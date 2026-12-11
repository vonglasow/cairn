//! The order of the board, moves, and the focus of each person.

use super::objectives::Objectives;
use super::task::{Tasks, enter, may_leave, no, shape, together};
use super::{Answer, Context, Engine, In, Result};
use crate::doc::{Board, between};
use crate::input::day::{self, Day, Zone};
use crate::model::task::Task;
use crate::model::words::Column;
use crate::refusal::Reason;
use serde_json::{Value as J, json};

/// The tasks a person focuses on, in the order taken, with since when.
pub(super) fn held(e: &Engine, person: &str) -> Result<Vec<(String, u64)>> {
    let m = e.board.focus_of(person)?;
    let mut out: Vec<(String, u64)> = m
        .keys()
        .map(|id| (id.to_string(), Board::int(&m, &id) as u64))
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    Ok(out)
}

/// Drops a task from the focus of every person.
pub(super) fn drop_everywhere(e: &Engine, id: &str) -> Result<Vec<String>> {
    let mut dropped = vec![];
    for person in e.board.focusing() {
        let m = e.board.focus_of(&person)?;
        if m.get(id).is_some() {
            m.delete(id)?;
            dropped.push(person);
        }
    }
    Ok(dropped)
}

/// What follows a change of column: only current holds a focus.
pub(super) fn settle(e: &mut Engine, was: &Task, t: &Task, cx: &Context) -> Result<()> {
    if t.column != was.column && t.column != Column::Current {
        let_go(e, cx, &t.id)?;
    }
    Ok(())
}

/// Takes a task out of every focus, and writes each one down.
pub(super) fn let_go(e: &mut Engine, cx: &Context, id: &str) -> Result<()> {
    for person in drop_everywhere(e, id)? {
        e.record(cx, "task.unfocus", id, person, String::new())?;
    }
    Ok(())
}

/// The columns in their order: the stopped ones before done.
const BOARD: [Column; 7] = [
    Column::Backlog,
    Column::Todo,
    Column::Current,
    Column::Blocked,
    Column::Watching,
    Column::Paused,
    Column::Done,
];

fn column_place(c: Column) -> usize {
    BOARD.iter().position(|x| *x == c).unwrap_or(0)
}

/// The tasks kept, in the board's order: column, then rank.
pub(super) fn ordered(tasks: &Tasks, keep: impl Fn(&Task) -> bool) -> Vec<&Task> {
    let mut out: Vec<&Task> = tasks.0.iter().filter(|t| keep(t)).collect();
    out.sort_by(|a, b| {
        (column_place(a.column), &a.rank, &a.id).cmp(&(column_place(b.column), &b.rank, &b.id))
    });
    out
}

fn row(tasks: &Tasks, objectives: &Objectives, t: &Task, today: Day, series: u64) -> J {
    let mut body = shape(tasks, t);
    let late = t
        .deadline
        .filter(|_| t.column != Column::Done)
        .map(|d| today.days_until(d));
    if let Some(o) = body.as_object_mut() {
        for k in ["description", "steps"] {
            o.remove(k);
        }
        o.insert("described".into(), json!(!t.description.is_empty()));
        o.insert("series".into(), json!(series));
        o.insert("blocks".into(), json!(tasks.blocking(&t.id).len()));
        o.insert("overdue".into(), json!(late.filter(|d| *d < 0).map(|d| -d)));
        o.insert("due_in".into(), json!(late.filter(|d| *d >= 0)));
        let since = Day::of_ms(t.column_since_ms, &Zone::UTC);
        o.insert("age".into(), json!(since.days_until(today).max(0)));
        o.insert(
            "objective_late".into(),
            json!(objectives.late(&t.objectives, today)),
        );
        let free = t.column == Column::Blocked
            && !t.blockers.is_empty()
            && t.blockers.iter().all(|b| {
                tasks
                    .0
                    .iter()
                    .any(|x| &x.id == b && x.column == Column::Done)
            });
        o.insert("free".into(), json!(free));
    }
    body
}

fn today(cx: &Context) -> Day {
    Day::of_ms(cx.now_ms, &cx.zone)
}

/// The rows of the tasks kept, as a listing answers them.
pub(super) fn rows(e: &Engine, cx: &Context, tasks: &Tasks, kept: &[&Task]) -> Vec<J> {
    let objectives = Objectives::of(e);
    let series = super::series::numbers(e);
    kept.iter()
        .map(|t| {
            let n = series.get(&t.id).copied().unwrap_or(0);
            row(tasks, &objectives, t, today(cx), n)
        })
        .collect()
}

