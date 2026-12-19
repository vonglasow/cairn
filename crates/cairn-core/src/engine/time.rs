//! Time: what focus and hand count, day by day and person by person, and the trace read back as acts.

use super::objectives::{self, Objectives};
use super::task::{Tasks, no};
use super::{Answer, Context, Engine, In, Result};
use crate::input::day::{self, Day, DayError, Zone};
use crate::model::task::Task;
use crate::model::words::Column;
use crate::refusal::Reason;
use serde_json::{Value as J, json};
use std::collections::{BTreeMap, BTreeSet};

/// What a focus taken while time is off says, so no time is counted for it.
pub(super) const WITHOUT_A_TIMER: &str = "without a timer";

const MINUTE: i64 = 60_000;
/// Each field the trace says, as cairn keys it and as the trace names it, in its order.
const FIELDS: [(&str, &str); 13] = [
    ("title", "title"),
    ("description", "description"),
    ("column", "column"),
    ("priority", "priority"),
    ("labels", "labels"),
    ("blocked_by", "blockers"),
    ("linked", "links"),
    ("reason", "because"),
    ("deadline", "deadline"),
    ("estimate", "estimate"),
    ("steps", "steps"),
    ("objectives", "objectives"),
    ("archived", "archived"),
];

/// How time shows: on, hidden or off.
pub(super) fn mode(e: &Engine) -> String {
    super::settings::value(e, "pages.time")
}

struct Span {
    person: String,
    task: String,
    from: u64,
    to: u64,
    left_open: bool,
}

#[derive(Default)]
struct Work {
    spans: Vec<Span>,
    by_hand: BTreeMap<(Day, String, String), i64>,
}

fn work(e: &Engine) -> Work {
    let mut w = Work::default();
    let mut open: BTreeMap<(String, String), u64> = BTreeMap::new();
    let (now, zone) = (e.now_ms, &e.zone);
    let cut = |w: &mut Work, (person, task): (String, String), from: u64, to: u64| {
        let midnight = Day::of_ms(from, zone).plus(1).start_ms(zone);
        w.spans.push(Span {
            person,
            task,
            from,
            to: to.min(midnight),
            left_open: to > midnight,
        });
    };
    for x in e.entries() {
        match x.action.as_str() {
            "task.focus" if x.after != "renewed" && x.before != WITHOUT_A_TIMER => {
                open.entry((x.person, x.target)).or_insert(x.at.ms);
            }
            "task.unfocus" => {
                if let Some(from) = open.remove(&(x.before.clone(), x.target.clone())) {
                    cut(&mut w, (x.before, x.target), from, x.at.ms);
                }
            }
            "timesheet.add" => {
                if let (Some(on), Ok(secs)) = (Day::parse(&x.before), x.after.parse::<i64>()) {
                    *w.by_hand.entry((on, x.person, x.target)).or_default() += secs * 1000;
                }
            }
            _ => {}
        }
    }
    for (key, from) in open {
        cut(&mut w, key, from, now);
    }
    w
}

/// The time each task took between two moments, the minutes shared split between the tasks in focus at once.
fn shared<'s>(
    spans: impl Iterator<Item = &'s Span>,
    from: u64,
    to: u64,
) -> BTreeMap<String, (i64, bool)> {
    let mut took: BTreeMap<String, (i64, bool)> = BTreeMap::new();
    let mut edges = vec![];
    for s in spans.filter(|s| s.to > from && s.from < to) {
        edges.push((s.from.max(from), true, s.task.clone()));
        edges.push((s.to.min(to), false, s.task.clone()));
        took.entry(s.task.clone()).or_default().1 |= s.left_open;
    }
    edges.sort_by_key(|e| e.0);
    let mut inside: BTreeMap<String, u32> = BTreeMap::new();
    let mut last = 0;
    for (at, opens, task) in edges {
        if !inside.is_empty() {
            let share = (at - last) as i64 / inside.len() as i64;
            for t in inside.keys() {
                took.entry(t.clone()).or_default().0 += share;
            }
        }
        last = at;
        if opens {
            *inside.entry(task).or_default() += 1;
        } else if let Some(n) = inside.get_mut(&task) {
            *n -= 1;
            if *n == 0 {
                inside.remove(&task);
            }
        }
    }
    took
}

