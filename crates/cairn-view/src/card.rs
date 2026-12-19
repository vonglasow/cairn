//! A task as a card shows it, and the columns of the board it is dealt into.

use cairn_core::input::day::Day;
pub use cairn_text::Lang;
use serde_json::Value as J;

/// The columns of the board, in their order.
pub const COLUMNS: [&str; 4] = ["backlog", "todo", "current", "done"];

/// The columns shown together in the band under the board: work that stopped.
pub const STALLED: [&str; 3] = ["blocked", "watching", "paused"];

/// Each column's name and whether the board keeps it, from the board's settings.
pub fn named(
    setting: impl Fn(&str) -> String,
) -> std::collections::BTreeMap<&'static str, (String, bool)> {
    COLUMNS
        .iter()
        .chain(&STALLED)
        .map(|c| {
            let name = setting(&format!("columns.{c}.name")).trim().to_string();
            let name = if name.is_empty() { c.to_string() } else { name };
            (*c, (name, setting(&format!("columns.{c}.on")) != "false"))
        })
        .collect()
}

const SOON: i64 = 7;

/// A task as a card shows it, read from the node's answer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Card {
    /// Its number.
    pub number: u64,
    /// Its title.
    pub title: String,
    /// Its column.
    pub column: String,
    /// Whether it is archived.
    pub archived: bool,
    /// Its priority.
    pub priority: String,
    /// Its labels.
    pub labels: Vec<String>,
    /// Its references to things outside cairn.
    pub refs: Vec<String>,
    /// The day and hour of an occurrence with an hour: `Fri 18 Dec · 10:30`.
    pub when: String,
    /// The state of its worktree, when it has one and git support is on.
    pub git: Option<Git>,
    /// The tasks in its way.
    pub blocked_by: Vec<u64>,
    /// Why it is blocked, when no task is.
    pub reason: String,
    /// Days to its deadline, or since it.
    pub due_in: Option<i64>,
    /// Days past its deadline.
    pub overdue: Option<i64>,
    /// Its estimate.
    pub estimate: String,
    /// The time spent on it.
    pub spent: String,
    /// The objectives it serves.
    pub objectives: Vec<u64>,
    /// How many open tasks it is in the way of.
    pub blocks: u64,
    /// Its steps: title, and whether done.
    pub steps: Vec<(String, bool)>,
    /// Whether it is in focus.
    pub in_focus: bool,
    /// The series it comes from, 0 for none.
    pub series: u64,
    /// Whether it has a description.
    pub described: bool,
    /// Days in its column.
    pub age: i64,
    /// Its steps done and all, as a listing says them without the steps.
    pub progress: Option<(usize, usize)>,
    /// Why it was dropped, when it was.
    pub dropped: Option<String>,
    /// Whether it is in a conflict.
    pub conflicted: bool,
}

fn text(j: &J, k: &str) -> String {
    j[k].as_str().unwrap_or_default().to_string()
}

fn numbers(j: &J, k: &str) -> Vec<u64> {
    j[k].as_array()
        .into_iter()
        .flatten()
        .filter_map(J::as_u64)
        .collect()
}

/// The day and hour of an occurrence with an hour, the year left out; nothing otherwise.
fn when(j: &J) -> String {
    let day = j["deadline"].as_str().and_then(Day::parse);
    match (j["series"].as_u64().unwrap_or(0), day, j["hour"].as_str()) {
        (1.., Some(d), Some(h)) => {
            let long = d.long();
            let day = long.rsplit_once(' ').map_or(long.as_str(), |(d, _)| d);
            format!("{day} · {h}")
        }
        _ => String::new(),
    }
}

/// The state of a task's worktree.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Git {
    /// Its branch.
    pub branch: String,
    /// The commits on it not on the repository's own branch.
    pub ahead: u64,
    /// The files changed and not committed.
    pub changes: u64,
    /// Whether the worktree is still there.
    pub there: bool,
    /// Where it is.
    pub path: String,
}

