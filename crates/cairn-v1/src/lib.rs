//! Reads a store of cairn v1, in its last shape, as one JSON document the engine migrates.

use cairn_core::refusal::{Reason, Refusal};
use rusqlite::{Connection, OpenFlags, Row};
use serde_json::{Value as J, json};
use std::collections::BTreeMap;
use std::path::Path;

const SECOND: i64 = 1_000_000_000;

fn unreadable(e: impl std::fmt::Display) -> Refusal {
    Refusal::new(Reason::StoreUnreadable, e.to_string())
}

struct Store(Connection);

impl Store {
    fn rows(
        &self,
        sql: &str,
        row: impl Fn(&Row) -> rusqlite::Result<J>,
    ) -> Result<Vec<J>, Refusal> {
        let mut q = self.0.prepare(sql).map_err(unreadable)?;
        let out = q.query_map([], |r| row(r)).map_err(unreadable)?;
        out.collect::<Result<_, _>>().map_err(unreadable)
    }

    fn by(&self, sql: &str) -> Result<BTreeMap<i64, Vec<J>>, Refusal> {
        let mut out: BTreeMap<i64, Vec<J>> = BTreeMap::new();
        for r in self.rows(sql, |r| {
            Ok(json!([
                r.get::<_, i64>(0)?,
                r.get::<_, rusqlite::types::Value>(1).map(value)?
            ]))
        })? {
            out.entry(r[0].as_i64().unwrap_or(0))
                .or_default()
                .push(r[1].clone());
        }
        Ok(out)
    }
}

fn value(v: rusqlite::types::Value) -> J {
    match v {
        rusqlite::types::Value::Integer(n) => json!(n),
        rusqlite::types::Value::Text(s) => json!(s),
        _ => J::Null,
    }
}

fn of(m: &BTreeMap<i64, Vec<J>>, n: i64) -> J {
    J::Array(m.get(&n).cloned().unwrap_or_default())
}

fn settings(folder: &Path) -> BTreeMap<String, String> {
    fn flat(prefix: &str, t: &toml::Table, out: &mut BTreeMap<String, String>) {
        for (k, v) in t {
            let key = if prefix.is_empty() {
                k.clone()
            } else {
                format!("{prefix}.{k}")
            };
            match v {
                toml::Value::Table(t) => flat(&key, t, out),
                toml::Value::String(s) => {
                    out.insert(key, s.clone());
                }
                other => {
                    out.insert(key, other.to_string());
                }
            }
        }
    }
    let mut out = BTreeMap::new();
    let text = std::fs::read_to_string(folder.join("settings.toml")).unwrap_or_default();
    if let Ok(t) = text.parse::<toml::Table>() {
        flat("", &t, &mut out);
    }
    out
}