fn minute_begun(ms: i64) -> i64 {
    (ms + MINUTE - 1).div_euclid(MINUTE) * MINUTE
}

/// What one person did on one day: each task, its time to the minute begun, and whether it was in focus at midnight.
fn day_of(w: &Work, person: Option<&str>, on: Day, zone: &Zone) -> BTreeMap<String, (i64, bool)> {
    let mine = |p: &str| person.is_none_or(|x| x == p);
    let people: BTreeSet<&str> = w.spans.iter().map(|s| s.person.as_str()).collect();
    let mut took: BTreeMap<String, (i64, bool)> = BTreeMap::new();
    for p in people.into_iter().filter(|p| mine(p)) {
        let spans = w.spans.iter().filter(|s| s.person == p);
        for (task, (ms, open)) in shared(spans, on.start_ms(zone), on.plus(1).start_ms(zone)) {
            let t = took.entry(task).or_default();
            t.0 += ms;
            t.1 |= open;
        }
    }
    for ((d, p, task), ms) in &w.by_hand {
        if *d == on && mine(p) {
            took.entry(task.clone()).or_default().0 += ms;
        }
    }
    took.into_iter()
        .filter(|(_, (ms, _))| *ms > 0)
        .map(|(t, (ms, open))| (t, (minute_begun(ms), open)))
        .collect()
}

/// The time spent on each task, in seconds, by one person or by all.
fn spent_by(w: &Work, person: Option<&str>, zone: &Zone) -> BTreeMap<String, u64> {
    let mut days: BTreeSet<Day> = w.spans.iter().map(|s| Day::of_ms(s.from, zone)).collect();
    days.extend(w.by_hand.keys().map(|k| k.0));
    let people: BTreeSet<&str> = w
        .spans
        .iter()
        .map(|s| s.person.as_str())
        .chain(w.by_hand.keys().map(|k| k.1.as_str()))
        .filter(|p| person.is_none_or(|x| x == *p))
        .collect();
    let mut took: BTreeMap<String, i64> = BTreeMap::new();
    for p in people {
        for on in &days {
            let spans = w
                .spans
                .iter()
                .filter(|s| s.person == p && Day::of_ms(s.from, zone) == *on);
            let mut focused: BTreeMap<String, i64> =
                shared(spans, on.start_ms(zone), on.plus(1).start_ms(zone))
                    .into_iter()
                    .map(|(t, (ms, _))| (t, ms))
                    .collect();
            for ((d, q, task), ms) in &w.by_hand {
                if d == on && q == p {
                    *focused.entry(task.clone()).or_default() += ms;
                }
            }
            for (task, ms) in focused {
                *took.entry(task).or_default() += ms.min(0) + minute_begun(ms.max(0));
            }
        }
    }
    took.into_iter()
        .filter(|(_, ms)| *ms > 0)
        .map(|(t, ms)| (t, (minute_begun(ms) / 1000) as u64))
        .collect()
}

/// The time spent on each task by everyone, day by day, as it is written.
pub(super) fn by_day(e: &Engine) -> BTreeMap<String, BTreeMap<String, String>> {
    let w = work(e);
    let mut days: BTreeSet<Day> = w
        .spans
        .iter()
        .map(|s| Day::of_ms(s.from, &e.zone))
        .collect();
    days.extend(w.by_hand.keys().map(|k| k.0));
    let mut out: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for on in days {
        for (task, (ms, _)) in day_of(&w, None, on, &e.zone) {
            let took = day::write_seconds((ms / 1000) as u64);
            out.entry(task).or_default().insert(on.to_string(), took);
        }
    }
    out
}

