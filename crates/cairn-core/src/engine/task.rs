//! The task actions.

use super::{Answer, Context, Engine, In, Result};
use crate::doc::between;
use crate::input::change::{self, NumberChange, Replace, SetChange};
use crate::input::day::{self, Day, DayError, DurationError};
use crate::input::text::{self, TextError};
use crate::model::label;
use crate::model::task::{Step, Task};
use crate::model::words::{Column, Priority};
use crate::numbers::{self, Number};
use crate::refusal::{Reason, Refusal};
use serde_json::{Value as J, json};
use std::collections::BTreeSet;

pub(super) fn no(reason: Reason, detail: impl Into<String>) -> Refusal {
    Refusal::new(reason, detail)
}

pub(super) fn text_no(e: TextError, said: &str) -> Refusal {
    let reason = match e {
        TextError::TitleRequired => Reason::TitleRequired,
        TextError::NotOneLine => Reason::TitleNotOneLine,
        TextError::NotText => Reason::NotText,
    };
    no(reason, format!("{said:?}"))
}

pub(super) fn duration(said: &str) -> Result<u64> {
    if said.is_empty() {
        return Ok(0);
    }
    if said.trim_start().starts_with('-') {
        return Err(no(Reason::NegativeAmount, format!("{said:?}")));
    }
    day::seconds(said).map_err(|e| {
        let reason = match e {
            DurationError::NotADuration => Reason::NotADuration,
            DurationError::Negative => Reason::NegativeAmount,
            DurationError::FinerThanASecond => Reason::FinerThanASecond,
        };
        no(reason, format!("{said:?}"))
    })
}

/// A reference as given: prefix:suffix, both there, one word.
fn reference(v: &str) -> std::result::Result<String, Reason> {
    let v = v.trim();
    match v.split_once(':') {
        Some((p, s)) if !p.is_empty() && !s.is_empty() && !v.contains(char::is_whitespace) => {
            Ok(v.to_string())
        }
        _ => Err(Reason::RefNotValid),
    }
}

fn spent(said: &str, current: u64) -> Result<u64> {
    let (sign, rest) = match said.chars().next() {
        Some(s @ ('+' | '-')) => (s, said[1..].trim()),
        _ => return duration(said),
    };
    if rest.starts_with(['+', '-']) {
        return Err(no(Reason::NotADuration, format!("{said:?}")));
    }
    let by = duration(rest)?;
    Ok(match sign {
        '+' => current + by,
        _ => current.saturating_sub(by),
    })
}

pub(super) struct Words {
    pub(super) required: Reason,
    pub(super) both_ways: Reason,
    pub(super) sign_at_creation: Reason,
}

pub(super) fn numbers_of(
    given: &[String],
    current: &[u64],
    at_creation: bool,
    w: Words,
) -> Result<Vec<u64>> {
    change::numbers(given, current, at_creation).map_err(|e| match e {
        NumberChange::NotANumber(s) => no(w.required, s),
        NumberChange::BothWays => no(w.both_ways, ""),
        NumberChange::SignAtCreation => no(w.sign_at_creation, ""),
    })
}

/// The tasks of a board, read once for one request.
pub(super) struct Tasks(pub(super) Vec<Task>);

impl Tasks {
    pub(super) fn of(e: &Engine) -> Tasks {
        let spent = super::time::spent(e);
        let mut all = e.tasks();
        for t in &mut all {
            t.spent = spent.get(&t.id).copied().unwrap_or(0);
        }
        Tasks(all)
    }

    pub(super) fn numbered(&self, n: u64) -> Result<&Task> {
        self.0
            .iter()
            .find(|t| t.number == Some(n))
            .ok_or_else(|| no(Reason::NoSuchTask, n.to_string()))
    }

    pub(super) fn id_of(&self, n: u64) -> Result<String> {
        Ok(self.numbered(n)?.id.clone())
    }

    pub(super) fn number_of(&self, id: &str) -> Option<u64> {
        self.0.iter().find(|t| t.id == id)?.number
    }

    pub(super) fn numbers_of(&self, ids: &[String]) -> Vec<u64> {
        let mut out: Vec<u64> = ids.iter().filter_map(|id| self.number_of(id)).collect();
        out.sort_unstable();
        out
    }

