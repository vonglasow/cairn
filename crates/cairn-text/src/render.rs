//! An answer as a person reads it: a record, a table, a tree, or a refusal.

use crate::message::{Lang, message_in};
use anstyle::{AnsiColor, Style as Tone};
use cairn_core::refusal::Refusal;
use serde_json::Value as J;

/// How text is written: in which language, and with tones or not.
#[derive(Debug, Clone, Copy)]
pub struct Style {
    /// The language.
    pub lang: Lang,
    /// Tones as ANSI codes; none when the output is not a terminal.
    pub tones: bool,
}

impl Default for Style {
    fn default() -> Style {
        Style {
            lang: crate::spoken(),
            tones: false,
        }
    }
}

const LISTS: &[(&str, &[&str])] = &[
    (
        "tasks",
        &["number", "title", "column", "priority", "deadline"],
    ),
    (
        "objectives",
        &["number", "title", "state", "priority", "deadline"],
    ),
    (
        "workspaces",
        &["name", "default", "here", "colour", "folder"],
    ),
    ("left", &["left"]),
    ("devices", &["name", "this", "key"]),
    ("backups", &["number", "made", "why", "damaged"]),
    ("trash", &["number", "title", "steps", "at", "until"]),
    ("conflicts", &["rule", "tasks"]),
    (
        "labels",
        &["label", "colour", "scope", "tasks", "objectives"],
    ),
    ("views", &["name"]),
    ("series", &["number", "title", "rule", "state"]),
    ("settings", &["key", "value", "from"]),
    ("agents", &["short", "state", "name", "folder", "waiting"]),
];

fn tone_of(key: &str, value: &str) -> Option<Tone> {
    let c = match (key, value) {
        ("column" | "state", "done" | "reached") => AnsiColor::Green,
        ("column" | "state", "blocked" | "abandoned") => AnsiColor::Red,
        ("column", "current") | ("state", "active") => AnsiColor::Yellow,
        ("priority", "critical") => return Some(AnsiColor::Red.on_default().bold()),
        ("priority", "high") => AnsiColor::Yellow,
        _ => return None,
    };
    Some(c.on_default())
}

