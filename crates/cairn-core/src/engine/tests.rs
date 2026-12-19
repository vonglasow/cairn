use super::*;
use crate::model::task::Task;
use crate::model::words::Column;
use crate::numbers;
use serde_json::{Value as J, json};
use std::collections::BTreeSet;

struct Counter(u32);

impl IdSource for Counter {
    fn next_id(&mut self) -> String {
        self.0 += 1;
        format!("01T{:06}", self.0)
    }
}

const NOW: u64 = 1_795_000_000_000;

struct Fixture {
    e: Engine,
    ids: Counter,
    now: u64,
    person: &'static str,
    local: BTreeMap<String, String>,
    given: Option<String>,
    zone: Zone,
}

impl Fixture {
    fn new() -> Fixture {
        let board = Board::new(1).unwrap();
        numbers::start(&board, "laptop").unwrap();
        numbers::start(&board, "laptop/objective").unwrap();
        numbers::start(&board, "laptop/series").unwrap();
        let e = Engine::new(
            board,
            Trace::new(1).unwrap(),
            1,
            "laptop",
            Some("/notes".into()),
        );
        Fixture {
            e,
            ids: Counter(0),
            now: NOW,
            person: "ana",
            local: BTreeMap::new(),
            given: None,
            zone: Zone::UTC,
        }
    }

    fn ask(&mut self, r: Request) -> std::result::Result<J, Reason> {
        let mut cx = Context {
            person: self.person.into(),
            surface: Surface::CommandLine,
            now_ms: self.now,
            zone: self.zone.clone(),
            ids: &mut self.ids,
            device: self.local.clone(),
            given: self.given.clone(),
        };
        self.e
            .ask(&r, &mut cx)
            .map(|a| a.body)
            .map_err(|r| r.reason)
    }

    fn ok(&mut self, r: Request) -> J {
        let name = r.action.clone();
        self.ask(r).unwrap_or_else(|e| panic!("{name}: {e:?}"))
    }

    fn made(&mut self, titles: &[&str]) {
        for t in titles {
            self.ok(Request::new("task.new").text("title", t));
        }
    }
}

fn new(title: &str) -> Request {
    Request::new("task.new").text("title", title)
}

fn edit(n: &str) -> Request {
    Request::new("task.edit").text("number", n)
}

#[test]
fn a_new_task_has_the_v1_defaults() {
    let mut f = Fixture::new();
    let got = f.ok(new("  Write the spec "));
    assert_eq!(
        got,
        json!({
            "number": 1, "title": "Write the spec", "column": "backlog",
            "archived": false, "priority": "normal", "labels": [],
            "blocked_by": [], "linked": [], "reason": "", "deadline": "",
            "estimate": "", "time_spent": "", "objectives": [],
            "description": "", "steps": [], "progress": null,
        })
    );
}

#[test]
fn a_new_task_carries_what_was_given() {
    let mut f = Fixture::new();
    f.made(&["One", "Two"]);
    let got = f.ok(new("Three")
        .text("desc", "what it is")
        .text("column", "todo")
        .text("priority", "high")
        .list("label", &["Spec", "docs,spec"])
        .list("blocker", &["1"])
        .list("link", &["2"])
        .text("reason", "the client")
        .text("deadline", "+3d")
        .text("estimate", "1h30m")
        .text("spent", "20m"));
    assert_eq!(got["number"], 3);
    assert_eq!(got["column"], "todo");
    assert_eq!(got["priority"], "high");
    assert_eq!(got["labels"], json!(["docs", "spec"]));
    assert_eq!(got["blocked_by"], json!([1]));
    assert_eq!(got["linked"], json!([2]));
    assert_eq!(got["reason"], "the client");
    assert_eq!(got["deadline"], "2026-11-21");
    assert_eq!(got["estimate"], "1h30m");
    assert_eq!(got["time_spent"], "20m");
    assert_eq!(got["description"], "what it is");
    let two = f.ok(Request::new("task.show").text("number", "2"));
    assert_eq!(two["linked"], json!([3]));
}

#[test]
fn a_new_task_reads_the_signs_of_its_title_and_its_flags_win() {
    let mut f = Fixture::new();
    let got = f.ok(new("Review PR #review !high ^friday"));
    let fields = |j: &J| {
        (
            j["title"].clone(),
            j["labels"].clone(),
            j["priority"].clone(),
            j["deadline"].clone(),
        )
    };
    assert_eq!(
        fields(&got),
        (
            json!("Review PR"),
            json!(["review"]),
            json!("high"),
            json!("2026-11-20")
        )
    );
    let got = f.ok(new("Pay #bills !low ^+3d")
        .text("priority", "high")
        .text("deadline", "2026-12-01")
        .list("label", &["home"]));
    assert_eq!(
        fields(&got),
        (
            json!("Pay"),
            json!(["bills", "home"]),
            json!("high"),
            json!("2026-12-01")
        )
    );
    let edited = f.ok(edit("1").text("title", "Read #docs"));
    assert_eq!(
        (&edited["title"], &edited["labels"]),
        (&json!("Read #docs"), &json!(["review"]))
    );
}

#[test]
fn a_new_task_goes_last_in_its_column() {
    let mut f = Fixture::new();
    f.made(&["One", "Two", "Three"]);
    let mut all = crate::model::task::Task::all(&f.e.board);
    all.sort_by(|a, b| a.rank.cmp(&b.rank));
    let titles: Vec<&str> = all.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(titles, ["One", "Two", "Three"]);
}

#[test]
fn a_new_task_is_refused_as_v1_refuses_it() {
    let cases = [
        (new(" "), Reason::TitleRequired),
        (new("a\nb"), Reason::TitleNotOneLine),
        (new("a\u{200b}b"), Reason::TitleNotOneLine),
        (new("a").text("desc", "x\u{7}"), Reason::NotText),
        (new("a").text("column", "doing"), Reason::NotAState),
        (new("a").text("priority", "urgent"), Reason::NotAPriority),
        (new("a").list("label", &["+x"]), Reason::LabelSignAtCreation),
        (new("a").list("label", &["a:b"]), Reason::LabelHasNoFamily),
        (new("a").list("blocker", &["9"]), Reason::NoSuchTask),
        (
            new("a").list("blocker", &["+1"]),
            Reason::BlockerSignAtCreation,
        ),
        (new("a").list("blocker", &["x"]), Reason::BlockerRequired),
        (new("a").list("link", &["x"]), Reason::LinkRequired),
        (new("a").list("link", &["-1"]), Reason::LinkSignAtCreation),
        (new("a").list("objective", &["4"]), Reason::NoSuchObjective),
        (
            new("a").list("objective", &["+4"]),
            Reason::ObjectiveSignAtCreation,
        ),
        (new("a").text("deadline", "next week"), Reason::NotADay),
        (new("a").text("deadline", "+3x"), Reason::NotADayFromToday),
        (new("a").text("estimate", "2 hours"), Reason::NotADuration),
        (new("a").text("estimate", "-2h"), Reason::NegativeAmount),
        (new("a").text("estimate", "1.5s"), Reason::FinerThanASecond),
        (new("a").text("color", "x"), Reason::NotUnderstood),
        (Request::new("task.new"), Reason::NotUnderstood),
        (new("a").yes("desc"), Reason::NotUnderstood),
    ];
    for (r, want) in cases {
        let mut f = Fixture::new();
        f.made(&["One"]);
        let said = format!("{:?}", r.args);
        assert_eq!(f.ask(r), Err(want), "{said}");
        assert_eq!(crate::model::task::Task::all(&f.e.board).len(), 1, "{said}");
    }
}

#[test]
fn an_edit_changes_only_what_it_names() {
    let mut f = Fixture::new();
    f.ok(new("One").text("priority", "high").list("label", &["spec"]));
    let got = f.ok(edit("1").text("column", "current"));
    assert_eq!(got["column"], "current");
    assert_eq!(got["priority"], "high");
    assert_eq!(got["labels"], json!(["spec"]));
}

#[test]
fn sets_change_the_same_way() {
    let mut f = Fixture::new();
    f.made(&["One", "Two", "Three", "Four"]);
    f.ok(edit("1")
        .list("label", &["a", "b"])
        .list("blocker", &["2", "3"])
        .list("link", &["2"]));
    let cases: [(&str, &[&str], J); 9] = [
        ("label", &["+c", "-a"], json!(["b", "c"])),
        ("label", &["d"], json!(["b", "c", "d"])),
        ("label", &["=e"], json!(["e"])),
        ("label", &["="], json!([])),
        ("blocker", &["-2", "+4"], json!([3, 4])),
        ("blocker", &["=2"], json!([2])),
        ("link", &["+3"], json!([2, 3])),
        ("link", &["-2"], json!([3])),
        ("link", &["=4"], json!([4])),
    ];
    for (arg, given, want) in cases {
        let got = f.ok(edit("1").list(arg, given));
        let field = match arg {
            "label" => "labels",
            "blocker" => "blocked_by",
            _ => "linked",
        };
        assert_eq!(got[field], want, "{arg} {given:?}");
    }
    let three = f.ok(Request::new("task.show").text("number", "3"));
    assert_eq!(three["linked"], json!([]));
}

#[test]
fn an_edit_is_refused_as_v1_refuses_it() {
    let cases = [
        (edit("1"), Reason::NothingToChange),
        (edit("9").text("title", "x"), Reason::NoSuchTask),
        (
            edit("1").list("label", &["=a", "+b"]),
            Reason::LabelsBothWays,
        ),
        (edit("1").list("blocker", &["1"]), Reason::BlockedByItself),
        (edit("1").list("blocker", &["2"]), Reason::BlockingCycle),
        (
            edit("1").list("blocker", &["=2", "-3"]),
            Reason::BlockersBothWays,
        ),
        (edit("1").list("link", &["1"]), Reason::LinkedToItself),
        (edit("1").list("link", &["=2", "+3"]), Reason::LinksBothWays),
        (
            edit("1").list("objective", &["=2", "+3"]),
            Reason::ObjectivesBothWays,
        ),
        (
            edit("1").list("objective", &["x"]),
            Reason::ObjectiveRequired,
        ),
        (edit("1").text("replace", "x"), Reason::ReplaceAlone),
        (
            edit("1")
                .text("replace", "a")
                .text("by", "b")
                .text("desc", "c"),
            Reason::DescriptionBothWays,
        ),
        (
            edit("1").text("replace", "zzz").text("by", "b"),
            Reason::ReplacedNowhere,
        ),
        (
            edit("1").text("replace", "o").text("by", "b"),
            Reason::ReplacedMoreThanOnce,
        ),
        (
            edit("1").text("title", "x").list("also", &["9"]),
            Reason::NoSuchTask,
        ),
        (edit("x").text("title", "x"), Reason::NotUnderstood),
    ];
    for (r, want) in cases {
        let mut f = Fixture::new();
        f.ok(new("One").text("desc", "one of two"));
        f.ok(new("Two").list("blocker", &["1"]));
        f.made(&["Three"]);
        let said = format!("{:?}", r.args);
        assert_eq!(f.ask(r), Err(want), "{said}");
        let one = f.ok(Request::new("task.show").text("number", "1"));
        assert_eq!(one["title"], "One", "{said}");
    }
}

#[test]
fn an_edit_replaces_one_passage_and_moves_time() {
    let mut f = Fixture::new();
    f.ok(new("One")
        .text("desc", "draft the spec")
        .text("spent", "1h"));
    let got = f.ok(edit("1")
        .text("replace", "draft")
        .text("by", "write")
        .text("spent", "+30m"));
    assert_eq!(got["description"], "write the spec");
    assert_eq!(got["time_spent"], "1h30m");
    let got = f.ok(edit("1")
        .text("spent", "-2h")
        .text("deadline", "2026-12-01"));
    assert_eq!(got["time_spent"], "");
    assert_eq!(got["deadline"], "2026-12-01");
    let got = f.ok(edit("1").text("deadline", "").text("estimate", ""));
    assert_eq!(got["deadline"], "");
}

#[test]
fn an_edit_with_also_is_all_or_nothing() {
    let mut f = Fixture::new();
    f.made(&["One", "Two", "Three"]);
    f.ok(edit("1").text("priority", "low").list("also", &["2", "3"]));
    for n in ["1", "2", "3"] {
        assert_eq!(
            f.ok(Request::new("task.show").text("number", n))["priority"],
            "low"
        );
    }
    assert_eq!(
        f.ask(edit("1").list("blocker", &["3"]).list("also", &["3"])),
        Err(Reason::BlockedByItself)
    );
    assert_eq!(
        f.ok(Request::new("task.show").text("number", "1"))["blocked_by"],
        json!([])
    );
}

#[test]
fn a_done_task_comes_back_when_moved_out() {
    let mut f = Fixture::new();
    f.made(&["One"]);
    f.ok(edit("1").text("column", "done"));
    f.now += 86_400_000;
    let got = f.ok(edit("1").text("column", "todo"));
    assert_eq!(got["column"], "todo");
    let shown = f.ok(Request::new("task.show").text("number", "1"));
    assert_eq!(shown["in_column_since"], "2026-11-19T11:06:40Z");
}

#[test]
fn show_says_the_whole_task() {
    let mut f = Fixture::new();
    f.made(&["One"]);
    f.ok(new("Two").list("blocker", &["1"]));
    let got = f.ok(Request::new("task.show").text("number", "1"));
    assert_eq!(got["notes"], "/notes/tasks/1");
    assert_eq!(got["blocking"], json!([2]));
    assert_eq!(got["in_column_since"], "2026-11-18T11:06:40Z");
    assert_eq!(
        f.ask(Request::new("task.show").text("number", "7")),
        Err(Reason::NoSuchTask)
    );
}

#[test]
fn delete_is_all_or_nothing() {
    let mut f = Fixture::new();
    f.made(&["One", "Two", "Three"]);
    f.ok(new("Four").list("blocker", &["1"]).list("link", &["2"]));
    let del = Request::new("task.delete").text("number", "1");
    assert_eq!(
        f.ask(del.clone().list("also", &["2", "9"])),
        Err(Reason::NoSuchTask)
    );
    assert_eq!(crate::model::task::Task::all(&f.e.board).len(), 4);
    let got = f.ok(del.list("also", &["2"]));
    assert_eq!(got, json!({"deleted": 1, "also": [2], "was_blocking": [4]}));
    let four = f.ok(Request::new("task.show").text("number", "4"));
    assert_eq!(four["blocked_by"], json!([]));
    assert_eq!(four["linked"], json!([]));
    f.made(&["Five"]);
    assert_eq!(
        f.ok(Request::new("task.show").text("number", "5"))["title"],
        "Five"
    );
}

#[test]
fn each_change_is_in_the_trace() {
    let mut f = Fixture::new();
    f.made(&["One"]);
    f.ok(edit("1").text("title", "Uno"));
    f.ok(Request::new("task.delete").text("number", "1").confirmed());
    let entries = f.e.trace.entries();
    let got: Vec<(&str, bool, bool)> = entries
        .iter()
        .map(|e| (e.action.as_str(), e.before.is_empty(), e.after.is_empty()))
        .collect();
    assert_eq!(
        got,
        [
            ("task.new", true, false),
            ("task.edit", false, false),
            ("task.delete", false, true)
        ]
    );
    assert!(entries[2].before.contains("\"Uno\""));
    assert_eq!(entries[0].person, "ana");
    assert_eq!(entries[0].device, "laptop");
}