    pub(super) fn numbers_in_order(&self, ids: &[String]) -> Vec<u64> {
        ids.iter().filter_map(|id| self.number_of(id)).collect()
    }

    pub(super) fn last_rank(&self, column: Column, but: &str) -> String {
        let last = self
            .0
            .iter()
            .filter(|t| t.column == column && !t.archived && t.id != but)
            .map(|t| t.rank.as_str())
            .max();
        between(last, None)
    }

    pub(super) fn blocking(&self, id: &str) -> Vec<String> {
        self.0
            .iter()
            .filter(|t| t.column != Column::Done && t.blockers.iter().any(|b| b == id))
            .map(|t| t.id.clone())
            .collect()
    }

    /// Whether nothing stops a task: no reason said, and no open task in its way.
    pub(super) fn free(&self, t: &Task) -> bool {
        t.reason.is_empty()
            && t.blockers.iter().all(|b| {
                self.0
                    .iter()
                    .find(|x| &x.id == b)
                    .is_none_or(|x| x.column == Column::Done)
            })
    }

    pub(super) fn put(&mut self, t: &Task) {
        match self.0.iter_mut().find(|x| x.id == t.id) {
            Some(x) => *x = t.clone(),
            None => self.0.push(t.clone()),
        }
    }

    fn cycle(&self, id: &str, blockers: &[String]) -> Option<String> {
        for first in blockers {
            let mut seen = BTreeSet::new();
            let mut waiting = vec![first.clone()];
            while let Some(one) = waiting.pop() {
                if one == id {
                    return Some(first.clone());
                }
                if !seen.insert(one.clone()) {
                    continue;
                }
                if let Some(t) = self.0.iter().find(|t| t.id == one) {
                    waiting.extend(t.blockers.iter().cloned());
                }
            }
        }
        None
    }
}

const FIELDS: [&str; 18] = [
    "steps",
    "title",
    "desc",
    "replace",
    "by",
    "column",
    "priority",
    "label",
    "ref",
    "blocker",
    "link",
    "reason",
    "deadline",
    "remind",
    "until",
    "estimate",
    "spent",
    "objective",
];

const SERIES: [&str; 4] = ["every", "after-done", "from", "series"];

/// A title, or why not.
pub(super) fn title(said: &str) -> Result<String> {
    text::title(said).map_err(|e| text_no(e, said))
}

/// A text, or why not.
pub(super) fn prose(said: &str) -> Result<String> {
    text::prose(said).map_err(|e| text_no(e, said))
}

/// The steps written one a line: `[x] title` done, `[ ] title` or `title` not.
pub(super) fn steps_in(said: &str) -> Result<Vec<Step>> {
    let mut out = vec![];
    for line in said.split('\n') {
        let mut rest = line.trim();
        if let Some((n, after)) = rest.split_once(' ')
            && n.strip_prefix('#')
                .is_some_and(|d| d.parse::<u64>().is_ok())
        {
            rest = after.trim();
        }
        let mut done = false;
        if let Some((mark, after)) = rest.split_once(']')
            && let Some(m) = mark.strip_prefix('[')
        {
            done = m.eq_ignore_ascii_case("x");
            rest = after.trim();
        }
        if rest.is_empty() {
            continue;
        }
        out.push(step_named(rest, done)?);
    }
    Ok(out)
}

/// A step, its title read as a title.
pub(super) fn step_named(raw: &str, done: bool) -> Result<Step> {
    let title = text::title(raw).map_err(|e| text_no(e, raw))?;
    Ok(Step { title, done })
}

/// What a label may be put on: tasks, objectives or both.
pub(super) fn label_scope(e: &Engine, name: &str) -> String {
    e.board
        .labels()
        .get(name)
        .and_then(|v| v.into_container().ok())
        .and_then(|c| c.into_map().ok())
        .and_then(|m| crate::doc::Board::str(&m, "scope"))
        .unwrap_or_else(|| "both".into())
}

fn in_the_way(t: &Task) -> bool {
    !t.blockers.is_empty() || !t.reason.is_empty()
}

/// A blocked task goes into todo or current only once nothing is in its way.
pub(super) fn may_leave(was: &Task, t: &Task) -> Result<()> {
    if was.column == Column::Blocked
        && matches!(t.column, Column::Todo | Column::Current)
        && in_the_way(t)
    {
        return Err(no(Reason::StillBlocked, t.number.unwrap_or(0).to_string()));
    }
    Ok(())
}

