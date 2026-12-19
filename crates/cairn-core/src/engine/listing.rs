//! What a listing keeps: filters, search, pages and counts; and what acts on all it keeps.

use super::focus::{held, let_go, ordered, rows};
use super::objectives::Objectives;
use super::task::{Tasks, label_scope, no, shape, task_answer, together};
use super::views::{self, View};
use super::{Answer, Context, Engine, In, Result};
use crate::catalog;
use crate::input::day::{self, Day, DayError};
use crate::input::{change, text};
use crate::model::label::{self, Pill};
use crate::model::task::Task;
use crate::model::words::{Column, Priority};
use crate::refusal::Reason;
use serde_json::{Value as J, json};
use std::collections::BTreeMap;

/// What a listing was told to keep; a filter never named keeps everything.
#[derive(Debug, Clone, Default)]
pub(super) struct Narrowing {
    pub(super) column: Option<Column>,
    pub(super) priority: Option<Priority>,
    pub(super) labels: Vec<Pill>,
    refs: Option<String>,
    pub(super) objectives: Vec<u64>,
    serving: Vec<Vec<u64>>,
    pub(super) due_before: Option<Day>,
    focus: Option<bool>,
    unblocked: bool,
    archived: bool,
    with_archived: bool,
    words: Vec<String>,
    narrows: bool,
}

fn reach(all: &Objectives, n: u64, itself: bool) -> Vec<u64> {
    let mut out = vec![n];
    if let (false, Ok(o)) = (itself, all.numbered(n)) {
        out.extend(all.below(o));
    }
    out
}

impl Narrowing {
    /// The filters a request names.
    pub(super) fn read(e: &Engine, input: &In) -> Result<Narrowing> {
        let mut n = Narrowing::default();
        if let Some(said) = input.text("column") {
            n.column = Some(Column::from_word(said).ok_or_else(|| no(Reason::NotAState, said))?);
        }
        if let Some(said) = input.text("priority") {
            n.priority =
                Some(Priority::from_word(said).ok_or_else(|| no(Reason::NotAPriority, said))?);
        }
        if let Some(said) = input.text("deadline-before") {
            let today = Day::of_ms(e.now_ms, &e.zone);
            n.due_before = Some(Day::read(said, today).map_err(|err| match err {
                DayError::NotADay => no(Reason::NotADay, said),
                DayError::NotFromToday => no(Reason::NotADayFromToday, said),
            })?);
        }
        if let Some(given) = input.list("label") {
            for said in change::listed(&given) {
                n.labels
                    .push(Pill::read(&said).map_err(|r| no(r, format!("{said:?}")))?);
            }
        }
        n.refs = input.text("ref").map(String::from);
        if let Some(words) = input.list("search") {
            n.words = words.into_iter().filter(|w| !w.trim().is_empty()).collect();
        }
        if let Some(given) = input.list("objective") {
            let all = Objectives::of(e);
            for said in change::listed(&given) {
                if said.trim().is_empty() {
                    continue;
                }
                let o = said
                    .trim()
                    .parse::<u64>()
                    .ok()
                    .filter(|o| *o > 0)
                    .ok_or_else(|| no(Reason::ObjectiveRequired, said.clone()))?;
                all.numbered(o)?;
                n.objectives.push(o);
            }
            n.objectives.sort_unstable();
            n.objectives.dedup();
            let itself = input.named("itself");
            n.serving = n
                .objectives
                .iter()
                .map(|o| reach(&all, *o, itself))
                .collect();
        }
        if input.named("focus") && input.named("no-focus") {
            return Err(no(
                Reason::FocusAndNot,
                "--focus and --no-focus keep nothing together: name one",
            ));
        }
        if input.named("focus") || input.named("no-focus") {
            n.focus = Some(input.named("focus"));
        }
        n.unblocked = input.named("unblocked");
        n.archived = input.named("archived");
        n.with_archived = input.named("with-archived");
        n.narrows = n.column.is_some()
            || n.priority.is_some()
            || n.due_before.is_some()
            || !n.labels.is_empty()
            || n.refs.is_some()
            || !n.words.is_empty()
            || !n.serving.is_empty()
            || n.focus.is_some()
            || n.unblocked
            || n.archived;
        Ok(n)
    }