impl Card {
    /// A card from a task as the node answers it, in a listing or shown.
    pub fn of(j: &J) -> Card {
        Card {
            number: j["number"].as_u64().unwrap_or_default(),
            title: text(j, "title"),
            column: text(j, "column"),
            archived: j["archived"] == true,
            priority: text(j, "priority"),
            labels: j["labels"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|l| l.as_str().map(String::from))
                .collect(),
            when: when(j),
            git: j["git"].as_object().map(|g| Git {
                branch: g
                    .get("branch")
                    .and_then(J::as_str)
                    .unwrap_or_default()
                    .into(),
                ahead: g.get("ahead").and_then(J::as_u64).unwrap_or_default(),
                changes: g.get("changes").and_then(J::as_u64).unwrap_or_default(),
                there: g.get("there") == Some(&J::Bool(true)),
                path: g.get("path").and_then(J::as_str).unwrap_or_default().into(),
            }),
            refs: j["refs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|l| l.as_str().map(String::from))
                .collect(),
            blocked_by: numbers(j, "blocked_by"),
            reason: text(j, "reason"),
            due_in: j["due_in"].as_i64(),
            overdue: j["overdue"].as_i64(),
            estimate: text(j, "estimate"),
            spent: text(j, "time_spent"),
            objectives: numbers(j, "objectives"),
            blocks: j["blocks"].as_u64().unwrap_or_default(),
            steps: j["steps"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|s| (text(s, "title"), s["done"] == true))
                .collect(),
            in_focus: false,
            series: j["series"].as_u64().unwrap_or_default(),
            described: j["described"] == true,
            age: j["age"].as_i64().unwrap_or_default(),
            progress: j["progress"]["steps"]["total"].as_u64().map(|all| {
                let done = j["progress"]["steps"]["done"].as_u64().unwrap_or_default();
                (done as usize, all as usize)
            }),
            dropped: j["dropped"]["from"]
                .is_string()
                .then(|| text(&j["dropped"], "reason")),
            conflicted: j["conflicts"].as_array().is_some_and(|c| !c.is_empty()),
        }
    }

    /// What is in its way: the tasks, or the reason.
    pub fn in_the_way(&self) -> String {
        match self.blocked_by.is_empty() {
            true => self.reason.clone(),
            false => self
                .blocked_by
                .iter()
                .map(|n| format!("#{n}"))
                .collect::<Vec<_>>()
                .join(", "),
        }
    }

    /// Its deadline as a card says it, and whether it is past; nothing when far or done.
    pub fn deadline(&self) -> Option<(String, bool)> {
        if self.column == "done" {
            return None;
        }
        match (self.overdue, self.due_in) {
            (Some(n), _) => Some((format!("−{n}d"), true)),
            (None, Some(n)) if n <= SOON => Some((format!("{n}d"), false)),
            _ => None,
        }
    }

    /// The time spent over the estimate, or whichever is said.
    pub fn cost(&self) -> String {
        match (self.spent.is_empty(), self.estimate.is_empty()) {
            (false, false) => format!("{}/{}", self.spent, self.estimate),
            (true, _) => self.estimate.clone(),
            (false, true) => self.spent.clone(),
        }
    }

    /// How many steps are done, out of how many; nothing without steps.
    pub fn steps_done(&self) -> Option<(usize, usize)> {
        let done = self.steps.iter().filter(|(_, d)| *d).count();
        match self.steps.is_empty() {
            true => self.progress,
            false => Some((done, self.steps.len())),
        }
    }

    /// The labels its row has room for, two at most, and how many it leaves out.
    pub fn pills(&self) -> (&[String], usize) {
        let shown = self.labels.len().min(2);
        (&self.labels[..shown], self.labels.len() - shown)
    }

    /// What the right end of its row says, in order: its day, what is in its way while stopped,
    /// the tasks it is in the way of, its time, and the objective it serves, named by `name`.
    pub fn facts(&self, name: impl Fn(u64) -> Option<String>) -> Vec<Fact> {
        let low = |said: String| Fact { said, late: false };
        if let Some(why) = &self.dropped {
            return vec![low(format!("⊘ {why}").trim_end().to_string())];
        }
        let mut out: Vec<Fact> = self
            .conflicted
            .then(|| Fact {
                said: "⚠".into(),
                late: true,
            })
            .into_iter()
            .chain(self.deadline().map(|(said, late)| Fact { said, late }))
            .collect();
        let way = self.in_the_way();
        if STALLED.contains(&self.column.as_str()) && !way.is_empty() {
            out.push(low(format!("← {way}")));
        }
        if self.blocks > 0 {
            out.push(low(format!("⊳{}", self.blocks)));
        }
        if !self.cost().is_empty() {
            out.push(low(self.cost()));
        }
        if let Some(first) = self.objectives.first().and_then(|n| name(*n)) {
            let more = match self.objectives.len() {
                1 => String::new(),
                n => format!(" +{}", n - 1),
            };
            out.push(low(format!("◇ {first}{more}")));
        }
        out
    }
}

/// One line of a card's tooltip: what it names, what it says, and whether it says it as late.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tip {
    /// What it names, the end of its word's id.
    pub key: &'static str,
    /// What it says.
    pub said: String,
    /// Whether it is late.
    pub late: bool,
}