/// Puts a task last in another column; into done, its open steps are ticked once confirmed.
pub(super) fn enter(
    tasks: &Tasks,
    t: &mut Task,
    column: Column,
    confirmed: bool,
    now_ms: u64,
) -> Result<()> {
    if column == Column::Done && t.steps.iter().any(|s| !s.done) {
        if !confirmed {
            return Err(no(Reason::StepStillOpen, t.number.unwrap_or(0).to_string()));
        }
        t.steps.iter_mut().for_each(|s| s.done = true);
    }
    t.column = column;
    t.column_since_ms = now_ms;
    t.rank = tasks.last_rank(column, &t.id);
    t.dropped = None;
    Ok(())
}

/// Lays the fields a request names over a task.
pub(super) fn apply(
    e: &Engine,
    tasks: &Tasks,
    t: &mut Task,
    input: &In,
    cx: &Context,
    at_creation: bool,
) -> Result<()> {
    let before = t.clone();
    if let Some(said) = input.text("title") {
        t.title = text::title(said).map_err(|e| text_no(e, said))?;
    }
    if let Some(said) = input.text("desc") {
        t.description = text::prose(said).map_err(|e| text_no(e, said))?;
    }
    if input.named("replace") || input.named("by") {
        let (Some(old), Some(by)) = (input.text("replace"), input.text("by")) else {
            return Err(no(Reason::ReplaceAlone, ""));
        };
        if input.named("desc") {
            return Err(no(Reason::DescriptionBothWays, ""));
        }
        let said = change::replace_once(&t.description, old, by).map_err(|e| match e {
            Replace::Nowhere => no(Reason::ReplacedNowhere, format!("{old:?}")),
            Replace::MoreThanOnce(n) => no(Reason::ReplacedMoreThanOnce, format!("{old:?} {n}")),
        })?;
        t.description = text::prose(&said).map_err(|e| text_no(e, &said))?;
    }
    if let Some(said) = input.text("column") {
        let column = super::settings::open_column(e, said)?;
        if column != t.column || at_creation {
            enter(tasks, t, column, input.req.confirmed, cx.now_ms)?;
        }
    }
    if let Some(said) = input.text("priority") {
        t.priority = Priority::from_word(said).ok_or_else(|| no(Reason::NotAPriority, said))?;
    }
    if let Some(given) = input.list("label") {
        let c = SetChange::parse(&given, |_, v| label::named(v), Reason::LabelsBothWays)
            .map_err(|r| no(r, ""))?;
        if at_creation && c.signed() {
            return Err(no(Reason::LabelSignAtCreation, ""));
        }
        let set: BTreeSet<String> = c.apply(&t.labels).into_iter().collect();
        t.labels = set.into_iter().collect();
    }
    if let Some(given) = input.list("ref") {
        let c = SetChange::parse(&given, |_, v| reference(v), Reason::RefsBothWays)
            .map_err(|r| no(r, ""))?;
        if at_creation && c.signed() {
            return Err(no(Reason::RefSignAtCreation, ""));
        }
        let set: BTreeSet<String> = c.apply(&t.refs).into_iter().collect();
        for r in set.iter().filter(|r| !t.refs.contains(r)) {
            if let Some(other) = tasks.0.iter().find(|o| o.id != t.id && o.refs.contains(r)) {
                let n = other.number.map(|n| format!("#{n}")).unwrap_or_default();
                return Err(no(Reason::RefTaken, format!("{r} {n}")));
            }
        }
        t.refs = set.into_iter().collect();
    }
    if let Some(given) = input.list("blocker") {
        let w = Words {
            required: Reason::BlockerRequired,
            both_ways: Reason::BlockersBothWays,
            sign_at_creation: Reason::BlockerSignAtCreation,
        };
        let numbers = numbers_of(&given, &tasks.numbers_of(&t.blockers), at_creation, w)?;
        if t.number.is_some_and(|n| numbers.contains(&n)) {
            return Err(no(Reason::BlockedByItself, ""));
        }
        let mut ids = numbers
            .iter()
            .map(|&n| tasks.id_of(n))
            .collect::<Result<Vec<_>>>()?;
        ids.sort();
        if let Some(via) = tasks.cycle(&t.id, &ids) {
            return Err(no(
                Reason::BlockingCycle,
                tasks.number_of(&via).unwrap_or(0).to_string(),
            ));
        }
        t.blockers = ids;
    }
    if let Some(given) = input.list("link") {
        let w = Words {
            required: Reason::LinkRequired,
            both_ways: Reason::LinksBothWays,
            sign_at_creation: Reason::LinkSignAtCreation,
        };
        let numbers = numbers_of(&given, &tasks.numbers_of(&t.links), at_creation, w)?;
        if t.number.is_some_and(|n| numbers.contains(&n)) {
            return Err(no(Reason::LinkedToItself, ""));
        }
        let mut ids = numbers
            .iter()
            .map(|&n| tasks.id_of(n))
            .collect::<Result<Vec<_>>>()?;
        ids.sort();
        t.links = ids;
    }
    if let Some(said) = input.text("reason") {
        t.reason = text::prose(said).map_err(|e| text_no(e, said))?;
    }
    if let Some(said) = input.text("deadline") {
        let (day_said, hour) = match said.trim().rsplit_once(' ') {
            Some((d, h)) if h.contains(':') => (
                d,
                Some(day::hour(h).ok_or_else(|| no(Reason::NotAnHour, h))?),
            ),
            _ => (said, None),
        };
        t.deadline = match day_said {
            "" => None,
            _ => Some(
                Day::read(day_said, Day::of_ms(cx.now_ms, &cx.zone)).map_err(|e| match e {
                    DayError::NotADay => no(Reason::NotADay, said),
                    DayError::NotFromToday => no(Reason::NotADayFromToday, said),
                })?,
            ),
        };
        t.hour = hour;
        if t.deadline.is_none() {
            t.reminders.clear();
        }
    }
    if let Some(given) = input.list("remind") {
        for said in given {
            let said = match said.strip_prefix('=') {
                Some(rest) => {
                    t.reminders.clear();
                    if rest.is_empty() {
                        continue;
                    }
                    rest.to_string()
                }
                None => said,
            };
            let (gone, said) = match said.strip_prefix('-') {
                Some(s) => (true, s),
                None => (false, said.as_str()),
            };
            let whole =
                |unit: &str, s: u64| said.strip_suffix(unit)?.parse::<u64>().ok().map(|n| n * s);
            let before = match whole("w", 604_800).or_else(|| whole("d", 86_400)) {
                Some(s) => s,
                None => duration(said)?,
            };
            t.reminders.retain(|r| *r != before);
            if !gone {
                t.reminders.push(before);
            }
        }
        t.reminders.sort_unstable_by(|a, b| b.cmp(a));
    }
    if !t.reminders.is_empty() && t.deadline.is_none() {
        return Err(no(Reason::ReminderWithoutDeadline, ""));
    }
    if let Some(said) = input.text("until") {
        let said = said.trim();
        let whole = |unit: &str, s: u64| {
            let n = said.strip_suffix(unit)?;
            n.bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| n.parse::<u64>().ok())?
                .map(|n| n * s)
        };
        t.until = match whole("w", 604_800).or_else(|| whole("d", 86_400)) {
            Some(secs) => secs.to_string(),
            None if said.is_empty() => String::new(),
            None => Day::read(said, Day::of_ms(cx.now_ms, &cx.zone))
                .map_err(|_| no(Reason::NotADay, said))?
                .to_string(),
        };
    }
    if t.until.parse::<u64>().is_ok() && t.deadline.is_none() {
        return Err(no(Reason::UntilWithoutDeadline, ""));
    }
    if let Some(said) = input.text("estimate") {
        t.estimate = duration(said)?;
    }
    if let Some(said) = input.text("spent") {
        t.spent = spent(said, t.spent)?;
    }
    if let Some(said) = input.text("steps") {
        t.steps = steps_in(said)?;
    }
    if let Some(given) = input.list("objective") {
        let w = Words {
            required: Reason::ObjectiveRequired,
            both_ways: Reason::ObjectivesBothWays,
            sign_at_creation: Reason::ObjectiveSignAtCreation,
        };
        let numbers = numbers_of(&given, &t.objectives, at_creation, w)?;
        let all = super::objectives::Objectives::of(e);
        for n in &numbers {
            all.numbered(*n)?;
        }
        all.counted_once(&numbers)?;
        t.objectives = numbers;
    }
    for name in t.labels.iter().filter(|l| !before.labels.contains(l)) {
        if label_scope(e, name) == "objectives" {
            return Err(no(Reason::LabelOutOfScope, name.clone()));
        }
    }
    may_leave(&before, t)?;
    if !at_creation
        && before.column == Column::Blocked
        && t.column == Column::Blocked
        && in_the_way(&before)
        && !in_the_way(t)
    {
        enter(tasks, t, Column::Todo, false, cx.now_ms)?;
    }
    Ok(())
}

