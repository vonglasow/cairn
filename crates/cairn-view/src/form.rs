//! A form made from an action of the catalogue: a field for each argument, and the request it asks.

use cairn_core::catalog::{Action, ArgKind};
use cairn_core::engine::{Request, Value};
use cairn_core::input::day::Day;
use cairn_core::model::rule::Rule;
pub use cairn_text::Lang;
use serde_json::Value as J;

/// How a field is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// One line of text.
    Line,
    /// A whole number.
    Number,
    /// A day.
    Day,
    /// A length of time.
    Duration,
    /// One of a few words.
    Choice(&'static [&'static str]),
    /// Several values, each ticked.
    Ticks,
    /// Yes or no.
    Check,
}

/// One field of a form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// The argument it fills.
    pub name: &'static str,
    /// How it is written in.
    pub input: Input,
    /// Whether the action needs it.
    pub required: bool,
    /// What it means, in the person's language.
    pub help: String,
    /// What it holds.
    pub value: Vec<String>,
}

/// A form for one action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    /// The action it asks.
    pub action: &'static str,
    /// What it does, in the person's language.
    pub title: String,
    /// Its fields, in the catalogue's order.
    pub fields: Vec<Field>,
}

const KEYS: [(&str, &str); 8] = [
    ("remind", "reminders"),
    ("desc", "description"),
    ("label", "labels"),
    ("ref", "refs"),
    ("blocker", "blocked_by"),
    ("objective", "objectives"),
    ("link", "linked"),
    ("spent", "time_spent"),
];

fn said(j: &J) -> Vec<String> {
    match j {
        J::Array(a) => a.iter().flat_map(said).collect(),
        J::String(s) if !s.is_empty() => vec![s.clone()],
        J::Number(n) => vec![n.to_string()],
        _ => vec![],
    }
}

impl Form {
    /// An empty form for an action.
    pub fn of(a: &'static Action, lang: Lang) -> Form {
        let id = a.name.replace('.', "-");
        let words = |k: &str| cairn_text::message_in(lang, k, &[]).unwrap_or_default();
        Form {
            action: a.name,
            title: words(&format!("{id}-short")),
            fields: a
                .args
                .iter()
                .map(|arg| Field {
                    name: arg.name,
                    input: match (arg.kind, arg.repeats) {
                        (_, _) if !arg.one_of.is_empty() => Input::Choice(arg.one_of),
                        (ArgKind::List, _) | (_, true) => Input::Ticks,
                        (ArgKind::Bool, _) => Input::Check,
                        (ArgKind::Number, _) => Input::Number,
                        (ArgKind::Day, _) => Input::Day,
                        (ArgKind::Duration, _) => Input::Duration,
                        (ArgKind::Text | ArgKind::Secret, _) => Input::Line,
                    },
                    required: arg.required,
                    help: words(&format!("{id}--{}", arg.name)),
                    value: vec![],
                })
                .collect(),
        }
    }