/// Every fact of a task the tooltip says, in order, from its row and `task.show`; a fact it has not is left out.
pub fn tip(row: &Card, shown: &J, rule: Option<&str>, lang: Lang) -> Vec<Tip> {
    let say = |id: &str, args: &[(&str, &str)]| {
        cairn_text::message_in(lang, &format!("desktop-tip-{id}"), args).unwrap_or_default()
    };
    let list = |k: &str| -> Vec<String> {
        shown[k]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str().map(String::from))
            .collect()
    };
    let tasks = |k: &str| {
        numbers(shown, k)
            .into_iter()
            .map(|n| format!("#{n}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let column = text(shown, "column");
    let mut out = vec![];
    let mut put = |key: &'static str, said: String, late: bool| {
        if !said.is_empty() {
            out.push(Tip { key, said, late });
        }
    };
    put("objectives", list("serves").join("\n"), false);
    if row.pills().1 > 0 {
        put("labels", row.labels.join(", "), false);
    }
    let day = text(shown, "deadline");
    let when = match (row.overdue, row.due_in) {
        (Some(n), _) => say("late", &[("days", &n.to_string())]),
        (None, Some(n)) => say("in", &[("days", &n.to_string())]),
        _ => String::new(),
    };
    let deadline = match (day.is_empty(), when.is_empty()) {
        (true, _) => String::new(),
        (false, true) => day,
        (false, false) => format!("{day} · {when}"),
    };
    put("deadline", deadline, row.overdue.is_some());
    let (spent, estimate) = (text(shown, "time_spent"), text(shown, "estimate"));
    let time = match (spent.is_empty(), estimate.is_empty()) {
        (false, false) => say("spent-of", &[("spent", &spent), ("estimate", &estimate)]),
        (false, true) => say("spent", &[("spent", &spent)]),
        (true, false) => say("estimated", &[("estimate", &estimate)]),
        (true, true) => String::new(),
    };
    put("time", time, false);
    if let Some(i) = shown["tokens_in"].as_u64() {
        let o = shown["tokens_out"].as_u64().unwrap_or_default();
        let sessions = shown["sessions"].as_u64().unwrap_or_default().to_string();
        let (i, o) = (crate::agents::tokens(i), crate::agents::tokens(o));
        put(
            "tokens",
            say(
                "tokens-said",
                &[("in", &i), ("out", &o), ("sessions", &sessions)],
            ),
            false,
        );
    }
    let steps = Card::of(shown).steps;
    if !steps.is_empty() {
        let done = steps.iter().filter(|(_, d)| *d).count().to_string();
        let all = steps.len().to_string();
        put(
            "steps",
            say("steps-of", &[("done", &done), ("all", &all)]),
            false,
        );
    }
    if row.series > 0 {
        let rule = rule.map(|r| format!(" {r}")).unwrap_or_default();
        put("series", format!("↻{}{rule}", row.series), false);
    }
    let way = match tasks("blocked_by").is_empty() {
        true => text(shown, "reason"),
        false => tasks("blocked_by"),
    };
    put("blocked-by", way, false);
    put("blocks", tasks("blocking"), false);
    put("linked", tasks("linked"), false);
    let age = row.age.to_string();
    put(
        "age",
        say("in-column", &[("column", &column), ("days", &age)]),
        false,
    );
    out
}

/// One fact a card says, and whether it says it in the tone of what is late.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    /// What it says.
    pub said: String,
    /// Whether it is late.
    pub late: bool,
}