/// Writes down, as time added by hand today, what an edit of the time spent changed.
fn spent_by_hand(e: &mut Engine, cx: &Context, was: &Task, t: &Task) -> Result<()> {
    if t.spent == was.spent {
        return Ok(());
    }
    let on = Day::of_ms(cx.now_ms, &cx.zone);
    let by = t.spent as i64 - was.spent as i64;
    super::time::add_by_hand(e, cx, &t.id, on, by)
}

pub(super) fn shape(tasks: &Tasks, t: &Task) -> J {
    let done = t.steps.iter().filter(|s| s.done).count();
    let total = t.steps.len();
    let progress = match total {
        0 => J::Null,
        _ => json!({"steps": {"total": total, "done": done}, "percent": percent(done, total)}),
    };
    let mut body = json!({
        "number": t.number,
        "title": t.title,
        "column": t.column.as_str(),
        "archived": t.archived,
        "priority": t.priority.as_str(),
        "labels": t.labels,
        "blocked_by": tasks.numbers_of(&t.blockers),
        "linked": tasks.numbers_of(&t.links),
        "reason": t.reason,
        "deadline": t.deadline.map(|d| d.to_string()).unwrap_or_default(),
        "estimate": day::write_seconds(t.estimate),
        "time_spent": day::write_seconds(t.spent),
        "objectives": t.objectives,
        "description": t.description,
        "steps": t.steps.iter().map(|s| json!({"title": s.title, "done": s.done})).collect::<Vec<_>>(),
        "progress": progress,
    });
    if let (false, Some(o)) = (t.refs.is_empty(), body.as_object_mut()) {
        o.insert("refs".into(), json!(t.refs));
    }
    if let (Some(h), Some(o)) = (t.hour, body.as_object_mut()) {
        o.insert("hour".into(), json!(day::write_hour(h)));
    }
    if let (false, Some(o)) = (t.reminders.is_empty(), body.as_object_mut()) {
        let said: Vec<String> = t.reminders.iter().map(|r| before(*r)).collect();
        o.insert("reminders".into(), json!(said));
    }
    if let (Some(back), Some(o)) = (t.back(), body.as_object_mut()) {
        let said = match t.until.parse::<u64>() {
            Ok(secs) => before(secs),
            Err(_) => t.until.clone(),
        };
        o.insert("until".into(), json!(said));
        o.insert("back".into(), json!(back.to_string()));
    }
    if let (Some(c), Some(o)) = (t.dropped, body.as_object_mut()) {
        o.insert(
            "dropped".into(),
            json!({"from": c.as_str(), "reason": t.dropped_why}),
        );
    }
    body
}