/// The time spent on each task, in seconds, by everyone; nothing while time is not shown.
pub(super) fn spent(e: &Engine) -> BTreeMap<String, u64> {
    match mode(e).as_str() {
        "on" => spent_by(&work(e), None, &e.zone),
        _ => BTreeMap::new(),
    }
}

fn today(e: &Engine) -> Day {
    Day::of_ms(e.now_ms, &e.zone)
}

fn day_said(e: &Engine, input: &In, name: &str) -> Result<Day> {
    let Some(said) = input.text(name) else {
        return Ok(today(e));
    };
    Day::read(said, today(e)).map_err(|err| match err {
        DayError::NotADay => no(Reason::NotADay, said),
        DayError::NotFromToday => no(Reason::NotADayFromToday, said),
    })
}

fn day_named(e: &Engine, input: &In, name: &str) -> Result<Day> {
    let on = day_said(e, input, name)?;
    match on > today(e) {
        true => Err(no(Reason::DayToCome, input.text(name).unwrap_or_default())),
        false => Ok(on),
    }
}

/// The title and number a task had, read from the trace once it is deleted.
fn gone(e: &Engine, id: &str) -> Option<J> {
    let x = e
        .entries()
        .into_iter()
        .rfind(|x| x.target == id && !x.before.is_empty())?;
    serde_json::from_str(&x.before).ok()
}

fn sheet(e: &Engine, person: &str, first: Day, last: Day) -> Answer {
    let w = work(e);
    let tasks = Tasks::of(e);
    let mut days = vec![];
    let mut on = first;
    while on <= last {
        let mut rows = vec![];
        let mut total = 0;
        let mut worked: Vec<(Option<u64>, J)> = vec![];
        for (id, (ms, open)) in day_of(&w, Some(person), on, &e.zone) {
            let minutes = ms / MINUTE;
            total += minutes;
            let (number, title, deleted) = match tasks.0.iter().find(|t| t.id == id) {
                Some(t) => (t.number, t.title.clone(), false),
                None => {
                    let was = gone(e, &id).unwrap_or_default();
                    (
                        was["number"].as_u64(),
                        was["title"].as_str().unwrap_or_default().to_string(),
                        true,
                    )
                }
            };
            let mut row = json!({"number": number, "title": title, "minutes": minutes,
                "left_open_at_midnight": open});
            if let (true, Some(o)) = (deleted, row.as_object_mut()) {
                o.insert("deleted".into(), json!(true));
            }
            worked.push((number, row));
        }
        worked.sort_by_key(|w| w.0);
        rows.extend(worked.into_iter().map(|w| w.1));
        days.push(json!({"day": on.to_string(), "minutes": total, "tasks": rows}));
        on = on.plus(1);
    }
    Answer {
        shape: "Timesheet",
        body: json!({ "days": days }),
    }
}

pub(super) fn show(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let first = day_said(e, input, "since")?;
    let last = day_said(e, input, "until")?;
    let now = today(e);
    let mut answer = sheet(e, &cx.person, first, last.min(now));
    let ahead = coming(e, now, (first.max(now), last));
    if let (false, Some(o)) = (ahead.is_empty(), answer.body.as_object_mut()) {
        o.insert("coming".into(), J::Array(ahead));
    }
    Ok(answer)
}

/// What falls on each day to come: the deadlines of open tasks and the occurrences still to make.
fn coming(e: &Engine, today: Day, (from, until): (Day, Day)) -> Vec<J> {
    let tasks = Tasks::of(e);
    let mut made = super::series::coming(e, today, (from, until));
    let mut out = vec![];
    let mut on = from;
    while on <= until {
        let deadlines: Vec<J> = tasks
            .0
            .iter()
            .filter(|t| t.deadline == Some(on) && !t.archived && t.column != Column::Done)
            .map(|t| {
                json!({"number": t.number, "title": t.title,
                "hour": t.hour.map(day::write_hour).unwrap_or_default()})
            })
            .collect();
        let occurrences: Vec<J> = made.extract_if(.., |m| m.0 == on).map(|m| m.1).collect();
        if !deadlines.is_empty() || !occurrences.is_empty() {
            out.push(
                json!({"day": on.to_string(), "deadlines": deadlines, "occurrences": occurrences}),
            );
        }
        on = on.plus(1);
    }
    out
}