    /// A form for an action, its fields holding what a task carries.
    pub fn filled(a: &'static Action, lang: Lang, task: &J) -> Form {
        let mut f = Form::of(a, lang);
        for field in &mut f.fields {
            let key = KEYS
                .iter()
                .find(|(k, _)| *k == field.name)
                .map_or(field.name, |(_, v)| v);
            field.value = match field.name {
                "steps" => task[key]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|s| {
                        let mark = if s["done"] == true { "x" } else { " " };
                        format!("[{mark}] {}", s["title"].as_str().unwrap_or_default())
                    })
                    .collect(),
                "deadline" => said(&task[key])
                    .into_iter()
                    .map(|d| {
                        let at = task["hour"].as_str().map(|h| format!(" {h}"));
                        d + &at.unwrap_or_default()
                    })
                    .collect(),
                _ => said(&task[key]),
            };
        }
        f
    }

    /// Puts values in a field.
    pub fn set(&mut self, name: &str, values: &[&str]) {
        if let Some(f) = self.fields.iter_mut().find(|f| f.name == name) {
            f.value = values
                .iter()
                .filter(|v| !v.is_empty())
                .map(|v| v.to_string())
                .collect();
        }
    }

    /// The edit that turns what was saved into what the form holds now; none when nothing changed.
    pub fn changes(&self, was: &Form) -> Option<Request> {
        let mut r = Request::new(self.action);
        for f in &self.fields {
            let before = was.fields.iter().find(|w| w.name == f.name);
            if f.name == "number" || before.is_some_and(|w| w.value == f.value) {
                continue;
            }
            let v = match (f.input, f.value.split_first()) {
                (Input::Ticks, None) => Value::List(vec!["=".into()]),
                (Input::Ticks, Some((first, rest))) => Value::List(
                    std::iter::once(format!("={first}"))
                        .chain(rest.iter().cloned())
                        .collect(),
                ),
                _ if f.name == "steps" => Value::Text(f.value.join("\n")),
                _ => Value::Text(f.value.join(",")),
            };
            r.args.insert(f.name.to_string(), v);
        }
        if r.args.is_empty() {
            return None;
        }
        let number = was.fields.iter().find(|w| w.name == "number");
        r.args.insert(
            "number".into(),
            Value::Text(number.map(|n| n.value.join("")).unwrap_or_default()),
        );
        Some(r)
    }

    /// The request the form asks: each field that holds something.
    pub fn request(&self) -> Request {
        let mut r = Request::new(self.action);
        for f in self.fields.iter().filter(|f| !f.value.is_empty()) {
            let v = match f.input {
                Input::Ticks => Value::List(f.value.clone()),
                Input::Check => Value::Bool(f.value.iter().any(|v| v == "true")),
                _ => Value::Text(f.value.join(",")),
            };
            r.args.insert(f.name.to_string(), v);
        }
        r
    }
}

/// What a rule typed under its field reads, before anything is saved.
#[derive(Debug, PartialEq)]
pub enum ReadBack {
    /// Nothing is typed.
    Nothing,
    /// What is typed is not a rule.
    Wrong,
    /// A rule.
    Reads {
        /// The whole rule.
        says: String,
        /// The days it comes on.
        next: String,
    },
}

/// Reads a rule typed back: the whole rule, and the days it comes on from today.
pub fn read_back(typed: &str, today: Day) -> ReadBack {
    if typed.trim().is_empty() {
        return ReadBack::Nothing;
    }
    let Ok(rule) = Rule::parse(typed) else {
        return ReadBack::Wrong;
    };
    let says = rule.sentence(today);
    let Some(first) = rule.first(today) else {
        return ReadBack::Reads {
            says,
            next: String::new(),
        };
    };
    let next = match rule.after_done() {
        true => format!("{}, {}", first.long(), rule.then()),
        false => std::iter::once(first)
            .chain(rule.dates(first, today, 2))
            .map(Day::long)
            .collect::<Vec<_>>()
            .join(" · "),
    };
    ReadBack::Reads { says, next }
}

/// What the form of an occurrence says of its series, as `series.show` answers it: what it counts from, how it ends, and the days missed.
pub fn series_box(shown: &J, lang: Lang) -> Vec<String> {
    let say = |id: &str, args: &[(&str, &str)]| {
        cairn_text::message_in(lang, &format!("desktop-occurrence-{id}"), args).unwrap_or_default()
    };
    let long = |d: &J| Day::parse(d.as_str().unwrap_or_default()).map_or(String::new(), Day::long);
    let parts = Rule::parse(shown["rule"].as_str().unwrap_or_default()).map(|r| r.parts());
    let (anchored, ends) = match &parts {
        Ok(p) => (
            if p.after_done {
                "after-done"
            } else {
                "calendar"
            },
            match (p.times, p.until) {
                (1, _) => say("ends-once", &[]),
                (0, Some(u)) => say("ends-until", &[("day", &u.long())]),
                (0, None) => say("ends-never", &[]),
                (n, _) => say("ends-times", &[("n", &n.to_string())]),
            },
        ),
        Err(_) => ("calendar", say("ends-never", &[])),
    };
    let mut out = vec![say(
        "since",
        &[
            ("anchored", &say(anchored, &[])),
            ("from", &long(&shown["from"])),
            ("ends", &ends),
        ],
    )];
    let missed: Vec<String> = shown["occurrences"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|o| o["is"] == "missed")
        .map(|o| long(&o["day"]))
        .collect();
    if !missed.is_empty() {
        out.push(say("missed", &[("days", &missed.join(", "))]));
    }
    out
}