/// A reminder as said: its time before the deadline, "0" for at it.
pub(super) fn before(seconds: u64) -> String {
    match seconds {
        0 => "0".into(),
        s if s % 604_800 == 0 => format!("{}w", s / 604_800),
        s if s % 86_400 == 0 => format!("{}d", s / 86_400),
        s => day::write_seconds(s),
    }
}

pub(super) fn percent(done: usize, total: usize) -> usize {
    match done {
        0 => 0,
        d if d == total => 100,
        d => ((d * 200 + total) / (total * 2)).clamp(1, 99),
    }
}

/// Says, under `warnings`, each objective a task brought into current counts in that waits on one not reached.
pub(super) fn warn(e: &Engine, body: &mut J, moved: &[(Task, Task)]) {
    let all = super::objectives::Objectives::of(e);
    let mut said: Vec<String> = vec![];
    for (was, t) in moved {
        if was.column == Column::Current || t.column != Column::Current {
            continue;
        }
        for w in all.unmet(&t.objectives) {
            if !said.contains(&w) {
                said.push(w);
            }
        }
    }
    if let (false, Some(o)) = (said.is_empty(), body.as_object_mut()) {
        o.insert("warnings".into(), json!(said));
    }
}

fn sets_of(tasks: &Tasks, from: &Task, to: &Task) -> J {
    let mut o = serde_json::Map::new();
    let labels: Vec<&String> = to
        .labels
        .iter()
        .filter(|x| !from.labels.contains(x))
        .collect();
    let numbers = |a: &[String], b: &[String]| {
        let ids: Vec<String> = b.iter().filter(|x| !a.contains(x)).cloned().collect();
        tasks.numbers_of(&ids)
    };
    let blockers = numbers(&from.blockers, &to.blockers);
    let links = numbers(&from.links, &to.links);
    let objectives: Vec<u64> = to
        .objectives
        .iter()
        .filter(|x| !from.objectives.contains(x))
        .copied()
        .collect();
    if !labels.is_empty() {
        o.insert("labels".into(), json!(labels));
    }
    let refs: Vec<&String> = to.refs.iter().filter(|x| !from.refs.contains(x)).collect();
    if !refs.is_empty() {
        o.insert("refs".into(), json!(refs));
    }
    if !blockers.is_empty() {
        o.insert("blockers".into(), json!(blockers));
    }
    if !links.is_empty() {
        o.insert("links".into(), json!(links));
    }
    if !objectives.is_empty() {
        o.insert("objectives".into(), json!(objectives));
    }
    J::Object(o)
}