fn order(f: &mut Fixture) -> Vec<(u64, String)> {
    let got = f.ok(Request::new("task.list"));
    got["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            (
                t["number"].as_u64().unwrap(),
                t["column"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn mv(n: &str) -> Request {
    Request::new("task.move").text("number", n)
}

fn numbers(f: &mut Fixture) -> Vec<u64> {
    order(f).into_iter().map(|(n, _)| n).collect()
}

#[test]
fn a_task_hidden_until_a_day_waits_off_the_list_and_is_never_lost() {
    let mut f = Fixture::new();
    let today = crate::input::day::Day::of_ms(NOW, &f.zone);
    f.ok(new("Renew the domain")
        .text("deadline", "+30d")
        .text("until", "15d"));
    f.ok(new("Call the bank").text("until", "+3d"));
    f.ok(new("Write the spec"));
    let listed = |f: &mut Fixture, r: Request| -> Vec<u64> {
        f.ok(r)["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["number"].as_u64().unwrap())
            .collect()
    };
    assert_eq!(listed(&mut f, Request::new("task.list")), [3]);
    assert_eq!(
        f.ok(Request::new("task.list"))["waiting"],
        json!([{"column": "backlog", "count": 2, "back": today.plus(3).to_string()}])
    );
    assert_eq!(
        listed(&mut f, Request::new("task.list").yes("waiting")),
        [1, 2]
    );
    assert_eq!(
        listed(&mut f, Request::new("task.list").text("number", "1")),
        [1]
    );
    let shown = f.ok(Request::new("task.show").text("number", "1"));
    assert_eq!(shown["until"], "15d");
    assert_eq!(shown["back"], today.plus(15).to_string());
    f.ok(edit("2").text("until", ""));
    assert_eq!(listed(&mut f, Request::new("task.list")), [2, 3]);
    assert_eq!(
        f.ask(new("No deadline").text("until", "15d")),
        Err(Reason::UntilWithoutDeadline)
    );
    assert_eq!(
        f.ask(new("Odd").text("until", "soon")),
        Err(Reason::NotADay)
    );
}

#[test]
fn a_task_moves_first_last_or_after_another() {
    let mut f = Fixture::new();
    f.made(&["One", "Two", "Three", "Four"]);
    f.ok(mv("3").yes("first"));
    assert_eq!(numbers(&mut f), [3, 1, 2, 4]);
    f.ok(mv("3").yes("last"));
    assert_eq!(numbers(&mut f), [1, 2, 4, 3]);
    f.ok(mv("3").text("after", "1"));
    assert_eq!(numbers(&mut f), [1, 3, 2, 4]);
    f.ok(mv("1").text("after", "2").list("also", &["4"]));
    assert_eq!(numbers(&mut f), [3, 2, 1, 4]);
}

#[test]
fn a_move_into_another_column_goes_last_and_says_so() {
    let mut f = Fixture::new();
    f.made(&["One", "Two", "Three"]);
    f.ok(edit("1").text("column", "todo"));
    let got = f.ok(mv("2").text("column", "todo"));
    assert_eq!(
        got["crossed"],
        json!({"task": 2, "from": "backlog", "to": "todo"})
    );
    let got = f.ok(mv("3").text("after", "1"));
    assert_eq!(got["crossed"]["to"], "todo");
    assert_eq!(
        order(&mut f),
        [(1, "todo".into()), (3, "todo".into()), (2, "todo".into())]
    );
    let got = f.ok(mv("3").yes("first"));
    assert!(got.get("crossed").is_none());
}

#[test]
fn the_board_reads_in_v1_order_whatever_is_in_focus() {
    let mut f = Fixture::new();
    f.made(&["Done", "Paused", "Current", "Focused", "Blocked"]);
    for (n, c) in [
        ("1", "done"),
        ("2", "paused"),
        ("3", "current"),
        ("4", "current"),
    ] {
        f.ok(edit(n).text("column", c));
    }
    f.ok(edit("5")
        .text("column", "blocked")
        .text("reason", "a client"));
    f.ok(focus("4"));
    assert_eq!(numbers(&mut f), [3, 4, 5, 2, 1]);
    let o = f.ok(Request::new("objective.new").text("title", "Ship"));
    for n in ["1", "2", "3", "5"] {
        f.ok(edit(n).list("objective", &[&o["number"].to_string()]));
    }
    let shown = f.ok(Request::new("objective.show").text("number", "1"));
    assert_eq!(shown["tasks"], json!([3, 5, 2, 1]));
}

#[test]
fn editing_another_field_never_moves_a_task() {
    let mut f = Fixture::new();
    f.made(&["One", "Two", "Three"]);
    f.ok(mv("3").yes("first"));
    f.ok(edit("3").text("title", "Tres").text("priority", "high"));
    assert_eq!(numbers(&mut f), [3, 1, 2]);
}

#[test]
fn a_move_is_refused_as_v1_refuses_it() {
    let cases = [
        (mv("1"), Reason::NowhereToMove),
        (mv("1").yes("first").yes("last"), Reason::MoreThanOnePlace),
        (mv("1").text("after", "1"), Reason::MovedBehindItself),
        (
            mv("1").text("after", "2").text("column", "todo"),
            Reason::OtherColumn,
        ),
        (mv("1").text("column", "doing"), Reason::NotAState),
        (mv("1").text("after", "9"), Reason::NoSuchTask),
        (mv("9").yes("first"), Reason::NoSuchTask),
    ];
    for (r, want) in cases {
        let mut f = Fixture::new();
        f.made(&["One", "Two"]);
        let said = format!("{:?}", r.args);
        assert_eq!(f.ask(r), Err(want), "{said}");
    }
}

#[test]
fn facts_say_what_a_person_chooses_by() {
    let mut f = Fixture::new();
    f.ok(new("One").text("deadline", "+2d"));
    f.ok(new("Two").list("blocker", &["1"]).text("deadline", "-3d"));
    f.now += 5 * 86_400_000;
    let got = f.ok(Request::new("task.list"));
    let one = &got["tasks"][0];
    assert_eq!(one["blocks"], 1);
    assert_eq!(one["overdue"], 3);
    assert_eq!(one["due_in"], J::Null);
    assert_eq!(one["age"], 5);
    assert_eq!(one["described"], false);
    assert!(one.get("description").is_none());
    let two = &got["tasks"][1];
    assert_eq!(two["overdue"], 8);
    assert_eq!(one["progress"], J::Null);
    f.ok(step("1").text("title", "Draft"));
    f.ok(step("1").text("title", "Wire"));
    f.ok(step_edit("1", "1").yes("done"));
    let got = f.ok(Request::new("task.list"));
    assert_eq!(
        got["tasks"][0]["progress"]["steps"],
        json!({"total": 2, "done": 1})
    );
    assert!(got["tasks"][0].get("steps").is_none());
}

fn focus(n: &str) -> Request {
    Request::new("task.focus").text("number", n)
}

#[test]
fn focus_brings_a_waiting_task_to_the_head_of_current() {
    let mut f = Fixture::new();
    f.made(&["One", "Two", "Three", "Four", "Five"]);
    f.ok(edit("1").text("column", "current"));
    f.ok(edit("4").text("column", "blocked"));
    let got = f.ok(focus("2"));
    assert_eq!(got["in_focus"], json!([2]));
    assert_eq!(got["tasks"][0]["column"], "current");
    f.ok(focus("4"));
    f.now += 1000;
    f.ok(focus("3"));
    assert_eq!(
        order(&mut f),
        [
            (5, "backlog".into()),
            (3, "current".into()),
            (4, "current".into()),
            (2, "current".into()),
            (1, "current".into())
        ]
    );
    let got = f.ok(Request::new("task.focus"));
    assert_eq!(got["in_focus"], json!([2, 4, 3]));
    assert_eq!(got["sessions"][0]["up"], "");
}

#[test]
fn focus_puts_the_task_in_current_or_says_why_not() {
    type Set = fn(&mut Fixture);
    let cases: [(&str, Set, std::result::Result<&str, Reason>); 9] = [
        ("backlog", |_| {}, Ok("current")),
        (
            "todo",
            |f| {
                f.ok(mv("1").text("column", "todo"));
            },
            Ok("current"),
        ),
        (
            "current",
            |f| {
                f.ok(mv("1").text("column", "current"));
            },
            Ok("current"),
        ),
        (
            "watching",
            |f| {
                f.ok(mv("1").text("column", "watching"));
            },
            Ok("current"),
        ),
        (
            "paused",
            |f| {
                f.ok(mv("1").text("column", "paused"));
            },
            Ok("current"),
        ),
        (
            "done",
            |f| {
                f.ok(mv("1").text("column", "done"));
            },
            Err(Reason::DoneHoldsNoFocus),
        ),
        (
            "blocked for a reason",
            |f| {
                f.ok(edit("1")
                    .text("column", "blocked")
                    .text("reason", "the client"));
            },
            Err(Reason::BlockedHoldsNoFocus),
        ),
        (
            "blocked by an open task",
            |f| {
                f.ok(new("Before"));
                f.ok(edit("1").text("column", "blocked").list("blocker", &["2"]));
            },
            Err(Reason::BlockedHoldsNoFocus),
        ),
        (
            "blocked by a done task",
            |f| {
                f.ok(new("Before"));
                f.ok(edit("1").text("column", "blocked").list("blocker", &["2"]));
                f.ok(mv("2").text("column", "done"));
            },
            Ok("current"),
        ),
    ];
    for (said, set, want) in cases {
        let mut f = Fixture::new();
        f.made(&["One"]);
        set(&mut f);
        let got = f.ask(focus("1")).map(|t| {
            t["tasks"][0]["column"]
                .as_str()
                .unwrap_or_default()
                .to_string()
        });
        assert_eq!(got, want.map(String::from), "{said}");
        let held = f.ok(Request::new("task.focus"))["in_focus"].clone();
        assert_eq!(held == json!([1]), want.is_ok(), "{said}");
    }
}

#[test]
fn a_task_that_leaves_current_lets_go_of_its_focus() {
    for column in ["backlog", "todo", "blocked", "watching", "paused", "done"] {
        let mut f = Fixture::new();
        f.made(&["One"]);
        f.ok(focus("1"));
        f.ok(mv("1").text("column", column));
        assert_eq!(
            f.ok(Request::new("task.focus"))["in_focus"],
            json!([]),
            "{column}"
        );
    }
}

#[test]
fn unfocus_lets_go_of_one_or_all() {
    let mut f = Fixture::new();
    f.made(&["One", "Two", "Three"]);
    f.ok(focus("1").list("also", &["2", "3"]));
    let got = f.ok(Request::new("task.unfocus").text("number", "2"));
    assert_eq!(got["in_focus"], json!([1, 3]));
    let got = f.ok(Request::new("task.unfocus"));
    assert_eq!(got["in_focus"], json!([]));
    f.ok(Request::new("task.unfocus"));
}

#[test]
fn a_long_focus_asks_to_be_renewed() {
    let mut f = Fixture::new();
    f.made(&["One"]);
    set(&mut f, "focus.session", "25m");
    f.ok(focus("1"));
    f.now += 30 * 60_000;
    let got = f.ok(Request::new("task.focus"));
    assert_eq!(got["sessions"][0]["up"], "30m");
    assert!(
        got["sessions"][0]["ask"]
            .as_str()
            .unwrap()
            .contains("renew")
    );
    let got = f.ok(focus("1"));
    assert_eq!(got["sessions"][0]["up"], "");
    assert!(got["sessions"][0].get("ask").is_none());
}

#[test]
fn each_person_has_their_own_focus() {
    let mut f = Fixture::new();
    f.made(&["One", "Two"]);
    f.ok(focus("1"));
    let mut cx = Context {
        person: "marc".into(),
        surface: Surface::Desktop,
        now_ms: NOW,
        zone: Zone::UTC,
        ids: &mut f.ids,
        device: BTreeMap::new(),
        given: None,
    };
    let got = f.e.ask(&focus("2"), &mut cx).unwrap().body;
    assert_eq!(got["in_focus"], json!([2]));
    assert_eq!(f.ok(Request::new("task.focus"))["in_focus"], json!([1]));
}

#[test]
fn done_with_an_open_step_asks_first() {
    let mut f = Fixture::new();
    f.made(&["One"]);
    let t = f.e.board.find_task("01T000001").unwrap();
    crate::doc::Board::push_step(&t, "draft").unwrap();
    assert_eq!(
        f.ask(edit("1").text("column", "done")),
        Err(Reason::StepStillOpen)
    );
    assert_eq!(
        f.ask(mv("1").text("column", "done")),
        Err(Reason::StepStillOpen)
    );
    let got = f.ok(edit("1").text("column", "done").confirmed());
    assert_eq!(got["steps"], json!([{"title": "draft", "done": true}]));
}

fn show(f: &mut Fixture, n: &str) -> J {
    f.ok(Request::new("task.show").text("number", n))
}

#[test]
fn a_blocked_task_stays_out_of_work_while_something_is_in_its_way() {
    let mut f = Fixture::new();
    f.made(&["One"]);
    f.ok(new("Two")
        .text("column", "blocked")
        .list("blocker", &["1"])
        .text("reason", "the client"));
    for column in ["todo", "current"] {
        assert_eq!(
            f.ask(edit("2").text("column", column)),
            Err(Reason::StillBlocked)
        );
        assert_eq!(
            f.ask(mv("2").text("column", column)),
            Err(Reason::StillBlocked)
        );
    }
    f.ok(edit("2").text("column", "paused"));
    f.ok(edit("2").text("column", "blocked"));
    f.ok(edit("2").text("reason", ""));
    assert_eq!(show(&mut f, "2")["column"], "blocked");
    let got = f.ok(edit("2").list("blocker", &["-1"]));
    assert_eq!(got["column"], "todo");
}

#[test]
fn a_blocked_task_whose_blockers_are_done_is_signalled_not_moved() {
    let mut f = Fixture::new();
    f.made(&["One"]);
    f.ok(new("Two").text("column", "blocked").list("blocker", &["1"]));
    let free = |f: &mut Fixture| f.ok(Request::new("task.list"))["tasks"][1]["free"].clone();
    assert_eq!(free(&mut f), false);
    f.ok(edit("1").text("column", "done"));
    let got = f.ok(Request::new("task.list"));
    let two = got["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["number"] == 2)
        .unwrap();
    assert_eq!(two["free"], true);
    assert_eq!(two["column"], "blocked");
}

fn step(n: &str) -> Request {
    Request::new("step.new").text("number", n)
}

fn step_edit(n: &str, at: &str) -> Request {
    Request::new("step.edit").text("number", n).text("step", at)
}

fn titles(got: &J) -> Vec<String> {
    got["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            format!(
                "{}{}",
                if s["done"] == true { "x " } else { "" },
                s["title"].as_str().unwrap()
            )
        })
        .collect()
}

#[test]
fn steps_are_added_ticked_renamed_moved_and_removed() {
    let mut f = Fixture::new();
    f.made(&["One"]);
    f.ok(step("1").text("title", "draft"));
    f.ok(step("1").text("title", "review").yes("done"));
    let got = f.ok(step("1").text("title", "ship"));
    assert_eq!(got["task"], 1);
    assert_eq!(got["steps"][2]["place"], 3);
    assert_eq!(titles(&got), ["draft", "x review", "ship"]);
    let got = f.ok(step_edit("1", "1").yes("done").text("title", "write"));
    assert_eq!(titles(&got), ["x write", "x review", "ship"]);
    let got = f.ok(step_edit("1", "2").yes("not-done"));
    assert_eq!(titles(&got), ["x write", "review", "ship"]);
    let got = f.ok(step_edit("1", "3").text("to", "1"));
    assert_eq!(titles(&got), ["ship", "x write", "review"]);
    let got = f.ok(Request::new("step.delete")
        .text("number", "1")
        .text("step", "2"));
    assert_eq!(titles(&got), ["ship", "review"]);
    let got = f.ok(Request::new("step.list").text("number", "1"));
    assert_eq!(titles(&got), ["ship", "review"]);
    let got = f.ok(edit("1").text("steps", "[x] one\n\n#4 [ ] two\nthree"));
    assert_eq!(
        got["progress"],
        json!({"steps": {"total": 3, "done": 1}, "percent": 33})
    );
    let got = f.ok(Request::new("step.list").text("number", "1"));
    assert_eq!(titles(&got), ["x one", "two", "three"]);
}

#[test]
fn a_step_is_refused_as_v1_refuses_it() {
    let cases = [
        (step("1").text("title", " "), Reason::TitleRequired),
        (step("9").text("title", "x"), Reason::NoSuchTask),
        (step_edit("1", "2").yes("done"), Reason::NoSuchStep),
        (
            step_edit("1", "1").yes("done").yes("not-done"),
            Reason::DoneAndNotDone,
        ),
        (step_edit("1", "1"), Reason::NothingToChange),
        (step_edit("1", "1").text("to", "3"), Reason::NoSuchStep),
        (
            Request::new("step.delete")
                .text("number", "1")
                .text("step", "0"),
            Reason::NoSuchStep,
        ),
        (
            edit("1").text("steps", "[x] a\nb\u{7}"),
            Reason::TitleNotOneLine,
        ),
    ];
    for (r, want) in cases {
        let mut f = Fixture::new();
        f.made(&["One"]);
        f.ok(step("1").text("title", "draft"));
        let said = format!("{} {:?}", r.action, r.args);
        assert_eq!(f.ask(r), Err(want), "{said}");
    }
}

fn labels(f: &mut Fixture) -> Vec<String> {
    let got = f.ok(Request::new("label.list"));
    got["labels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            format!(
                "{} {} {} {}",
                l["label"].as_str().unwrap(),
                l["tasks"],
                l["colour"].as_str().unwrap(),
                l["scope"].as_str().unwrap()
            )
        })
        .collect()
}

#[test]
fn labels_are_kept_coloured_scoped_renamed_and_deleted() {
    let mut f = Fixture::new();
    f.ok(new("One").list("label", &["spec", "home"]));
    f.ok(new("Two").list("label", &["spec"]));
    f.ok(Request::new("label.new").text("label", "Release Train"));
    assert_eq!(
        labels(&mut f),
        [
            "home 1 pink tasks",
            "release-train 0 teal both",
            "spec 2 blue both"
        ]
        .map(|s| s.replace(" tasks", " both"))
    );
    f.ok(Request::new("label.colour")
        .text("label", "spec")
        .text("colour", "Peach"));
    f.ok(Request::new("label.scope")
        .text("label", "home")
        .text("scope", "tasks"));
    assert_eq!(
        labels(&mut f),
        [
            "home 1 pink tasks",
            "release-train 0 teal both",
            "spec 2 peach both"
        ]
    );
    f.ok(Request::new("label.rename")
        .text("label", "home")
        .text("to", "spec"));
    assert_eq!(show(&mut f, "1")["labels"], json!(["spec"]));
    assert_eq!(
        labels(&mut f),
        ["release-train 0 teal both", "spec 2 peach both"]
    );
    let del = Request::new("label.delete").text("label", "spec");
    assert_eq!(f.ask(del.clone()), Err(Reason::NotConfirmed));
    f.ok(del.confirmed());
    assert_eq!(show(&mut f, "2")["labels"], json!([]));
    assert_eq!(labels(&mut f), ["release-train 0 teal both"]);
    let got = f.ok(Request::new("label.list").text("for", "objectives"));
    assert_eq!(got["labels"].as_array().unwrap().len(), 1);
}

#[test]
fn a_label_is_refused_as_v1_refuses_it() {
    let cases = [
        (
            Request::new("label.new").text("label", "a:b"),
            Reason::LabelHasNoFamily,
        ),
        (
            Request::new("label.new")
                .text("label", "x")
                .text("scope", "people"),
            Reason::NoSuchScope,
        ),
        (
            Request::new("label.colour")
                .text("label", "nope")
                .text("colour", "blue"),
            Reason::NoSuchLabel,
        ),
        (
            Request::new("label.colour")
                .text("label", "spec")
                .text("colour", "beige"),
            Reason::NoSuchColour,
        ),
        (
            Request::new("label.scope")
                .text("label", "spec")
                .text("scope", "objectives"),
            Reason::LabelOutOfScope,
        ),
        (
            Request::new("label.list").text("for", "people"),
            Reason::NoSuchScope,
        ),
        (new("Two").list("label", &["area"]), Reason::LabelOutOfScope),
        (edit("1").list("label", &["+area"]), Reason::LabelOutOfScope),
    ];
    for (r, want) in cases {
        let mut f = Fixture::new();
        f.ok(new("One").list("label", &["spec"]));
        f.ok(Request::new("label.new")
            .text("label", "area")
            .text("scope", "objectives"));
        let said = format!("{} {:?}", r.action, r.args);
        assert_eq!(f.ask(r), Err(want), "{said}");
    }
}

fn obj(title: &str) -> Request {
    Request::new("objective.new").text("title", title)
}

fn obj_edit(n: &str) -> Request {
    Request::new("objective.edit").text("number", n)
}

fn obj_show(f: &mut Fixture, n: &str) -> J {
    f.ok(Request::new("objective.show").text("number", n))
}

fn objectives(f: &mut Fixture) -> Vec<String> {
    let got = f.ok(Request::new("objective.list"));
    got["objectives"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| match o["parent"].as_u64() {
            Some(p) => format!("{p}>{}", o["number"]),
            None => o["number"].to_string(),
        })
        .collect()
}

#[test]
fn a_new_objective_has_the_v1_defaults() {
    let mut f = Fixture::new();
    let got = f.ok(obj(" Ship it "));
    assert_eq!(
        got,
        json!({
            "number": 1, "title": "Ship it", "state": "active", "priority": "normal",
            "description": "", "labels": [], "deadline": "", "estimate": "",
            "tasks": [], "progress": null, "time_by_person": [], "time_spent": "", "left": [],
            "parent": null, "children": [], "waits_on": [], "waited_on_by": [],
        })
    );
    assert_eq!(f.ok(new("A task"))["number"], 1);
}

#[test]
fn progress_counts_tasks_and_steps_apart_archived_included() {
    let mut f = Fixture::new();
    f.ok(obj("Ship"));
    f.ok(obj("Docs").text("parent", "1"));
    f.ok(new("One")
        .list("objective", &["1"])
        .text("column", "done")
        .text("spent", "1h"));
    f.ok(new("Two")
        .list("objective", &["2"])
        .text("steps", "[x] a\nb")
        .text("spent", "30m"));
    f.ok(new("Three").list("objective", &["2"]));
    f.e.board
        .find_task("01T000003")
        .unwrap()
        .insert("archived", true)
        .unwrap();
    let got = obj_show(&mut f, "1");
    assert_eq!(got["tasks"], json!([2, 3, 1]));
    assert_eq!(got["left"], json!([2]));
    assert_eq!(got["children"], json!([2]));
    assert_eq!(got["time_spent"], "1h30m");
    assert_eq!(
        got["progress"],
        json!({"tasks": {"total": 3, "done": 1}, "steps": {"total": 2, "done": 1}, "percent": 40})
    );
    let two = obj_show(&mut f, "2");
    assert_eq!(two["parent"], 1);
    assert_eq!(two["progress"]["tasks"], json!({"total": 2, "done": 0}));
    let show = show(&mut f, "2");
    assert_eq!(show["serves"], json!(["Ship › Docs"]));
}

#[test]
fn objectives_nest_at_any_depth_and_a_task_counts_once() {
    let mut f = Fixture::new();
    f.ok(obj("One"));
    f.ok(obj("Two").text("parent", "1"));
    f.ok(obj("Three"));
    f.ok(obj("Four").text("parent", "2"));
    f.ok(obj("Five").text("parent", "4"));
    assert_eq!(objectives(&mut f), ["1", "1>2", "2>4", "4>5", "3"]);
    f.ok(new("Deep").list("objective", &["5"]));
    let one = obj_show(&mut f, "1");
    assert_eq!(one["notes"], "/notes/objectives/1");
    assert_eq!(one["tasks"], json!([1]));
    assert_eq!(one["progress"]["tasks"], json!({"total": 1, "done": 0}));
    assert_eq!(
        show(&mut f, "1")["serves"],
        json!(["One › Two › Four › Five"])
    );
    assert_eq!(
        f.ok(Request::new("task.list").text("objective", "2"))["tasks"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    let cases = [
        (
            obj_edit("1").text("parent", "5"),
            Reason::ObjectiveUnderItself,
        ),
        (
            obj_edit("3").text("parent", "3"),
            Reason::ObjectiveUnderItself,
        ),
        (
            new("T").list("objective", &["1", "5"]),
            Reason::CountedTwice,
        ),
        (obj("Four").text("parent", "9"), Reason::NoSuchObjective),
        (obj("Four").text("parent", "x"), Reason::ObjectiveRequired),
        (
            new("T").list("objective", &["1", "2"]),
            Reason::CountedTwice,
        ),
        (
            obj("Four").text("state", "done"),
            Reason::NotAnObjectiveState,
        ),
        (obj_edit("1"), Reason::NothingToChange),
        (
            Request::new("objective.show").text("number", "9"),
            Reason::NoSuchObjective,
        ),
    ];
    for (r, want) in cases {
        let said = format!("{} {:?}", r.action, r.args);
        assert_eq!(f.ask(r), Err(want), "{said}");
    }
    f.ok(new("T").list("objective", &["1"]));
    f.ok(new("U").list("objective", &["2"]));
    assert_eq!(
        f.ask(edit("3").list("objective", &["+1"])),
        Err(Reason::CountedTwice)
    );
    f.ok(new("V").list("objective", &["1", "3"]));
    assert_eq!(
        f.ask(obj_edit("3").text("parent", "1")),
        Err(Reason::CountedTwice)
    );
    f.ok(add_time("1", "15m"));
    let r = f.ok(Request::new("objective.report")
        .text("number", "1")
        .text("since", "2026-11-01"));
    assert_eq!(r["time_spent"], "15m");
    assert_eq!(
        r["months"][0]["sub_objectives"],
        json!([{"number": 2, "time_spent": "15m"}])
    );
    let gone = f.ok(Request::new("objective.delete")
        .text("number", "2")
        .text("sub-objectives", "delete")
        .text("tasks", "detach")
        .confirmed());
    assert_eq!(gone["sub_objectives_deleted"], json!([4, 5]));
    assert_eq!(gone["detached"], json!([1, 3]));
    assert_eq!(objectives(&mut f), ["1", "3"]);
}

#[test]
fn the_parent_is_proposed_reached_never_put_so() {
    let mut f = Fixture::new();
    f.ok(obj("Ship"));
    f.ok(obj("A").text("parent", "1"));
    f.ok(obj("B").text("parent", "1"));
    let got = f.ok(obj_edit("2").text("state", "reached"));
    assert!(got.get("proposed_reached").is_none());
    let got = f.ok(obj_edit("3").text("state", "reached"));
    assert_eq!(got["proposed_reached"], 1);
    assert_eq!(obj_show(&mut f, "1")["proposed_reached"], 1);
    assert_eq!(obj_show(&mut f, "1")["state"], "active");
    assert!(obj_show(&mut f, "3").get("proposed_reached").is_none());
    let report = f.ok(Request::new("objective.report")
        .text("number", "1")
        .text("since", "2026-11-01"));
    assert!(report["objective"].get("proposed_reached").is_none());
}

#[test]
fn waits_warn_and_never_block() {
    let mut f = Fixture::new();
    f.ok(obj("Design"));
    f.ok(obj("Build").list("waits-on", &["1"]));
    assert_eq!(obj_show(&mut f, "1")["waited_on_by"], json!([2]));
    assert_eq!(
        f.ask(obj_edit("1").list("waits-on", &["2"])),
        Err(Reason::WaitsOnItself)
    );
    assert_eq!(
        f.ask(obj_edit("1").list("waits-on", &["1"])),
        Err(Reason::WaitsOnItself)
    );
    assert_eq!(
        f.ask(obj_edit("1").list("waits-on", &["9"])),
        Err(Reason::NoSuchObjective)
    );
    assert_eq!(
        f.ask(obj("X").list("waits-on", &["+1"])),
        Err(Reason::WaitsOnSignAtBirth)
    );
    f.ok(new("Code").list("objective", &["2"]));
    let got = f.ok(edit("1").text("column", "current"));
    assert_eq!(
        got["warnings"],
        json!(["#2 Build waits on #1 Design, not reached"])
    );
    f.ok(edit("1").text("column", "todo"));
    let got = f.ok(focus("1"));
    assert_eq!(got["warnings"].as_array().unwrap().len(), 1);
    f.ok(obj_edit("1").text("state", "reached"));
    f.ok(edit("1").text("column", "todo"));
    let got = f.ok(mv("1").text("column", "current"));
    assert!(got.get("warnings").is_none());
}

#[test]
fn objectives_move_with_their_sub_objectives() {
    let mut f = Fixture::new();
    for t in ["One", "Two", "Three"] {
        f.ok(obj(t));
    }
    f.ok(obj("Sub").text("parent", "1"));
    assert_eq!(objectives(&mut f), ["1", "1>4", "2", "3"]);
    f.ok(Request::new("objective.move")
        .text("number", "1")
        .yes("last"));
    assert_eq!(objectives(&mut f), ["2", "3", "1", "1>4"]);
    f.ok(Request::new("objective.move")
        .text("number", "3")
        .yes("first"));
    assert_eq!(objectives(&mut f), ["3", "2", "1", "1>4"]);
    f.ok(Request::new("objective.move")
        .text("number", "2")
        .text("parent", "3"));
    assert_eq!(objectives(&mut f), ["3", "3>2", "1", "1>4"]);
    f.ok(Request::new("objective.move")
        .text("number", "4")
        .text("after", "2"));
    assert_eq!(objectives(&mut f), ["3", "3>2", "3>4", "1"]);
    f.ok(Request::new("objective.move")
        .text("number", "2")
        .text("parent", "none"));
    assert_eq!(objectives(&mut f), ["3", "3>4", "1", "2"]);
    let cases = [
        (
            Request::new("objective.move")
                .text("number", "1")
                .text("after", "1"),
            Reason::ObjectiveNowhereToGo,
        ),
        (
            Request::new("objective.move")
                .text("number", "1")
                .text("after", "4")
                .text("parent", "none"),
            Reason::ObjectiveParentAndAfter,
        ),
    ];
    for (r, want) in cases {
        assert_eq!(f.ask(r), Err(want));
    }
}

#[test]
fn objectives_are_listed_and_searched() {
    let mut f = Fixture::new();
    f.ok(obj("Ship cairn")
        .text("priority", "high")
        .list("label", &["work"]));
    f.ok(obj("Garden").text("state", "on-hold"));
    let n = |got: J| -> Vec<u64> {
        got["objectives"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["number"].as_u64().unwrap())
            .collect()
    };
    assert_eq!(
        n(f.ok(Request::new("objective.list").text("state", "on-hold"))),
        [2]
    );
    assert_eq!(
        n(f.ok(Request::new("objective.list")
            .text("priority", "high")
            .list("label", &["work"]))),
        [1]
    );
    assert_eq!(
        n(f.ok(Request::new("objective.search").list("named", &["CAIRN", "work"]))),
        [1]
    );
    assert_eq!(
        n(f.ok(Request::new("objective.search").list("named", &["hold"]))),
        [2]
    );
    let got = f.ok(obj_edit("1").list("label", &["+team", "-work"]));
    assert_eq!(got["added"], json!({"labels": ["team"]}));
    assert_eq!(got["taken_off"], json!({"labels": ["work"]}));
    f.ok(Request::new("label.new")
        .text("label", "chores")
        .text("scope", "tasks"));
    assert_eq!(
        f.ask(obj_edit("2").list("label", &["chores"])),
        Err(Reason::LabelOutOfScope)
    );
    let late = f.ok(obj_edit("2")
        .text("deadline", "-1d")
        .text("state", "active"));
    assert_eq!(late["deadline"], "2026-11-17");
    f.ok(new("Dig").list("objective", &["2"]));
    assert_eq!(
        f.ok(Request::new("task.list"))["tasks"][0]["objective_late"],
        true
    );
}

#[test]
fn deleting_an_objective_says_what_goes_with_it() {
    let setup = || {
        let mut f = Fixture::new();
        f.ok(obj("Ship"));
        f.ok(obj("A").text("parent", "1"));
        f.ok(obj("B").text("parent", "1"));
        f.ok(new("T").list("objective", &["1"]));
        f.ok(new("U").list("objective", &["2"]));
        f
    };
    let del = || {
        Request::new("objective.delete")
            .text("number", "1")
            .confirmed()
    };
    let mut f = setup();
    assert_eq!(
        f.ask(Request::new("objective.delete").text("number", "1")),
        Err(Reason::NotConfirmed)
    );
    assert_eq!(f.ask(del()), Err(Reason::ObjectiveHoldsSubObjectives));
    assert_eq!(
        f.ask(del().text("sub-objectives", "keep")),
        Err(Reason::ObjectiveCarriesTasks)
    );
    assert_eq!(
        f.ask(del().list("keep", &["9"])),
        Err(Reason::NotASubObjective)
    );
    assert_eq!(f.ask(del().text("tasks", "drop")), Err(Reason::NotOneOf));
    let got = f.ok(del()
        .list("keep", &["2"])
        .list("delete", &["3"])
        .text("tasks", "detach"));
    assert_eq!(
        got,
        json!({"deleted": 1, "kept": [2], "sub_objectives_deleted": [3], "detached": [1]})
    );
    assert_eq!(objectives(&mut f), ["2"]);
    assert_eq!(show(&mut f, "1")["objectives"], json!([]));
    assert_eq!(show(&mut f, "2")["objectives"], json!([2]));
    let mut f = setup();
    let got = f.ok(del()
        .text("sub-objectives", "delete")
        .text("tasks", "delete"));
    assert_eq!(
        got,
        json!({"deleted": 1, "sub_objectives_deleted": [2, 3], "tasks_deleted": [1, 2]})
    );
    assert_eq!(objectives(&mut f), Vec::<String>::new());
    assert_eq!(f.ok(Request::new("task.list"))["tasks"], json!([]));
}

const DAY: u64 = 86_400_000;

fn series_on() -> Fixture {
    let mut f = Fixture::new();
    set(&mut f, "series.on", "true");
    f
}

fn every(title: &str, rule: &str) -> Request {
    new(title).text("every", rule)
}

fn done(n: &str) -> Request {
    edit(n).text("column", "done")
}

fn series(action: &str, n: &str) -> Request {
    Request::new(&format!("series.{action}")).text("number", n)
}

#[test]
fn series_are_refused_while_off() {
    let mut f = Fixture::new();
    assert_eq!(
        f.ask(every("Stand-up", "every day")),
        Err(Reason::SeriesOff)
    );
    assert_eq!(f.ask(Request::new("series.list")), Err(Reason::SeriesOff));
    f.made(&["Plain"]);
    assert_eq!(
        f.ask(Request::new("task.skip").text("number", "1")),
        Err(Reason::SeriesOff)
    );
}

#[test]
fn a_task_said_every_begins_a_series() {
    let mut f = series_on();
    let t = f.ok(every("Stand-up", "every weekday 10:30"));
    assert_eq!(t["column"], "todo");
    assert_eq!(t["deadline"], "2026-11-18");
    let shown = show(&mut f, "1");
    assert_eq!(
        shown["series"],
        json!({"series": 1, "rule": "every weekday 10:30", "often": "every weekday at 10:30",
            "says": "every weekday at 10:30, on the calendar, from Wed 18 Nov 2026, never ending",
            "day": "2026-11-18", "at": "10:30", "then": ["2026-11-19", "2026-11-20", "2026-11-23"],
            "stopped": false})
    );
    let s = f.ok(series("show", "↻1"));
    assert_eq!(s["next"], json!(["2026-11-18", "2026-11-19", "2026-11-20"]));
    assert_eq!(s["open"], json!([1]));
    assert_eq!(s["template"]["arrives"], "todo");
    assert_eq!(s["acts"][0]["did"], "made");
    let rows = f.ok(Request::new("task.list"));
    assert_eq!(rows["tasks"][0]["series"], 1);
    let later = f.ok(new("Later")
        .text("every", "every 2 weeks")
        .text("from", "2026-12-01")
        .text("column", "backlog")
        .text("deadline", "2026-11-30"));
    assert_eq!(
        (later["column"].as_str(), later["deadline"].as_str()),
        (Some("backlog"), Some("2026-11-30"))
    );
}

#[test]
fn the_trace_of_an_occurrence_names_its_series() {
    let mut f = series_on();
    f.ok(every("Stand-up", "every day"));
    f.ok(Request::new("task.skip").text("number", "1"));
    let acts = f.ok(Request::new("trace.show").text("number", "2"))["acts"].clone();
    let made = acts
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["did"] == "made from series")
        .cloned();
    assert_eq!(made.map(|a| a["became"].clone()), Some(json!("↻1")));
}

#[test]
fn a_text_given_more_than_once_comes_as_a_list() {
    let mut f = series_on();
    let t = f.ok(new("Stand-up")
        .list("every", &["every", "day"])
        .list("from", &["2026-12-01"]));
    let shown = show(&mut f, &t["number"].to_string());
    assert_eq!(shown["series"]["rule"], "every day");
    assert_eq!(f.ok(series("show", "1"))["from"], "2026-12-01");
}

#[test]
fn a_series_is_refused_as_v1_refuses_it() {
    let mut f = series_on();
    let cases = [
        (every("A", "every fortnight"), Reason::NotARule),
        (
            every("A", "every day until 2026-01-01"),
            Reason::SeriesEndsBefore,
        ),
        (new("A").yes("after-done"), Reason::EveryRequired),
        (new("A").text("from", "2026-12-01"), Reason::EveryRequired),
    ];
    for (r, want) in cases {
        assert_eq!(f.ask(r), Err(want));
    }
    f.ok(every("Stand-up", "every day"));
    f.made(&["Plain"]);
    let cases = [
        (
            edit("1").text("every", "every week"),
            Reason::AlreadyAnOccurrence,
        ),
        (
            edit("2").yes("series").text("title", "B"),
            Reason::NoOccurrence,
        ),
        (
            Request::new("task.skip").text("number", "2"),
            Reason::NoOccurrence,
        ),
        (series("show", "9"), Reason::NoSuchSeries),
        (series("show", "one"), Reason::NoSuchSeries),
        (series("edit", "1"), Reason::NothingToChange),
        (
            series("edit", "1").text("from", "2026-12-01"),
            Reason::EveryRequired,
        ),
        (
            series("edit", "1").text("column", "done"),
            Reason::NotAnArrival,
        ),
        (
            series("edit", "1").text("every", "every fortnight"),
            Reason::NotARule,
        ),
        (series("resume", "1"), Reason::SeriesActive),
        (series("delete", "1").confirmed(), Reason::SeriesDeleteAsks),
        (
            series("delete", "1").yes("keep-tasks"),
            Reason::NotConfirmed,
        ),
    ];
    for (r, want) in cases {
        let name = format!("{r:?}");
        assert_eq!(f.ask(r), Err(want), "{name}");
    }
}

#[test]
fn a_done_occurrence_makes_the_next_and_missed_days_stay_missed() {
    let mut f = series_on();
    f.ok(every("Stand-up", "every weekday"));
    let t = f.ok(done("1"));
    assert_eq!(
        t["made"],
        json!([{"series": 1, "task": 2, "day": "2026-11-19"}])
    );
    let next = show(&mut f, "2");
    assert_eq!(
        (next["title"].as_str(), next["column"].as_str()),
        (Some("Stand-up"), Some("todo"))
    );
    f.now += 5 * DAY;
    let t = f.ok(done("2"));
    assert_eq!(
        t["made"],
        json!([{"series": 1, "task": 3, "day": "2026-11-23", "missed": ["2026-11-20"]}])
    );
    let s = f.ok(series("show", "1"));
    assert_eq!(
        (s["done"].as_u64(), s["missed"].as_u64()),
        (Some(2), Some(1))
    );
    let days: Vec<&str> = s["occurrences"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["is"].as_str().unwrap())
        .collect();
    assert_eq!(days, ["todo", "missed", "done", "done"]);
}

#[test]
fn a_rule_after_done_counts_from_the_day_done() {
    let mut f = series_on();
    f.ok(every("Water", "every 3 days").yes("after-done"));
    f.now += DAY;
    let t = f.ok(done("1"));
    assert_eq!(t["made"][0]["day"], "2026-11-22");
    assert_eq!(show(&mut f, "2")["series"]["then"], json!([]));
}

#[test]
fn a_series_ends_after_its_times() {
    let mut f = series_on();
    f.ok(every("Pill", "every day 2 times"));
    f.ok(done("1"));
    let t = f.ok(done("2"));
    assert!(t.get("made").is_none());
    let s = f.ok(series("show", "1"));
    assert_eq!(
        (s["ended"].as_bool(), s["next"].clone()),
        (Some(true), json!([]))
    );
}

#[test]
fn skip_stop_and_resume() {
    let mut f = series_on();
    f.ok(every("Stand-up", "every day"));
    let t = f.ok(Request::new("task.skip").text("number", "1"));
    assert_eq!(t["archived"], true);
    assert_eq!(t["made"][0]["day"], "2026-11-19");
    assert_eq!(
        f.ask(Request::new("task.skip").text("number", "1")),
        Err(Reason::OccurrenceNotOpen)
    );
    let s = f.ok(series("stop", "1"));
    assert_eq!(
        (s["state"].as_str(), s["stopped"].as_str()),
        (Some("stopped"), Some("2026-11-18"))
    );
    assert_eq!(f.ask(series("stop", "1")), Err(Reason::SeriesStopped));
    assert_eq!(
        f.ask(Request::new("task.skip").text("number", "2")),
        Err(Reason::SeriesStopped)
    );
    assert!(f.ok(done("2")).get("made").is_none());
    f.now += 3 * DAY;
    let s = f.ok(series("resume", "1"));
    assert_eq!(
        s["made"],
        json!([{"series": 1, "task": 3, "day": "2026-11-21"}])
    );
    assert_eq!(f.ok(series("show", "1"))["missed"], 0);
}

#[test]
fn a_series_due_today_makes_its_occurrence_at_the_next_ask() {
    let mut f = series_on();
    f.ok(every("Stand-up", "every day"));
    set(&mut f, "series.on", "false");
    f.ok(done("1"));
    set(&mut f, "series.on", "true");
    f.now += DAY;
    f.ok(Request::new("task.list"));
    assert_eq!(show(&mut f, "2")["deadline"], "2026-11-19");
}

#[test]
fn a_task_in_backlog_moves_to_todo_on_its_day_once_the_board_says_so() {
    let mut f = Fixture::new();
    let column = |f: &mut Fixture, n: &str| show(f, n)["column"].clone();
    f.ok(new("Call").text("deadline", "2026-11-19"));
    f.ok(new("Plan").text("deadline", "2026-11-19"));
    f.ok(new("Later").text("deadline", "2026-11-20"));
    f.now += DAY;
    f.ok(Request::new("task.list"));
    assert_eq!(column(&mut f, "1"), "backlog");
    set(&mut f, "time.todo", "true");
    f.ok(new("Meet").text("deadline", "2026-11-19"));
    f.ok(Request::new("task.list"));
    assert_eq!(
        ["1", "2", "3", "4"].map(|n| column(&mut f, n)),
        ["todo", "todo", "backlog", "todo"]
    );
    f.ok(edit("2").text("column", "backlog"));
    f.ok(Request::new("task.list"));
    assert_eq!(column(&mut f, "2"), "backlog");
}

#[test]
fn an_edit_changes_the_ones_to_come() {
    let mut f = series_on();
    f.ok(every("Stand-up", "every day"));
    let s = f.ok(series("edit", "1")
        .text("title", "Daily")
        .text("every", "every 2 days")
        .text("column", "current")
        .text("estimate", "15m"));
    assert_eq!(
        (s["title"].as_str(), s["rule"].as_str()),
        (Some("Daily"), Some("every 2 days"))
    );
    assert_eq!(show(&mut f, "1")["title"], "Stand-up");
    f.ok(edit("1").yes("series").text("priority", "high"));
    let t = f.ok(done("1"));
    assert_eq!(t["made"][0]["day"], "2026-11-20");
    let next = show(&mut f, "2");
    assert_eq!(
        (
            next["title"].as_str(),
            next["column"].as_str(),
            next["priority"].as_str(),
            next["estimate"].as_str()
        ),
        (Some("Daily"), Some("current"), Some("high"), Some("15m"))
    );
    let acts = f.ok(series("show", "1"))["acts"].clone();
    let fields: Vec<&str> = acts
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|a| a["field"].as_str())
        .collect();
    assert_eq!(fields, ["title", "estimate", "rule", "column", "priority"]);
    let listed = f.ok(Request::new("series.list").text("search", "daily"));
    assert_eq!(listed["series"].as_array().unwrap().len(), 1);
    let listed = f.ok(Request::new("series.list").text("state", "stopped"));
    assert_eq!(listed["series"], json!([]));
}

#[test]
fn delete_says_what_becomes_of_the_tasks() {
    let mut f = series_on();
    f.ok(every("Stand-up", "every day"));
    f.ok(done("1"));
    let gone = f.ok(series("delete", "1").yes("delete-open").confirmed());
    assert_eq!(
        gone,
        json!({"deleted": 1, "kept": [1], "tasks_deleted": [2]})
    );
    assert_eq!(f.ask(series("show", "1")), Err(Reason::NoSuchSeries));
    assert!(show(&mut f, "1").get("series").is_none());
}

const HOUR: u64 = 3_600_000;

fn sheet(since: &str, until: &str) -> Request {
    Request::new("timesheet.show")
        .text("since", since)
        .text("until", until)
}

fn add_time(n: &str, time: &str) -> Request {
    Request::new("timesheet.add")
        .text("number", n)
        .text("time", time)
}

#[test]
fn the_days_to_come_say_their_deadlines_and_the_occurrences_still_to_make() {
    let mut f = series_on();
    let today = crate::input::day::Day::of_ms(NOW, &f.zone);
    let d = |n: i64| today.plus(n).to_string();
    f.ok(new("Send the invoice").text("deadline", &format!("{} 14:00", d(2))));
    f.ok(new("Done already")
        .text("deadline", &d(2))
        .text("column", "done"));
    f.ok(every("Water the plants", "every 3 days"));
    let got = f.ok(sheet(&d(-1), &d(4)))["coming"].clone();
    let on = |day: &str| {
        got.as_array()
            .unwrap()
            .iter()
            .find(|c| c["day"] == day)
            .cloned()
    };
    assert_eq!(
        on(&d(2)).unwrap()["deadlines"],
        json!([{"number": 1, "title": "Send the invoice", "hour": "14:00"}])
    );
    assert_eq!(
        on(&d(0)).unwrap()["deadlines"],
        json!([{"number": 3, "title": "Water the plants", "hour": ""}])
    );
    assert_eq!(
        on(&d(3)).unwrap()["occurrences"],
        json!([{"series": 1, "title": "Water the plants", "hour": ""}])
    );
    assert!(on(&d(-1)).is_none() && on(&d(1)).is_none(), "{got}");
}

#[test]
fn focus_counts_time_until_midnight() {
    let mut f = Fixture::new();
    f.made(&["Write", "Read"]);
    f.ok(focus("1"));
    f.now += 2 * HOUR;
    f.ok(Request::new("task.unfocus").text("number", "1"));
    assert_eq!(show(&mut f, "1")["time_spent"], "2h");
    f.now = NOW - 400_000 + 12 * HOUR;
    f.ok(focus("2"));
    f.now += 3 * HOUR;
    f.ok(Request::new("task.unfocus").text("number", "2"));
    let s = f.ok(sheet("2026-11-18", "2026-11-19"));
    assert_eq!(
        s,
        json!({"days": [
            {"day": "2026-11-18", "minutes": 180, "tasks": [
                {"number": 1, "title": "Write", "minutes": 120, "left_open_at_midnight": false},
                {"number": 2, "title": "Read", "minutes": 60, "left_open_at_midnight": true}]},
            {"day": "2026-11-19", "minutes": 0, "tasks": []}]})
    );
    assert_eq!(show(&mut f, "2")["time_spent"], "1h");
}

#[test]
fn minutes_shared_are_split_between_the_tasks_in_focus() {
    let mut f = Fixture::new();
    f.made(&["Write", "Read"]);
    f.ok(focus("1"));
    f.ok(focus("2"));
    f.now += HOUR;
    f.ok(Request::new("task.unfocus").text("number", "1"));
    f.now += HOUR;
    assert_eq!(show(&mut f, "1")["time_spent"], "30m");
    assert_eq!(show(&mut f, "2")["time_spent"], "1h30m");
}

#[test]
fn days_are_counted_in_the_person_s_time_zone_summer_time_included() {
    let mut f = Fixture::new();
    f.zone = Zone::posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap();
    f.ok(new("Write"));
    for (at, r) in [
        (1824935400000, focus("1")),
        (
            1824939000000,
            Request::new("task.unfocus").text("number", "1"),
        ),
        (1825021800000, focus("1")),
        (
            1825025400000,
            Request::new("task.unfocus").text("number", "1"),
        ),
    ] {
        f.now = at;
        f.ok(r);
    }
    let days = f.ok(sheet("2027-10-30", "2027-11-01"))["days"].clone();
    let minutes: Vec<J> = days
        .as_array()
        .into_iter()
        .flatten()
        .map(|d| d["minutes"].clone())
        .collect();
    assert_eq!(minutes, [json!(0), json!(90), json!(0)]);
}

#[test]
fn time_is_added_by_hand_to_a_day_and_taken_back() {
    let mut f = Fixture::new();
    f.made(&["Write"]);
    let s = f.ok(add_time("1", "1h30m"));
    assert_eq!(s["days"][0]["minutes"], 90);
    f.ok(add_time("1", "-30m").text("on", "2026-11-18"));
    f.ok(add_time("1", "45m").text("on", "2026-11-17"));
    assert_eq!(show(&mut f, "1")["time_spent"], "1h45m");
    f.ok(edit("1").text("spent", "+15m"));
    assert_eq!(show(&mut f, "1")["time_spent"], "2h");
    f.ok(edit("1").text("spent", "1h"));
    assert_eq!(show(&mut f, "1")["time_spent"], "1h");
    let made = f.ok(new("Read").text("spent", "20m"));
    assert_eq!(made["time_spent"], "20m");
    for (r, want) in [
        (add_time("1", "0m"), Reason::NotATime),
        (add_time("1", "soon"), Reason::NotATime),
        (
            add_time("1", "1h").text("on", "2026-11-19"),
            Reason::DayToCome,
        ),
        (add_time("9", "1h"), Reason::NoSuchTask),
    ] {
        assert_eq!(f.ask(r), Err(want));
    }
}

#[test]
fn each_person_has_their_own_time_and_the_task_all_of_it() {
    let mut f = Fixture::new();
    f.ok(Request::new("objective.new").text("title", "Ship"));
    f.ok(new("Write").list("objective", &["1"]));
    f.ok(focus("1"));
    f.person = "bob";
    f.ok(focus("1"));
    f.now += HOUR;
    f.ok(Request::new("task.unfocus").text("number", "1"));
    f.ok(add_time("1", "1h"));
    f.person = "ana";
    f.now += HOUR;
    f.ok(Request::new("task.unfocus").text("number", "1"));
    assert_eq!(show(&mut f, "1")["time_spent"], "4h");
    assert_eq!(
        f.ok(sheet("2026-11-18", "2026-11-18"))["days"][0]["minutes"],
        120
    );
    let o = f.ok(Request::new("objective.show").text("number", "1"));
    assert_eq!(o["time_spent"], "4h");
    assert_eq!(
        o["time_by_person"],
        json!([{"person": "ana", "time_spent": "2h"}, {"person": "bob", "time_spent": "2h"}])
    );
}

#[test]
fn the_trace_says_what_was_done_to_a_task() {
    let mut f = Fixture::new();
    f.made(&["Write"]);
    f.ok(edit("1").text("title", "Draft").text("column", "todo"));
    f.ok(focus("1"));
    f.person = "bob";
    f.ok(add_time("1", "10m"));
    let acts = f.ok(Request::new("trace.show").text("number", "1"))["acts"].clone();
    let said: Vec<(String, String, String, String)> = acts
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            let s = |k: &str| a[k].as_str().unwrap_or_default().to_string();
            (s("did"), s("field"), s("became"), s("by"))
        })
        .collect();
    let want = [
        ("created", "", "", "ana"),
        ("created", "title", "Write", "ana"),
        ("created", "column", "backlog", "ana"),
        ("created", "priority", "normal", "ana"),
        ("changed", "title", "Draft", "ana"),
        ("changed", "column", "todo", "ana"),
        ("focus taken", "", "", "ana"),
        ("changed", "column", "current", "ana"),
        ("time added", "", "10m", "bob"),
    ];
    let want: Vec<(String, String, String, String)> = want
        .iter()
        .map(|(a, b, c, d)| (a.to_string(), b.to_string(), c.to_string(), d.to_string()))
        .collect();
    assert_eq!(said, want);
    assert_eq!(acts[0]["task"], 1);
    assert_eq!(acts[0]["through"], "command-line");
    assert_eq!(acts[0]["at"], "2026-11-18T11:06:40Z");
    let all = f.ok(Request::new("trace.list"));
    assert_eq!(all["acts"].as_array().unwrap().len(), 9);
    let bob = f.ok(Request::new("trace.list").text("by", "bob"));
    assert_eq!(bob["acts"].as_array().unwrap().len(), 1);
    let none = f.ok(Request::new("trace.list")
        .text("since", "2026-11-17")
        .text("until", "2026-11-17"));
    assert_eq!(none["acts"], json!([]));
    assert_eq!(
        f.ask(Request::new("trace.show").text("number", "9")),
        Err(Reason::NoSuchTask)
    );
}

