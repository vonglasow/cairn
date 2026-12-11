//! The objectives of a board: a tree, waits, progress and deletion.

use super::task::{Tasks, Words, duration, label_scope, no, numbers_of, prose, title};
use super::{Answer, Context, Engine, In, Result};
use crate::input::change::{self, Replace, SetChange};
use crate::input::day::{self, Day, DayError};
use crate::input::text;
use crate::model::label;
use crate::model::objective::Objective;
use crate::model::task::Task;
use crate::model::words::{Column, ObjectiveState, Priority};
use crate::numbers::{self, Number};
use crate::refusal::Reason;
use loro::{TreeID, TreeParentId};
use serde_json::{Value as J, json};
use std::collections::BTreeSet;

/// The objectives of a board, read once for one request.
pub(super) struct Objectives(pub(super) Vec<Objective>);

impl Objectives {
    pub(super) fn of(e: &Engine) -> Objectives {
        Objectives(Objective::all(&e.board))
    }

    pub(super) fn numbered(&self, n: u64) -> Result<&Objective> {
        self.0
            .iter()
            .find(|o| o.number == Some(n))
            .ok_or_else(|| no(Reason::NoSuchObjective, n.to_string()))
    }

    fn by_id(&self, id: TreeID) -> Option<&Objective> {
        self.0.iter().find(|o| o.id == id)
    }

    fn number_of(&self, id: TreeID) -> Option<u64> {
        self.by_id(id)?.number
    }

    pub(super) fn parent_of(&self, n: u64) -> Option<u64> {
        let o = self.0.iter().find(|o| o.number == Some(n))?;
        self.number_of(o.parent?)
    }

    pub(super) fn children(&self, o: &Objective) -> Vec<&Objective> {
        self.0.iter().filter(|c| c.parent == Some(o.id)).collect()
    }

    /// The objectives above `n`, its parent first.
    pub(super) fn above(&self, n: u64) -> Vec<u64> {
        let mut out: Vec<u64> = vec![];
        let mut at = self.parent_of(n);
        while let Some(p) = at.filter(|p| *p != n && !out.contains(p)) {
            out.push(p);
            at = self.parent_of(p);
        }
        out
    }

    /// The objectives under `o`, at any depth.
    pub(super) fn below(&self, o: &Objective) -> Vec<u64> {
        let mut out: Vec<&Objective> = self.children(o);
        let mut at = 0;
        while let Some(c) = out.get(at).copied() {
            out.extend(self.children(c).into_iter().filter(|x| x.id != o.id));
            at += 1;
        }
        out.iter().filter_map(|c| c.number).collect()
    }