pub(super) fn task_answer(body: J) -> Answer {
    Answer {
        shape: "Task",
        body,
    }
}

/// The numbers a request names: `number`, then each `also`, once each, all of them tasks.
pub(super) fn together(tasks: &Tasks, input: &In) -> Result<Vec<String>> {
    let mut numbers = vec![input.number("number")?.unwrap_or(0)];
    for said in input.list("also").unwrap_or_default() {
        for piece in change::listed(&[said]) {
            match piece.trim().parse::<u64>() {
                Ok(n) if n > 0 => numbers.push(n),
                _ => return Err(no(Reason::NotUnderstood, format!("also: {piece:?}"))),
            }
        }
    }
    let mut seen = BTreeSet::new();
    numbers.retain(|n| seen.insert(*n));
    numbers.iter().map(|&n| tasks.id_of(n)).collect()
}

pub(super) fn new(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let tasks = Tasks::of(e);
    let mut t = Task {
        id: cx.ids.next_id(),
        created_ms: cx.now_ms,
        column_since_ms: cx.now_ms,
        rank: tasks.last_rank(Column::Backlog, ""),
        ..Task::default()
    };
    let said = input.text("title").unwrap_or_default();
    t.title = text::title(said).map_err(|e| text_no(e, said))?;
    let begun = super::series::beginning(e, input, cx)?;
    apply(e, &tasks, &mut t, input, cx, true)?;
    let signed = crate::input::signs::signs(&t.title, Day::of_ms(cx.now_ms, &cx.zone));
    t.title = text::title(&signed.title).map_err(|e| text_no(e, said))?;
    let labels: BTreeSet<String> = t.labels.drain(..).chain(signed.labels).collect();
    t.labels = labels.into_iter().collect();
    if let (false, Some(p)) = (input.named("priority"), signed.priority) {
        t.priority = p;
    }
    if !input.named("deadline") {
        t.deadline = signed.deadline.or(t.deadline);
    }
    if let Some(b) = &begun {
        if !input.named("deadline") {
            t.deadline = Some(b.day);
        }
        if !input.named("hour") {
            t.hour = day::hour(b.rule.at()).or(t.hour);
        }
        if !input.named("column") {
            enter(&tasks, &mut t, Column::Todo, false, cx.now_ms)?;
        }
    }
    t.number = match numbers::take(&e.board, &e.device)? {
        Number::Given(n) => Some(n),
        Number::Pending => None,
    };
    t.write(&e.board, None)?;
    spent_by_hand(e, cx, &Task::default(), &t)?;
    if let Some(b) = &begun {
        super::series::begin(e, cx, &mut t, b)?;
    }
    let tasks = Tasks::of(e);
    let mut body = shape(&tasks, &t);
    e.record(cx, "task.new", &t.id, String::new(), body.to_string())?;
    other_ends(e, cx, &Task::default(), &t)?;
    let was = Task {
        column: Column::Backlog,
        ..t.clone()
    };
    warn(e, &mut body, &[(was, t.clone())]);
    Ok(task_answer(body))
}