/// The board as a listing answers it.
fn listing(e: &Engine, cx: &Context) -> Result<J> {
    let tasks = Tasks::of(e);
    let focus: Vec<String> = held(e, &cx.person)?.into_iter().map(|f| f.0).collect();
    let kept = ordered(&tasks, |t| !t.archived);
    let rows = rows(e, cx, &tasks, &kept);
    Ok(json!({"tasks": rows, "in_focus": tasks.numbers_in_order(&focus)}))
}

/// The rank right after `after` in its column, before the next one.
fn rank_after(tasks: &Tasks, after: &Task, moving: &str) -> String {
    let next = tasks
        .0
        .iter()
        .filter(|t| {
            t.column == after.column && !t.archived && t.id != moving && t.rank > after.rank
        })
        .map(|t| t.rank.as_str())
        .min();
    between(Some(&after.rank), next)
}

fn rank_first(tasks: &Tasks, column: Column, moving: &str) -> String {
    let first = tasks
        .0
        .iter()
        .filter(|t| t.column == column && !t.archived && t.id != moving)
        .map(|t| t.rank.as_str())
        .min();
    between(None, first)
}

fn find(tasks: &Tasks, id: &str) -> Task {
    tasks
        .0
        .iter()
        .find(|t| t.id == id)
        .cloned()
        .unwrap_or_default()
}

fn save(
    e: &mut Engine,
    tasks: &mut Tasks,
    was: &Task,
    t: &Task,
    cx: &Context,
    action: &str,
) -> Result<()> {
    t.write(&e.board, Some(was))?;
    settle(e, was, t, cx)?;
    tasks.put(t);
    e.record(
        cx,
        action,
        &t.id,
        shape(tasks, was).to_string(),
        shape(tasks, t).to_string(),
    )
}

pub(super) fn move_(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let mut tasks = Tasks::of(e);
    let ids = together(&tasks, input)?;
    let after = input.number("after")?;
    let places = [input.named("first"), after.is_some(), input.named("last")];
    match places.iter().filter(|p| **p).count() {
        0 if !input.named("column") => return Err(no(Reason::NowhereToMove, "")),
        0 | 1 => {}
        _ => return Err(no(Reason::MoreThanOnePlace, "")),
    }
    let was = find(&tasks, &ids[0]);
    let target = after.map(|n| tasks.numbered(n).cloned()).transpose()?;
    if target.as_ref().is_some_and(|tg| tg.id == was.id) {
        return Err(no(Reason::MovedBehindItself, ""));
    }
    let named = match input.text("column") {
        Some(said) => Some(Column::from_word(said).ok_or_else(|| no(Reason::NotAState, said))?),
        None => None,
    };
    if let (Some(c), Some(tg)) = (named, &target)
        && c != tg.column
    {
        return Err(no(Reason::OtherColumn, ""));
    }
    let into = named.or(target.as_ref().map(|tg| tg.column));
    let mut t = was.clone();
    if let Some(c) = into.filter(|c| *c != t.column) {
        enter(&tasks, &mut t, c, input.req.confirmed, cx.now_ms)?;
        may_leave(&was, &t)?;
    }
    if input.named("first") {
        t.rank = rank_first(&tasks, t.column, &t.id);
    } else if let Some(tg) = &target {
        t.rank = rank_after(&tasks, tg, &t.id);
    } else if input.named("last") {
        t.rank = tasks.last_rank(t.column, &t.id);
    }
    let mut followers = vec![];
    let mut behind = t.clone();
    let mut probe = Tasks(tasks.0.clone());
    probe.put(&t);
    for id in &ids[1..] {
        let o_was = find(&probe, id);
        let mut o = o_was.clone();
        if o.column != t.column {
            enter(&probe, &mut o, t.column, input.req.confirmed, cx.now_ms)?;
            may_leave(&o_was, &o)?;
        }
        o.rank = rank_after(&probe, &behind, &o.id);
        probe.put(&o);
        behind = o.clone();
        followers.push((o_was, o));
    }
    if t != was {
        save(e, &mut tasks, &was, &t, cx, "task.move")?;
    }
    for (o_was, o) in &followers {
        save(e, &mut tasks, o_was, o, cx, "task.move")?;
    }
    let mut body = listing(e, cx)?;
    let mut moved = vec![(was.clone(), t.clone())];
    moved.extend(followers.iter().cloned());
    super::task::warn(e, &mut body, &moved);
    if t.column != was.column
        && let Some(o) = body.as_object_mut()
    {
        o.insert(
            "crossed".into(),
            json!({"task": was.number, "from": was.column.as_str(), "to": t.column.as_str()}),
        );
    }
    Ok(Answer {
        shape: "Tasks",
        body,
    })
}