    /// The filters a view holds, the objectives and labels still there.
    pub(super) fn of_view(e: &Engine, v: &View, objectives: &[u64], labels: &[Pill]) -> Narrowing {
        let all = Objectives::of(e);
        Narrowing {
            column: Column::from_word(&v.column),
            priority: Priority::from_word(&v.priority),
            labels: labels.to_vec(),
            refs: None,
            objectives: objectives.to_vec(),
            serving: objectives
                .iter()
                .map(|o| reach(&all, *o, v.itself))
                .collect(),
            due_before: Day::parse(&v.due_before),
            focus: match v.focus.as_str() {
                "in" => Some(true),
                "out" => Some(false),
                _ => None,
            },
            unblocked: v.unblocked,
            archived: v.archived,
            with_archived: v.with_archived,
            words: v.search.split_whitespace().map(String::from).collect(),
            narrows: true,
        }
    }

    /// Whether it keeps a task, given the focus of the person asking.
    pub(super) fn keeps(&self, tasks: &Tasks, focus: &[String], t: &Task) -> bool {
        let on_board = match (self.archived, self.with_archived) {
            (true, _) => t.archived,
            (false, true) => true,
            (false, false) => !t.archived,
        };
        let free = tasks.free(t);
        on_board
            && self.column.is_none_or(|c| t.column == c)
            && self.priority.is_none_or(|p| t.priority == p)
            && self.labels.iter().all(|p| p.keeps(&t.labels))
            && self.refs.as_ref().is_none_or(|r| {
                t.refs
                    .iter()
                    .any(|x| x == r || (r.ends_with(':') && x.starts_with(r.as_str())))
            })
            && self
                .serving
                .iter()
                .all(|s| t.objectives.iter().any(|o| s.contains(o)))
            && self
                .due_before
                .is_none_or(|d| t.deadline.is_some_and(|x| x <= d))
            && self.focus.is_none_or(|f| focus.contains(&t.id) == f)
            && (!self.unblocked || free && t.dropped.is_none())
            && (self.words.is_empty() || text::reaches(&said(t), &self.words))
    }
}

/// What a search reads of a task, the way it is shown.
fn said(t: &Task) -> Vec<String> {
    let mut out = vec![
        t.number.map(|n| n.to_string()).unwrap_or_default(),
        t.title.clone(),
        t.column.as_str().into(),
        t.priority.as_str().into(),
        t.description.clone(),
    ];
    out.extend(t.labels.iter().cloned());
    out.extend(t.refs.iter().cloned());
    out.extend(t.steps.iter().map(|s| s.title.clone()));
    out.push(t.reason.clone());
    out.extend(t.deadline.map(|d| d.to_string()));
    out.push(day::write_seconds(t.estimate));
    out.push(day::write_seconds(t.spent));
    out.retain(|s| !s.is_empty());
    out
}

fn fields(input: &In, action: &str) -> Result<Option<Vec<String>>> {
    let Some(asked) = input.list("fields") else {
        return Ok(None);
    };
    let known = catalog::find(action)
        .and_then(|a| a.args.iter().find(|x| x.name == "fields"))
        .map(|x| x.one_of)
        .unwrap_or_default();
    if asked.is_empty() {
        return Err(no(Reason::NotUnderstood, "fields: name at least one"));
    }
    for f in &asked {
        if !known.contains(&f.as_str()) {
            return Err(no(Reason::NotAField, format!("{f:?}")));
        }
    }
    Ok(Some(asked))
}

struct Page {
    asked: bool,
    limit: Option<usize>,
    offset: usize,
}

fn page(input: &In) -> Result<Page> {
    let whole = |name: &str, least: usize| -> Result<Option<usize>> {
        match input.text(name) {
            Some(said) => match said.trim().parse::<usize>() {
                Ok(n) if n >= least => Ok(Some(n)),
                _ => Err(no(Reason::NotUnderstood, format!("{name}: {said:?}"))),
            },
            None => Ok(None),
        }
    };
    let limit = whole("limit", 1)?;
    let offset = whole("offset", 0)?;
    Ok(Page {
        asked: limit.is_some() || offset.is_some(),
        limit,
        offset: offset.unwrap_or(0),
    })
}

impl Page {
    fn of<'a>(&self, kept: Vec<&'a Task>) -> Vec<&'a Task> {
        kept.into_iter()
            .skip(self.offset)
            .take(self.limit.unwrap_or(usize::MAX))
            .collect()
    }
}

