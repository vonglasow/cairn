//! A v1 store, read by the node, made into this board: numbers, days and trace kept.

use super::task::{Tasks, no};
use super::{Answer, Context, Engine, In, Result, labels, views};
use crate::doc::Entry;
use crate::input::day::{self, Day};
use crate::model::objective::Objective;
use crate::model::series::{Act, Series};
use crate::model::settings::{self, Level};
use crate::model::task::{Step, Task};
use crate::model::words::{Column, ObjectiveState, Priority, Surface};
use crate::numbers;
use crate::refusal::Reason;
use loro::{TreeID, TreeParentId};
use serde_json::{Value as J, json};
use std::collections::BTreeMap;

fn items<'a>(v: &'a J, k: &str) -> &'a [J] {
    v[k].as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn text(v: &J, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}

fn int(v: &J, k: &str) -> u64 {
    v[k].as_u64().unwrap_or(0)
}

fn nums(v: &J, k: &str) -> Vec<u64> {
    let mut out: Vec<u64> = items(v, k).iter().filter_map(J::as_u64).collect();
    out.sort_unstable();
    out
}

fn words(v: &J, k: &str) -> Vec<String> {
    let mut out: Vec<String> = items(v, k)
        .iter()
        .filter_map(|x| x.as_str().map(String::from))
        .collect();
    out.sort();
    out
}

fn ms(at: &str) -> u64 {
    day::moment_ms(at).unwrap_or(0)
}

/// What a v1 store holds, counted as the migration would make it.
fn counts(f: &J) -> J {
    let steps: usize = items(f, "tasks")
        .iter()
        .map(|t| items(t, "steps").len())
        .sum();
    json!({
        "tasks": items(f, "tasks").len(), "objectives": items(f, "objectives").len(),
        "labels": items(f, "labels").len(), "steps": steps, "links": items(f, "links").len(),
        "views": items(f, "views").len(), "series": items(f, "series").len(),
        "trace": items(f, "trace").len(),
    })
}

fn surface(through: &str) -> Surface {
    match through {
        "gui" => Surface::Desktop,
        "mcp" => Surface::Agent,
        _ => Surface::CommandLine,
    }
}

fn field(v1: &str) -> &str {
    match v1 {
        "because" => "reason",
        "links" => "linked",
        "blockers" => "blocked_by",
        f => f,
    }
}

/// One v1 trace row as the entry cairn writes for it.
fn entry(e: &mut Engine, cx: &Context, ids: &BTreeMap<u64, String>, x: &J) -> Entry {
    let did = text(x, "did");
    let (action, before, after) = match did.as_str() {
        "created" => ("task.new", String::new(), "{}".to_string()),
        "deleted" => (
            "task.delete",
            json!({"number": int(x, "task")}).to_string(),
            String::new(),
        ),
        "focus taken" => ("task.focus", String::new(), String::new()),
        "focus released" => ("task.unfocus", String::new(), String::new()),
        "time added" => {
            let said = text(x, "became");
            let secs = match said.strip_prefix('-') {
                Some(d) => -(day::seconds(d).unwrap_or(0) as i64),
                None => day::seconds(&said).unwrap_or(0) as i64,
            };
            ("timesheet.add", text(x, "was"), secs.to_string())
        }
        _ => {
            let f = match text(x, "field").as_str() {
                "" => "place".to_string(),
                f => field(f).to_string(),
            };
            let was = json!({ f.as_str(): text(x, "was") }).to_string();
            let became = json!({ f.as_str(): text(x, "became") }).to_string();
            ("task.edit", was, became)
        }
    };
    // v1 has one focus a board: its time is the person's who migrates it.
    let person = match (action, text(x, "author")) {
        ("task.focus" | "task.unfocus" | "timesheet.add", _) => cx.person.clone(),
        (_, a) if a.is_empty() => cx.person.clone(),
        (_, a) => a,
    };
    let (before, after) = match action {
        "task.focus" => (before, person.clone()),
        "task.unfocus" => (person.clone(), after),
        _ => (before, after),
    };
    Entry {
        at: e.hlc.tick(ms(&text(x, "at"))),
        person,
        device: e.device.clone(),
        surface: surface(&text(x, "through")),
        action: action.into(),
        target: ids.get(&int(x, "task")).cloned().unwrap_or_default(),
        before,
        after,
    }
}

fn objectives_in(e: &Engine, f: &J) -> Result<()> {
    let mut all: Vec<&J> = items(f, "objectives").iter().collect();
    all.sort_by_key(|o| (int(o, "parent") != 0, int(o, "position"), int(o, "number")));
    let mut made: BTreeMap<u64, TreeID> = BTreeMap::new();
    let tree = e.board.objectives();
    for o in &all {
        let parent = made.get(&int(o, "parent")).copied();
        let node = match parent {
            Some(p) => TreeParentId::Node(p),
            None => TreeParentId::Root,
        };
        let id = tree.create(node)?;
        made.insert(int(o, "number"), id);
        let ob = Objective {
            number: Some(int(o, "number")),
            title: text(o, "title"),
            description: text(o, "description"),
            state: ObjectiveState::from_word(&text(o, "state")).unwrap_or(ObjectiveState::Active),
            priority: Priority::from_word(&text(o, "priority")).unwrap_or_default(),
            labels: words(o, "labels"),
            deadline: Day::parse(&text(o, "deadline")),
            estimate: int(o, "estimate"),
            parent,
            waits_on: nums(o, "waits_on"),
            ..Objective::new(id)
        };
        ob.write(&e.board, None)?;
    }
    Ok(())
}