fn said(v: &J, style: &Style) -> String {
    match v {
        J::String(s) => s.clone(),
        J::Bool(true) => message_in(style.lang, "yes", &[]).unwrap_or_default(),
        J::Bool(false) | J::Null => String::new(),
        J::Array(a) => a
            .iter()
            .map(|x| said(x, style))
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        J::Number(n) => n.to_string(),
        J::Object(o) => o
            .iter()
            .map(|(k, v)| format!("{} {}", label(k, style), said(v, style)))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

fn label(key: &str, style: &Style) -> String {
    message_in(style.lang, &format!("field-{key}"), &[]).unwrap_or_else(|| key.replace('_', " "))
}

fn toned(key: &str, text: &str, width: usize, style: &Style) -> String {
    let padded = format!("{text:width$}");
    match tone_of(key, text).filter(|_| style.tones) {
        Some(t) => format!("{t}{padded}{t:#}"),
        None => padded,
    }
}

fn width(s: &str) -> usize {
    s.chars().count()
}

fn line(cells: Vec<String>) -> String {
    format!("{}\n", cells.join("  ").trim_end())
}

/// Rows of a list, aligned under a header.
fn table(rows: &[&J], columns: &[&str], indent: &[usize], style: &Style) -> String {
    let texts: Vec<Vec<String>> = rows
        .iter()
        .zip(indent)
        .map(|(r, d)| {
            columns
                .iter()
                .map(|c| match (*c, d) {
                    ("title", d) if *d > 0 => {
                        format!("{}└ {}", "  ".repeat(d - 1), said(&r[*c], style))
                    }
                    _ => said(&r[*c], style),
                })
                .collect()
        })
        .collect();
    let header: Vec<String> = columns.iter().map(|c| label(c, style)).collect();
    let widths: Vec<usize> = (0..columns.len())
        .map(|i| {
            texts
                .iter()
                .map(|t| width(&t[i]))
                .chain([width(&header[i])])
                .max()
                .unwrap_or(0)
        })
        .collect();
    let mut out = line(
        header
            .iter()
            .zip(&widths)
            .map(|(h, w)| format!("{h:w$}"))
            .collect(),
    );
    for t in &texts {
        out += &line(
            columns
                .iter()
                .zip(t)
                .zip(&widths)
                .map(|((c, x), w)| toned(c, x, *w, style))
                .collect(),
        );
    }
    out
}

/// Objectives in their tree: each under its parent, one level deeper.
pub fn tree(rows: &[J]) -> (Vec<&J>, Vec<usize>) {
    fn under<'a>(rows: &'a [J], parent: &J, depth: usize, out: &mut (Vec<&'a J>, Vec<usize>)) {
        for r in rows
            .iter()
            .filter(|r| &r["parent"] == parent || (parent.is_null() && r["parent"] == 0))
        {
            out.0.push(r);
            out.1.push(depth);
            under(rows, &r["number"], depth + 1, out);
        }
    }
    let mut out = (vec![], vec![]);
    under(rows, &J::Null, 0, &mut out);
    let missed: Vec<&J> = rows.iter().filter(|r| !out.0.contains(r)).collect();
    out.1.extend(missed.iter().map(|_| 0));
    out.0.extend(missed);
    out
}

fn first(k: &str) -> usize {
    ["number", "title"]
        .iter()
        .position(|f| *f == k)
        .unwrap_or(2)
}

/// A list no table is made for: each row, the rows of its own lists under it.
fn rows_of(list: &[J]) -> (Vec<&J>, Vec<usize>) {
    let mut out = (vec![], vec![]);
    for r in list {
        out.0.push(r);
        out.1.push(0);
        let inner = r.as_object().into_iter().flat_map(|o| o.values());
        for x in inner
            .filter_map(J::as_array)
            .flatten()
            .filter(|x| x.is_object())
        {
            out.0.push(x);
            out.1.push(1);
        }
    }
    out
}

/// The short fields of rows that one of them fills, number and title first.
fn columns_of<'a>(rows: &[&'a J], style: &Style) -> Vec<&'a str> {
    let mut cols: Vec<&str> = vec![];
    for (k, v) in rows.iter().filter_map(|r| r.as_object()).flatten() {
        let filled = || rows.iter().any(|r| !said(&r[k], style).is_empty());
        if !v.is_object() && !v.is_array() && !cols.contains(&k.as_str()) && filled() {
            cols.push(k);
        }
    }
    cols.sort_by_key(|k| first(k));
    cols
}

/// One thing, a field a line: what it says, aligned after the name of each field.
fn record(o: &serde_json::Map<String, J>, style: &Style) -> String {
    let mut shown: Vec<(&String, String)> = o
        .iter()
        .filter(|(_, v)| {
            let nested = |x: &J| x.is_object() || x.is_array();
            !v.as_object().is_some_and(|o| o.values().any(nested))
                && !v.as_array().is_some_and(|a| a.iter().any(J::is_object))
        })
        .map(|(k, v)| (k, said(v, style)))
        .filter(|(_, v)| !v.is_empty())
        .collect();
    shown.sort_by_key(|(k, _)| first(k));
    let names: Vec<String> = shown.iter().map(|(k, _)| label(k, style)).collect();
    let w = names.iter().map(|n| width(n)).max().unwrap_or(0);
    let mut out = String::new();
    for ((k, v), n) in shown.iter().zip(&names) {
        out += &line(vec![format!("{n:w$}"), toned(k, v, 0, style)]);
    }
    out
}

/// Cells a line, each column as wide as its widest cell in the lines around it that go past it; the last cell of a line is free.
fn aligned(rows: &[Vec<String>]) -> String {
    let mut widths: Vec<Vec<usize>> = rows
        .iter()
        .map(|r| vec![0; r.len().saturating_sub(1)])
        .collect();
    let most = rows.iter().map(Vec::len).max().unwrap_or(0);
    for c in 0..most {
        let mut i = 0;
        while i < rows.len() {
            let start = i;
            while i < rows.len() && rows[i].len() > c + 1 {
                i += 1;
            }
            let w = rows[start..i]
                .iter()
                .map(|r| width(&r[c]))
                .max()
                .unwrap_or(0);
            widths[start..i].iter_mut().for_each(|r| r[c] = w);
            i += usize::from(i == start);
        }
    }
    rows.iter()
        .zip(&widths)
        .map(|(r, w)| {
            let cells = r.iter().zip(w).map(|(c, w)| format!("{c:w$}"));
            line(cells.chain(r.last().cloned()).collect())
        })
        .collect()
}