#[test]
fn the_trace_says_each_field_a_new_task_got_and_both_ends_of_a_link() {
    let mut f = Fixture::new();
    f.made(&["Write"]);
    f.ok(new("Read")
        .list("link", &["1"])
        .list("label", &["docs", "core"])
        .text("estimate", "1h30m")
        .text("steps", "[x] a\nb"));
    let acts = |f: &mut Fixture, n: &str| -> Vec<(String, String, String)> {
        let got = f.ok(Request::new("trace.show").text("number", n))["acts"].clone();
        got.as_array()
            .unwrap()
            .iter()
            .map(|a| {
                let s = |k: &str| a[k].as_str().unwrap_or_default().to_string();
                (s("did"), s("field"), s("became"))
            })
            .collect()
    };
    let row = |d: &str, f: &str, b: &str| (d.to_string(), f.to_string(), b.to_string());
    assert_eq!(
        acts(&mut f, "2"),
        [
            row("created", "", ""),
            row("created", "title", "Read"),
            row("created", "column", "backlog"),
            row("created", "priority", "normal"),
            row("created", "labels", "core, docs"),
            row("created", "links", "#1"),
            row("created", "estimate", "1h30m"),
            row("created", "steps", "[x] a; [ ] b"),
        ]
    );
    assert_eq!(
        acts(&mut f, "1").last(),
        Some(&row("changed", "links", "#2"))
    );
}