    /// What a task serving `served` counts in: each, and every objective above each.
    pub(super) fn counted(&self, served: &[u64]) -> Vec<u64> {
        let mut out = served.to_vec();
        for n in served {
            for p in self.above(*n) {
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        out
    }

    /// A task serves an objective and one under it at once: refused.
    pub(super) fn counted_once(&self, served: &[u64]) -> Result<()> {
        match served
            .iter()
            .find(|n| self.above(**n).iter().any(|p| served.contains(p)))
        {
            Some(n) => Err(no(Reason::CountedTwice, n.to_string())),
            None => Ok(()),
        }
    }

    /// `#n title`, as an objective is named.
    pub(super) fn named(&self, n: u64) -> String {
        let title = self.numbered(n).map(|o| o.title.as_str()).unwrap_or("");
        format!("#{n} {title}")
    }

    /// Each objective a task counts in, waiting on one not reached.
    pub(super) fn unmet(&self, served: &[u64]) -> Vec<String> {
        let mut counted = self.counted(served);
        counted.sort_unstable();
        let mut said = vec![];
        for n in counted {
            let Ok(o) = self.numbered(n) else { continue };
            for on in &o.waits_on {
                if self
                    .numbered(*on)
                    .is_ok_and(|w| w.state != ObjectiveState::Reached)
                {
                    said.push(format!(
                        "{} waits on {}, not reached",
                        self.named(n),
                        self.named(*on)
                    ));
                }
            }
        }
        said
    }

    /// Whether an objective a task serves is past its deadline, neither reached nor dropped.
    pub(super) fn late(&self, served: &[u64], today: Day) -> bool {
        served.iter().any(|n| {
            self.numbered(*n).is_ok_and(|o| {
                o.deadline.is_some_and(|d| d < today)
                    && matches!(o.state, ObjectiveState::Active | ObjectiveState::OnHold)
            })
        })
    }

    /// Each objective a task serves, written under every objective above it: `Top › Parent › Objective`.
    pub(super) fn serves(&self, served: &[u64]) -> Vec<String> {
        served
            .iter()
            .filter_map(|n| {
                let o = self.numbered(*n).ok()?;
                let mut path: Vec<&str> = self
                    .above(*n)
                    .iter()
                    .rev()
                    .filter_map(|p| self.numbered(*p).ok())
                    .map(|p| p.title.as_str())
                    .collect();
                path.push(&o.title);
                Some(path.join(" › "))
            })
            .collect()
    }
}

fn waits_on_itself(all: &Objectives, o: &Objective) -> bool {
    let Some(me) = o.number else { return false };
    let mut seen = BTreeSet::new();
    let mut waiting = o.waits_on.clone();
    while let Some(at) = waiting.pop() {
        if at == me {
            return true;
        }
        if seen.insert(at)
            && let Ok(next) = all.numbered(at)
        {
            waiting.extend(&next.waits_on);
        }
    }
    false
}

fn tally(tasks: &[&Task]) -> J {
    let total = tasks.len();
    let done = tasks.iter().filter(|t| t.column == Column::Done).count();
    let steps: usize = tasks.iter().map(|t| t.steps.len()).sum();
    let steps_done: usize = tasks
        .iter()
        .map(|t| t.steps.iter().filter(|s| s.done).count())
        .sum();
    if total + steps == 0 {
        return J::Null;
    }
    let mut p = json!({"percent": super::task::percent(done + steps_done, total + steps)});
    if let Some(o) = p.as_object_mut() {
        if total > 0 {
            o.insert("tasks".into(), json!({"total": total, "done": done}));
        }
        if steps > 0 {
            o.insert("steps".into(), json!({"total": steps, "done": steps_done}));
        }
    }
    p
}

fn row(all: &Objectives, tasks: &Tasks, o: &Objective, under: Option<&[&Task]>) -> J {
    let n = o.number.unwrap_or(0);
    let counting: Vec<&Task> = tasks
        .0
        .iter()
        .filter(|t| all.counted(&t.objectives).contains(&n))
        .collect();
    let spent: u64 = counting.iter().map(|t| t.spent).sum();
    let under = under.unwrap_or(&[]);
    let mut waited: Vec<u64> = all
        .0
        .iter()
        .filter(|w| w.waits_on.contains(&n))
        .filter_map(|w| w.number)
        .collect();
    waited.sort_unstable();
    json!({
        "number": o.number,
        "title": o.title,
        "state": o.state.as_str(),
        "priority": o.priority.as_str(),
        "description": o.description,
        "labels": o.labels,
        "deadline": o.deadline.map(|d| d.to_string()).unwrap_or_default(),
        "estimate": day::write_seconds(o.estimate),
        "tasks": under.iter().filter_map(|t| t.number).collect::<Vec<_>>(),
        "progress": tally(&counting.iter().copied().filter(|t| t.dropped.is_none()).collect::<Vec<_>>()),
        "time_spent": day::write_seconds(spent),
        "left": under.iter().filter(|t| !t.archived && t.column != Column::Done).filter_map(|t| t.number).collect::<Vec<_>>(),
        "parent": o.parent.and_then(|p| all.number_of(p)),
        "children": all.children(o).iter().filter_map(|c| c.number).collect::<Vec<_>>(),
        "waits_on": o.waits_on,
        "waited_on_by": waited,
    })
}

fn all_reached(all: &Objectives, o: &Objective) -> bool {
    let children = all.children(o);
    !children.is_empty()
        && o.state != ObjectiveState::Reached
        && children.iter().all(|c| c.state == ObjectiveState::Reached)
}

pub(super) fn shown(e: &Engine, n: u64, was: Option<&Objective>) -> Result<Answer> {
    let all = Objectives::of(e);
    let tasks = Tasks::of(e);
    let o = all.numbered(n)?;
    let reach: Vec<u64> = std::iter::once(n).chain(all.below(o)).collect();
    let under = super::focus::ordered(&tasks, |t| t.objectives.iter().any(|s| reach.contains(s)));
    let mut body = row(&all, &tasks, o, Some(&under));
    let reached_now = o.state == ObjectiveState::Reached
        && was.is_none_or(|w| w.state != ObjectiveState::Reached);
    let parent = o.parent.and_then(|p| all.by_id(p));
    let proposed = match parent {
        Some(p) if reached_now && all_reached(&all, p) => p.number,
        _ if all_reached(&all, o) => o.number,
        _ => None,
    };
    if let Some(b) = body.as_object_mut() {
        let counting: Vec<&str> = tasks
            .0
            .iter()
            .filter(|t| all.counted(&t.objectives).contains(&n))
            .map(|t| t.id.as_str())
            .collect();
        b.insert(
            "time_by_person".into(),
            super::time::by_person(e, &counting),
        );
        if let Some(p) = proposed {
            b.insert("proposed_reached".into(), json!(p));
        }
        if let Some(w) = was {
            let added: Vec<&String> = o.labels.iter().filter(|l| !w.labels.contains(l)).collect();
            let gone: Vec<&String> = w.labels.iter().filter(|l| !o.labels.contains(l)).collect();
            if !added.is_empty() {
                b.insert("added".into(), json!({"labels": added}));
            }
            if !gone.is_empty() {
                b.insert("taken_off".into(), json!({"labels": gone}));
            }
        }
    }
    Ok(Answer {
        shape: "ObjectiveRow",
        body,
    })
}

fn parent_named(all: &Objectives, said: &str) -> Result<Option<TreeID>> {
    let s = said.trim();
    if s.is_empty() || s == "none" {
        return Ok(None);
    }
    match s.parse::<u64>() {
        Ok(n) if n > 0 => Ok(Some(all.numbered(n)?.id)),
        _ => Err(no(Reason::ObjectiveRequired, said)),
    }
}

/// Whether `o` may sit under `parent`: never under itself or one under it, no task counted twice.
fn may_hang(all: &Objectives, tasks: &Tasks, o: &Objective, parent: Option<TreeID>) -> Result<()> {
    let Some(p) = parent.and_then(|p| all.by_id(p)) else {
        return Ok(());
    };
    if p.id == o.id || p.number.is_some_and(|n| all.below(o).contains(&n)) {
        return Err(no(Reason::ObjectiveUnderItself, ""));
    }
    let Some(n) = o.number else { return Ok(()) };
    let mut moved = Objectives(all.0.clone());
    if let Some(x) = moved.0.iter_mut().find(|x| x.id == o.id) {
        x.parent = Some(p.id);
    }
    for t in tasks.0.iter().filter(|t| t.objectives.contains(&n)) {
        moved.counted_once(&t.objectives)?;
    }
    Ok(())
}

fn apply(
    e: &Engine,
    all: &Objectives,
    o: &mut Objective,
    input: &In,
    cx: &Context,
    at_creation: bool,
) -> Result<()> {
    let before = o.clone();
    if let Some(said) = input.text("title") {
        o.title = title(said)?;
    }
    if let Some(said) = input.text("desc") {
        o.description = prose(said)?;
    }
    if input.named("replace") || input.named("by") {
        let (Some(old), Some(by)) = (input.text("replace"), input.text("by")) else {
            return Err(no(Reason::ReplaceAlone, ""));
        };
        if input.named("desc") {
            return Err(no(Reason::DescriptionBothWays, ""));
        }
        let said = change::replace_once(&o.description, old, by).map_err(|e| match e {
            Replace::Nowhere => no(Reason::ReplacedNowhere, format!("{old:?}")),
            Replace::MoreThanOnce(n) => no(Reason::ReplacedMoreThanOnce, format!("{old:?} {n}")),
        })?;
        o.description = prose(&said)?;
    }
    if let Some(said) = input.text("state") {
        o.state = match said {
            "" => ObjectiveState::Active,
            s => ObjectiveState::from_word(s).ok_or_else(|| no(Reason::NotAnObjectiveState, s))?,
        };
    }
    if let Some(said) = input.text("priority") {
        o.priority = Priority::from_word(said).ok_or_else(|| no(Reason::NotAPriority, said))?;
    }
    if let Some(given) = input.list("label") {
        let c = SetChange::parse(&given, |_, v| label::named(v), Reason::LabelsBothWays)
            .map_err(|r| no(r, ""))?;
        if at_creation && c.signed() {
            return Err(no(Reason::LabelSignAtCreation, ""));
        }
        let set: BTreeSet<String> = c.apply(&o.labels).into_iter().collect();
        o.labels = set.into_iter().collect();
    }
    if let Some(said) = input.text("deadline") {
        o.deadline = match said {
            "" => None,
            _ => Some(
                Day::read(said, Day::of_ms(cx.now_ms, &cx.zone)).map_err(|e| match e {
                    DayError::NotADay => no(Reason::NotADay, said),
                    DayError::NotFromToday => no(Reason::NotADayFromToday, said),
                })?,
            ),
        };
    }
    if let Some(said) = input.text("estimate") {
        o.estimate = duration(said)?;
    }
    if let Some(said) = input.text("parent") {
        o.parent = parent_named(all, said)?;
    }
    if let Some(given) = input.list("waits-on") {
        let w = Words {
            required: Reason::WaitsOnRequired,
            both_ways: Reason::WaitsOnBothWays,
            sign_at_creation: Reason::WaitsOnSignAtBirth,
        };
        o.waits_on = numbers_of(&given, &o.waits_on, at_creation, w)?;
    }
    for name in o.labels.iter().filter(|l| !before.labels.contains(l)) {
        if label_scope(e, name) == "tasks" {
            return Err(no(Reason::LabelOutOfScope, name.clone()));
        }
    }
    if o.parent != before.parent || at_creation {
        may_hang(all, &Tasks::of(e), o, o.parent)?;
    }
    for n in &o.waits_on {
        all.numbered(*n)?;
    }
    let mut seen = Objectives(all.0.clone());
    match seen.0.iter_mut().find(|x| x.id == o.id) {
        Some(x) => *x = o.clone(),
        None => seen.0.push(o.clone()),
    }
    if o.number.is_some_and(|n| o.waits_on.contains(&n)) || waits_on_itself(&seen, o) {
        return Err(no(Reason::WaitsOnItself, ""));
    }
    Ok(())
}

fn parent_id(p: Option<TreeID>) -> TreeParentId {
    match p {
        Some(id) => TreeParentId::Node(id),
        None => TreeParentId::Root,
    }
}

fn record(
    e: &mut Engine,
    cx: &Context,
    action: &str,
    id: TreeID,
    before: String,
    after: String,
) -> Result<()> {
    e.record(cx, action, &id.to_string(), before, after)
}

pub(super) fn new(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let all = Objectives::of(e);
    let probe = TreeID::new(u64::MAX, 0);
    let mut o = Objective::new(probe);
    o.title = title(input.text("title").unwrap_or_default())?;
    apply(e, &all, &mut o, input, cx, true)?;
    let tree = e.board.objectives();
    o.id = tree.create(parent_id(o.parent))?;
    o.number = match numbers::take(&e.board, &format!("{}/objective", e.device))? {
        Number::Given(n) => Some(n),
        Number::Pending => None,
    };
    o.write(&e.board, None)?;
    let after = shown(e, o.number.unwrap_or(0), None)?;
    record(
        e,
        cx,
        "objective.new",
        o.id,
        String::new(),
        after.body.to_string(),
    )?;
    Ok(after)
}

pub(super) fn show(e: &mut Engine, input: &In) -> Result<Answer> {
    let n = input.number("number")?.unwrap_or(0);
    let now = Objectives::of(e).numbered(n)?.clone();
    let mut a = shown(e, n, Some(&now))?;
    if let (Some(notes), Some(o)) = (&e.notes, a.body.as_object_mut()) {
        o.insert("notes".into(), json!(format!("{notes}/objectives/{n}")));
    }
    Ok(a)
}

pub(super) fn edit(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let fields = [
        "title", "desc", "state", "priority", "label", "deadline", "estimate", "parent",
        "waits-on", "replace", "by",
    ];
    if !fields.iter().any(|f| input.named(f)) {
        return Err(no(Reason::NothingToChange, ""));
    }
    let all = Objectives::of(e);
    let n = input.number("number")?.unwrap_or(0);
    let was = all.numbered(n)?.clone();
    let mut o = was.clone();
    apply(e, &all, &mut o, input, cx, false)?;
    o.write(&e.board, Some(&was))?;
    if o.parent != was.parent {
        e.board.objectives().mov(o.id, parent_id(o.parent))?;
    }
    let before = shown(e, n, None)?.body.to_string();
    let after = shown(e, n, Some(&was))?;
    record(
        e,
        cx,
        "objective.edit",
        o.id,
        before,
        after.body.to_string(),
    )?;
    Ok(after)
}

fn listing(e: &Engine, keep: impl Fn(&Objective) -> bool) -> Answer {
    let all = Objectives::of(e);
    let tasks = Tasks::of(e);
    let rows: Vec<J> = all
        .0
        .iter()
        .filter(|o| keep(o))
        .map(|o| row(&all, &tasks, o, None))
        .collect();
    Answer {
        shape: "ObjectivesListed",
        body: json!({ "objectives": rows }),
    }
}

pub(super) fn list(e: &mut Engine, input: &In) -> Result<Answer> {
    let state = match input.text("state") {
        Some(s) => {
            Some(ObjectiveState::from_word(s).ok_or_else(|| no(Reason::NotAnObjectiveState, s))?)
        }
        None => None,
    };
    let priority = match input.text("priority") {
        Some(s) => Some(Priority::from_word(s).ok_or_else(|| no(Reason::NotAPriority, s))?),
        None => None,
    };
    let labels = input
        .list("label")
        .unwrap_or_default()
        .iter()
        .map(|l| label::named(l).map_err(|r| no(r, l.as_str())))
        .collect::<Result<Vec<_>>>()?;
    Ok(listing(e, |o| {
        state.is_none_or(|s| o.state == s)
            && priority.is_none_or(|p| o.priority == p)
            && labels.iter().all(|l| o.labels.contains(l))
    }))
}

/// Everything a search looks in, read the way a person reads it.
fn said(o: &Objective) -> Vec<String> {
    let mut out = vec![
        o.number.unwrap_or(0).to_string(),
        o.title.clone(),
        o.state.as_str().into(),
        o.priority.as_str().into(),
        o.description.clone(),
    ];
    out.extend(o.labels.iter().cloned());
    out.extend(o.deadline.map(|d| d.to_string()));
    out.push(day::write_seconds(o.estimate));
    out
}

pub(super) fn search(e: &mut Engine, input: &In) -> Result<Answer> {
    let named = input.list("named").unwrap_or_default();
    Ok(listing(e, |o| text::reaches(&said(o), &named)))
}

pub(super) fn move_(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let all = Objectives::of(e);
    let n = input.number("number")?.unwrap_or(0);
    let was = all.numbered(n)?.clone();
    let mut parent = was.parent;
    if let Some(said) = input.text("parent") {
        parent = parent_named(&all, said)?;
    }
    let mut behind = None;
    if let Some(after) = input.number("after")? {
        if after == n {
            return Err(no(Reason::ObjectiveNowhereToGo, ""));
        }
        let b = all.numbered(after)?;
        if input.named("parent") && b.parent != parent {
            return Err(no(Reason::ObjectiveParentAndAfter, ""));
        }
        parent = b.parent;
        behind = Some(b.id);
    }
    if parent != was.parent {
        may_hang(&all, &Tasks::of(e), &was, parent)?;
    }
    let tree = e.board.objectives();
    match behind {
        Some(b) => tree.mov_after(was.id, b)?,
        None if input.named("first") => tree.mov_to(was.id, parent_id(parent), 0)?,
        None => {
            let siblings = tree.children(parent_id(parent)).unwrap_or_default();
            let last = siblings.iter().filter(|s| **s != was.id).count();
            tree.mov_to(was.id, parent_id(parent), last)?
        }
    }
    record(
        e,
        cx,
        "objective.move",
        was.id,
        String::new(),
        String::new(),
    )?;
    Ok(listing(e, |_| true))
}

pub(super) fn delete(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let all = Objectives::of(e);
    let mut numbers = vec![input.number("number")?.unwrap_or(0)];
    for said in input.list("also").unwrap_or_default() {
        for piece in change::listed(&[said]) {
            match piece.trim().parse::<u64>() {
                Ok(n) if n > 0 && !numbers.contains(&n) => numbers.push(n),
                Ok(n) if n > 0 => {}
                _ => return Err(no(Reason::NotUnderstood, format!("also: {piece:?}"))),
            }
        }
    }
    for n in &numbers {
        all.numbered(*n)?;
    }
    let choice = |arg: &str, ok: [&str; 2]| -> Result<Option<String>> {
        match input.text(arg) {
            Some(s) if ok.contains(&s) => Ok(Some(s.to_string())),
            Some(s) => Err(no(Reason::NotOneOf, format!("--{arg} {s}"))),
            None => Ok(None),
        }
    };
    let subs = choice("sub-objectives", ["keep", "delete"])?;
    let tasks_go = choice("tasks", ["detach", "delete"])?;
    let views_go = choice("views", ["off", "delete"])?;
    let read = |arg: &str| -> Result<Vec<u64>> {
        let mut out = vec![];
        for raw in change::listed(&input.list(arg).unwrap_or_default()) {
            match raw.trim().parse::<u64>() {
                Ok(n) => out.push(n),
                Err(_) => return Err(no(Reason::ObjectiveRequired, raw)),
            }
        }
        Ok(out)
    };
    let (keep, delete) = (read("keep")?, read("delete")?);
    for c in keep.iter().chain(&delete) {
        let held = all.parent_of(*c).is_some_and(|p| numbers.contains(&p));
        if !held || keep.contains(c) && delete.contains(c) {
            return Err(no(Reason::NotASubObjective, c.to_string()));
        }
    }
    let mut goners = numbers.clone();
    let (mut kept, mut gone, mut undecided) = (vec![], vec![], vec![]);
    for n in &numbers {
        let o = all.numbered(*n)?;
        for c in all.children(o).iter().filter_map(|c| c.number) {
            if numbers.contains(&c) {
                continue;
            }
            if keep.contains(&c) || !delete.contains(&c) && subs.as_deref() == Some("keep") {
                kept.push(c);
            } else if delete.contains(&c) || subs.as_deref() == Some("delete") {
                let under = all.below(all.numbered(c)?);
                goners.extend(std::iter::once(c).chain(under.iter().copied()));
                gone.extend(std::iter::once(c).chain(under));
            } else {
                undecided.push(c);
            }
        }
    }
    let tasks = Tasks::of(e);
    let touched: Vec<Task> = tasks
        .0
        .iter()
        .filter(|t| t.objectives.iter().any(|o| goners.contains(o)))
        .cloned()
        .collect();
    if !undecided.is_empty() {
        return Err(no(
            Reason::ObjectiveHoldsSubObjectives,
            numbers[0].to_string(),
        ));
    }
    if !touched.is_empty() && tasks_go.is_none() {
        return Err(no(Reason::ObjectiveCarriesTasks, numbers[0].to_string()));
    }
    if views_go.is_none() && super::views::naming(e, &goners) {
        return Err(no(Reason::ObjectiveNamedByAView, numbers[0].to_string()));
    }
    if let Some(how) = &views_go {
        super::views::unview(e, &goners, how)?;
    }
    let tree = e.board.objectives();
    for c in &kept {
        tree.mov(all.numbered(*c)?.id, TreeParentId::Root)?;
    }
    let (mut detached, mut deleted) = (vec![], vec![]);
    for was in &touched {
        let n = was.number.unwrap_or(0);
        if tasks_go.as_deref() == Some("delete") {
            super::task::remove(e, cx, std::slice::from_ref(&was.id))?;
            deleted.push(n);
            continue;
        }
        let mut t = was.clone();
        t.objectives.retain(|o| !goners.contains(o));
        t.write(&e.board, Some(was))?;
        e.record(cx, "task.edit", &t.id, String::new(), String::new())?;
        detached.push(n);
    }
    for g in &goners {
        let id = all.numbered(*g)?.id;
        tree.delete(id)?;
        record(e, cx, "objective.delete", id, String::new(), String::new())?;
    }
    let mut body = json!({"deleted": numbers[0]});
    if let Some(b) = body.as_object_mut() {
        for (k, v) in [
            ("also", numbers[1..].to_vec()),
            ("kept", kept),
            ("sub_objectives_deleted", gone),
            ("detached", detached),
            ("tasks_deleted", deleted),
        ] {
            if !v.is_empty() {
                b.insert(k.into(), json!(v));
            }
        }
    }
    Ok(Answer {
        shape: "Deleted",
        body,
    })
}