fn picked(rows: Vec<J>, fields: &Option<Vec<String>>) -> Vec<J> {
    let Some(f) = fields else {
        return rows;
    };
    rows.into_iter()
        .map(|r| {
            let o: serde_json::Map<String, J> = f
                .iter()
                .filter_map(|k| r.get(k).map(|v| (k.clone(), v.clone())))
                .collect();
            J::Object(o)
        })
        .collect()
}

fn answer(
    e: &Engine,
    cx: &Context,
    tasks: &Tasks,
    kept: &[&Task],
    fields: &Option<Vec<String>>,
) -> J {
    let focus: Vec<String> = held(e, &cx.person)
        .unwrap_or_default()
        .into_iter()
        .map(|f| f.0)
        .filter(|id| kept.iter().any(|t| &t.id == id))
        .collect();
    json!({"tasks": picked(rows(e, cx, tasks, kept), fields), "in_focus": tasks.numbers_in_order(&focus)})
}

fn insert(body: &mut J, k: &str, v: J) {
    if let Some(o) = body.as_object_mut() {
        o.insert(k.into(), v);
    }
}

fn focus_of(e: &Engine, cx: &Context) -> Vec<String> {
    held(e, &cx.person)
        .unwrap_or_default()
        .into_iter()
        .map(|f| f.0)
        .collect()
}

pub(super) fn list(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let mut n = Narrowing::read(e, input)?;
    let fields = fields(input, "task.list")?;
    let mut numbers: Vec<u64> = vec![];
    for said in change::listed(&input.list("number").unwrap_or_default()) {
        match said.trim().parse::<u64>() {
            Ok(x) if x > 0 => {
                if !numbers.contains(&x) {
                    numbers.push(x);
                }
            }
            _ => return Err(no(Reason::NotUnderstood, format!("number: {said:?}"))),
        }
    }
    let blocker = match input.text("blocker") {
        Some(said) => Some(
            said.trim()
                .parse::<u64>()
                .ok()
                .filter(|x| *x > 0)
                .ok_or_else(|| no(Reason::BlockerRequired, said))?,
        ),
        None => None,
    };
    let page = page(input)?;
    let count = match input.text("count") {
        Some(by) if by == "column" || by == "label" => {
            if fields.is_some() || page.asked {
                return Err(no(
                    Reason::NotUnderstood,
                    "a count answers no row, so it takes no fields, limit or offset",
                ));
            }
            Some(by.to_string())
        }
        Some(by) => return Err(no(Reason::NotOneOf, format!("{by:?}: column, label"))),
        None => None,
    };
    if input.named("number") && !n.archived {
        n.with_archived = true;
    }
    let seen = match input.text("view") {
        Some(name) => Some(views::seen(e, name)?),
        None => None,
    };
    let occurrences = super::series::occurrences_in(e, input)?;
    let tasks = Tasks::of(e);
    let focus = focus_of(e, cx);
    let blocker_id = blocker.and_then(|b| tasks.id_of(b).ok());
    let base = |t: &Task| {
        n.keeps(&tasks, &focus, t)
            && seen
                .as_ref()
                .is_none_or(|s| !s.nothing && s.narrowing.keeps(&tasks, &focus, t))
            && occurrences.as_ref().is_none_or(|o| o.contains(&t.id))
            && blocker.is_none_or(|_| blocker_id.as_ref().is_some_and(|b| t.blockers.contains(b)))
            && (numbers.is_empty() || t.number.is_some_and(|x| numbers.contains(&x)))
    };
    let today = Day::of_ms(cx.now_ms, &cx.zone);
    let waits = |t: &Task| t.back().is_some_and(|b| b > today);
    let waiting = input.named("waiting");
    let kept = ordered(&tasks, |t| {
        base(t) && (!numbers.is_empty() || waits(t) == waiting)
    });
    let mut away: BTreeMap<Column, (usize, Day)> = BTreeMap::new();
    if numbers.is_empty() && !waiting {
        for t in ordered(&tasks, |t| base(t) && waits(t)) {
            let back = t.back().unwrap_or(today);
            let e = away.entry(t.column).or_insert((0, back));
            e.0 += 1;
            e.1 = e.1.min(back);
        }
    }
    let unknown: Vec<u64> = numbers
        .iter()
        .filter(|x| tasks.numbered(**x).is_err())
        .copied()
        .collect();
    let total = kept.len();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let shown = match &count {
        Some(by) => {
            for t in &kept {
                let groups = match by.as_str() {
                    "column" => vec![t.column.as_str().to_string()],
                    _ => t.labels.clone(),
                };
                for g in groups {
                    *counts.entry(g).or_default() += 1;
                }
            }
            vec![]
        }
        None => page.of(kept.clone()),
    };
    let mut body = answer(e, cx, &tasks, &shown, &fields);
    if count.is_some() || page.asked {
        insert(&mut body, "total", json!(total));
    }
    if count.is_some() {
        insert(&mut body, "counts", json!(counts));
    }
    if !unknown.is_empty() {
        insert(&mut body, "unknown", json!(unknown));
    }
    if !away.is_empty() {
        let away: Vec<J> = away
            .iter()
            .map(|(c, (n, back))| json!({"column": c.as_str(), "count": n, "back": back.to_string()}))
            .collect();
        insert(&mut body, "waiting", json!(away));
    }
    if let Some(s) = seen {
        insert(&mut body, "view", json!(s.name));
        if !s.lost.is_empty() {
            insert(&mut body, "gone", json!(s.lost));
        }
        if count.is_none() {
            insert(&mut body, "outside", views::outside(&tasks, &shown));
        }
    }
    Ok(Answer {
        shape: "Tasks",
        body,
    })
}