#[test]
fn time_hidden_says_none_and_time_off_counts_none() {
    let mut f = Fixture::new();
    f.made(&["Write"]);
    f.ok(add_time("1", "1h"));
    set(&mut f, "pages.time", "hidden");
    assert_eq!(show(&mut f, "1")["time_spent"], "");
    set(&mut f, "pages.time", "off");
    f.ok(focus("1"));
    f.now += HOUR;
    set(&mut f, "pages.time", "on");
    assert_eq!(show(&mut f, "1")["time_spent"], "1h");
}

#[test]
fn an_objective_report_says_the_time_month_by_month_and_what_was_done() {
    let mut f = Fixture::new();
    f.ok(Request::new("objective.new").text("title", "Ship"));
    f.ok(Request::new("objective.new")
        .text("title", "Docs")
        .text("parent", "1"));
    f.ok(new("Plan").list("objective", &["1"]));
    f.ok(new("Write").list("objective", &["2"]));
    f.ok(add_time("1", "1h").text("on", "2026-10-30"));
    f.ok(add_time("2", "30m"));
    f.ok(edit("2").text("column", "done"));
    f.now += 1000;
    f.ok(edit("1").text("column", "done"));
    let r = f.ok(Request::new("objective.report")
        .text("number", "1")
        .text("since", "2026-10-01"));
    assert_eq!(
        (r["since"].as_str(), r["until"].as_str()),
        (Some("2026-10-01"), Some("2026-11-18"))
    );
    assert_eq!(r["time_spent"], "1h30m");
    assert_eq!(
        r["months"],
        json!([
            {"month": "2026-10", "time_spent": "1h", "sub_objectives": [{"number": 2, "time_spent": ""}], "itself": "1h"},
            {"month": "2026-11", "time_spent": "30m", "sub_objectives": [{"number": 2, "time_spent": "30m"}]}])
    );
    assert_eq!(
        r["done"],
        json!([{"number": 1, "title": "Plan", "on": "2026-11-18"}, {"number": 2, "title": "Write", "on": "2026-11-18"}])
    );
    assert_eq!(r["objective"]["number"], 1);
}