/// The fields a new task was made with, each under the act that made it.
fn born(a: &J) -> bool {
    a["did"] == "created" && a["field"].as_str().is_some_and(|f| !f.is_empty())
}

/// An act as its cells: when, what, what it went from and to, and who did it through what.
fn act(a: &J, style: &Style) -> Vec<String> {
    let s = |k: &str| a[k].as_str().unwrap_or_default();
    let say =
        |id: &str, args: &[(&str, &str)]| message_in(style.lang, id, args).unwrap_or_default();
    let at: String = s("at").replacen('T', " ", 1).chars().take(16).collect();
    let (field, was, became) = (s("field"), s("was"), s("became"));
    let nothing = |v: &str| {
        if v.is_empty() {
            "—".to_string()
        } else {
            v.to_string()
        }
    };
    let rest = match (s("did"), field) {
        ("time added", _) if was.is_empty() => became.to_string(),
        ("time added", _) => say("trace-for", &[("took", became), ("day", was)]),
        (_, "") if !became.is_empty() => became.to_string(),
        (_, "") => was.to_string(),
        _ if was.is_empty() && became.is_empty() => String::new(),
        _ => format!("{} → {}", nothing(was), nothing(became)),
    };
    let credit: Vec<String> = [
        ("trace-by", "who", s("by")),
        ("trace-through", "what", s("through")),
    ]
    .iter()
    .filter(|(_, _, v)| !v.is_empty())
    .map(|(id, k, v)| say(id, &[(k, v)]))
    .collect();
    let credit = match credit.is_empty() {
        true => String::new(),
        false => format!("  ({})", credit.join(", ")),
    };
    let what = if field.is_empty() { s("did") } else { field };
    match rest.is_empty() {
        true => vec![at, format!("{what}{credit}")],
        false => vec![at, what.to_string(), format!("{rest}{credit}")],
    }
}

/// The acts of one task, oldest first, the fields it was made with under its birth; or of several, each naming its task.
fn trace(acts: &[J], style: &Style) -> String {
    let one = acts.windows(2).all(|w| w[0]["task"] == w[1]["task"]);
    let rows: Vec<Vec<String>> = match one {
        true => acts
            .iter()
            .map(|a| match born(a) {
                true => vec![
                    String::new(),
                    said(&a["field"], style),
                    said(&a["became"], style),
                ],
                false => act(a, style),
            })
            .collect(),
        false => acts
            .iter()
            .filter(|a| !born(a))
            .map(|a| {
                let mut r = act(a, style);
                r.insert(1, format!("#{}", said(&a["task"], style)));
                r
            })
            .collect(),
    };
    match rows.is_empty() {
        true => line(vec![
            message_in(style.lang, "trace-nothing", &[]).unwrap_or_default(),
        ]),
        false => aligned(&rows),
    }
}