fn session_length(e: &Engine) -> Result<u64> {
    Ok(day::seconds(&super::settings::value(e, "focus.session")).unwrap_or(0))
}

fn in_focus(e: &Engine, cx: &Context, shown: &[String]) -> Result<J> {
    let tasks = Tasks::of(e);
    let length = session_length(e)?;
    let focus = held(e, &cx.person)?;
    let ids: Vec<String> = focus.iter().map(|f| f.0.clone()).collect();
    let sessions: Vec<J> = focus
        .iter()
        .filter_map(|(id, since)| {
            let n = tasks.number_of(id)?;
            let up = cx.now_ms.saturating_sub(*since) / 60_000 * 60;
            let mut s = json!({"task": n, "since": day::moment(*since), "up": day::write_seconds(up)});
            if length > 0 && up >= length {
                let ask = format!(
                    "this focus session has been up {}: renew it by focusing task {n} again, or end it by unfocusing task {n}",
                    day::write_seconds(up)
                );
                if let Some(o) = s.as_object_mut() {
                    o.insert("ask".into(), json!(ask));
                }
            }
            Some(s)
        })
        .collect();
    let shown: Vec<J> = shown
        .iter()
        .filter_map(|id| tasks.0.iter().find(|t| &t.id == id))
        .map(|t| shape(&tasks, t))
        .collect();
    Ok(json!({"tasks": shown, "in_focus": tasks.numbers_in_order(&ids), "sessions": sessions}))
}

fn focus_answer(body: J) -> Answer {
    Answer {
        shape: "Focus",
        body,
    }
}

pub(super) fn focus(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    if !input.named("number") {
        let ids: Vec<String> = held(e, &cx.person)?.into_iter().map(|f| f.0).collect();
        return Ok(focus_answer(in_focus(e, cx, &ids)?));
    }
    let mut tasks = Tasks::of(e);
    let ids = together(&tasks, input)?;
    if let Some(t) = ids
        .iter()
        .map(|id| find(&tasks, id))
        .find(|t| t.column == Column::Done)
    {
        return Err(no(
            Reason::DoneHoldsNoFocus,
            t.number.unwrap_or(0).to_string(),
        ));
    }
    if let Some(t) = ids
        .iter()
        .map(|id| find(&tasks, id))
        .find(|t| t.column == Column::Blocked && !tasks.free(t))
    {
        return Err(no(
            Reason::BlockedHoldsNoFocus,
            t.number.unwrap_or(0).to_string(),
        ));
    }
    let length = session_length(e)?;
    let m = e.board.focus_of(&cx.person)?;
    let mut brought = vec![];
    for id in ids.iter().rev() {
        match m.get(id) {
            Some(_) => {
                let since = Board::int(&m, id) as u64;
                if length > 0 && cx.now_ms.saturating_sub(since) / 60_000 * 60 >= length {
                    m.insert(id, cx.now_ms as i64)?;
                    e.record(cx, "task.focus", id, String::new(), "renewed".into())?;
                }
            }
            None => {
                m.insert(id, cx.now_ms as i64)?;
                let timer = match super::time::mode(e).as_str() {
                    "off" => super::time::WITHOUT_A_TIMER.to_string(),
                    _ => String::new(),
                };
                e.record(cx, "task.focus", id, timer, cx.person.clone())?;
                let was = find(&tasks, id);
                if was.column != Column::Current {
                    let mut t = was.clone();
                    enter(&tasks, &mut t, Column::Current, false, cx.now_ms)?;
                    t.rank = rank_first(&tasks, Column::Current, id);
                    save(e, &mut tasks, &was, &t, cx, "task.move")?;
                    brought.push((was, t));
                }
            }
        }
    }
    let mut body = in_focus(e, cx, &ids[..1])?;
    super::task::warn(e, &mut body, &brought);
    Ok(focus_answer(body))
}

pub(super) fn unfocus(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let tasks = Tasks::of(e);
    let ids = match input.named("number") {
        true => together(&tasks, input)?,
        false => held(e, &cx.person)?.into_iter().map(|f| f.0).collect(),
    };
    let m = e.board.focus_of(&cx.person)?;
    for id in &ids {
        if m.get(id).is_some() {
            m.delete(id)?;
            e.record(cx, "task.unfocus", id, cx.person.clone(), String::new())?;
        }
    }
    let rest: Vec<String> = held(e, &cx.person)?.into_iter().map(|f| f.0).collect();
    Ok(focus_answer(in_focus(e, cx, &rest)?))
}