/// A field's text and cursor after a line key of a terminal, ⌃ and a, e, k or u; none for another key. The cursor is a byte offset.
pub fn line_key(text: &str, at: usize, key: &str) -> Option<(String, usize)> {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
    let cut = |from: usize, to: usize| format!("{}{}", &text[..from], &text[to..]);
    match key {
        "a" => Some((text.to_string(), start)),
        "e" => Some((text.to_string(), end)),
        "k" if at == end && end < text.len() => Some((cut(at, end + 1), at)),
        "k" => Some((cut(at, end), at)),
        "u" => Some((cut(start, at), start)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_keys_of_a_terminal_edit_a_field() {
        let cases = [
            ("ab\ncdé\nf", 5, "a", "ab\ncdé\nf", 3),
            ("ab\ncdé\nf", 4, "e", "ab\ncdé\nf", 7),
            ("ab\ncdé\nf", 4, "k", "ab\nc\nf", 4),
            ("ab\ncdé\nf", 7, "k", "ab\ncdéf", 7),
            ("ab\ncdé\nf", 7, "u", "ab\n\nf", 3),
            ("abc", 9, "e", "abc", 3),
            ("abc", 0, "a", "abc", 0),
        ];
        for (text, at, key, want, now) in cases {
            assert_eq!(
                line_key(text, at, key),
                Some((want.to_string(), now)),
                "{key} at {at}"
            );
        }
        assert_eq!(line_key("abc", 1, "b"), None);
    }
    use cairn_core::catalog;
    use cairn_core::engine::{Request, Value};
    use serde_json::json;
    #[test]
    fn a_rule_typed_is_read_back_with_its_next_days() {
        let today = Day::parse("2026-11-29").unwrap();
        let cases = [
            ("", ReadBack::Nothing),
            ("every blue moon", ReadBack::Wrong),
            (
                "every day",
                ReadBack::Reads {
                    says: "every day, on the calendar, from Sun 29 Nov 2026, never ending".into(),
                    next: "Sun 29 Nov 2026 · Mon 30 Nov 2026 · Tue 1 Dec 2026".into(),
                },
            ),
        ];
        for (typed, want) in cases {
            assert_eq!(read_back(typed, today), want, "{typed:?}");
        }
    }

    #[test]
    fn the_series_box_says_what_it_counts_from_how_it_ends_and_the_days_missed() {
        let cases = [
            (
                serde_json::json!({"rule": "every day", "from": "2026-11-01",
                    "occurrences": [{"day": "2026-11-02", "is": "missed"}, {"day": "2026-11-03", "is": "missed"}, {"day": "2026-11-04", "is": "todo"}]}),
                vec![
                    "On the calendar · from Sun 1 Nov 2026 · ends never",
                    "missed: Mon 2 Nov 2026, Tue 3 Nov 2026 — nobody was there; not made up",
                ],
            ),
            (
                serde_json::json!({"rule": "every 2 days after done 10 times", "from": "2026-11-01", "occurrences": []}),
                vec!["After the last is done · from Sun 1 Nov 2026 · ends after 10 times"],
            ),
            (
                serde_json::json!({"rule": "every day until 2026-12-31", "from": "2026-11-01", "occurrences": []}),
                vec!["On the calendar · from Sun 1 Nov 2026 · ends on Thu 31 Dec 2026"],
            ),
        ];
        for (shown, want) in cases {
            assert_eq!(series_box(&shown, Lang::En), want, "{shown}");
        }
    }

    #[test]
    fn a_form_has_a_field_per_argument_and_asks_what_it_holds() {
        let a = catalog::find("task.new").unwrap();
        let mut f = Form::of(a, Lang::En);
        assert_eq!(f.title, "Make a new task");
        let title = f.fields.iter().find(|x| x.name == "title").unwrap();
        assert!(title.required && title.input == Input::Line);
        let priority = f.fields.iter().find(|x| x.name == "priority").unwrap();
        assert!(matches!(priority.input, Input::Choice(c) if c.contains(&"critical")));
        assert_eq!(
            f.fields.iter().find(|x| x.name == "label").unwrap().input,
            Input::Ticks
        );
        f.set("title", &["Write"]);
        f.set("label", &["docs", "core"]);
        f.set("priority", &[""]);
        assert_eq!(
            f.request(),
            Request::new("task.new")
                .text("title", "Write")
                .list("label", &["docs", "core"])
        );
    }

    #[test]
    fn an_edit_form_starts_from_the_task() {
        let a = catalog::find("task.edit").unwrap();
        let task = json!({"number": 4, "title": "Write", "description": "Some", "column": "todo",
            "priority": "high", "labels": ["docs"], "blocked_by": [2], "objectives": [1], "deadline": "",
            "time_spent": "1h30m", "reason": "the client", "refs": ["ado:74337"]});
        let f = Form::filled(a, Lang::Fr, &task);
        let r = f.request();
        assert_eq!(r.args.get("title"), Some(&Value::Text("Write".into())));
        assert_eq!(r.args.get("desc"), Some(&Value::Text("Some".into())));
        assert_eq!(r.args.get("number"), Some(&Value::Text("4".into())));
        assert_eq!(r.args.get("label"), Some(&Value::List(vec!["docs".into()])));
        assert_eq!(
            r.args.get("ref"),
            Some(&Value::List(vec!["ado:74337".into()]))
        );
        assert_eq!(r.args.get("blocker"), Some(&Value::List(vec!["2".into()])));
        assert_eq!(r.args.get("deadline"), None);
        assert_eq!(r.args.get("spent"), Some(&Value::Text("1h30m".into())));
        assert_eq!(
            r.args.get("reason"),
            Some(&Value::Text("the client".into()))
        );
        assert!(!f.fields[0].help.is_empty());
    }

    #[test]
    fn a_form_changes_only_what_differs_and_sets_lists_whole() {
        let a = catalog::find("task.edit").unwrap();
        let task = json!({"number": 4, "title": "Write", "labels": ["docs", "core"], "deadline": "2026-11-27",
            "steps": [{"title": "a", "done": true}, {"title": "b", "done": false}]});
        let was = Form::filled(a, Lang::En, &task);
        assert_eq!(was.changes(&was), None);
        let mut now = was.clone();
        now.set("title", &["Write more"]);
        now.set("label", &["core", "site"]);
        now.set("deadline", &[]);
        now.set("steps", &["[ ] b", "[x] a"]);
        assert_eq!(
            now.changes(&was),
            Some(
                Request::new("task.edit")
                    .text("number", "4")
                    .text("title", "Write more")
                    .list("label", &["=core", "site"])
                    .text("deadline", "")
                    .text("steps", "[ ] b\n[x] a")
            )
        );
        let timed = json!({"number": 4, "deadline": "2026-11-27", "hour": "14:00", "reminders": ["1d", "1h"], "until": "15d"});
        let at = Form::filled(a, Lang::En, &timed);
        let field =
            |f: &Form, n: &str| f.fields.iter().find(|x| x.name == n).unwrap().value.clone();
        assert_eq!(field(&at, "deadline"), ["2026-11-27 14:00"]);
        assert_eq!(field(&at, "remind"), ["1d", "1h"]);
        assert_eq!(field(&at, "until"), ["15d"]);
        now.set("label", &[]);
        let cleared = now.changes(&was).unwrap();
        assert_eq!(
            cleared.args.get("label"),
            Some(&Value::List(vec!["=".into()]))
        );
    }
}