/// An answer as a person reads it.
pub fn render(body: &J, style: &Style) -> String {
    let Some(o) = body.as_object() else {
        return line(vec![said(body, style)]);
    };
    if let Some(acts) = o.get("acts").and_then(J::as_array) {
        return trace(acts, style);
    }
    if let Some(hook) = o.get("hook") {
        return format!("{hook}\n");
    }
    if let Some(words) = o.get("words").and_then(J::as_array) {
        let mut rest = o.clone();
        rest.remove("words");
        let mut out = record(&rest, style) + "\n";
        for (i, w) in words.iter().enumerate() {
            out += &format!("{:>2}  {}\n", i + 1, w.as_str().unwrap_or_default());
        }
        return out;
    }
    if let Some(peers) = o
        .get("peers")
        .and_then(J::as_array)
        .filter(|p| !p.is_empty())
    {
        let rows: Vec<&J> = peers.iter().collect();
        return record(o, style) + &table(&rows, &["name", "met"], &vec![0; rows.len()], style);
    }
    if let (Some(_), Some(kept)) = (o.get("back"), o.get("backups").and_then(J::as_array)) {
        let mut rest = o.clone();
        rest.remove("backups");
        let rows: Vec<&J> = kept.iter().collect();
        let columns = ["number", "made", "why", "damaged"];
        return record(&rest, style) + "\n" + &table(&rows, &columns, &vec![0; rows.len()], style);
    }
    let lists: Vec<(&str, &[&str])> = LISTS
        .iter()
        .filter(|(k, _)| {
            o.get(*k)
                .and_then(J::as_array)
                .is_some_and(|a| a.first().is_some_and(J::is_object))
        })
        .copied()
        .collect();
    if lists.is_empty() {
        let mut out = record(o, style);
        for a in o.values().filter_map(J::as_array) {
            if !a.first().is_some_and(J::is_object) {
                continue;
            }
            let (rows, depth) = rows_of(a);
            if !out.is_empty() {
                out += "\n";
            }
            out += &table(&rows, &columns_of(&rows, style), &depth, style);
        }
        if out.is_empty() && o.values().any(J::is_array) {
            out = line(vec![
                message_in(style.lang, "none", &[]).unwrap_or_default(),
            ]);
        }
        return out;
    }
    let mut out = String::new();
    if let Some(place) = o.get("place").and_then(J::as_object) {
        out += &record(place, style);
        out += "\n";
    }
    for (k, columns) in lists {
        let rows = o[k].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let (rows, depth) = match rows.iter().any(|r| r.get("parent").is_some()) {
            true => tree(rows),
            false => (rows.iter().collect(), vec![0; rows.len()]),
        };
        out += &table(&rows, columns, &depth, style);
    }
    out
}

