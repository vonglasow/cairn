//! The whole board as one file another board reads: tasks, objectives, labels, series and views.

use super::objectives::Objectives;
use super::task::{Tasks, shape};
use super::{Answer, Context, Engine, In, Request, Result, focus, labels, series, time, views};
use crate::input::day;
use crate::model::label;
use crate::refusal::{Reason, Refusal};
use serde_json::{Value as J, json};
use std::collections::{BTreeMap, BTreeSet};

const KIND: &str = "tasks";
const VERSION: u64 = 8;

fn objectives(e: &Engine) -> Vec<J> {
    let all = Objectives::of(e);
    let number_of = |id| all.0.iter().find(|o| o.id == id).and_then(|o| o.number);
    let mut out: Vec<(Option<u64>, J)> = all
        .0
        .iter()
        .map(|o| {
            let mut body = json!({
                "number": o.number, "title": o.title, "description": o.description,
                "state": o.state.as_str(), "priority": o.priority.as_str(), "labels": o.labels,
                "deadline": o.deadline.map(|d| d.to_string()).unwrap_or_default(),
                "estimate": day::write_seconds(o.estimate),
            });
            if let Some(b) = body.as_object_mut() {
                if let Some(p) = o.parent.and_then(number_of) {
                    b.insert("parent".into(), json!(p));
                }
                if !o.waits_on.is_empty() {
                    b.insert("waits_on".into(), json!(o.waits_on));
                }
            }
            (o.number, body)
        })
        .collect();
    out.sort_by_key(|(n, _)| *n);
    out.into_iter().map(|(_, b)| b).collect()
}

fn tasks(e: &Engine, cx: &Context) -> Result<Vec<J>> {
    let all = Tasks::of(e);
    let spent = time::by_day(e);
    let held: Vec<String> = focus::held(e, &cx.person)?
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let mut rows: Vec<_> = all.0.iter().filter(|t| t.number.is_some()).collect();
    rows.sort_by_key(|t| t.number);
    Ok(rows
        .into_iter()
        .map(|t| {
            let mut body = shape(&all, t);
            if let Some(b) = body.as_object_mut() {
                b.remove("progress");
                if let Some(days) = spent.get(&t.id) {
                    b.insert("spent".into(), json!(days));
                }
                if held.contains(&t.id) {
                    b.insert("focused".into(), json!(true));
                }
            }
            body
        })
        .collect())
}

/// The whole board as a file, for the node to write where it is told; never over a file already there.
pub(super) fn export(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let to = input.text("to").unwrap_or_default();
    let tasks = tasks(e, cx)?;
    let objectives = objectives(e);
    let holds: BTreeMap<&str, usize> =
        BTreeMap::from([("tasks", tasks.len()), ("objectives", objectives.len())]);
    let file = json!({
        "cairn": KIND, "version": VERSION, "objectives": objectives, "labels": labels::filed(e),
        "tasks": tasks, "series": series::filed(e), "views": views::filed(e),
    });
    Ok(Answer {
        shape: "Exported",
        body: json!({"exported": to, "holds": holds, "file": file}),
    })
}

fn not_an_export(detail: impl Into<String>) -> Refusal {
    Refusal::new(Reason::NotAnExport, detail)
}

fn outside(who: &str, n: u64, what: &str, m: u64) -> Refusal {
    Refusal::new(
        Reason::ExportPointsOutside,
        format!("{who} {n} names {what} {m} — {what} {m} is not in the file"),
    )
}

fn items<'a>(v: &'a J, k: &str) -> &'a [J] {
    v[k].as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn text<'a>(v: &'a J, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn nums(v: &J, k: &str) -> Vec<u64> {
    items(v, k).iter().filter_map(J::as_u64).collect()
}

fn number(v: &J) -> u64 {
    v["number"].as_u64().unwrap_or(0)
}