/// The whole of a v1 store, read only: tasks, objectives, labels, links, focus, views, series, trace and settings.
pub fn read(db: &Path) -> Result<J, Refusal> {
    let c =
        Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(unreadable)?;
    let s = Store(c);
    let labels = s.by("SELECT task_number, label FROM labels ORDER BY label")?;
    let blockers =
        s.by("SELECT task_number, blocker_number FROM blockers ORDER BY blocker_number")?;
    let serves = s.by(
        "SELECT task_number, objective_number FROM task_objectives ORDER BY objective_number",
    )?;
    let steps: BTreeMap<i64, Vec<J>> = {
        let mut m: BTreeMap<i64, Vec<J>> = BTreeMap::new();
        for r in s.rows("SELECT task_number, title, done FROM steps ORDER BY task_number, place", |r| {
            Ok(json!([r.get::<_, i64>(0)?, {"title": r.get::<_, String>(1)?, "done": r.get::<_, i64>(2)? != 0}]))
        })? {
            m.entry(r[0].as_i64().unwrap_or(0)).or_default().push(r[1].clone());
        }
        m
    };
    let tasks = s.rows(
        "SELECT number, title, description, state, priority, deadline, estimate, because, archived, position FROM tasks ORDER BY number",
        |r| {
            let n: i64 = r.get(0)?;
            Ok(json!({
                "number": n, "title": r.get::<_, String>(1)?, "description": r.get::<_, String>(2)?,
                "state": r.get::<_, String>(3)?, "priority": r.get::<_, String>(4)?,
                "deadline": r.get::<_, String>(5)?, "estimate": r.get::<_, i64>(6)? / SECOND,
                "because": r.get::<_, String>(7)?, "archived": r.get::<_, i64>(8)? != 0,
                "position": r.get::<_, i64>(9)?,
                "labels": of(&labels, n), "blockers": of(&blockers, n),
                "objectives": of(&serves, n), "steps": J::Array(steps.get(&n).cloned().unwrap_or_default()),
            }))
        },
    )?;
    let o_labels = s.by("SELECT objective_number, label FROM objective_labels ORDER BY label")?;
    let waits = s.by("SELECT objective_number, waits_on FROM objective_waits ORDER BY waits_on")?;
    let objectives = s.rows(
        "SELECT number, title, description, state, priority, deadline, estimate, COALESCE(parent, 0), position FROM objectives ORDER BY number",
        |r| {
            let n: i64 = r.get(0)?;
            Ok(json!({
                "number": n, "title": r.get::<_, String>(1)?, "description": r.get::<_, String>(2)?,
                "state": r.get::<_, String>(3)?, "priority": r.get::<_, String>(4)?,
                "deadline": r.get::<_, String>(5)?, "estimate": r.get::<_, i64>(6)? / SECOND,
                "parent": r.get::<_, i64>(7)?, "position": r.get::<_, i64>(8)?,
                "labels": of(&o_labels, n), "waits_on": of(&waits, n),
            }))
        },
    )?;
    let named = |sql: &str| -> Result<BTreeMap<String, String>, Refusal> {
        Ok(s.rows(sql, |r| {
            Ok(json!([r.get::<_, String>(0)?, r.get::<_, String>(1)?]))
        })?
        .into_iter()
        .map(|p| {
            (
                p[0].as_str().unwrap_or("").to_string(),
                p[1].as_str().unwrap_or("").to_string(),
            )
        })
        .collect())
    };
    let colours = named("SELECT label, colour FROM label_colours")?;
    let scopes = named("SELECT label, scope FROM label_scopes")?;
    let kept = named("SELECT label, '' FROM labels_kept")?;
    let mut names: Vec<&String> = colours
        .keys()
        .chain(scopes.keys())
        .chain(kept.keys())
        .collect();
    names.sort();
    names.dedup();
    let label_rows: Vec<J> = names
        .into_iter()
        .map(|l| json!({"label": l, "kept": kept.contains_key(l), "colour": colours.get(l), "scope": scopes.get(l)}))
        .collect();
    let links = s.rows("SELECT low, high FROM links ORDER BY low, high", |r| {
        Ok(json!([r.get::<_, i64>(0)?, r.get::<_, i64>(1)?]))
    })?;
    let focused = s.rows("SELECT task_number FROM focused ORDER BY id", |r| {
        Ok(json!(r.get::<_, i64>(0)?))
    })?;
    let v_labels = s.by("SELECT view_id, label FROM view_labels ORDER BY label")?;
    let v_objectives =
        s.by("SELECT view_id, objective_number FROM view_objectives ORDER BY objective_number")?;
    let views = s.rows(
        "SELECT id, name, state, priority, due_before, itself, archived, with_archived, search, focus, unblocked FROM views ORDER BY place",
        |r| {
            let id: i64 = r.get(0)?;
            Ok(json!({
                "name": r.get::<_, String>(1)?, "state": r.get::<_, String>(2)?, "priority": r.get::<_, String>(3)?,
                "due_before": r.get::<_, String>(4)?, "itself": r.get::<_, i64>(5)? != 0,
                "archived": r.get::<_, i64>(6)? != 0, "with_archived": r.get::<_, i64>(7)? != 0,
                "search": r.get::<_, String>(8)?, "focus": r.get::<_, String>(9)?, "unblocked": r.get::<_, i64>(10)? != 0,
                "labels": of(&v_labels, id), "objectives": of(&v_objectives, id),
            }))
        },
    )?;
    let act = |r: &Row, first: usize| -> rusqlite::Result<J> {
        Ok(json!({
            "did": r.get::<_, String>(first)?, "task": r.get::<_, i64>(first + 1)?,
            "field": r.get::<_, String>(first + 2)?, "was": r.get::<_, String>(first + 3)?,
            "became": r.get::<_, String>(first + 4)?, "through": r.get::<_, String>(first + 5)?,
            "author": r.get::<_, String>(first + 6)?, "at": r.get::<_, String>(first + 7)?,
        }))
    };
    let mut acts: BTreeMap<i64, Vec<J>> = BTreeMap::new();
    for r in s.rows(
        "SELECT series_number, did, task_number, field, was, became, through, author, at, day FROM series_acts ORDER BY id",
        |r| {
            let mut a = act(r, 1)?;
            a["day"] = json!(r.get::<_, String>(9)?);
            Ok(json!([r.get::<_, i64>(0)?, a]))
        },
    )? {
        acts.entry(r[0].as_i64().unwrap_or(0)).or_default().push(r[1].clone());
    }
    let s_labels = s.by("SELECT series_number, label FROM series_labels ORDER BY label")?;
    let s_objectives = s.by(
        "SELECT series_number, objective_number FROM series_objectives ORDER BY objective_number",
    )?;
    let series = s.rows(
        "SELECT number, rule, start, stopped, title, priority, estimate, steps, arrives FROM series ORDER BY number",
        |r| {
            let n: i64 = r.get(0)?;
            Ok(json!({
                "number": n, "rule": r.get::<_, String>(1)?, "start": r.get::<_, String>(2)?,
                "stopped": r.get::<_, String>(3)?, "title": r.get::<_, String>(4)?,
                "priority": r.get::<_, String>(5)?, "estimate": r.get::<_, i64>(6)? / SECOND,
                "steps": r.get::<_, String>(7)?, "arrives": r.get::<_, String>(8)?,
                "labels": of(&s_labels, n), "objectives": of(&s_objectives, n),
                "acts": J::Array(acts.get(&n).cloned().unwrap_or_default()),
            }))
        },
    )?;
    let trace = s.rows(
        "SELECT did, task_number, field, was, became, through, author, at FROM trace ORDER BY id",
        |r| act(r, 0),
    )?;
    Ok(json!({
        "tasks": tasks, "objectives": objectives, "labels": label_rows, "links": links,
        "focused": focused, "views": views, "series": series, "trace": trace,
        "settings": db.parent().map(settings).unwrap_or_default(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_v1_store_is_read_whole() {
        let folder_kept = tempfile::tempdir().unwrap();
        let folder = folder_kept
            .path()
            .join(format!("cairn-v1-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let db = folder.join("cairn.db");
        let c = Connection::open(&db).unwrap();
        c.execute_batch(include_str!("schema.sql")).unwrap();
        c.execute_batch(
            "INSERT INTO tasks (number, title, state, priority, estimate, position) VALUES (4, 'Write', 'todo', 'high', 7200000000000, 0);
             INSERT INTO tasks (number, title, state, priority, position, because) VALUES (9, 'Read', 'blocked', 'normal', 1, 'Ana');
             INSERT INTO labels VALUES (4, 'docs');
             INSERT INTO blockers VALUES (9, 4);
             INSERT INTO steps VALUES (4, 0, 'Draft', 1);
             INSERT INTO links VALUES (4, 9);
             INSERT INTO objectives (number, title, state, priority) VALUES (1, 'Ship', 'active', 'high');
             INSERT INTO task_objectives VALUES (4, 1);
             INSERT INTO label_colours VALUES ('docs', 'teal');
             INSERT INTO labels_kept VALUES ('old');
             INSERT INTO focused (task_number) VALUES (4);
             INSERT INTO views (id, name, place, state) VALUES (1, 'Docs', 0, 'todo');
             INSERT INTO view_labels VALUES (1, 'docs');
             INSERT INTO series (number, rule, start, title, priority) VALUES (1, 'every day', '2026-11-01', 'Stand-up', 'normal');
             INSERT INTO series_acts (series_number, did, task_number, day, at) VALUES (1, 'made', 4, '2026-11-01', '2026-11-01T09:00:00Z');
             INSERT INTO trace (task_number, did, at, author) VALUES (4, 'created', '2026-11-01T09:00:00Z', 'ana');",
        )
        .unwrap();
        std::fs::write(
            folder.join("settings.toml"),
            "[archive]\ndays = 7\n[series]\non = true\n",
        )
        .unwrap();
        let got = read(&db).unwrap();
        assert_eq!(got["tasks"][0]["estimate"], 7200);
        assert_eq!(got["tasks"][0]["labels"], json!(["docs"]));
        assert_eq!(
            got["tasks"][0]["steps"],
            json!([{"title": "Draft", "done": true}])
        );
        assert_eq!(got["tasks"][1]["blockers"], json!([4]));
        assert_eq!(got["tasks"][1]["because"], "Ana");
        assert_eq!(got["links"], json!([[4, 9]]));
        assert_eq!(
            got["labels"],
            json!([
                {"label": "docs", "kept": false, "colour": "teal", "scope": null},
                {"label": "old", "kept": true, "colour": null, "scope": null}
            ])
        );
        assert_eq!(got["views"][0]["labels"], json!(["docs"]));
        assert_eq!(got["series"][0]["acts"][0]["task"], 4);
        assert_eq!(got["trace"][0]["author"], "ana");
        assert_eq!(
            got["settings"],
            json!({"archive.days": "7", "series.on": "true"})
        );
    }

    #[test]
    fn a_store_that_is_none_is_refused() {
        let got = read(Path::new("/nowhere/cairn.db"));
        assert_eq!(got.err().map(|r| r.reason), Some(Reason::StoreUnreadable));
    }
}