pub(super) fn search(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let named: Vec<String> = input.list("named").unwrap_or_default();
    if named.iter().all(|w| w.trim().is_empty()) {
        return Err(no(
            Reason::NothingToLookFor,
            "search: there is nothing to look for",
        ));
    }
    let n = Narrowing::read(e, input)?;
    let fields = fields(input, "task.search")?;
    let page = page(input)?;
    let tasks = Tasks::of(e);
    let focus = focus_of(e, cx);
    let any = input.named("any");
    let one = |t: &Task, w: &String| text::reaches(&said(t), std::slice::from_ref(w));
    let kept = ordered(&tasks, |t| {
        n.keeps(&tasks, &focus, t)
            && match any {
                true => named.iter().any(|w| one(t, w)),
                false => text::reaches(&said(t), &named),
            }
    });
    let total = kept.len();
    let shown = page.of(kept);
    let mut body = answer(e, cx, &tasks, &shown, &fields);
    if page.asked {
        insert(&mut body, "total", json!(total));
    }
    if any {
        let matched: BTreeMap<&String, Vec<u64>> = named
            .iter()
            .map(|w| {
                let hit = shown.iter().filter(|t| one(t, w)).filter_map(|t| t.number);
                (w, hit.collect())
            })
            .collect();
        insert(&mut body, "matched", json!(matched));
    }
    Ok(Answer {
        shape: "Tasks",
        body,
    })
}

fn put_away(e: &mut Engine, cx: &Context, tasks: &Tasks, was: &Task, away: bool) -> Result<Task> {
    let mut t = was.clone();
    t.archived = away;
    t.write(&e.board, Some(was))?;
    if away {
        let_go(e, cx, &t.id)?;
    }
    let action = if away {
        "task.archive"
    } else {
        "task.unarchive"
    };
    e.record(
        cx,
        action,
        &t.id,
        shape(tasks, was).to_string(),
        shape(tasks, &t).to_string(),
    )?;
    Ok(t)
}

pub(super) fn archive(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let tasks = Tasks::of(e);
    if input.named("number") {
        let ids = together(&tasks, input)?;
        let chosen: Vec<Task> = ids
            .iter()
            .filter_map(|id| tasks.0.iter().find(|t| &t.id == id).cloned())
            .collect();
        if let Some(t) = chosen.iter().find(|t| t.archived) {
            return Err(no(
                Reason::AlreadyArchived,
                t.number.unwrap_or(0).to_string(),
            ));
        }
        let mut first = None;
        for was in &chosen {
            let t = put_away(e, cx, &tasks, was, true)?;
            first.get_or_insert(t);
        }
        let task = first.map(|t| shape(&tasks, &t)).unwrap_or_default();
        return Ok(Answer {
            shape: "Swept",
            body: json!({"archived": chosen.len(), "task": task}),
        });
    }
    if input.named("also") {
        return Err(no(
            Reason::AlsoWithoutNumber,
            "--also names tasks beside a number, and no number was given",
        ));
    }
    let n = Narrowing::read(e, input)?;
    if !n.narrows {
        return Err(no(
            Reason::NothingToArchive,
            "archiving needs a number or something to narrow by",
        ));
    }
    let focus = focus_of(e, cx);
    let found: Vec<Task> = tasks
        .0
        .iter()
        .filter(|t| !t.archived && n.keeps(&tasks, &focus, t))
        .cloned()
        .collect();
    for was in &found {
        put_away(e, cx, &tasks, was, true)?;
    }
    Ok(Answer {
        shape: "Swept",
        body: json!({"archived": found.len()}),
    })
}