fn listed(body: &J) -> Vec<u64> {
    body["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["number"].as_u64().unwrap())
        .collect()
}

fn kept(f: &mut Fixture, r: Request) -> Vec<u64> {
    let body = f.ok(r);
    listed(&body)
}

fn list() -> Request {
    Request::new("task.list")
}

/// 1 Write spec, todo, high, spec+team, objective 1, in focus; 2 Ship, current, blocked by 1;
/// 3 Review spec, done, spec, objective 2 (under 1); 4 Old, archived; 5 Plan, deadline, reason.
fn board() -> Fixture {
    let mut f = Fixture::new();
    f.ok(obj("Ship it"));
    f.ok(obj("Docs").text("parent", "1"));
    f.ok(new("Write spec")
        .text("column", "todo")
        .text("priority", "high")
        .list("label", &["spec", "team"])
        .list("objective", &["1"]));
    f.ok(new("Ship")
        .text("column", "current")
        .list("blocker", &["1"]));
    f.ok(new("Review spec")
        .list("label", &["spec"])
        .list("objective", &["2"])
        .text("column", "done"));
    f.ok(new("Old"));
    f.ok(Request::new("task.archive").text("number", "4"));
    f.ok(new("Plan")
        .text("deadline", "2026-11-20")
        .text("reason", "the client"));
    f.ok(focus("1"));
    f
}

#[test]
fn a_listing_keeps_what_every_filter_names() {
    let mut f = board();
    let cases: [(Request, &[u64]); 17] = [
        (list(), &[5, 1, 2, 3]),
        (list().text("column", "todo"), &[]),
        (list().text("column", "current"), &[1, 2]),
        (list().text("priority", "high"), &[1]),
        (list().list("label", &["spec"]), &[1, 3]),
        (list().list("label", &["spec", "team"]), &[1]),
        (list().list("objective", &["1"]), &[1, 3]),
        (list().list("objective", &["1"]).yes("itself"), &[1]),
        (list().text("deadline-before", "2026-11-21"), &[5]),
        (list().yes("unblocked"), &[1, 3]),
        (list().yes("focus"), &[1]),
        (list().yes("no-focus"), &[5, 2, 3]),
        (list().yes("archived"), &[4]),
        (list().yes("with-archived"), &[4, 5, 1, 2, 3]),
        (list().text("blocker", "1"), &[2]),
        (list().list("number", &["3", "4", "9"]), &[4, 3]),
        (
            Request::new("task.search").list("named", &["SPEC"]),
            &[1, 3],
        ),
    ];
    for (r, want) in cases {
        let name = format!("{r:?}");
        assert_eq!(kept(&mut f, r), want, "{name}");
    }
    let body = f.ok(list().list("number", &["3", "9"]));
    assert_eq!(body["unknown"], json!([9]));
}

#[test]
fn a_listing_is_refused_as_v1_refuses_it() {
    let mut f = board();
    let cases = [
        (list().text("column", "soon"), Reason::NotAState),
        (list().text("priority", "top"), Reason::NotAPriority),
        (list().yes("focus").yes("no-focus"), Reason::FocusAndNot),
        (list().list("objective", &["x"]), Reason::ObjectiveRequired),
        (list().list("objective", &["9"]), Reason::NoSuchObjective),
        (list().text("deadline-before", "soon"), Reason::NotADay),
        (list().list("fields", &["colour"]), Reason::NotAField),
        (list().text("count", "priority"), Reason::NotOneOf),
        (
            list().text("count", "column").text("limit", "2"),
            Reason::NotUnderstood,
        ),
        (list().text("limit", "0"), Reason::NotUnderstood),
        (list().list("number", &["x"]), Reason::NotUnderstood),
        (list().text("blocker", "x"), Reason::BlockerRequired),
        (list().text("view", "Nope"), Reason::NoSuchView),
        (
            Request::new("task.search").list("named", &[" "]),
            Reason::NothingToLookFor,
        ),
    ];
    for (r, want) in cases {
        let name = format!("{r:?}");
        assert_eq!(f.ask(r), Err(want), "{name}");
    }
}

#[test]
fn a_listing_pages_counts_and_picks_its_fields() {
    let mut f = board();
    let body = f.ok(list().text("limit", "2").text("offset", "1"));
    assert_eq!(
        (listed(&body), body["total"].clone()),
        (vec![1, 2], json!(4))
    );
    let body = f.ok(list().text("count", "column"));
    assert_eq!(
        body["counts"],
        json!({"backlog": 1, "current": 2, "done": 1})
    );
    assert_eq!(
        (body["tasks"].clone(), body["total"].clone()),
        (json!([]), json!(4))
    );
    let body = f.ok(list().text("count", "label"));
    assert_eq!(body["counts"], json!({"spec": 2, "team": 1}));
    let body = f.ok(list()
        .list("fields", &["number", "column"])
        .text("limit", "1"));
    assert_eq!(body["tasks"], json!([{"number": 5, "column": "backlog"}]));
    assert_eq!(body["in_focus"], json!([]));
}

#[test]
fn a_search_for_any_says_what_each_word_matched() {
    let mut f = board();
    let body = f.ok(Request::new("task.search")
        .list("named", &["spec", "client", "nothing"])
        .yes("any"));
    assert_eq!(listed(&body), [5, 1, 3]);
    assert_eq!(
        body["matched"],
        json!({"client": [5], "nothing": [], "spec": [1, 3]})
    );
    let body = f.ok(Request::new("task.search")
        .list("named", &["spec"])
        .yes("any")
        .text("limit", "1"));
    assert_eq!(
        (body["matched"].clone(), body["total"].clone()),
        (json!({"spec": [1]}), json!(2))
    );
    let both = kept(
        &mut f,
        Request::new("task.search").list("named", &["spec", "review"]),
    );
    assert_eq!(both, [3]);
}

#[test]
fn archive_takes_tasks_off_the_board_and_unarchive_brings_them_back() {
    let mut f = board();
    let body = f.ok(Request::new("task.archive")
        .text("number", "5")
        .list("also", &["2"]));
    assert_eq!(
        (body["archived"].clone(), body["task"]["number"].clone()),
        (json!(2), json!(5))
    );
    assert_eq!(numbers(&mut f), [1, 3]);
    let body = f.ok(Request::new("task.archive").text("column", "done"));
    assert_eq!(body, json!({"archived": 1}));
    let body = f.ok(Request::new("task.unarchive").text("number", "3"));
    assert_eq!(
        (body["archived"].clone(), body["column"].clone()),
        (json!(false), json!("done"))
    );
    let unfocused = f.ok(Request::new("task.archive").text("number", "1"));
    assert_eq!(unfocused["task"]["number"], 1);
    assert_eq!(f.ok(list().yes("focus"))["tasks"], json!([]));
    let cases = [
        (Request::new("task.archive"), Reason::NothingToArchive),
        (
            Request::new("task.archive").list("also", &["2"]),
            Reason::AlsoWithoutNumber,
        ),
        (
            Request::new("task.archive").text("number", "4"),
            Reason::AlreadyArchived,
        ),
        (
            Request::new("task.unarchive").text("number", "3"),
            Reason::NotArchived,
        ),
    ];
    for (r, want) in cases {
        let name = format!("{r:?}");
        assert_eq!(f.ask(r), Err(want), "{name}");
    }
}

#[test]
fn done_tasks_are_archived_on_their_own_once_a_period_begins() {
    let mut f = board();
    set(&mut f, "archive.start", "2026-11-01");
    set(&mut f, "archive.days", "7");
    f.ok(list());
    assert_eq!(numbers(&mut f), [5, 1, 2, 3]);
    f.now += 5 * DAY;
    f.ok(list());
    assert_eq!(numbers(&mut f), [5, 1, 2]);
}

#[test]
fn a_label_goes_on_every_task_a_filter_reaches() {
    let mut f = board();
    let body = f.ok(Request::new("task.label")
        .text("put", "sprint")
        .text("column", "current"));
    assert_eq!(body, json!({"labelled": 2}));
    assert_eq!(kept(&mut f, list().list("label", &["sprint"])), [1, 2]);
    assert_eq!(
        f.ask(Request::new("task.label").text("put", "sprint")),
        Err(Reason::NothingToLabel)
    );
}

fn view(action: &str, name: &str) -> Request {
    Request::new(&format!("view.{action}")).text("view", name)
}

#[test]
fn a_view_keeps_its_filters_under_a_name() {
    let mut f = board();
    let v = f.ok(Request::new("view.new")
        .text("name", "Spec work")
        .list("label", &["spec"])
        .text("search", " write   spec "));
    assert_eq!(
        v,
        json!({"name": "Spec work", "place": 1, "holds": {"label": ["spec"], "search": "write spec"},
            "keeps": 1, "of": 4, "done": 0, "gone": []})
    );
    f.ok(Request::new("view.new")
        .text("name", "Docs")
        .list("objective", &["2"]));
    let listed_views = f.ok(Request::new("view.list"));
    let names: Vec<&str> = listed_views["views"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Spec work", "Docs"]);
    let shown = f.ok(view("show", "docs"));
    assert_eq!(shown["outside"], json!([]));
    assert_eq!(shown["objectives"][0]["number"], 2);
    let body = f.ok(list().text("view", "spec work"));
    assert_eq!(
        (listed(&body), body["view"].clone()),
        (vec![1], json!("Spec work"))
    );
    assert_eq!(
        body["outside"],
        json!([{"number": 2, "title": "Ship", "column": "current", "why": [{"is": "waits on", "of": 1}]}])
    );
    let edited = f.ok(view("edit", "Docs")
        .text("name", "Writing")
        .text("place", "1")
        .text("search", ""));
    assert_eq!(
        (edited["place"].clone(), edited["was"].clone()),
        (json!(1), json!("Docs"))
    );
    let cases = [
        (
            Request::new("view.new")
                .text("name", "spec WORK")
                .text("column", "done"),
            Reason::ViewNameTaken,
        ),
        (
            Request::new("view.new").text("name", "Empty"),
            Reason::ViewHoldsNothing,
        ),
        (view("edit", "Writing"), Reason::NothingToChange),
        (
            view("edit", "Writing").text("place", "3"),
            Reason::NoSuchPlace,
        ),
        (view("show", "Nope"), Reason::NoSuchView),
    ];
    for (r, want) in cases {
        let name = format!("{r:?}");
        assert_eq!(f.ask(r), Err(want), "{name}");
    }
    assert_eq!(
        f.ok(view("delete", "writing")),
        json!({"deleted": "Writing"})
    );
}

#[test]
fn a_label_filter_keeps_one_or_another_and_leaves_one_out() {
    let mut f = Fixture::new();
    f.ok(new("A").list("label", &["core"]));
    f.ok(new("B").list("label", &["sync", "wip"]));
    f.ok(new("C").list("label", &["docs"]));
    let mut kept = |pills: &[&str]| -> Vec<String> {
        let listed = f.ok(Request::new("task.list").list("label", pills));
        listed["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["title"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(kept(&["core|sync"]), ["A", "B"]);
    assert_eq!(kept(&["-wip"]), ["A", "C"]);
    assert_eq!(kept(&["core|sync", "-wip"]), ["A"]);
    assert_eq!(
        f.ask(Request::new("task.list").list("label", &["core|"])),
        Err(Reason::LabelRequired)
    );
    f.ok(Request::new("view.new")
        .text("name", "Mine")
        .list("label", &["core|sync", "-wip"]));
    f.ok(Request::new("label.rename")
        .text("label", "sync")
        .text("to", "s2"));
    assert_eq!(
        f.ok(view("show", "Mine"))["holds"]["label"],
        json!(["core|s2", "-wip"])
    );
    f.ok(Request::new("label.delete")
        .text("label", "core")
        .confirmed());
    let mine = f.ok(view("show", "Mine"));
    assert_eq!(
        (&mine["holds"]["label"], &mine["gone"]),
        (&json!(["core|s2", "-wip"]), &json!(["label core"]))
    );
}

#[test]
fn views_follow_their_labels_and_objectives() {
    let mut f = board();
    f.ok(Request::new("view.new")
        .text("name", "Team")
        .list("label", &["team"]));
    f.ok(Request::new("view.new")
        .text("name", "Docs")
        .list("objective", &["2"])
        .text("priority", "high"));
    f.ok(Request::new("label.rename")
        .text("label", "team")
        .text("to", "crew"));
    assert_eq!(
        f.ok(view("show", "Team"))["holds"]["label"],
        json!(["crew"])
    );
    let gone = f.ok(Request::new("label.delete")
        .text("label", "crew")
        .confirmed());
    assert_eq!(
        gone["warnings"],
        json!(["1 view holds the label crew; it narrows nothing there now"])
    );
    let team = f.ok(view("show", "Team"));
    assert_eq!(
        (team["gone"].clone(), team["keeps"].clone()),
        (json!(["label crew"]), json!(0))
    );
    let del = Request::new("objective.delete")
        .text("number", "2")
        .text("tasks", "detach")
        .confirmed();
    assert_eq!(f.ask(del.clone()), Err(Reason::ObjectiveNamedByAView));
    f.ok(del.text("views", "off"));
    assert_eq!(
        f.ok(view("show", "Docs"))["holds"],
        json!({"priority": "high"})
    );
}

fn set(f: &mut Fixture, key: &str, value: &str) -> J {
    f.ok(Request::new("config.set")
        .text("key", key)
        .text("value", value))
}

fn setting(f: &mut Fixture, key: &str) -> J {
    let all = f.ok(Request::new("config.show"));
    all["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == key)
        .unwrap()
        .clone()
}

#[test]
fn the_most_precise_level_answers_and_says_where_it_comes_from() {
    let mut f = Fixture::new();
    let got = setting(&mut f, "pages.time");
    assert_eq!(
        (got["value"].clone(), got["from"].clone()),
        (json!("on"), json!("default"))
    );
    assert_eq!(got["levels"], json!(["device", "person", "board"]));
    set(&mut f, "pages.time", "hidden");
    assert_eq!(setting(&mut f, "pages.time")["from"], "board");
    let got = f.ok(Request::new("config.set")
        .text("key", "pages.time")
        .text("value", "off")
        .text("level", "person"));
    assert_eq!(got["level"], "person");
    assert_eq!(setting(&mut f, "pages.time")["value"], "off");
    f.person = "marc";
    assert_eq!(setting(&mut f, "pages.time")["value"], "hidden");
    f.local.insert("pages.time".into(), "on".into());
    let got = setting(&mut f, "pages.time");
    assert_eq!(
        (got["value"].clone(), got["from"].clone()),
        (json!("on"), json!("device"))
    );
}

#[test]
fn a_setting_says_its_kind_and_its_choices() {
    let mut f = Fixture::new();
    let colours = crate::model::colour::COLOURS;
    for (key, kind, choices) in [
        ("series.on", "bool", json!([])),
        ("pages.time", "words", json!(["on", "hidden", "off"])),
        ("window.ghost", "percent", json!([])),
        ("workspace.colour", "colour", json!(colours)),
        ("focus.session", "duration", json!([])),
        ("backup.every", "duration", json!([])),
        ("backup.kept", "number", json!([])),
        ("workspace.name", "text", json!([])),
    ] {
        let got = setting(&mut f, key);
        assert_eq!(
            (got["kind"].clone(), got["choices"].clone()),
            (json!(kind), choices),
            "{key}"
        );
    }
}

#[test]
fn a_device_setting_is_answered_for_the_device_to_keep() {
    let mut f = Fixture::new();
    let got = f.ok(Request::new("config.set")
        .text("key", "window.theme")
        .text("value", "dark")
        .text("level", "device"));
    assert_eq!(got["level"], "device");
    assert_eq!(got["value"], "dark");
    assert_eq!(setting(&mut f, "window.theme")["from"], "default");
}

#[test]
fn a_setting_is_refused_with_its_reason() {
    let mut f = Fixture::new();
    let cases = [
        ("galaxy", "on", "board", Reason::ConfigNotAKey),
        ("series.on", "maybe", "board", Reason::ConfigRecurrence),
        ("window.theme", "dark", "board", Reason::ConfigStoreKey),
        ("focus.session", "soon", "person", Reason::ConfigFocus),
        ("backup.every", "daily", "board", Reason::ConfigBackup),
        ("backup.kept", "0", "board", Reason::ConfigBackup),
        ("backup.age", "soon", "board", Reason::ConfigBackup),
        (
            "backup.to",
            "ftp://nas.local/x",
            "board",
            Reason::ConfigBackup,
        ),
    ];
    for (key, value, level, why) in cases {
        let r = Request::new("config.set")
            .text("key", key)
            .text("value", value)
            .text("level", level);
        assert_eq!(f.ask(r), Err(why), "{key}");
    }
}

#[test]
fn a_column_is_renamed_and_a_stopped_one_deleted_while_empty() {
    let mut f = Fixture::new();
    f.ok(new("One"));
    f.ok(edit("1").text("column", "watching"));
    let board = |k: &str, v: &str| {
        Request::new("config.set")
            .text("key", k)
            .text("value", v)
            .text("level", "board")
    };
    f.ok(board("columns.todo.name", "Next"));
    assert_eq!(setting(&mut f, "columns.todo.name")["value"], "Next");
    assert_eq!(
        f.ask(board("columns.watching.on", "false")),
        Err(Reason::ColumnNotEmpty)
    );
    assert_eq!(
        f.ask(board("columns.todo.on", "false")),
        Err(Reason::ConfigNotAKey)
    );
    f.ok(edit("1").text("column", "todo"));
    f.ok(board("columns.watching.on", "false"));
    assert_eq!(
        f.ask(edit("1").text("column", "watching")),
        Err(Reason::ColumnDeleted)
    );
    assert_eq!(
        f.ask(mv("1").text("column", "watching")),
        Err(Reason::ColumnDeleted)
    );
    assert_eq!(
        f.ask(new("Two").text("column", "watching")),
        Err(Reason::ColumnDeleted)
    );
    f.ok(board("columns.watching.on", "true"));
    f.ok(mv("1").text("column", "watching"));
}

#[test]
fn unset_lets_the_level_under_it_answer() {
    let mut f = Fixture::new();
    set(&mut f, "archive.days", "7");
    let got = f.ok(Request::new("config.unset").text("key", "archive.days"));
    assert_eq!(got["set"], false);
    assert_eq!(setting(&mut f, "archive.days")["value"], "14");
    assert_eq!(
        f.ask(Request::new("config.unset").text("key", "archive.days")),
        Err(Reason::ConfigNotSet)
    );
}

#[test]
fn an_unknown_key_is_reported_and_an_unreadable_value_refused() {
    let mut f = Fixture::new();
    f.e.board.settings().insert("galaxy", "far").unwrap();
    let all = f.ok(Request::new("config.show"));
    assert_eq!(all["unknown"], json!([{"key": "galaxy", "level": "board"}]));
    f.ok(new("One"));
    f.e.board.settings().insert("archive.days", "soon").unwrap();
    assert_eq!(f.ask(new("Two")), Err(Reason::ConfigArchive));
    f.ok(Request::new("config.show"));
    f.ok(Request::new("config.unset").text("key", "archive.days"));
    f.ok(new("Two"));
}

#[test]
fn an_export_files_the_whole_board() {
    let mut f = series_on();
    f.ok(Request::new("objective.new").text("title", "Ship"));
    f.ok(Request::new("objective.new")
        .text("title", "Spec")
        .text("parent", "1"));
    f.ok(new("Write")
        .list("objective", &["2"])
        .list("label", &["docs"]));
    f.ok(new("Read").list("blocker", &["1"]));
    f.ok(Request::new("label.colour")
        .text("label", "docs")
        .text("colour", "teal"));
    f.ok(add_time("1", "1h"));
    f.ok(focus("1"));
    f.ok(every("Stand-up", "every day"));
    f.ok(Request::new("view.new")
        .text("name", "Docs")
        .list("label", &["docs"]));
    let got = f.ok(Request::new("task.export").text("to", "/out/board.json"));
    assert_eq!(got["exported"], "/out/board.json");
    assert_eq!(got["holds"], json!({"tasks": 3, "objectives": 2}));
    let file = &got["file"];
    assert_eq!(
        (file["cairn"].clone(), file["version"].clone()),
        (json!("tasks"), json!(8))
    );
    let write = &file["tasks"][0];
    assert_eq!(write["title"], "Write");
    assert_eq!(write["objectives"], json!([2]));
    assert_eq!(write["spent"], json!({"2026-11-18": "1h"}));
    assert_eq!(write["focused"], true);
    assert_eq!(file["tasks"][1]["blocked_by"], json!([1]));
    assert_eq!(file["objectives"][1]["parent"], 1);
    assert_eq!(file["labels"], json!([{"label": "docs", "colour": "teal"}]));
    assert_eq!(file["series"][0]["state"], "active");
    assert_eq!(file["series"][0]["template"]["title"], "Stand-up");
    assert_eq!(file["series"][0]["acts"][0]["did"], "made");
    assert_eq!(file["views"], json!([{"name": "Docs", "label": ["docs"]}]));
}

fn import(f: &mut Fixture, text: &str) -> std::result::Result<J, Reason> {
    f.given = Some(text.into());
    f.ask(Request::new("task.import").text("from", "/in/board.json"))
}

#[test]
fn time_comes_in_day_by_day_in_order() {
    let mut f = Fixture::new();
    import(
        &mut f,
        r#"{"cairn": "tasks", "version": 7, "tasks": [{"number": 1, "title": "A", "spent": {"-1d": "1h", "-13d": "2h", "-3d": "3h"}}]}"#,
    )
    .unwrap();
    let acts = f.ok(Request::new("trace.show").text("number", "1"))["acts"].clone();
    let days: Vec<&str> = acts
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["did"] == "time added")
        .map(|a| a["was"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(days, ["2026-11-05", "2026-11-15", "2026-11-17"]);
}

#[test]
fn v1_fixtures_come_in_whole() {
    let mut f = series_on();
    let got = import(&mut f, include_str!("../../../../assets/fixtures.json")).unwrap();
    assert_eq!(got["imported"], "/in/board.json");
    assert_eq!(got["added"], json!({"tasks": 72, "objectives": 17}));
    let one = show(&mut f, "1");
    assert_eq!(one["title"], "Write the packaging spec");
    assert_eq!(one["column"], "current");
    assert_eq!(one["deadline"], "2026-11-17");
    assert_eq!(one["time_spent"], "5h");
    assert_eq!(
        one["steps"][1],
        json!({"title": "Settle the multi-chart question", "done": true})
    );
    assert!(
        f.ok(Request::new("task.focus"))["in_focus"]
            .as_array()
            .unwrap()
            .contains(&json!(1))
    );
    let two = f.ok(Request::new("objective.show").text("number", "2"));
    assert_eq!(two["parent"], 1);
    let labels = f.ok(Request::new("label.list"));
    assert!(
        labels["labels"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l["label"] == "chore" && l["colour"] == "green" && l["scope"] == "tasks")
    );
    assert_eq!(
        f.ok(Request::new("series.list"))["series"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(
        f.ok(Request::new("view.list"))["views"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn a_file_refused_adds_nothing() {
    let cases = [
        ("{}", Reason::NotAnExport),
        (
            r#"{"cairn": "tasks", "version": 9, "tasks": [{"number": 1, "title": "A"}]}"#,
            Reason::NotAnExport,
        ),
        (
            r#"{"cairn": "tasks", "version": 7, "tasks": []}"#,
            Reason::NotAnExport,
        ),
        (
            r#"{"cairn": "tasks", "version": 7, "tasks": [{"number": 1, "title": "A"}, {"number": 1, "title": "B"}]}"#,
            Reason::NotAnExport,
        ),
        (
            r#"{"cairn": "tasks", "version": 7, "tasks": [{"number": 1, "title": "A", "blocked_by": [9]}]}"#,
            Reason::ExportPointsOutside,
        ),
        (
            r#"{"cairn": "tasks", "version": 7, "tasks": [{"number": 1, "title": "A"}, {"number": 2, "title": "B", "deadline": "soon"}]}"#,
            Reason::NotADay,
        ),
    ];
    for (text, why) in cases {
        let mut f = Fixture::new();
        assert_eq!(import(&mut f, text), Err(why), "{text}");
        assert_eq!(f.ok(list())["tasks"], json!([]), "{text}");
    }
}

#[test]
fn an_export_comes_back_as_it_left() {
    let mut f = series_on();
    f.ok(Request::new("objective.new").text("title", "Ship"));
    f.ok(new("Write")
        .list("objective", &["1"])
        .list("label", &["docs"]));
    f.ok(new("Read").list("blocker", &["1"]));
    f.ok(add_time("1", "1h"));
    f.ok(every("Stand-up", "every day"));
    let file = f.ok(Request::new("task.export").text("to", "/out/board.json"))["file"].to_string();
    let mut g = series_on();
    import(&mut g, &file).unwrap();
    assert_eq!(show(&mut g, "2")["blocked_by"], json!([1]));
    assert_eq!(show(&mut g, "1")["time_spent"], "1h");
    assert_eq!(show(&mut g, "3")["series"]["series"], 1);
}

fn v1_store() -> J {
    json!({
        "tasks": [
            {"number": 4, "title": "Write", "state": "current", "priority": "high", "deadline": "2026-11-20",
             "estimate": 7200, "because": "", "archived": false, "position": 0, "labels": ["docs"],
             "blockers": [], "objectives": [2], "steps": [{"title": "Draft", "done": true}]},
            {"number": 9, "title": "Read", "state": "blocked", "priority": "normal", "deadline": "",
             "estimate": 0, "because": "waits on Ana", "archived": false, "position": 1, "labels": [],
             "blockers": [4], "objectives": [], "steps": []}
        ],
        "objectives": [
            {"number": 1, "title": "Ship", "state": "active", "priority": "high", "parent": 0, "position": 0, "labels": [], "waits_on": []},
            {"number": 2, "title": "Spec", "state": "active", "priority": "normal", "parent": 1, "position": 0, "labels": [], "waits_on": []}
        ],
        "labels": [{"label": "docs", "kept": true, "colour": "teal", "scope": null}],
        "links": [[4, 9]],
        "focused": [4],
        "views": [{"name": "Docs", "state": "", "priority": "", "due_before": "", "itself": false, "archived": false,
                   "with_archived": false, "search": "", "focus": "", "unblocked": false, "labels": ["docs"], "objectives": []}],
        "series": [],
        "trace": [
            {"did": "focus taken", "task": 2, "field": "", "was": "", "became": "", "through": "cli", "author": "", "at": "2026-11-16T09:00:00Z"},
            {"did": "focus released", "task": 2, "field": "", "was": "", "became": "", "through": "cli", "author": "", "at": "2026-11-16T09:10:00Z"},
            {"did": "deleted", "task": 2, "field": "", "was": "", "became": "", "through": "cli", "author": "", "at": "2026-11-16T10:00:00Z"},
            {"did": "focus taken", "task": 3, "field": "", "was": "", "became": "", "through": "cli", "author": "", "at": "2026-11-16T10:20:00Z"},
            {"did": "focus released", "task": 3, "field": "", "was": "", "became": "", "through": "cli", "author": "", "at": "2026-11-16T10:25:00Z"},
            {"did": "deleted", "task": 3, "field": "", "was": "", "became": "", "through": "cli", "author": "", "at": "2026-11-16T11:00:00Z"},
            {"did": "created", "task": 4, "field": "", "was": "", "became": "", "through": "cli", "author": "", "at": "2026-11-17T09:00:00Z"},
            {"did": "created", "task": 4, "field": "title", "was": "", "became": "Wrte", "through": "cli", "author": "", "at": "2026-11-17T09:00:00Z"},
            {"did": "created", "task": 4, "field": "blockers", "was": "", "became": "#9", "through": "cli", "author": "", "at": "2026-11-17T09:00:00Z"},
            {"did": "changed", "task": 4, "field": "title", "was": "Wrte", "became": "Write", "through": "gui", "author": "", "at": "2026-11-17T09:01:00Z"},
            {"did": "time added", "task": 4, "field": "", "was": "2026-11-17", "became": "1h", "through": "cli", "author": "", "at": "2026-11-17T10:00:00Z"},
            {"did": "focus taken", "task": 9, "field": "", "was": "", "became": "", "through": "mcp", "author": "claude-code", "at": "2026-11-17T12:00:00Z"},
            {"did": "focus released", "task": 9, "field": "", "was": "", "became": "", "through": "cli", "author": "claude session 1", "at": "2026-11-17T12:30:00Z"},
            {"did": "focus taken", "task": 4, "field": "", "was": "", "became": "", "through": "cli", "author": "", "at": "2026-11-18T11:00:00Z"}
        ],
        "settings": {"archive.days": "7", "window.theme": "dark", "galaxy": "far"}
    })
}

fn migrate(f: &mut Fixture, action: &str) -> std::result::Result<J, Reason> {
    f.given = Some(v1_store().to_string());
    f.ask(Request::new(action).text("from", "v1:work").confirmed())
}

#[test]
fn a_person_setting_follows_the_person_to_every_board() {
    let mut work = Fixture::new();
    let mut home = Fixture::new();
    home.e.person_doc = work.e.person_doc.clone();
    work.ok(Request::new("config.set")
        .text("key", "pages.time")
        .text("value", "off")
        .text("level", "person"));
    let got = setting(&mut home, "pages.time");
    assert_eq!(
        (got["value"].clone(), got["from"].clone()),
        (json!("off"), json!("person"))
    );
}

#[test]
fn a_person_setting_kept_in_a_board_moves_to_the_person_document() {
    let mut f = Fixture::new();
    let people = f.e.board.settings().ensure_mergeable_map("people").unwrap();
    let ana = people.ensure_mergeable_map("ana").unwrap();
    ana.insert("pages.time", "off").unwrap();
    let person = crate::doc::Person::new(1).unwrap();
    f.e.take_person(person.clone()).unwrap();
    assert_eq!(setting(&mut f, "pages.time")["from"], "person");
    assert!(f.e.board.settings().get("people").is_none());
    let mut other = Fixture::new();
    other.e.take_person(person).unwrap();
    assert_eq!(setting(&mut other, "pages.time")["value"], "off");
}

#[test]
fn a_migration_without_from_says_there_is_nothing_to_migrate() {
    let mut f = Fixture::new();
    for action in ["migration.show", "migration.apply"] {
        let asked = f.ask(Request::new(action).confirmed());
        assert_eq!(asked, Err(Reason::NothingToMigrate), "{action}");
    }
    let listed = f.ok(Request::new("migration.list"));
    assert_eq!(listed["writes"], crate::doc::format::FORMAT);
}

#[test]
fn a_v1_store_becomes_this_board_with_its_numbers_and_days() {
    let mut f = Fixture::new();
    let shown = migrate(&mut f, "migration.show").unwrap();
    assert_eq!(shown["holds"]["tasks"], 2);
    assert_eq!(shown["holds"]["steps"], 1);
    assert_eq!(f.ok(list())["tasks"], json!([]));
    let asked = Request::new("migration.apply").text("from", "v1:work");
    assert_eq!(f.ask(asked), Err(Reason::NotConfirmed));
    let got = migrate(&mut f, "migration.apply").unwrap();
    assert_eq!(got["left_out"], json!(["galaxy"]));
    assert_eq!(setting(&mut f, "window.theme")["from"], "person");
    let write = show(&mut f, "4");
    assert_eq!(write["column"], "current");
    assert_eq!(write["objectives"], json!([2]));
    assert_eq!(write["linked"], json!([9]));
    assert_eq!(write["estimate"], "2h");
    assert_eq!(write["time_spent"], "1h7m");
    assert_eq!(show(&mut f, "9")["blocked_by"], json!([4]));
    assert_eq!(show(&mut f, "9")["time_spent"], "30m");
    let gone = &f.ok(sheet("2026-11-16", "2026-11-16"))["days"][0]["tasks"];
    let said: Vec<(J, J)> = gone
        .as_array()
        .into_iter()
        .flatten()
        .map(|t| (t["number"].clone(), t["minutes"].clone()))
        .collect();
    assert_eq!(said, [(json!(2), json!(10)), (json!(3), json!(5))]);
    assert_eq!(
        f.ok(Request::new("objective.show").text("number", "2"))["parent"],
        1
    );
    assert_eq!(f.ok(Request::new("task.focus"))["in_focus"], json!([4]));
    assert_eq!(setting(&mut f, "archive.days")["value"], "7");
    let trace = f.ok(Request::new("trace.show").text("number", "4"));
    let first: Vec<(&str, &str)> = trace["acts"].as_array().unwrap()[..3]
        .iter()
        .map(|a| {
            (
                a["field"].as_str().unwrap_or_default(),
                a["became"].as_str().unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(first, [("", ""), ("title", "Wrte"), ("blockers", "#9")]);
    assert!(
        trace["acts"].as_array().unwrap()[..3]
            .iter()
            .all(|a| a["did"] == "created")
    );
    assert_eq!(f.ok(new("Next"))["number"], 10);
    assert_eq!(
        migrate(&mut f, "migration.apply"),
        Err(Reason::MigrationNotEmpty)
    );
}

#[test]
#[cfg_attr(debug_assertions, ignore = "the budget is the release build's")]
fn a_board_of_5000_tasks_opens_lists_and_changes_in_under_a_second() {
    let mut f = Fixture::new();
    let mut ids = Counter(0);
    let cx = Context {
        person: "ana".into(),
        surface: Surface::CommandLine,
        now_ms: NOW,
        zone: Zone::UTC,
        ids: &mut ids,
        device: BTreeMap::new(),
        given: None,
    };
    for n in 0..5000u64 {
        let t = Task {
            id: format!("01B{n:06}"),
            number: Some(n + 1),
            title: format!("Task {n}"),
            description: "What the task is, on a few words.".into(),
            column: Column::ALL[(n % 5) as usize],
            rank: format!("{n:06}"),
            labels: vec!["core".into()],
            ..Task::default()
        };
        t.write(&f.e.board, None).unwrap();
        f.e.record(&cx, "task.new", &t.id, String::new(), t.title.clone())
            .unwrap();
    }
    numbers::after(&f.e.board, "laptop", 5000).unwrap();
    let (board, trace) = (f.e.board.snapshot().unwrap(), f.e.trace.snapshot().unwrap());
    let started = std::time::Instant::now();
    f.e = Engine::new(
        Board::load(&board, 2).unwrap(),
        Trace::load(&trace, 2).unwrap(),
        2,
        "laptop",
        Some("/notes".into()),
    );
    let listed = f.ok(Request::new("task.list").text("column", "backlog"));
    let opened = started.elapsed();
    assert_eq!(listed["tasks"].as_array().map(Vec::len), Some(1000));
    let started = std::time::Instant::now();
    f.ok(Request::new("task.edit")
        .text("number", "4999")
        .text("priority", "high"));
    let changed = started.elapsed();
    assert!(opened.as_millis() < 1000, "opened in {opened:?}");
    assert!(changed.as_millis() < 1000, "changed in {changed:?}");
}

#[test]
fn a_request_reads_the_board_again_only_once_it_changed() {
    let mut f = series_on();
    set(&mut f, "pages.time", "on");
    f.made(&["One", "Two"]);
    f.ok(focus("1"));
    f.ok(Request::new("task.list"));
    let cases = [
        (Request::new("task.list"), 0),
        (Request::new("task.show").text("number", "1"), 0),
        (Request::new("timesheet.show"), 0),
        (edit("2").text("title", "Deux"), 2),
        (Request::new("task.list"), 0),
    ];
    for (r, most) in cases {
        let name = r.action.clone();
        f.e.kept.reads.store(0, Ordering::Relaxed);
        f.ok(r);
        let reads = f.e.kept.reads.load(Ordering::Relaxed);
        assert!(reads <= most, "{name}: {reads} reads, {most} at most");
    }
}

#[test]
fn an_act_is_undone_and_redone_unless_it_changed_since() {
    let mut f = Fixture::new();
    let undo = || Request::new("trace.undo");
    let redo = || Request::new("trace.redo");
    let column = |f: &mut Fixture| show(f, "1")["column"].clone();
    assert_eq!(f.ask(undo()), Err(Reason::NothingToUndo));
    f.ok(new("A"));
    f.ok(edit("1").text("column", "todo"));
    assert_eq!(f.ok(undo())["undone"], "task.edit");
    assert_eq!(column(&mut f), "backlog");
    assert_eq!(f.ok(redo())["redone"], "task.edit");
    assert_eq!(column(&mut f), "todo");
    assert_eq!(f.ask(redo()), Err(Reason::NothingToRedo));
    f.ok(undo());
    f.ok(undo());
    assert_eq!(
        f.ask(Request::new("task.show").text("number", "1")),
        Err(Reason::NoSuchTask)
    );
    f.ok(redo());
    assert_eq!(column(&mut f), "backlog");
    f.now += 1000;
    f.ok(edit("1").text("priority", "high"));
    assert_eq!(
        f.ask(undo().text("since", &(f.now + 1).to_string())),
        Err(Reason::NothingToUndo)
    );
    f.person = "bo";
    f.ok(edit("1").text("title", "B"));
    f.person = "ana";
    assert_eq!(f.ask(undo()), Err(Reason::ChangedSince));
    assert_eq!(show(&mut f, "1")["priority"], "high");
}

#[test]
fn a_dropped_task_leaves_every_count_and_comes_back() {
    let mut f = Fixture::new();
    f.ok(obj("Ship"));
    f.ok(obj("Docs").text("parent", "1"));
    f.ok(new("A").list("objective", &["2"]));
    f.ok(new("B").list("objective", &["1"]));
    f.ok(new("C").list("blocker", &["1"]));
    f.ok(Request::new("step.new")
        .text("number", "1")
        .text("title", "Draft"));
    let drop = |n: &str| Request::new("task.drop").text("number", n);
    let undrop = |n: &str| Request::new("task.undrop").text("number", n);
    let got = f.ok(drop("1").text("reason", "not needed"));
    assert_eq!(got["column"], "done");
    assert_eq!(
        got["dropped"],
        json!({"from": "backlog", "reason": "not needed"})
    );
    assert_eq!(got["steps"][0]["done"], false);
    assert_eq!(obj_show(&mut f, "1")["progress"]["tasks"]["total"], 1);
    assert_eq!(obj_show(&mut f, "2")["progress"], J::Null);
    assert_eq!(kept(&mut f, list().yes("unblocked")), [2, 3]);
    let cases = [
        (drop("1"), Reason::AlreadyDropped),
        (undrop("2"), Reason::NotDropped),
        (drop("9"), Reason::NoSuchTask),
    ];
    for (r, want) in cases {
        assert_eq!(f.ask(r), Err(want));
    }
    let back = f.ok(undrop("1"));
    assert_eq!(
        (back["column"].as_str(), &back["dropped"]),
        (Some("backlog"), &J::Null)
    );
    assert_eq!(obj_show(&mut f, "2")["progress"]["tasks"]["total"], 1);
    f.ok(drop("2"));
    f.ok(mv("2").text("column", "todo"));
    assert_eq!(show(&mut f, "2")["dropped"], J::Null);
}

#[test]
fn a_dropped_occurrence_counts_as_skipped() {
    let mut f = series_on();
    f.ok(every("Stand-up", "every day"));
    let got = f.ok(Request::new("task.drop").text("number", "1"));
    assert_eq!(got["made"][0]["day"], "2026-11-19");
    let s = f.ok(series("show", "1"));
    assert_eq!(
        (s["done"].as_u64(), s["skipped"].as_u64()),
        (Some(0), Some(1))
    );
}

#[test]
fn a_board_made_under_the_old_device_name_numbers_what_waited() {
    let mut f = Fixture::new();
    f.made(&["Before"]);
    let snapshot = f.e.board.snapshot().unwrap();
    let renamed = Board::load(&snapshot, 1).unwrap();
    for range in ["", "/objective", "/series"] {
        let mine = Board::str(&renamed.numbers(), &format!("laptop{range}")).unwrap();
        renamed
            .numbers()
            .insert(&format!("device{range}"), mine)
            .unwrap();
        renamed.numbers().delete(&format!("laptop{range}")).unwrap();
    }
    f.e = Engine::new(renamed, Trace::new(1).unwrap(), 1, "Mac", None);
    assert_eq!(f.ok(new("Waited"))["number"], J::Null);
    f.e.number_what_waits().unwrap();
    let listed = f.ok(Request::new("task.list"));
    let numbers: Vec<&J> = listed["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| &t["number"])
        .collect();
    assert_eq!(numbers, [&json!(1), &json!(2)]);
    assert_eq!(f.ok(new("After"))["number"], 3);
}

#[test]
fn a_deleted_task_waits_in_the_trash_and_comes_back_whole() {
    let mut f = Fixture::new();
    f.made(&["One", "Two"]);
    f.ok(edit("1")
        .list("label", &["ux"])
        .list("link", &["2"])
        .text("column", "current")
        .text("steps", "[x] a\nb"));
    f.ok(Request::new("task.delete").text("number", "1"));
    let show = |f: &mut Fixture| f.ask(Request::new("task.show").text("number", "1"));
    assert_eq!(show(&mut f), Err(Reason::NoSuchTask));
    let trash = f.ok(Request::new("trash.list"));
    assert_eq!(
        (
            &trash["trash"][0]["number"],
            &trash["trash"][0]["title"],
            &trash["trash"][0]["steps"]
        ),
        (&json!(1), &json!("One"), &json!(2)),
        "{trash}"
    );
    assert_eq!(trash["trash"][0]["until"], "2026-12-18", "{trash}");
    f.ok(Request::new("trash.restore").text("number", "1"));
    let one = show(&mut f).unwrap();
    assert_eq!(
        (
            &one["labels"],
            &one["linked"],
            &one["column"],
            one["steps"].as_array().map(Vec::len)
        ),
        (&json!(["ux"]), &json!([2]), &json!("current"), Some(2))
    );
    assert_eq!(f.ok(Request::new("trash.list"))["trash"], json!([]));
    assert_eq!(
        f.ask(Request::new("trash.restore").text("number", "1")),
        Err(Reason::NotInTheTrash)
    );
}

#[test]
fn the_trash_is_emptied_when_asked_and_by_itself_after_30_days() {
    let mut f = Fixture::new();
    f.made(&["One", "Two", "Three", "Four"]);
    for n in ["1", "2"] {
        f.ok(Request::new("task.delete").text("number", n));
    }
    let purge = Request::new("trash.purge").text("number", "1");
    assert_eq!(f.ask(purge.clone()), Err(Reason::NotConfirmed));
    assert_eq!(f.ok(purge.confirmed()), json!({"purged": [1]}));
    let empty = Request::new("trash.empty");
    assert_eq!(f.ask(empty.clone()), Err(Reason::NotConfirmed));
    assert_eq!(f.ok(empty.confirmed()), json!({"purged": [2]}));
    f.ok(Request::new("task.delete").text("number", "3"));
    f.now += 31 * 86_400_000;
    assert_eq!(f.ok(Request::new("trash.list"))["trash"], json!([]));
    let got = f.ok(Request::new("task.delete").text("number", "4"));
    assert_eq!(got["purged"], json!([3]), "{got}");
    f.made(&["Five"]);
    assert_eq!(
        f.ok(Request::new("task.show").text("number", "5"))["title"],
        "Five"
    );
}

struct Ids(u64, u32);

impl IdSource for Ids {
    fn next_id(&mut self) -> String {
        self.1 += 1;
        format!("01R{}{:06}", self.0, self.1)
    }
}

fn replicas() -> Vec<(Engine, Ids)> {
    let first = Board::new(1).unwrap();
    numbers::start(&first, "d0").unwrap();
    numbers::start(&first, "d0/series").unwrap();
    numbers::start(&first, "d0/objective").unwrap();
    numbers::grant(&first, "d1", 100_000, 10_000).unwrap();
    numbers::grant(&first, "d2", 200_000, 10_000).unwrap();
    (0..3u64)
        .map(|i| {
            let b = Board::new(i + 1).unwrap();
            b.merge(&first).unwrap();
            let e = Engine::new(b, Trace::new(i + 1).unwrap(), i + 1, &format!("d{i}"), None);
            (e, Ids(i, 0))
        })
        .collect()
}

fn on(r: &mut (Engine, Ids), req: Request) -> std::result::Result<J, Reason> {
    on_at(r, req, NOW)
}

fn on_at(r: &mut (Engine, Ids), req: Request, now_ms: u64) -> std::result::Result<J, Reason> {
    let mut cx = Context {
        person: "ana".into(),
        surface: Surface::CommandLine,
        now_ms,
        zone: Zone::UTC,
        ids: &mut r.1,
        device: BTreeMap::new(),
        given: None,
    };
    r.0.ask(&req, &mut cx).map(|a| a.body).map_err(|r| r.reason)
}

fn merged(all: &mut [(Engine, Ids)], to: usize, from: usize) {
    let other = all[from].0.board.fork();
    all[to].0.board.merge(&other).unwrap();
}

fn state(e: &Engine) -> String {
    let mut live = Task::all(&e.board);
    live.sort_by(|a, b| a.id.cmp(&b.id));
    let mut gone = e.board.trashed_ids();
    gone.sort();
    format!("{live:?}{gone:?}")
}

proptest::proptest! {
    #[test]
    fn any_order_of_changes_gives_the_same_board_and_loses_nothing(
        acts in proptest::collection::vec((0usize..3, 0u8..7, 0usize..64), 1..60),
    ) {
        let mut all = replicas();
        let (mut made, mut deleted) = (BTreeSet::new(), BTreeSet::new());
        let mut labelled: Vec<(String, String)> = vec![];
        for (k, (r, act, pick)) in acts.into_iter().enumerate() {
            if act == 6 {
                merged(&mut all, r, pick % 3);
                continue;
            }
            let live = Task::all(&all[r].0.board);
            let numbered: Vec<&Task> = live.iter().filter(|t| t.number.is_some()).collect();
            if act == 0 || numbered.is_empty() {
                let got = on(&mut all[r], Request::new("task.new").text("title", &format!("t{k}")));
                let id = Task::all(&all[r].0.board).into_iter().find(|t| t.title == format!("t{k}"));
                proptest::prop_assert!(got.is_ok(), "{got:?}");
                made.insert(id.map(|t| t.id).unwrap_or_default());
                continue;
            }
            let t = numbered[pick % numbered.len()];
            let n = t.number.unwrap_or(0).to_string();
            let req = match act {
                1 => Request::new("task.edit").text("number", &n).text("title", &format!("e{k}")),
                2 => Request::new("task.edit").text("number", &n).text("column", ["todo", "current", "done"][pick % 3]).confirmed(),
                3 => {
                    labelled.push((t.id.clone(), format!("l{}", pick % 3)));
                    Request::new("task.edit").text("number", &n).list("label", &[&format!("l{}", pick % 3)])
                }
                4 => Request::new("step.new").text("number", &n).text("title", &format!("s{k}")),
                _ => {
                    deleted.insert(t.id.clone());
                    Request::new("task.delete").text("number", &n)
                }
            };
            let got = on(&mut all[r], req);
            proptest::prop_assert!(got.is_ok(), "{act}: {got:?}");
        }
        for _ in 0..2 {
            for to in 0..3 {
                for from in 0..3 {
                    merged(&mut all, to, from);
                }
            }
        }
        let first = state(&all[0].0);
        for r in &all[1..] {
            proptest::prop_assert_eq!(&state(&r.0), &first);
        }
        let b = &all[0].0.board;
        let live: BTreeSet<String> = b.task_ids().into_iter().collect();
        let gone: BTreeSet<String> = b.trashed_ids().into_iter().collect();
        proptest::prop_assert_eq!(&gone, &deleted);
        proptest::prop_assert_eq!(&live, &made.difference(&deleted).cloned().collect());
        for (id, label) in labelled {
            let t = Task::read(b, &id);
            proptest::prop_assert!(t.is_some_and(|t| t.labels.contains(&label)), "{id} lost {label}");
        }
    }
}

#[test]
fn two_devices_apart_make_one_occurrence_of_a_day() {
    let mut all = replicas();
    let set = |v: &str| {
        Request::new("config.set")
            .text("key", "series.on")
            .text("value", v)
            .text("level", "board")
    };
    let r = &mut all[0];
    on(r, set("true")).unwrap();
    on(r, every("Stand-up", "every day")).unwrap();
    on(r, set("false")).unwrap();
    on(r, done("1")).unwrap();
    on(r, set("true")).unwrap();
    merged(&mut all, 1, 0);
    for r in &mut all[..2] {
        on_at(r, Request::new("task.list"), NOW + DAY).unwrap();
    }
    merged(&mut all, 0, 1);
    merged(&mut all, 1, 0);
    assert_eq!(state(&all[0].0), state(&all[1].0));
    let days: Vec<String> = Task::all(&all[0].0.board)
        .iter()
        .filter_map(|t| t.day.map(|d| d.to_string()))
        .collect();
    assert_eq!(days, ["2026-11-18", "2026-11-19"]);
    let shown = on(&mut all[0], Request::new("series.show").text("number", "1")).unwrap();
    let made: Vec<&J> = shown["acts"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["did"] == "made")
        .collect();
    assert_eq!(made.len(), 2, "{shown}");
}

fn way(j: &J) -> Request {
    let mut r = Request::new(j["action"].as_str().unwrap_or(""));
    for (k, v) in j["args"].as_object().into_iter().flatten() {
        r = match v.as_array() {
            Some(a) => r.list(k, &a.iter().filter_map(J::as_str).collect::<Vec<_>>()),
            None => r.text(k, v.as_str().unwrap_or("")),
        };
    }
    r
}

type Act = fn(&mut (Engine, Ids));

#[test]
fn a_merge_that_breaks_a_rule_is_a_conflict_with_its_ways_out() {
    let cases: [(Act, Act, &str, J); 4] = [
        (
            |r| drop(on(r, edit("1").list("blocker", &["2"]))),
            |r| drop(on(r, edit("2").list("blocker", &["1"]))),
            "blocking-cycle",
            json!([1, 2]),
        ),
        (
            |r| drop(on(r, edit("1").list("objective", &["1"]))),
            |r| drop(on(r, edit("1").list("objective", &["2"]))),
            "counted-twice",
            json!([1]),
        ),
        (
            |r| drop(on(r, Request::new("task.delete").text("number", "2"))),
            |r| drop(on(r, edit("1").list("blocker", &["2"]))),
            "waits-on-deleted",
            json!([1, 2]),
        ),
        (
            |r| {
                let gone = Request::new("objective.delete")
                    .text("number", "2")
                    .text("tasks", "detach")
                    .confirmed();
                drop(on(r, gone))
            },
            |r| drop(on(r, edit("1").list("objective", &["2"]))),
            "serves-deleted",
            json!([1]),
        ),
    ];
    for (here, there, rule, tasks) in cases {
        let mut all = replicas();
        for t in ["One", "Two"] {
            on(&mut all[0], new(t)).unwrap();
        }
        on(&mut all[0], obj("Ship")).unwrap();
        on(&mut all[0], obj("Docs").text("parent", "1")).unwrap();
        merged(&mut all, 1, 0);
        here(&mut all[0]);
        there(&mut all[1]);
        merged(&mut all, 0, 1);
        let got = on(&mut all[0], Request::new("conflict.list")).unwrap();
        let c = &got["conflicts"][0];
        assert_eq!((&c["rule"], &c["tasks"]), (&json!(rule), &tasks), "{got}");
        let shown = on(&mut all[0], Request::new("task.show").text("number", "1")).unwrap();
        assert_eq!(shown["conflicts"][0]["rule"], rule, "{shown}");
        let out = way(&c["ways"][0]);
        on(&mut all[0], out).unwrap();
        let after = on(&mut all[0], Request::new("conflict.list")).unwrap();
        assert_eq!(after["conflicts"], json!([]), "{rule}: {after}");
    }
    let mut one = replicas();
    on(&mut one[0], new("One")).unwrap();
    let shown = on(&mut one[0], Request::new("task.show").text("number", "1")).unwrap();
    assert!(shown.get("conflicts").is_none(), "{shown}");
}

#[test]
fn a_deadline_carries_an_hour_and_reminders_before_it() {
    let mut f = Fixture::new();
    let got = f.ok(new("Call")
        .text("deadline", "2026-11-20 14:00")
        .list("remind", &["1d", "1h"]));
    assert_eq!(
        (&got["deadline"], &got["hour"], &got["reminders"]),
        (&json!("2026-11-20"), &json!("14:00"), &json!(["1d", "1h"]))
    );
    let whole = f.ok(edit("1").list("remind", &["=2h", "0"]));
    assert_eq!(whole["reminders"], json!(["2h", "0"]));
    let none = f.ok(edit("1").list("remind", &["="]));
    assert_eq!(none["reminders"], J::Null);
    f.ok(edit("1").list("remind", &["1d", "1h"]));
    let less = f.ok(edit("1").list("remind", &["-1d"]));
    assert_eq!(less["reminders"], json!(["1h"]));
    f.ok(new("Pay")
        .text("deadline", "2026-11-19")
        .list("remind", &["0"]));
    let refusals = [
        (
            new("x").text("deadline", "2026-11-20 25:00"),
            Reason::NotAnHour,
        ),
        (
            new("x").list("remind", &["1h"]),
            Reason::ReminderWithoutDeadline,
        ),
        (
            new("x").text("deadline", "+1d").list("remind", &["soon"]),
            Reason::NotADuration,
        ),
    ];
    for (r, want) in refusals {
        assert_eq!(f.ask(r), Err(want));
    }
    let day = 86_400_000;
    let nine = crate::input::day::Day::parse("2026-11-19")
        .unwrap()
        .start_ms(&Zone::UTC)
        + 9 * 3_600_000;
    let due = |from: u64, to: u64| -> Vec<(u64, String)> {
        reminders::due(&f.e.board, &Zone::UTC, from, to)
            .into_iter()
            .map(|r| (r.number, r.before))
            .collect()
    };
    assert_eq!(due(nine - 1, nine), [(2, "0".to_string())]);
    let call = nine + day + 5 * 3_600_000;
    assert_eq!(due(call - day - 1, call - day), []);
    assert_eq!(
        due(call - 3_600_001, call - 3_600_000),
        [(1, "1h".to_string())]
    );
    let cleared = f.ok(edit("1").text("deadline", ""));
    assert_eq!(
        (&cleared["hour"], &cleared["reminders"]),
        (&J::Null, &J::Null)
    );
}

#[test]
fn a_task_carries_references_one_task_each() {
    let mut f = Fixture::new();
    let made = f.ok(new("Pods restart").list("ref", &["ado:74337", "calharvest:9f2c"]));
    assert_eq!(made["refs"], json!(["ado:74337", "calharvest:9f2c"]));
    let edited = f.ok(edit("1").list("ref", &["-calharvest:9f2c", "+jira:ABC-12"]));
    assert_eq!(edited["refs"], json!(["ado:74337", "jira:ABC-12"]));
    let cases = [
        (new("b").list("ref", &["ado:74337"]), Reason::RefTaken),
        (new("b").list("ref", &["74337"]), Reason::RefNotValid),
        (new("b").list("ref", &["ado:"]), Reason::RefNotValid),
        (new("b").list("ref", &["+ado:1"]), Reason::RefSignAtCreation),
    ];
    for (r, why) in cases {
        assert_eq!(f.ask(r), Err(why));
    }
    f.ok(new("Other").list("ref", &["ado:5"]));
    let found = |f: &mut Fixture, r: &str| -> Vec<u64> {
        f.ok(Request::new("task.list").text("ref", r))["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["number"].as_u64())
            .collect()
    };
    assert_eq!(found(&mut f, "ado:74337"), [1]);
    assert_eq!(found(&mut f, "ado:"), [1, 2]);
    assert_eq!(found(&mut f, "jira:ABC"), Vec::<u64>::new());
}

#[test]
fn an_occurrence_takes_the_hour_of_its_rule() {
    let mut f = series_on();
    f.ok(every("Stand-up", "every day 10:30"));
    assert_eq!(show(&mut f, "1")["hour"], "10:30");
    f.ok(done("1"));
    assert_eq!(show(&mut f, "2")["hour"], "10:30");
    f.ok(every("Review", "every day"));
    assert_eq!(show(&mut f, "3")["hour"], J::Null);
}