fn length(said: &str) -> Result<i64> {
    let (sign, rest) = match said.trim().strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, said.trim()),
    };
    match day::seconds(rest) {
        Ok(s) if s > 0 => Ok(sign * s as i64),
        _ => Err(no(Reason::NotATime, format!("{said:?}"))),
    }
}

/// Writes down time spent on a task by hand, on a day, for the person who says it.
pub(super) fn add_by_hand(
    e: &mut Engine,
    cx: &Context,
    id: &str,
    on: Day,
    secs: i64,
) -> Result<()> {
    e.record(cx, "timesheet.add", id, on.to_string(), secs.to_string())
}

pub(super) fn add(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let tasks = Tasks::of(e);
    let id = tasks.id_of(input.number("number")?.unwrap_or(0))?;
    let secs = length(input.text("time").unwrap_or_default())?;
    let on = day_named(e, input, "on")?;
    add_by_hand(e, cx, &id, on, secs)?;
    Ok(sheet(e, &cx.person, on, on))
}

/// A value as the trace writes it.
fn said(key: &str, v: &J) -> String {
    let numbered = matches!(key, "blocked_by" | "linked" | "objectives");
    match v {
        J::String(s) => s.clone(),
        J::Bool(true) => "yes".into(),
        J::Number(n) if numbered => format!("#{n}"),
        J::Number(n) => n.to_string(),
        J::Array(a) => {
            let each = a.iter().map(|x| match x {
                J::Object(o) if key == "steps" => {
                    let mark = if o.get("done") == Some(&J::Bool(true)) {
                        "x"
                    } else {
                        " "
                    };
                    format!(
                        "[{mark}] {}",
                        o.get("title").and_then(J::as_str).unwrap_or_default()
                    )
                }
                x => said(key, x),
            });
            each.collect::<Vec<_>>()
                .join(if key == "steps" { "; " } else { ", " })
        }
        _ => String::new(),
    }
}

/// The acts an entry of the trace stands for, in the trace's words.
fn acts(x: &crate::doc::Entry, number: Option<u64>) -> Vec<J> {
    let one = |did: &str, field: &str, was: &str, became: &str| {
        let mut a = json!({"task": number, "did": did, "through": x.surface.as_str(),
            "by": x.person, "at": day::moment(x.at.ms)});
        if let Some(o) = a.as_object_mut() {
            for (k, v) in [("field", field), ("was", was), ("became", became)] {
                if !v.is_empty() {
                    o.insert(k.into(), json!(v));
                }
            }
        }
        a
    };
    match x.action.as_str() {
        "task.new" => {
            let after: J = serde_json::from_str(&x.after).unwrap_or_default();
            let fields = FIELDS
                .iter()
                .map(|(k, v1)| (*v1, said(k, &after[*k])))
                .filter(|(_, v)| !v.is_empty())
                .map(|(f, v)| one("created", f, "", &v));
            std::iter::once(one("created", "", "", ""))
                .chain(fields)
                .collect()
        }
        "task.delete" => vec![one("deleted", "", "", "")],
        "task.series" => vec![one("made from series", "", "", &x.after)],
        "task.focus" if x.after == "renewed" => vec![one("focus renewed", "", "", "")],
        "task.focus" => vec![one("focus taken", "", "", &x.before)],
        "task.unfocus" => vec![one("focus released", "", "", "")],
        "timesheet.add" => {
            let secs: i64 = x.after.parse().unwrap_or(0);
            let sign = if secs < 0 { "-" } else { "" };
            let len = format!("{sign}{}", day::write_seconds(secs.unsigned_abs()));
            vec![one("time added", "", &x.before, &len)]
        }
        _ => {
            let before: J = serde_json::from_str(&x.before).unwrap_or_default();
            let after: J = serde_json::from_str(&x.after).unwrap_or_default();
            let mut out: Vec<J> = FIELDS
                .iter()
                .filter(|(k, _)| before[*k] != after[*k])
                .map(|(k, v1)| one("changed", v1, &said(k, &before[*k]), &said(k, &after[*k])))
                .collect();
            if out.is_empty() && x.action == "task.move" {
                out.push(one("moved", "", "", ""));
            }
            out
        }
    }
}