pub(super) fn show(e: &mut Engine, input: &In) -> Result<Answer> {
    let tasks = Tasks::of(e);
    let n = input.number("number")?.unwrap_or(0);
    let t = tasks.numbered(n)?;
    let mut body = shape(&tasks, t);
    if let Some(o) = body.as_object_mut() {
        let conflicts = super::conflicts::of(e, n);
        if !conflicts.is_empty() {
            o.insert("conflicts".into(), json!(conflicts));
        }
        if let Some(notes) = &e.notes {
            o.insert("notes".into(), json!(format!("{notes}/tasks/{n}")));
        }
        o.insert(
            "in_column_since".into(),
            json!(day::moment(t.column_since_ms)),
        );
        let serves = super::objectives::Objectives::of(e).serves(&t.objectives);
        if !serves.is_empty() {
            o.insert("serves".into(), json!(serves));
        }
        let blocking = tasks.numbers_of(&tasks.blocking(&t.id));
        if !blocking.is_empty() {
            o.insert("blocking".into(), json!(blocking));
        }
        if let Some(occurs) = super::series::occurs(e, t) {
            o.insert("series".into(), occurs);
        }
    }
    Ok(task_answer(body))
}

pub(super) fn edit(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    if !FIELDS.iter().chain(SERIES.iter()).any(|f| input.named(f)) {
        return Err(no(Reason::NothingToChange, ""));
    }
    let mut tasks = Tasks::of(e);
    let ids = together(&tasks, input)?;
    let mut changed = vec![];
    for id in &ids {
        let Some(was) = tasks.0.iter().find(|t| &t.id == id).cloned() else {
            continue;
        };
        let begun = super::series::repeating(e, input, &was, cx)?;
        let mut t = was.clone();
        apply(e, &tasks, &mut t, input, cx, false)?;
        if let (Some(b), None) = (&begun, t.deadline) {
            t.deadline = Some(b.day);
        }
        if let (Some(b), None) = (&begun, t.hour) {
            t.hour = day::hour(b.rule.at());
        }
        tasks.put(&t);
        changed.push((was, t, begun));
    }
    for (was, t, begun) in &mut changed {
        t.write(&e.board, Some(was))?;
        spent_by_hand(e, cx, was, t)?;
        super::focus::settle(e, was, t, cx)?;
        if let Some(b) = begun {
            super::series::begin(e, cx, t, b)?;
        } else if input.named("series") {
            super::series::follows_task(e, cx, input, t)?;
        }
    }
    let changed: Vec<(Task, Task)> = changed.into_iter().map(|(w, t, _)| (w, t)).collect();
    let mut first = J::Null;
    for (was, t) in &changed {
        let mut body = shape(&tasks, t);
        if first.is_null()
            && let Some(o) = body.as_object_mut()
        {
            for (k, v) in [
                ("added", sets_of(&tasks, was, t)),
                ("taken_off", sets_of(&tasks, t, was)),
            ] {
                if v.as_object().is_some_and(|m| !m.is_empty()) {
                    o.insert(k.into(), v);
                }
            }
        }
        e.record(
            cx,
            "task.edit",
            &t.id,
            shape(&tasks, was).to_string(),
            body.to_string(),
        )?;
        other_ends(e, cx, was, t)?;
        if first.is_null() {
            first = body;
        }
    }
    warn(e, &mut first, &changed[..changed.len().min(1)]);
    Ok(task_answer(first))
}

/// Writes down the other end of each link gained or lost.
fn other_ends(e: &mut Engine, cx: &Context, was: &Task, t: &Task) -> Result<()> {
    let tasks = Tasks::of(e);
    let gone = was.links.iter().filter(|x| !t.links.contains(x));
    let new = t.links.iter().filter(|x| !was.links.contains(x));
    for other in gone.chain(new) {
        let Some(o) = tasks.0.iter().find(|x| &x.id == other) else {
            continue;
        };
        let after = tasks.numbers_of(&o.links);
        let mut before = after.clone();
        match (t.links.contains(other), t.number) {
            (true, Some(n)) => before.retain(|x| *x != n),
            (false, Some(n)) => {
                before.push(n);
                before.sort_unstable();
            }
            _ => {}
        }
        let side = |n: Vec<u64>| json!({ "linked": n }).to_string();
        e.record(cx, "task.edit", other, side(before), side(after))?;
    }
    Ok(())
}