/// The file read and checked against itself, its subtasks made steps of their parents.
fn read(said: &str) -> Result<J> {
    let mut f: J = serde_json::from_str(said).map_err(|e| not_an_export(e.to_string()))?;
    if f["cairn"] != KIND {
        return Err(not_an_export(""));
    }
    let v = f["version"].as_u64().unwrap_or(0);
    if !(1..=VERSION).contains(&v) {
        return Err(not_an_export(format!(
            "it is of version {v}, and this cairn reads versions 1 to {VERSION}"
        )));
    }
    let kinds = ["tasks", "objectives", "labels", "series", "views"];
    if kinds.iter().all(|k| items(&f, k).is_empty()) {
        return Err(not_an_export("it holds nothing to add"));
    }
    for (what, k) in [
        ("task", "tasks"),
        ("objective", "objectives"),
        ("series", "series"),
    ] {
        let mut seen = BTreeSet::new();
        for x in items(&f, k) {
            if !seen.insert(number(x)) {
                return Err(not_an_export(format!(
                    "{what} {} is in the file twice",
                    number(x)
                )));
            }
        }
    }
    let tasks: BTreeSet<u64> = items(&f, "tasks").iter().map(number).collect();
    let objectives: BTreeSet<u64> = items(&f, "objectives").iter().map(number).collect();
    let pointing = [
        (
            "task",
            "tasks",
            "task",
            &tasks,
            vec!["blocked_by", "linked", "parent"],
        ),
        (
            "task",
            "tasks",
            "objective",
            &objectives,
            vec!["objectives"],
        ),
        (
            "objective",
            "objectives",
            "objective",
            &objectives,
            vec!["parent", "waits_on"],
        ),
        ("view", "views", "objective", &objectives, vec!["objective"]),
    ];
    for (who, k, what, there, fields) in pointing {
        for x in items(&f, k) {
            for field in &fields {
                let named = nums(x, field).into_iter().chain(x[*field].as_u64());
                if let Some(m) = named.into_iter().find(|m| !there.contains(m)) {
                    return Err(outside(who, number(x), what, m));
                }
            }
        }
    }
    for s in items(&f, "series") {
        if let Some(m) = nums(&s["template"], "objectives")
            .into_iter()
            .find(|m| !objectives.contains(m))
        {
            return Err(outside("series", number(s), "objective", m));
        }
    }
    let all = items(&f, "tasks").to_vec();
    let done = |t: &J| text(t, "column") == "done" || text(t, "state") == "done";
    let mut kept = vec![];
    for t in all.iter().filter(|t| t["parent"].as_u64().is_none()) {
        let mut t = t.clone();
        let subs: Vec<&J> = all
            .iter()
            .filter(|s| s["parent"].as_u64() == Some(number(&t)))
            .collect();
        let mut steps = items(&t, "steps").to_vec();
        for s in subs
            .iter()
            .filter(|s| !done(s))
            .chain(subs.iter().filter(|s| done(s)))
        {
            steps.push(json!({"title": s["title"], "done": done(s)}));
        }
        t["steps"] = J::Array(steps);
        kept.push(t);
    }
    f["tasks"] = J::Array(kept);
    Ok(f)
}

fn run(e: &mut Engine, cx: &mut Context, what: &str, r: Request) -> Result<J> {
    e.ask(&r.confirmed(), cx)
        .map(|a| a.body)
        .map_err(|x| Refusal::new(x.reason, format!("{what}: {}", x.detail)))
}

fn said(r: Request, name: &str, v: &str) -> Request {
    match v.is_empty() {
        true => r,
        false => r.text(name, v),
    }
}

fn many(r: Request, name: &str, v: &[String]) -> Request {
    match v.is_empty() {
        true => r,
        false => r.list(name, &v.iter().map(String::as_str).collect::<Vec<_>>()),
    }
}

fn mapped(m: &BTreeMap<u64, u64>, ns: Vec<u64>) -> Vec<String> {
    ns.iter()
        .map(|n| m.get(n).copied().unwrap_or(0).to_string())
        .collect()
}