/// One column of the board and its cards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    /// The column's word.
    pub column: &'static str,
    /// Its cards, in board order.
    pub cards: Vec<Card>,
}

/// Deals cards into the four columns and the band, the cards in focus first
/// in `current`, in the order they were taken.
pub fn deal(cards: &[Card], focus: &[u64], with_archived: bool) -> (Vec<Column>, Vec<Card>) {
    let mut columns: Vec<Column> = COLUMNS
        .iter()
        .map(|c| Column {
            column: c,
            cards: vec![],
        })
        .collect();
    let mut band = vec![];
    for c in cards.iter().filter(|c| with_archived || !c.archived) {
        let mut c = c.clone();
        c.in_focus = focus.contains(&c.number);
        match columns.iter_mut().find(|col| col.column == c.column) {
            Some(col) => col.cards.push(c),
            None if STALLED.contains(&c.column.as_str()) => band.push(c),
            None => {}
        }
    }
    for col in columns.iter_mut().filter(|c| c.column == "current") {
        col.cards.sort_by_key(|c| {
            focus
                .iter()
                .position(|n| *n == c.number)
                .unwrap_or(focus.len())
        });
    }
    (columns, band)
}

/// A conflict as the form says it: the rule broken, and one line per way out.
pub fn conflict(c: &J, lang: Lang) -> (String, Vec<String>) {
    let say = |id: &str, args: &[(&str, &str)]| {
        cairn_text::message_in(lang, &format!("desktop-conflict-{id}"), args).unwrap_or_default()
    };
    let tasks = numbers(c, "tasks");
    let (one, two) = (
        tasks.first().map(|n| format!("#{n}")).unwrap_or_default(),
        tasks.get(1).map(|n| format!("#{n}")).unwrap_or_default(),
    );
    let gone = c["ways"][0]["args"]["objective"][0]
        .as_str()
        .map(|o| format!("◇{}", o.trim_start_matches('-')))
        .unwrap_or_default();
    let rule = say(
        &text(c, "rule"),
        &[("one", &one), ("two", &two), ("objective", &gone)],
    );
    let ways = c["ways"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|w| {
            let n = format!("#{}", text(&w["args"], "number"));
            let off = |f: &str| {
                w["args"][f][0]
                    .as_str()
                    .map(|o| o.trim_start_matches('-').to_string())
            };
            match (off("blocker"), off("objective")) {
                _ if text(w, "action") == "trash.restore" => say("restore", &[("task", &n)]),
                (Some(b), _) => say("unblock", &[("task", &n), ("other", &format!("#{b}"))]),
                (_, Some(o)) => say("unserve", &[("task", &n), ("objective", &format!("◇{o}"))]),
                _ => String::new(),
            }
        })
        .collect();
    (rule, ways)
}

/// A row of the list of conflicts: its first task, that task's title, and the rule broken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflicted {
    /// The first task of the conflict.
    pub number: u64,
    /// Its title, when a card shows it.
    pub title: String,
    /// The rule broken, as the form says it.
    pub rule: String,
}