pub(super) fn unarchive(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let tasks = Tasks::of(e);
    let n = input.number("number")?.unwrap_or(0);
    let was = tasks.numbered(n)?.clone();
    if !was.archived {
        return Err(no(Reason::NotArchived, n.to_string()));
    }
    let t = put_away(e, cx, &tasks, &was, false)?;
    Ok(task_answer(shape(&tasks, &t)))
}

pub(super) fn label(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let said = input.text("put").unwrap_or_default();
    let name = label::named(said).map_err(|r| no(r, format!("{said:?}")))?;
    let n = Narrowing::read(e, input)?;
    if !n.narrows {
        return Err(no(
            Reason::NothingToLabel,
            "labelling needs something to narrow by",
        ));
    }
    if label_scope(e, &name) == "objectives" {
        return Err(no(Reason::LabelOutOfScope, name));
    }
    let tasks = Tasks::of(e);
    let focus = focus_of(e, cx);
    let found: Vec<Task> = tasks
        .0
        .iter()
        .filter(|t| n.keeps(&tasks, &focus, t))
        .cloned()
        .collect();
    for was in &found {
        if was.labels.contains(&name) {
            continue;
        }
        let mut t = was.clone();
        t.labels.push(name.clone());
        t.labels.sort();
        t.write(&e.board, Some(was))?;
        e.record(
            cx,
            "task.edit",
            &t.id,
            shape(&tasks, was).to_string(),
            shape(&tasks, &t).to_string(),
        )?;
    }
    Ok(Answer {
        shape: "Labelled",
        body: json!({"labelled": found.len()}),
    })
}

/// Archives the done tasks put in done before the period under way began.
/// Moves each task in backlog whose deadline is today into todo, while the board says so; a move by hand that day wins.
pub(super) fn bring_due(e: &mut Engine, cx: &Context) -> Result<()> {
    if super::settings::value(e, "time.todo") != "true" {
        return Ok(());
    }
    let today = Day::of_ms(cx.now_ms, &cx.zone);
    let due: Vec<Task> = Tasks::of(e)
        .0
        .into_iter()
        .filter(|t| !t.archived && t.column == Column::Backlog && t.deadline == Some(today))
        .filter(|t| {
            t.column_since_ms == t.created_ms || Day::of_ms(t.column_since_ms, &cx.zone) < today
        })
        .collect();
    for was in &due {
        let tasks = Tasks::of(e);
        let mut t = was.clone();
        t.column = Column::Todo;
        t.rank = tasks.last_rank(Column::Todo, &t.id);
        t.column_since_ms = cx.now_ms;
        t.write(&e.board, Some(was))?;
        let (before, after) = (shape(&tasks, was), shape(&tasks, &t));
        e.record(
            cx,
            "task.edit",
            &t.id,
            before.to_string(),
            after.to_string(),
        )?;
    }
    Ok(())
}

pub(super) fn sweep(e: &mut Engine, cx: &Context) -> Result<()> {
    let Some(start) = Day::parse(&super::settings::value(e, "archive.start")) else {
        return Ok(());
    };
    let days: i64 = super::settings::value(e, "archive.days")
        .parse()
        .unwrap_or(14);
    let today = Day::of_ms(cx.now_ms, &cx.zone);
    if days < 1 || today < start {
        return Ok(());
    }
    let begun = start.plus(start.days_until(today) / days * days);
    let before = begun.start_ms(&cx.zone);
    let tasks = Tasks::of(e);
    let done: Vec<Task> = tasks
        .0
        .iter()
        .filter(|t| !t.archived && t.column == Column::Done && t.column_since_ms < before)
        .cloned()
        .collect();
    for was in &done {
        put_away(e, cx, &tasks, was, true)?;
    }
    Ok(())
}