fn words(v: &J, k: &str) -> Vec<String> {
    items(v, k)
        .iter()
        .filter_map(|x| x.as_str().map(String::from))
        .collect()
}

fn either<'a>(v: &'a J, now: &str, then: &str) -> &'a str {
    match text(v, now) {
        "" => text(v, then),
        s => s,
    }
}

fn labels_in(e: &mut Engine, cx: &mut Context, f: &J) -> Result<()> {
    let known = labels::names(e);
    for l in items(f, "labels") {
        let name = text(l, "label");
        if known.iter().any(|k| k == name) {
            continue;
        }
        let what = format!("label {name:?}");
        let r = said(
            Request::new("label.new").text("label", name),
            "scope",
            text(l, "scope"),
        );
        run(e, cx, &what, r)?;
        if !text(l, "colour").is_empty() {
            let r = Request::new("label.colour")
                .text("label", name)
                .text("colour", text(l, "colour"));
            run(e, cx, &what, r)?;
        }
    }
    Ok(())
}

fn objectives_in(e: &mut Engine, cx: &mut Context, f: &J) -> Result<BTreeMap<u64, u64>> {
    let mut made = BTreeMap::new();
    for o in items(f, "objectives") {
        let what = format!("objective {}", number(o));
        let mut r = Request::new("objective.new").text("title", text(o, "title"));
        for (name, k) in [
            ("desc", "description"),
            ("state", "state"),
            ("priority", "priority"),
            ("deadline", "deadline"),
            ("estimate", "estimate"),
        ] {
            r = said(r, name, text(o, k));
        }
        r = many(r, "label", &words(o, "labels"));
        let got = run(e, cx, &what, r)?;
        made.insert(number(o), got["number"].as_u64().unwrap_or(0));
    }
    for o in items(f, "objectives") {
        let mut r = Request::new("objective.edit").text("number", &made[&number(o)].to_string());
        r = said(
            r,
            "parent",
            &mapped(&made, o["parent"].as_u64().into_iter().collect()).concat(),
        );
        r = many(r, "waits-on", &mapped(&made, nums(o, "waits_on")));
        if r.args.len() > 1 {
            run(e, cx, &format!("objective {}", number(o)), r)?;
        }
    }
    Ok(made)
}