/// Every conflict of `conflict.list`, one row each, the title read from the cards.
pub fn conflicts(list: &J, cards: &[Card], lang: Lang) -> Vec<Conflicted> {
    list["conflicts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            let number = numbers(c, "tasks").first().copied().unwrap_or_default();
            Conflicted {
                number,
                title: cards
                    .iter()
                    .find(|k| k.number == number)
                    .map(|k| k.title.clone())
                    .unwrap_or_default(),
                rule: conflict(c, lang).0,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_column_shows_the_name_the_board_gave_it_and_a_deleted_one_is_off() {
        let set = |k: &str| match k {
            "columns.todo.name" => " Next ".to_string(),
            "columns.watching.on" => "false".to_string(),
            _ => String::new(),
        };
        let got = named(set);
        assert_eq!(got["todo"], ("Next".to_string(), true));
        assert_eq!(got["backlog"], ("backlog".to_string(), true));
        assert_eq!(got["watching"], ("watching".to_string(), false));
        assert_eq!(got.len(), 7);
    }

    fn card(n: u64, column: &str) -> Card {
        Card::of(&json!({"number": n, "title": format!("T{n}"), "column": column}))
    }

    #[test]
    fn a_tooltip_says_every_fact_the_card_does_not() {
        let row = Card::of(
            &json!({"number": 1, "column": "current", "overdue": 1, "age": 2, "series": 3,
                "labels": ["backend", "sprint-172", "docs"]}),
        );
        let shown = json!({"number": 1, "title": "Write the spec", "column": "current",
            "priority": "high", "labels": ["backend", "sprint-172"], "serves": ["Ship › Packaging", "Store"],
            "deadline": "2026-11-19", "estimate": "8h", "time_spent": "5h",
            "tokens_in": 1240000, "tokens_out": 86000, "sessions": 3,
            "steps": [{"title": "Read", "done": false}, {"title": "Settle", "done": true}, {"title": "Write", "done": false}],
            "blocked_by": [], "reason": "", "blocking": [4], "linked": [13, 20],
            "description": "Three ADRs to read.\nThen more."});
        let got: Vec<(&str, String, bool)> = tip(&row, &shown, Some("every monday"), Lang::En)
            .into_iter()
            .map(|t| (t.key, t.said, t.late))
            .collect();
        let want = [
            ("objectives", "Ship › Packaging\nStore", false),
            ("labels", "backend, sprint-172, docs", false),
            ("deadline", "2026-11-19 · 1 d late", true),
            ("time", "5h spent of 8h estimated", false),
            ("tokens", "1.24M in · 86k out · 3 sessions", false),
            ("steps", "1 of 3", false),
            ("series", "↻3 every monday", false),
            ("blocks", "#4", false),
            ("linked", "#13, #20", false),
            ("age", "in current for 2 d", false),
        ];
        let want: Vec<(&str, String, bool)> = want
            .iter()
            .map(|(k, s, l)| (*k, s.to_string(), *l))
            .collect();
        assert_eq!(got, want);
        let bare = Card::of(&json!({"number": 2, "column": "blocked", "due_in": 4}));
        let shown = json!({"number": 2, "column": "blocked", "priority": "normal", "deadline": "2026-11-25",
            "blocked_by": [], "reason": "the client", "steps": [], "estimate": "", "time_spent": "2h"});
        let got: Vec<(&str, String)> = tip(&bare, &shown, None, Lang::En)
            .into_iter()
            .map(|t| (t.key, t.said))
            .collect();
        assert_eq!(
            got,
            [
                ("deadline", "2026-11-25 · in 4 d".to_string()),
                ("time", "2h spent".to_string()),
                ("blocked-by", "the client".to_string()),
                ("age", "in blocked for 0 d".to_string()),
            ]
        );
    }

    #[test]
    fn a_card_carries_the_git_state_of_its_worktree() {
        let j = json!({"number": 42, "git": {"branch": "write-the-sync-protocol", "ahead": 3, "changes": 2, "there": true, "path": "/r/.worktrees/write-the-sync-protocol"}});
        assert_eq!(
            Card::of(&j).git,
            Some(Git {
                branch: "write-the-sync-protocol".into(),
                ahead: 3,
                changes: 2,
                there: true,
                path: "/r/.worktrees/write-the-sync-protocol".into(),
            })
        );
        assert_eq!(Card::of(&json!({"number": 1})).git, None);
    }

    #[test]
    fn an_occurrence_with_an_hour_says_its_day_and_hour() {
        let cases = [
            (
                json!({"series": 2, "deadline": "2026-12-18", "hour": "10:30"}),
                "Fri 18 Dec · 10:30",
            ),
            (json!({"series": 2, "deadline": "2026-12-18"}), ""),
            (json!({"deadline": "2026-12-18", "hour": "10:30"}), ""),
            (json!({"series": 2, "hour": "10:30"}), ""),
        ];
        for (j, said) in cases {
            assert_eq!(Card::of(&j).when, said, "{j}");
        }
    }

    #[test]
    fn a_card_says_its_facts_as_v1_does() {
        let c = Card::of(
            &json!({"number": 4, "title": "Write", "column": "todo", "priority": "high",
            "labels": ["docs"], "blocked_by": [2, 3], "reason": "", "overdue": 2, "due_in": null,
            "estimate": "2h", "time_spent": "1h", "blocks": 1,
            "steps": [{"title": "a", "done": true}, {"title": "b", "done": false}]}),
        );
        let cases = [
            (c.in_the_way(), "#2, #3".to_string()),
            (
                c.deadline().map(|d| d.0).unwrap_or_default(),
                "−2d".to_string(),
            ),
            (c.cost(), "1h/2h".to_string()),
        ];
        for (got, want) in cases {
            assert_eq!(got, want);
        }
        assert_eq!(c.deadline().map(|d| d.1), Some(true));
        let soon = Card::of(
            &json!({"number": 1, "column": "todo", "due_in": 3, "reason": "the client", "estimate": "2h"}),
        );
        assert_eq!(
            (
                soon.deadline(),
                soon.in_the_way(),
                soon.cost(),
                soon.steps_done()
            ),
            (
                Some(("3d".into(), false)),
                "the client".into(),
                "2h".into(),
                None
            )
        );
        let far =
            Card::of(&json!({"number": 1, "column": "todo", "due_in": 9, "time_spent": "1h"}));
        assert_eq!((far.deadline(), far.cost()), (None, "1h".into()));
        let done = Card::of(&json!({"number": 1, "column": "done", "overdue": 1}));
        assert_eq!(done.deadline(), None);
    }

    #[test]
    fn a_conflict_marks_its_card_and_says_its_rule_and_ways_out() {
        let shown = json!({"number": 3, "column": "todo", "due_in": 2, "conflicts": [{}]});
        let c = Card::of(&shown);
        let said: Vec<(String, bool)> = c
            .facts(|_| None)
            .into_iter()
            .map(|f| (f.said, f.late))
            .collect();
        assert_eq!(said, [("⚠".to_string(), true), ("2d".to_string(), false)]);
        assert!(!Card::of(&json!({"number": 3, "conflicts": []})).conflicted);
        let edit = |n: &str, f: &str, gone: &str| json!({"action": "task.edit", "args": {"number": n, f: [format!("-{gone}")]}});
        let cases = [
            (
                json!({"rule": "blocking-cycle", "tasks": [3, 9], "ways": [edit("3", "blocker", "9"), edit("9", "blocker", "3")]}),
                "Conflict: #3 and #9 wait on each other.",
                vec!["#3 no longer waits on #9", "#9 no longer waits on #3"],
            ),
            (
                json!({"rule": "counted-twice", "tasks": [3], "ways": [edit("3", "objective", "1"), edit("3", "objective", "2")]}),
                "Conflict: #3 serves an objective and one under it.",
                vec!["#3 no longer serves ◇1", "#3 no longer serves ◇2"],
            ),
            (
                json!({"rule": "waits-on-deleted", "tasks": [3, 9], "ways": [edit("3", "blocker", "9"), {"action": "trash.restore", "args": {"number": "9"}}]}),
                "Conflict: #3 waits on #9, deleted.",
                vec!["#3 no longer waits on #9", "Restore #9"],
            ),
            (
                json!({"rule": "serves-deleted", "tasks": [3], "ways": [edit("3", "objective", "4")]}),
                "Conflict: #3 serves ◇4, deleted.",
                vec!["#3 no longer serves ◇4"],
            ),
        ];
        for (c, rule, ways) in cases {
            let (r, w) = conflict(&c, Lang::En);
            assert_eq!(
                (r.as_str(), w),
                (rule, ways.iter().map(|w| w.to_string()).collect::<Vec<_>>()),
                "{c}"
            );
        }
    }

    #[test]
    fn the_list_of_conflicts_names_the_first_task_of_each_and_its_rule() {
        let cards = [Card {
            number: 3,
            title: "Fractional rank".into(),
            ..Card::default()
        }];
        let list = json!({"conflicts": [
            {"rule": "blocking-cycle", "tasks": [3, 9], "ways": []},
            {"rule": "serves-deleted", "tasks": [4], "ways": [
                {"action": "task.edit", "args": {"number": "4", "objective": ["-2"]}}
            ]},
        ]});
        let rows: Vec<(u64, String, String)> = conflicts(&list, &cards, Lang::En)
            .into_iter()
            .map(|c| (c.number, c.title, c.rule))
            .collect();
        let row = |n: u64, t: &str, r: &str| (n, t.to_string(), r.to_string());
        assert_eq!(
            rows,
            [
                row(
                    3,
                    "Fractional rank",
                    "Conflict: #3 and #9 wait on each other."
                ),
                row(4, "", "Conflict: #4 serves ◇2, deleted."),
            ]
        );
    }

    #[test]
    fn a_card_row_says_its_steps_pills_and_facts_in_their_tone() {
        let name = |n: u64| (n == 7).then(|| "Ship › Packaging".to_string());
        let late = Card::of(
            &json!({"number": 4, "column": "blocked", "labels": ["a", "b", "c", "d"],
            "blocked_by": [2], "overdue": 2, "estimate": "8h", "time_spent": "5h", "blocks": 1,
            "objectives": [7, 9, 8], "steps": [{"title": "a", "done": true}, {"title": "b"}, {"title": "c"}]}),
        );
        let said = |f: Vec<Fact>| f.into_iter().map(|f| (f.said, f.late)).collect::<Vec<_>>();
        assert_eq!(
            said(late.facts(name)),
            [
                ("−2d".into(), true),
                ("← #2".into(), false),
                ("⊳1".into(), false),
                ("5h/8h".into(), false),
                ("◇ Ship › Packaging +2".into(), false),
            ]
        );
        assert_eq!(late.steps_done(), Some((1, 3)));
        assert_eq!(late.pills(), (&late.labels[..2], 2));
        let plain = card(1, "todo");
        assert_eq!(said(plain.facts(name)), []);
        assert_eq!(plain.pills(), (&[][..], 0));
        let todo =
            Card::of(&json!({"number": 1, "column": "todo", "reason": "x", "objectives": [9]}));
        assert_eq!(said(todo.facts(name)), []);
        let dropped = Card::of(&json!({"number": 1, "column": "done",
            "dropped": {"from": "todo", "reason": "not needed"}}));
        assert_eq!(said(dropped.facts(name)), [("⊘ not needed".into(), false)]);
        let bare = Card::of(&json!({"number": 1, "column": "done",
            "dropped": {"from": "todo", "reason": ""}}));
        assert_eq!(said(bare.facts(name)), [("⊘".into(), false)]);
    }

    #[test]
    fn cards_are_dealt_into_four_columns_and_a_band_focus_first() {
        let mut archived = card(7, "todo");
        archived.archived = true;
        let cards = vec![
            card(1, "current"),
            card(2, "blocked"),
            card(3, "current"),
            card(4, "todo"),
            card(5, "current"),
            archived,
        ];
        let (columns, band) = deal(&cards, &[5, 3], false);
        let numbers = |cs: &[Card]| cs.iter().map(|c| c.number).collect::<Vec<_>>();
        assert_eq!(
            columns.iter().map(|c| c.column).collect::<Vec<_>>(),
            COLUMNS
        );
        assert_eq!(numbers(&columns[1].cards), [4]);
        assert_eq!(numbers(&columns[2].cards), [5, 3, 1]);
        assert_eq!(numbers(&band), [2]);
        assert!(columns[2].cards[0].in_focus && !columns[2].cards[2].in_focus);
        let (columns, _) = deal(&cards, &[], true);
        assert_eq!(numbers(&columns[1].cards), [4, 7]);
    }
}