fn tasks_in(e: &mut Engine, cx: &mut Context, f: &J) -> Result<BTreeMap<u64, String>> {
    let ids: BTreeMap<u64, String> = items(f, "tasks")
        .iter()
        .map(|t| (int(t, "number"), cx.ids.next_id()))
        .collect();
    let mut since: BTreeMap<u64, (u64, u64)> = BTreeMap::new();
    for x in items(f, "trace") {
        let at = ms(&text(x, "at"));
        let s = since.entry(int(x, "task")).or_insert((at, at));
        if text(x, "did") == "moved" || text(x, "field") == "column" {
            s.1 = at;
        }
    }
    let mut order: Vec<&J> = items(f, "tasks").iter().collect();
    order.sort_by_key(|t| (int(t, "position"), int(t, "number")));
    for t in order {
        let n = int(t, "number");
        let column = Column::from_word(&text(t, "state")).unwrap_or(Column::Todo);
        let (created, moved) = since.get(&n).copied().unwrap_or((cx.now_ms, cx.now_ms));
        let all = Tasks::of(e);
        let task = Task {
            id: ids[&n].clone(),
            number: Some(n),
            title: text(t, "title"),
            description: text(t, "description"),
            column,
            rank: all.last_rank(column, ""),
            priority: Priority::from_word(&text(t, "priority")).unwrap_or_default(),
            labels: words(t, "labels"),
            blockers: nums(t, "blockers")
                .iter()
                .filter_map(|b| ids.get(b).cloned())
                .collect(),
            objectives: nums(t, "objectives"),
            reason: text(t, "because"),
            deadline: Day::parse(&text(t, "deadline")),
            estimate: int(t, "estimate"),
            archived: t["archived"] == true,
            created_ms: created,
            column_since_ms: moved,
            steps: items(t, "steps")
                .iter()
                .map(|s| Step {
                    title: text(s, "title"),
                    done: s["done"] == true,
                })
                .collect(),
            ..Task::default()
        };
        task.write(&e.board, None)?;
    }
    for l in items(f, "links") {
        if let (Some(a), Some(b)) = (
            l[0].as_u64().and_then(|n| ids.get(&n)),
            l[1].as_u64().and_then(|n| ids.get(&n)),
        ) {
            e.board.link(a, b)?;
        }
    }
    Ok(ids)
}

fn series_in(e: &mut Engine, cx: &mut Context, f: &J, ids: &BTreeMap<u64, String>) -> Result<()> {
    for s in items(f, "series") {
        let one = Series {
            id: cx.ids.next_id(),
            number: Some(int(s, "number")),
            title: text(s, "title"),
            priority: Priority::from_word(&text(s, "priority")).unwrap_or_default(),
            estimate: int(s, "estimate"),
            arrives: Column::from_word(&text(s, "arrives")).unwrap_or(Column::Todo),
            rule: text(s, "rule"),
            start: Day::parse(&text(s, "start")).unwrap_or_else(|| Day::of_ms(cx.now_ms, &cx.zone)),
            stopped: Day::parse(&text(s, "stopped")),
            labels: words(s, "labels"),
            steps: text(s, "steps")
                .split('\n')
                .filter(|x| !x.is_empty())
                .map(String::from)
                .collect(),
            objectives: nums(s, "objectives"),
        };
        one.write(&e.board, None)?;
        for a in items(s, "acts") {
            let task = ids.get(&int(a, "task")).cloned().unwrap_or_default();
            one.record(
                &e.board,
                &Act {
                    did: text(a, "did"),
                    task: task.clone(),
                    day: text(a, "day"),
                    field: text(a, "field"),
                    was: text(a, "was"),
                    became: text(a, "became"),
                    by: text(a, "author"),
                    through: text(a, "through"),
                    at_ms: ms(&text(a, "at")),
                },
            )?;
            if let (true, Some(mut t)) = (text(a, "did") == "made", Task::read(&e.board, &task)) {
                let was = t.clone();
                t.series = one.id.clone();
                t.day = Day::parse(&text(a, "day"));
                t.write(&e.board, Some(&was))?;
            }
        }
    }
    Ok(())
}