/// A refusal as a person reads it: the reason and what was found, then why and what to do.
pub fn refusal(r: &Refusal, style: &Style) -> String {
    let word = message_in(style.lang, "refused", &[]).unwrap_or_default();
    let head = match style.tones {
        true => {
            let t = AnsiColor::Red.on_default().bold();
            format!("{t}{word}{t:#}")
        }
        false => word,
    };
    let why = message_in(style.lang, &format!("refusal-{}", r.reason), &[])
        .map(|s| format!("  {s}\n"))
        .unwrap_or_default();
    match r.detail.is_empty() {
        true => format!("{head}  {}\n{why}", r.reason),
        false => format!("{head}  {}: {}\n{why}", r.reason, r.detail),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cairn_core::refusal::Reason;
    use serde_json::json;

    const PLAIN: Style = Style {
        lang: Lang::En,
        tones: false,
    };

    #[test]
    fn every_reason_says_why_and_what_to_do() {
        for r in Reason::ALL {
            let said = message_in(Lang::En, &format!("refusal-{r}"), &[]).unwrap_or_default();
            assert!(said.ends_with('.') && said.contains(". "), "{r}: {said}");
        }
    }

    #[test]
    fn a_decision_prints_the_hook_as_claude_code_reads_it() {
        let d = json!({"session": "a3f9c1d2", "answer": "allow", "hook": {"a": 1}});
        assert_eq!(render(&d, &PLAIN), "{\"a\":1}\n");
        assert_eq!(render(&json!({}), &PLAIN), "");
        let listed = json!({"agents": [{"short": "a3f9c1", "state": "waiting", "name": "spec", "folder": "/w", "waiting": "permission", "task": {"number": 1}}], "waiting": 1});
        assert!(render(&listed, &PLAIN).contains("a3f9c1"));
    }

    #[test]
    fn a_task_reads_as_a_record() {
        let body = json!({"objectives": [], "number": 4, "title": "Write", "column": "current", "priority": "high",
            "labels": ["docs", "core"], "archived": false, "steps": [{"title": "Draft", "done": true}]});
        insta::assert_snapshot!(render(&body, &PLAIN));
    }

    #[test]
    fn the_place_of_the_backups_reads_above_them() {
        let body = json!({"place": {"to": "/Volumes/B", "reached": "2026-12-10 09:00", "since": null, "waiting": 0},
            "backups": [{"number": 1, "made": "2026-12-10 09:00"}]});
        assert_eq!(
            render(&body, &PLAIN),
            "reached  2026-12-10 09:00\nto       /Volumes/B\nwaiting  0\n\n#  made              why  damaged\n1  2026-12-10 09:00\n"
        );
    }

    #[test]
    fn a_check_says_what_reads_then_the_backups() {
        let body = json!({"folder": "/w", "board": "damaged", "trace": "reads",
            "aside": ["board.damaged-2026-12-10T0902.loro"], "back": 1, "devices": 1,
            "backups": [{"number": 1, "made": "2026-12-10 09:00"},
                {"number": 2, "made": "2026-12-10 10:00", "damaged": true}]});
        assert_eq!(
            render(&body, &PLAIN),
            "aside    board.damaged-2026-12-10T0902.loro\nback     1\nboard    damaged\ndevices  1\nfolder   /w\ntrace    reads\n\n#  made              why  damaged\n1  2026-12-10 09:00\n2  2026-12-10 10:00       yes\n"
        );
    }

    #[test]
    fn what_a_backup_holds_reads_on_its_line() {
        let body = json!({"number": 1, "made": "2026-11-18 10:00", "holds": {"tasks": 3, "objectives": 1}});
        assert_eq!(
            render(&body, &PLAIN),
            "#      1\nholds  objectives 1, tasks 3\nmade   2026-11-18 10:00\n"
        );
        let body = json!({"backups": [{"number": 1, "made": "2026-11-18 10:00"},
            {"number": 2, "made": "2026-11-19 10:00", "why": "automatic"}]});
        assert_eq!(
            render(&body, &PLAIN),
            "#  made              why        damaged\n1  2026-11-18 10:00\n2  2026-11-19 10:00  automatic\n"
        );
    }

    #[test]
    fn a_conflict_reads_its_rule_and_its_tasks() {
        let body = json!({"conflicts": [{"rule": "blocking-cycle", "tasks": [3, 9], "ways": []}]});
        assert_eq!(
            render(&body, &PLAIN),
            "rule            tasks\nblocking-cycle  3, 9\n"
        );
    }

    #[test]
    fn the_trash_reads_a_task_a_line() {
        let body = json!({"trash": [{"number": 8, "title": "Fix", "steps": 3, "at": "2026-12-10T18:20:00Z", "until": "2027-01-09"}]});
        assert_eq!(
            render(&body, &PLAIN),
            "#  title  steps  at                    until\n8  Fix    3      2026-12-10T18:20:00Z  2027-01-09\n"
        );
    }

    #[test]
    fn a_trace_reads_an_act_a_line_and_a_new_task_field_by_field() {
        let body = json!({"acts": [
            {"task": 2, "did": "created", "by": "avg", "through": "cli", "at": "2026-11-15T21:30:28Z"},
            {"task": 2, "did": "created", "field": "title", "became": "One", "at": "2026-11-15T21:30:28Z"},
            {"task": 2, "did": "changed", "field": "column", "was": "backlog", "became": "current", "by": "avg", "at": "2026-11-19T00:44:00Z"},
            {"task": 2, "did": "changed", "field": "deadline", "was": "2026-12-01", "became": "", "at": "2026-11-19T00:45:00Z"},
            {"task": 2, "did": "focus taken", "through": "desktop", "at": "2026-11-19T00:46:00Z"}
        ]});
        assert_eq!(
            render(&body, &PLAIN),
            "2026-11-15 21:30  created  (by avg, through cli)\n\
             \x20                 title     One\n\
             2026-11-19 00:44  column    backlog → current  (by avg)\n\
             2026-11-19 00:45  deadline  2026-12-01 → —\n\
             2026-11-19 00:46  focus taken  (through desktop)\n"
        );
        let body = json!({"acts": [
            {"task": 2, "did": "created", "at": "2026-11-15T21:30:28Z"},
            {"task": 2, "did": "created", "field": "title", "became": "One", "at": "2026-11-15T21:30:28Z"},
            {"task": 12, "did": "time added", "was": "2026-11-17", "became": "1h", "at": "2026-11-17T10:00:00Z"}
        ]});
        assert_eq!(
            render(&body, &PLAIN),
            "2026-11-15 21:30  #2   created\n2026-11-17 10:00  #12  time added  1h for 2026-11-17\n"
        );
        assert_eq!(render(&json!({"acts": []}), &PLAIN), "nothing was done\n");
    }

    #[test]
    fn a_list_out_of_the_known_ones_reads_as_a_table() {
        let steps = json!({"task": 1, "steps": [{"title": "Read", "done": true}, {"title": "Write", "done": false}]});
        assert_eq!(
            render(&steps, &PLAIN),
            "task  1\n\ntitle  done\nRead   yes\nWrite\n"
        );
        let days = json!({"days": [{"day": "2026-12-15", "minutes": 30, "tasks": [
            {"number": 1, "title": "Spec", "minutes": 30, "left_open_at_midnight": false}]}]});
        assert_eq!(
            render(&days, &PLAIN),
            "#  title   day         minutes\n           2026-12-15  30\n1  └ Spec              30\n"
        );
    }

    #[test]
    fn an_empty_list_says_there_is_none() {
        assert_eq!(render(&json!({"views": []}), &PLAIN), "none\n");
        assert_eq!(
            render(&json!({"in_focus": [], "tasks": []}), &PLAIN),
            "none\n"
        );
    }

    #[test]
    fn tasks_read_as_a_table() {
        let body = json!({"tasks": [
            {"number": 4, "title": "Write", "column": "current", "priority": "high", "deadline": "2026-11-20"},
            {"number": 12, "title": "Read the spec", "column": "done", "priority": "normal", "deadline": ""}
        ]});
        insta::assert_snapshot!(render(&body, &PLAIN));
        insta::assert_snapshot!(
            "tasks_in_tones",
            render(
                &body,
                &Style {
                    tones: true,
                    ..PLAIN
                }
            )
        );
    }

    #[test]
    fn devices_read_as_a_table() {
        let body = json!({"devices": [
            {"name": "laptop", "this": true, "key": "1a60"},
            {"name": "phone", "this": false, "key": "11ae"}
        ]});
        let said = render(&body, &PLAIN);
        assert!(said.contains("laptop") && said.contains("phone"), "{said}");
    }

    #[test]
    fn the_recovery_words_read_numbered_one_a_line() {
        let body = json!({"made": "2026-12-09T00:02:53Z", "words": ["audit", "guitar", "palm"]});
        assert_eq!(
            render(&body, &PLAIN),
            "made  2026-12-09T00:02:53Z\n\n 1  audit\n 2  guitar\n 3  palm\n"
        );
    }

    #[test]
    fn the_sync_state_reads_as_a_record_then_its_devices() {
        let body = json!({"state": "offline", "waiting": 3, "peers": [
            {"name": "phone", "met": "2026-12-09T14:02:00Z"},
            {"name": "imac", "met": null}
        ]});
        insta::assert_snapshot!(render(&body, &PLAIN));
        let alone = json!({"state": "alone", "waiting": 0, "peers": []});
        assert_eq!(render(&alone, &PLAIN), "state    alone\nwaiting  0\n");
    }

    #[test]
    fn objectives_read_as_a_tree_and_in_french() {
        let body = json!({"objectives": [
            {"number": 1, "title": "Ship", "state": "active", "priority": "high", "parent": null},
            {"number": 3, "title": "Docs", "state": "reached", "priority": "normal", "parent": 2},
            {"number": 2, "title": "Spec", "state": "active", "priority": "normal", "parent": 1}
        ]});
        insta::assert_snapshot!(render(
            &body,
            &Style {
                lang: Lang::Fr,
                ..PLAIN
            }
        ));
    }

    #[test]
    fn a_refusal_says_its_reason_and_what_was_found() {
        let r = Refusal::new(Reason::NoSuchTask, "#9");
        assert_eq!(
            refusal(&r, &PLAIN),
            "refused  no-such-task: #9\n  No task has this number. cairn task list shows the tasks.\n"
        );
        assert_eq!(
            refusal(
                &Refusal::new(Reason::NotConfirmed, ""),
                &Style {
                    lang: Lang::Fr,
                    ..PLAIN
                }
            ),
            "refusé  not-confirmed\n  Ceci retire des données. Recommencez avec --yes.\n"
        );
        assert!(
            refusal(
                &r,
                &Style {
                    tones: true,
                    ..PLAIN
                }
            )
            .starts_with("\u{1b}[")
        );
        assert_eq!(render(&json!("plain"), &PLAIN), "plain\n");
        assert_eq!(Lang::of("fr_FR.UTF-8"), Lang::Fr);
        assert_eq!(Lang::of("C"), Lang::En);
        assert_eq!(Lang::chosen("fr", "C"), Lang::Fr);
        assert_eq!(Lang::chosen("en", "fr_FR.UTF-8"), Lang::En);
        assert_eq!(Lang::chosen("system", "fr_FR.UTF-8"), Lang::Fr);
    }
}