fn of_tasks(x: &crate::doc::Entry) -> bool {
    x.action.starts_with("task.") || x.action == "timesheet.add"
}

fn number(e: &Engine, tasks: &Tasks, id: &str) -> Option<u64> {
    tasks
        .number_of(id)
        .or_else(|| gone(e, id).and_then(|j| j["number"].as_u64()))
}

pub(super) fn trace_show(e: &mut Engine, input: &In) -> Result<Answer> {
    let tasks = Tasks::of(e);
    let n = input.number("number")?.unwrap_or(0);
    let id = tasks.id_of(n)?;
    let all: Vec<J> = e
        .entries()
        .iter()
        .filter(|x| x.target == id && of_tasks(x))
        .flat_map(|x| acts(x, Some(n)))
        .collect();
    Ok(Answer {
        shape: "Acts",
        body: json!({ "acts": all }),
    })
}

pub(super) fn trace_list(e: &mut Engine, input: &In) -> Result<Answer> {
    let first = match input.text("since") {
        Some(_) => day_named(e, input, "since")?,
        None => today(e),
    };
    let end = match input.text("until") {
        Some(_) => Some(day_named(e, input, "until")?.plus(1).start_ms(&e.zone)),
        None => None,
    };
    let from = first.start_ms(&e.zone);
    let by = input.text("by");
    let tasks = Tasks::of(e);
    let all: Vec<J> = e
        .entries()
        .iter()
        .filter(|x| of_tasks(x) && x.at.ms >= from && end.is_none_or(|t| x.at.ms < t))
        .filter(|x| by.is_none_or(|b| x.person == b))
        .flat_map(|x| acts(x, number(e, &tasks, &x.target)))
        .collect();
    Ok(Answer {
        shape: "Acts",
        body: json!({ "acts": all }),
    })
}

/// The time each person spent on these tasks, in a list by person.
pub(super) fn by_person(e: &Engine, ids: &[&str]) -> J {
    if mode(e) != "on" {
        return json!([]);
    }
    let w = work(e);
    let mut people: BTreeSet<String> = w.spans.iter().map(|s| s.person.clone()).collect();
    people.extend(w.by_hand.keys().map(|k| k.1.clone()));
    let rows: Vec<J> = people
        .iter()
        .map(|p| {
            let spent = spent_by(&w, Some(p), &e.zone);
            let secs: u64 = ids.iter().filter_map(|id| spent.get(*id)).sum();
            (p, secs)
        })
        .filter(|(_, secs)| *secs > 0)
        .map(|(p, secs)| json!({"person": p, "time_spent": day::write_seconds(secs)}))
        .collect();
    J::Array(rows)
}

fn monthly(e: &Engine, w: &Work, ids: &[String], first: Day, last: Day) -> Vec<(String, i64)> {
    let mut months: Vec<(String, i64)> = vec![];
    let mut on = first;
    while on <= last {
        let took: i64 = day_of(w, None, on, &e.zone)
            .iter()
            .filter(|(id, _)| ids.contains(id))
            .map(|(_, (ms, _))| ms)
            .sum();
        if took > 0 {
            let (y, m, _) = on.ymd();
            let month = format!("{y:04}-{m:02}");
            match months.last_mut() {
                Some(last) if last.0 == month => last.1 += took,
                _ => months.push((month, took)),
            }
        }
        on = on.plus(1);
    }
    months
}