/// Takes tasks off the board, out of every blocker, link and focus; answers the open tasks they blocked.
pub(super) fn remove(e: &mut Engine, cx: &Context, ids: &[String]) -> Result<Vec<String>> {
    let tasks = Tasks::of(e);
    let mut waiting = BTreeSet::new();
    for id in ids {
        waiting.extend(tasks.blocking(id));
    }
    for other in &tasks.0 {
        if ids.contains(&other.id) {
            continue;
        }
        let mut t = other.clone();
        t.blockers.retain(|b| !ids.contains(b));
        t.links.retain(|l| !ids.contains(l));
        if &t != other {
            t.write(&e.board, Some(other))?;
        }
    }
    for id in ids {
        if let Some(t) = tasks.0.iter().find(|t| &t.id == id) {
            let mut gone = t.clone();
            gone.links.clear();
            gone.write(&e.board, Some(t))?;
            super::trash::put(e, cx, id, &t.links)?;
            super::focus::let_go(e, cx, id)?;
            e.record(
                cx,
                "task.delete",
                id,
                shape(&tasks, t).to_string(),
                String::new(),
            )?;
        }
    }
    Ok(waiting.into_iter().filter(|w| !ids.contains(w)).collect())
}

/// Gives a task up: into done, its steps as they are, out of every count.
pub(super) fn drop_(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let tasks = Tasks::of(e);
    let n = input.number("number")?.unwrap_or(0);
    let was = tasks.numbered(n)?.clone();
    if was.dropped.is_some() {
        return Err(no(Reason::AlreadyDropped, n.to_string()));
    }
    let mut t = was.clone();
    if t.column != Column::Done {
        t.column = Column::Done;
        t.column_since_ms = cx.now_ms;
        t.rank = tasks.last_rank(Column::Done, &t.id);
    }
    t.dropped = Some(was.column);
    t.dropped_why = input.text("reason").unwrap_or("").trim().to_string();
    t.write(&e.board, Some(&was))?;
    super::focus::let_go(e, cx, &t.id)?;
    e.record(cx, "task.drop", &t.id, side(&tasks, &was), side(&tasks, &t))?;
    super::series::dropped(e, cx, &t)?;
    Ok(task_answer(shape(&Tasks::of(e), &t)))
}

/// Brings a dropped task back to the column it left.
pub(super) fn undrop(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let tasks = Tasks::of(e);
    let n = input.number("number")?.unwrap_or(0);
    let was = tasks.numbered(n)?.clone();
    let Some(from) = was.dropped else {
        return Err(no(Reason::NotDropped, n.to_string()));
    };
    let mut t = was.clone();
    t.column = from;
    t.column_since_ms = cx.now_ms;
    t.rank = tasks.last_rank(from, &t.id);
    t.dropped = None;
    t.write(&e.board, Some(&was))?;
    e.record(
        cx,
        "task.undrop",
        &t.id,
        side(&tasks, &was),
        side(&tasks, &t),
    )?;
    Ok(task_answer(shape(&Tasks::of(e), &t)))
}

fn side(tasks: &Tasks, t: &Task) -> String {
    shape(tasks, t).to_string()
}

pub(super) fn delete(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let tasks = Tasks::of(e);
    let ids = together(&tasks, input)?;
    let waiting = remove(e, cx, &ids)?;
    let purged = super::trash::expired(e, cx)?;
    let mut body = json!({"deleted": tasks.number_of(&ids[0])});
    if let Some(o) = body.as_object_mut() {
        if !purged.is_empty() {
            o.insert("purged".into(), json!(purged));
        }
        let also: Vec<u64> = ids[1..]
            .iter()
            .filter_map(|id| tasks.number_of(id))
            .collect();
        if !also.is_empty() {
            o.insert("also".into(), json!(also));
        }
        if !waiting.is_empty() {
            o.insert("was_blocking".into(), json!(tasks.numbers_of(&waiting)));
        }
    }
    Ok(Answer {
        shape: "Deleted",
        body,
    })
}