fn rest_in(e: &mut Engine, cx: &mut Context, f: &J, ids: &BTreeMap<u64, String>) -> Result<J> {
    for l in items(f, "labels") {
        let m = labels::meta(e, &text(l, "label"))?;
        if l["kept"] == true {
            m.insert("kept", true)?;
        }
        for k in ["colour", "scope"] {
            if !text(l, k).is_empty() {
                m.insert(k, text(l, k))?;
            }
        }
    }
    for (at, v) in items(f, "views").iter().enumerate() {
        let view = views::View {
            name: text(v, "name"),
            column: text(v, "state"),
            priority: text(v, "priority"),
            due_before: text(v, "due_before"),
            focus: text(v, "focus"),
            search: text(v, "search"),
            objectives: nums(v, "objectives"),
            labels: words(v, "labels"),
            itself: v["itself"] == true,
            archived: v["archived"] == true,
            with_archived: v["with_archived"] == true,
            unblocked: v["unblocked"] == true,
        };
        views::put(e, at, &view)?;
    }
    let mut left_out = vec![];
    for (k, v) in f["settings"].as_object().into_iter().flatten() {
        let said = v.as_str().unwrap_or("");
        let key = settings::key(k).filter(|key| key.read(said).is_ok());
        match key.map(|key| key.levels) {
            Some(l) if l.contains(&Level::Board) => e.board.settings().insert(k, said)?,
            Some(l) if l.contains(&Level::Person) => {
                super::settings::person_mut(e)?.insert(k, said)?
            }
            _ => left_out.push(k.clone()),
        }
    }
    let mut traced = ids.clone();
    for x in items(f, "trace") {
        traced
            .entry(int(x, "task"))
            .or_insert_with(|| cx.ids.next_id());
    }
    let mut entries: Vec<Entry> = vec![];
    for x in items(f, "trace") {
        let target = traced.get(&int(x, "task")).cloned().unwrap_or_default();
        let made = entries
            .iter_mut()
            .rfind(|y| y.action == "task.new" && y.target == target);
        match (text(x, "did").as_str(), text(x, "field"), made) {
            ("created", f, Some(m)) if !f.is_empty() => {
                let mut after: J = serde_json::from_str(&m.after).unwrap_or_default();
                if let Some(o) = after.as_object_mut() {
                    o.insert(field(&f).to_string(), json!(text(x, "became")));
                }
                m.after = after.to_string();
            }
            _ => entries.push(entry(e, cx, &traced, x)),
        }
    }
    for x in &entries {
        e.trace.record(x)?;
    }
    let focus = e.board.focus_of(&cx.person)?;
    for n in items(f, "focused").iter().filter_map(J::as_u64) {
        let Some(id) = ids.get(&n) else { continue };
        let since = entries
            .iter()
            .rev()
            .find(|x| x.action == "task.focus" && &x.target == id)
            .map_or(cx.now_ms, |x| x.at.ms);
        focus.insert(id, since as i64)?;
    }
    Ok(json!(left_out))
}

fn migrate(e: &mut Engine, cx: &mut Context, f: &J) -> Result<J> {
    if !Tasks::of(e).0.is_empty() {
        return Err(no(Reason::MigrationNotEmpty, ""));
    }
    objectives_in(e, f)?;
    let ids = tasks_in(e, cx, f)?;
    series_in(e, cx, f, &ids)?;
    let left_out = rest_in(e, cx, f, &ids)?;
    let top = |k: &str| {
        items(f, k)
            .iter()
            .map(|x| int(x, "number"))
            .max()
            .unwrap_or(0)
    };
    for (range, k) in [
        ("", "tasks"),
        ("/objective", "objectives"),
        ("/series", "series"),
    ] {
        numbers::after(&e.board, &format!("{}{range}", e.device), top(k))?;
    }
    Ok(left_out)
}

fn read(cx: &Context) -> Result<J> {
    let given = cx.given.as_deref().ok_or_else(|| {
        no(
            Reason::NothingToMigrate,
            format!("format {}", crate::doc::format::FORMAT),
        )
    })?;
    serde_json::from_str(given).map_err(|x| no(Reason::StoreUnreadable, x.to_string()))
}

/// The format the board is in, and the one this build writes.
pub(super) fn list(e: &Engine) -> Answer {
    let writes = crate::doc::format::FORMAT;
    let format = crate::doc::format::format(&e.board).unwrap_or(writes);
    Answer {
        shape: "Ledger",
        body: json!({"format": format, "writes": writes}),
    }
}

/// Says what a v1 store would become, and changes nothing.
pub(super) fn show(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let f = read(cx)?;
    let left_out = migrate(&mut e.trial(), cx, &f)?;
    Ok(Answer {
        shape: "Shape",
        body: json!({"from": input.text("from"), "holds": counts(&f), "left_out": left_out}),
    })
}

/// Makes a v1 store into this board, which must hold no task yet, once the person agrees.
pub(super) fn apply(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let f = read(cx)?;
    let left_out = migrate(e, cx, &f)?;
    Ok(Answer {
        shape: "Applied",
        body: json!({"from": input.text("from"), "holds": counts(&f), "left_out": left_out}),
    })
}