fn written(ms: i64) -> String {
    day::write_seconds((ms.max(0) / 1000) as u64)
}

pub(super) fn report(e: &mut Engine, input: &In) -> Result<Answer> {
    let n = input.number("number")?.unwrap_or(0);
    let first = day_named(e, input, "since")?;
    let last = day_named(e, input, "until")?;
    let mut objective = objectives::shown(e, n, None)?.body;
    if let Some(o) = objective.as_object_mut() {
        o.remove("proposed_reached");
    }
    let all = Objectives::of(e);
    let tasks = Tasks::of(e);
    let o = all.numbered(n)?;
    let serving = |numbers: &[u64]| -> Vec<&Task> {
        tasks
            .0
            .iter()
            .filter(|t| t.objectives.iter().any(|s| numbers.contains(s)))
            .collect()
    };
    let children: Vec<&_> = all.children(o);
    let under = serving(&[&[n][..], &all.below(o)].concat());
    let ids = |ts: &[&Task]| ts.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
    let under_ids = ids(&under);
    let w = match mode(e).as_str() {
        "on" => work(e),
        _ => Work::default(),
    };
    let mut parts: Vec<(u64, Vec<(String, i64)>)> = vec![];
    if !children.is_empty() {
        for c in children.iter().map(Some).chain([None]) {
            let of = match c {
                Some(c) => [c.number.into_iter().collect(), all.below(c)].concat(),
                None => vec![n],
            };
            let ts = ids(&serving(&of));
            let place = c.and_then(|c| c.number).unwrap_or(0);
            parts.push((place, monthly(e, &w, &ts, first, last)));
        }
    }
    let months: Vec<J> = monthly(e, &w, &under_ids, first, last)
        .into_iter()
        .map(|(month, ms)| {
            let mut m = json!({"month": month, "time_spent": written(ms)});
            let took = |p: &[(String, i64)]| p.iter().find(|x| x.0 == month).map_or(0, |x| x.1);
            if let (false, Some(o)) = (parts.is_empty(), m.as_object_mut()) {
                let subs: Vec<J> = parts
                    .iter()
                    .filter(|p| p.0 != 0)
                    .map(|p| json!({"number": p.0, "time_spent": written(took(&p.1))}))
                    .collect();
                o.insert("sub_objectives".into(), json!(subs));
                if let Some(itself) = parts
                    .iter()
                    .find(|p| p.0 == 0)
                    .map(|p| took(&p.1))
                    .filter(|ms| *ms > 0)
                {
                    o.insert("itself".into(), json!(written(itself)));
                }
            }
            m
        })
        .collect();
    let total: i64 = monthly(e, &w, &under_ids, first, last)
        .iter()
        .map(|m| m.1)
        .sum();
    let (from, end) = (first.start_ms(&e.zone), last.plus(1).start_ms(&e.zone));
    let mut done: Vec<(Day, u64, String)> = vec![];
    for t in under.iter().filter(|t| t.column == Column::Done) {
        let on = e
            .entries()
            .into_iter()
            .filter(|x| x.target == t.id && x.at.ms >= from && x.at.ms < end)
            .filter(|x| {
                let b: J = serde_json::from_str(&x.before).unwrap_or_default();
                let a: J = serde_json::from_str(&x.after).unwrap_or_default();
                a["column"] == "done" && b["column"] != "done"
            })
            .map(|x| x.at.ms)
            .next_back();
        if let (Some(at), Some(number)) = (on, t.number) {
            done.push((Day::of_ms(at, &e.zone), number, t.title.clone()));
        }
    }
    done.sort();
    let done: Vec<J> = done
        .into_iter()
        .map(|(on, number, title)| json!({"number": number, "title": title, "on": on.to_string()}))
        .collect();
    Ok(Answer {
        shape: "Reported",
        body: json!({"objective": objective, "since": first.to_string(), "until": last.to_string(),
            "time_spent": written(total), "months": months, "done": done}),
    })
}