fn steps(t: &J) -> String {
    items(t, "steps")
        .iter()
        .map(|s| {
            let mark = if s["done"] == true { "x" } else { " " };
            format!("[{mark}] {}", text(s, "title"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn tasks_in(
    e: &mut Engine,
    cx: &mut Context,
    f: &J,
    objectives: &BTreeMap<u64, u64>,
) -> Result<BTreeMap<u64, u64>> {
    let mut made = BTreeMap::new();
    let mut columns = BTreeMap::new();
    for t in items(f, "tasks") {
        let what = format!("task {}", number(t));
        let mut r = Request::new("task.new").text("title", text(t, "title"));
        for (name, v) in [
            ("desc", text(t, "description")),
            ("priority", text(t, "priority")),
            ("reason", either(t, "reason", "because")),
            ("deadline", text(t, "deadline")),
            ("estimate", text(t, "estimate")),
            ("steps", &steps(t)),
        ] {
            r = said(r, name, v);
        }
        if !t["spent"].is_object() {
            r = said(r, "spent", text(t, "time_spent"));
        }
        r = many(r, "label", &words(t, "labels"));
        r = many(r, "ref", &words(t, "refs"));
        r = many(r, "objective", &mapped(objectives, nums(t, "objectives")));
        let got = run(e, cx, &what, r)?;
        let n = got["number"].as_u64().unwrap_or(0);
        made.insert(number(t), n);
        columns.insert(n, got["column"].as_str().unwrap_or("").to_string());
        let today = day::Day::of_ms(cx.now_ms, &cx.zone);
        let mut spent: Vec<(&String, &J)> = t["spent"].as_object().into_iter().flatten().collect();
        spent.sort_by_key(|(on, _)| day::Day::read(on, today).ok());
        for (on, took) in spent {
            let r = Request::new("timesheet.add")
                .text("number", &n.to_string())
                .text("time", took.as_str().unwrap_or(""))
                .text("on", on);
            run(e, cx, &what, r)?;
        }
    }
    let mut links: BTreeSet<(u64, u64)> = BTreeSet::new();
    for t in items(f, "tasks").iter().rev() {
        let n = made[&number(t)];
        let mut r = Request::new("task.edit").text("number", &n.to_string());
        let column = either(t, "column", "state");
        if column != columns[&n] {
            r = said(r, "column", column);
        }
        r = many(r, "blocker", &mapped(&made, nums(t, "blocked_by")));
        let new: Vec<u64> = mapped(&made, nums(t, "linked"))
            .iter()
            .filter_map(|m| m.parse().ok())
            .filter(|m| links.insert((n.min(*m), n.max(*m))))
            .collect();
        let new: Vec<String> = new.iter().map(|m| format!("+{m}")).collect();
        r = many(r, "link", &new);
        if r.args.len() > 1 {
            run(e, cx, &format!("task {}", number(t)), r)?;
        }
    }
    for t in items(f, "tasks") {
        let n = made[&number(t)].to_string();
        if t["archived"] == true {
            run(
                e,
                cx,
                &format!("task {}", number(t)),
                Request::new("task.archive").text("number", &n),
            )?;
        }
        if t["focused"] == true {
            run(
                e,
                cx,
                &format!("task {}", number(t)),
                Request::new("task.focus").text("number", &n),
            )?;
        }
    }
    Ok(made)
}

fn views_in(
    e: &mut Engine,
    cx: &mut Context,
    f: &J,
    objectives: &BTreeMap<u64, u64>,
) -> Result<()> {
    let taken: Vec<String> = views::all(e)
        .iter()
        .map(|v| label::folded(&v.name))
        .collect();
    for v in items(f, "views") {
        let name = text(v, "name");
        if taken.contains(&label::folded(name)) {
            continue;
        }
        let mut r = Request::new("view.new").text("name", name);
        for (arg, k) in [
            ("priority", "priority"),
            ("deadline-before", "due_before"),
            ("search", "search"),
        ] {
            r = said(r, arg, text(v, k));
        }
        r = said(r, "column", either(v, "column", "state"));
        r = many(r, "label", &words(v, "label"));
        r = many(r, "objective", &mapped(objectives, nums(v, "objective")));
        match text(v, "focus") {
            "in" => r = r.yes("focus"),
            "out" => r = r.yes("no-focus"),
            _ => {}
        }
        for k in ["itself", "archived", "with_archived", "unblocked"] {
            if v[k] == true {
                r = r.yes(&k.replace('_', "-"));
            }
        }
        run(e, cx, &format!("view {name:?}"), r)?;
    }
    Ok(())
}

fn add(e: &mut Engine, cx: &mut Context, f: &J) -> Result<J> {
    labels_in(e, cx, f)?;
    let objectives = objectives_in(e, cx, f)?;
    let tasks = tasks_in(e, cx, f, &objectives)?;
    for s in items(f, "series") {
        series::file_in(e, cx, s, &tasks, &objectives)?;
    }
    views_in(e, cx, f, &objectives)?;
    Ok(json!({"tasks": tasks.len(), "objectives": objectives.len()}))
}

/// Adds what a file holds as new; it is tried on a copy first, so a file refused adds nothing.
pub(super) fn import(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let from = input.text("from").unwrap_or_default().to_string();
    let f = read(cx.given.as_deref().unwrap_or(""))?;
    add(&mut e.trial(), cx, &f)?;
    let added = add(e, cx, &f)?;
    Ok(Answer {
        shape: "ImportedFile",
        body: json!({"imported": from, "added": added}),
    })
}
