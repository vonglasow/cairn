//! Views: filters kept under a name, in a place, shared by the board.

use super::listing::Narrowing;
use super::objectives::{self, Objectives};
use super::task::{Tasks, no, title};
use super::{Answer, Context, Engine, In, Result};
use crate::doc::Board;
use crate::model::label::{self, Pill};
use crate::model::task::Task;
use crate::model::words::Column;
use crate::refusal::Reason;
use loro::{LoroMap, ValueOrContainer};
use serde_json::{Value as J, json};

/// A view: its name and the filters it holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct View {
    pub(super) name: String,
    pub(super) column: String,
    pub(super) priority: String,
    pub(super) due_before: String,
    pub(super) focus: String,
    pub(super) search: String,
    pub(super) objectives: Vec<u64>,
    pub(super) labels: Vec<String>,
    pub(super) itself: bool,
    pub(super) archived: bool,
    pub(super) with_archived: bool,
    pub(super) unblocked: bool,
}

const TEXTS: [&str; 6] = [
    "name",
    "column",
    "priority",
    "due_before",
    "focus",
    "search",
];
const FLAGS: [&str; 4] = ["itself", "archived", "with_archived", "unblocked"];

impl View {
    fn texts(&mut self) -> [&mut String; 6] {
        [
            &mut self.name,
            &mut self.column,
            &mut self.priority,
            &mut self.due_before,
            &mut self.focus,
            &mut self.search,
        ]
    }

    fn flags(&mut self) -> [&mut bool; 4] {
        [
            &mut self.itself,
            &mut self.archived,
            &mut self.with_archived,
            &mut self.unblocked,
        ]
    }

    fn read(m: &LoroMap) -> View {
        let mut v = View::default();
        for (k, into) in TEXTS.iter().zip(v.texts()) {
            *into = Board::str(m, k).unwrap_or_default();
        }
        for (k, into) in FLAGS.iter().zip(v.flags()) {
            *into = Board::bool(m, k);
        }
        let said = |k| Board::str(m, k).unwrap_or_default();
        v.labels = said("labels")
            .split('\n')
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect();
        v.objectives = said("objectives")
            .split(',')
            .filter_map(|s| s.parse().ok())
            .collect();
        v
    }

    fn write(&self, m: &LoroMap) -> Result<()> {
        let mut v = self.clone();
        for (k, now) in TEXTS.iter().zip(v.texts()) {
            m.insert(k, now.as_str())?;
        }
        for (k, now) in FLAGS.iter().zip(v.flags()) {
            m.insert(k, *now)?;
        }
        m.insert("labels", self.labels.join("\n"))?;
        let numbers: Vec<String> = self.objectives.iter().map(u64::to_string).collect();
        m.insert("objectives", numbers.join(","))?;
        Ok(())
    }

    fn narrows(&self) -> bool {
        !self.focus.is_empty()
            || self.unblocked
            || !self.column.is_empty()
            || !self.priority.is_empty()
            || !self.due_before.is_empty()
            || self.archived
            || !self.search.is_empty()
            || !self.objectives.is_empty()
            || !self.labels.is_empty()
    }

    fn holds(&self) -> J {
        let mut o = serde_json::Map::new();
        for (k, v) in [
            ("column", &self.column),
            ("priority", &self.priority),
            ("due_before", &self.due_before),
            ("focus", &self.focus),
            ("search", &self.search),
        ] {
            if !v.is_empty() {
                o.insert(k.into(), json!(v));
            }
        }
        if !self.labels.is_empty() {
            o.insert("label".into(), json!(self.labels));
        }
        if !self.objectives.is_empty() {
            o.insert("objective".into(), json!(self.objectives));
        }
        for (k, v) in [
            ("itself", self.itself),
            ("archived", self.archived),
            ("with_archived", self.with_archived),
            ("unblocked", self.unblocked),
        ] {
            if v {
                o.insert(k.into(), json!(true));
            }
        }
        J::Object(o)
    }
}

/// Every view that narrows something, as an export files it.
pub(super) fn filed(e: &Engine) -> Vec<J> {
    all(e)
        .iter()
        .filter(|v| v.narrows())
        .map(|v| {
            let mut body = json!({"name": v.name});
            if let (Some(o), J::Object(h)) = (body.as_object_mut(), v.holds()) {
                o.extend(h);
            }
            body
        })
        .collect()
}

/// Every view, in its place.
pub(super) fn all(e: &Engine) -> Vec<View> {
    let list = e.board.views();
    (0..list.len())
        .filter_map(|i| match list.get(i)? {
            ValueOrContainer::Container(loro::Container::Map(m)) => Some(View::read(&m)),
            _ => None,
        })
        .collect()
}

pub(super) fn put(e: &Engine, at: usize, v: &View) -> Result<()> {
    let list = e.board.views();
    let m = match list.get(at) {
        Some(ValueOrContainer::Container(loro::Container::Map(m))) => m,
        _ => list.insert_container(at, LoroMap::new())?,
    };
    v.write(&m)
}

fn at(views: &[View], name: &str) -> Result<usize> {
    views
        .iter()
        .position(|v| label::folded(&v.name) == label::folded(name))
        .ok_or_else(|| no(Reason::NoSuchView, name.trim()))
}

/// A view as a listing reads it: what it keeps, and the conditions it lost.
pub(super) struct Seen {
    pub(super) name: String,
    pub(super) narrowing: Narrowing,
    pub(super) lost: Vec<String>,
    pub(super) nothing: bool,
}

/// The view named, as a listing reads it.
pub(super) fn seen(e: &Engine, name: &str) -> Result<Seen> {
    let views = all(e);
    let v = &views[at(&views, name)?];
    Ok(seeing(e, v))
}

fn seeing(e: &Engine, v: &View) -> Seen {
    let all = Objectives::of(e);
    let known = super::labels::names(e);
    let mut lost = vec![];
    let mut objectives = vec![];
    for n in &v.objectives {
        match all.numbered(*n) {
            Ok(_) => objectives.push(*n),
            Err(_) => lost.push(format!("objective {n}")),
        }
    }
    let mut labels = vec![];
    let mut parts = 0;
    for word in &v.labels {
        let Ok(mut pill) = Pill::read(word) else {
            continue;
        };
        parts += pill.any.len();
        for name in pill.any.iter().filter(|n| !known.contains(*n)) {
            lost.push(format!("label {name}"));
        }
        pill.any.retain(|n| known.contains(n));
        if !pill.any.is_empty() {
            labels.push(pill);
        }
    }
    let conditions = [
        !v.column.is_empty(),
        !v.priority.is_empty(),
        !v.due_before.is_empty(),
        !v.focus.is_empty(),
        v.unblocked,
        v.archived,
        !v.search.is_empty(),
    ]
    .iter()
    .filter(|x| **x)
    .count()
        + v.objectives.len()
        + parts;
    Seen {
        name: v.name.clone(),
        narrowing: Narrowing::of_view(e, v, &objectives, &labels),
        nothing: lost.len() == conditions,
        lost,
    }
}

/// The tasks outside those kept that block, wait on or are linked to one kept.
pub(super) fn outside(tasks: &Tasks, kept: &[&Task]) -> J {
    let mut out = vec![];
    for o in tasks.0.iter().filter(|t| !t.archived) {
        if kept.iter().any(|k| k.id == o.id) {
            continue;
        }
        let mut why = vec![];
        for is in ["blocks", "waits on", "linked to"] {
            for k in kept {
                let touches = match is {
                    "blocks" => k.blockers.contains(&o.id),
                    "waits on" => o.blockers.contains(&k.id),
                    _ => o.links.contains(&k.id) || k.links.contains(&o.id),
                };
                if touches {
                    why.push(json!({"is": is, "of": k.number}));
                }
            }
        }
        if !why.is_empty() {
            out.push((
                o.number,
                json!({"number": o.number, "title": o.title, "column": o.column.as_str(), "why": why}),
            ));
        }
    }
    out.sort_by_key(|x| x.0);
    J::Array(out.into_iter().map(|x| x.1).collect())
}

fn shown(e: &Engine, person: &str, views: &[View], at: usize, whole: bool, was: &str) -> Answer {
    let v = &views[at];
    let s = seeing(e, v);
    let tasks = Tasks::of(e);
    let focus: Vec<String> = super::focus::held(e, person)
        .unwrap_or_default()
        .into_iter()
        .map(|f| f.0)
        .collect();
    let kept: Vec<&Task> = match s.nothing {
        true => vec![],
        false => tasks
            .0
            .iter()
            .filter(|t| s.narrowing.keeps(&tasks, &focus, t))
            .collect(),
    };
    let mut body = json!({
        "name": v.name, "place": at + 1, "holds": v.holds(), "keeps": kept.len(),
        "of": tasks.0.iter().filter(|t| !t.archived).count(),
        "done": kept.iter().filter(|t| t.column == Column::Done).count(),
        "gone": s.lost,
    });
    if let Some(o) = body.as_object_mut() {
        if !was.is_empty() {
            o.insert("was".into(), json!(was));
        }
        if whole {
            o.insert("outside".into(), outside(&tasks, &kept));
            let all = Objectives::of(e);
            let figures: Vec<J> = v
                .objectives
                .iter()
                .filter(|n| all.numbered(**n).is_ok())
                .filter_map(|n| objectives::shown(e, *n, None).ok())
                .map(|a| {
                    let b = a.body;
                    json!({"number": b["number"], "title": b["title"], "progress": b["progress"],
                        "time_spent": b["time_spent"]})
                })
                .collect();
            o.insert("objectives".into(), json!(figures));
        }
    }
    Answer {
        shape: "View",
        body,
    }
}

fn named(views: &[View], said: &str, except: Option<usize>) -> Result<String> {
    let name = title(said)?;
    if let Some(v) = views
        .iter()
        .enumerate()
        .find(|(i, v)| Some(*i) != except && label::folded(&v.name) == label::folded(&name))
    {
        return Err(no(Reason::ViewNameTaken, v.1.name.clone()));
    }
    Ok(name)
}

fn holding(e: &Engine, mut v: View, input: &In) -> Result<View> {
    let n = Narrowing::read(e, input)?;
    if let Some(c) = n.column {
        v.column = c.as_str().into();
    }
    if let Some(p) = n.priority {
        v.priority = p.as_str().into();
    }
    if let Some(d) = n.due_before {
        v.due_before = d.to_string();
    }
    if let Some(said) = input.text("search") {
        v.search = said.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    for (k, into) in FLAGS.iter().zip(v.flags()) {
        if input.named(&k.replace('_', "-")) {
            *into = true;
        }
    }
    if input.named("focus") {
        v.focus = "in".into();
    }
    if input.named("no-focus") {
        v.focus = "out".into();
    }
    if input.named("objective") {
        v.objectives = n.objectives.clone();
    }
    if input.named("label") {
        v.labels = n.labels.iter().map(Pill::word).collect();
    }
    if !v.narrows() {
        return Err(no(Reason::ViewHoldsNothing, v.name));
    }
    for pill in &n.labels {
        for name in &pill.any {
            e.board
                .labels()
                .ensure_mergeable_map(name)?
                .insert("kept", true)?;
        }
    }
    Ok(v)
}

pub(super) fn list(e: &mut Engine, cx: &mut Context) -> Result<Answer> {
    let views = all(e);
    let rows: Vec<J> = (0..views.len())
        .map(|i| shown(e, &cx.person, &views, i, false, "").body)
        .collect();
    Ok(Answer {
        shape: "Views",
        body: json!({ "views": rows }),
    })
}

pub(super) fn new(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let mut views = all(e);
    let name = named(&views, input.text("name").unwrap_or_default(), None)?;
    let v = holding(
        e,
        View {
            name,
            ..View::default()
        },
        input,
    )?;
    put(e, views.len(), &v)?;
    views.push(v);
    Ok(shown(e, &cx.person, &views, views.len() - 1, false, ""))
}

pub(super) fn show(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let views = all(e);
    let i = at(&views, input.text("view").unwrap_or_default())?;
    Ok(shown(e, &cx.person, &views, i, true, ""))
}

pub(super) fn edit(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let views = all(e);
    let mut i = at(&views, input.text("view").unwrap_or_default())?;
    let changes = input.req.args.keys().any(|k| k != "view");
    if !changes {
        return Err(no(Reason::NothingToChange, ""));
    }
    let mut v = views[i].clone();
    let mut was = String::new();
    if let Some(said) = input.text("name") {
        let name = named(&views, said, Some(i))?;
        if name != v.name {
            was = v.name.clone();
        }
        v.name = name;
    }
    let v = holding(e, v, input)?;
    let place = match input.text("place") {
        Some(said) => match said.trim().parse::<usize>() {
            Ok(p) if (1..=views.len()).contains(&p) => Some(p - 1),
            _ => return Err(no(Reason::NoSuchPlace, said)),
        },
        None => None,
    };
    put(e, i, &v)?;
    if let Some(p) = place.filter(|p| *p != i) {
        e.board.views().mov(i, p)?;
        i = p;
    }
    Ok(shown(e, &cx.person, &all(e), i, false, &was))
}

pub(super) fn delete(e: &mut Engine, input: &In) -> Result<Answer> {
    let views = all(e);
    let i = at(&views, input.text("view").unwrap_or_default())?;
    e.board.views().delete(i, 1)?;
    Ok(Answer {
        shape: "Deleted",
        body: json!({"deleted": views[i].name}),
    })
}

fn names(v: &View) -> Vec<String> {
    v.labels
        .iter()
        .filter_map(|w| Pill::read(w).ok())
        .flat_map(|p| p.any)
        .collect()
}

/// Puts `to` in place of a label in every view holding it.
pub(super) fn relabel(e: &Engine, from: &str, to: &str) -> Result<()> {
    for (i, mut v) in all(e).into_iter().enumerate() {
        if !names(&v).iter().any(|l| l == from) {
            continue;
        }
        for word in v.labels.iter_mut() {
            if let Ok(mut pill) = Pill::read(word) {
                let mut any = vec![];
                for name in pill.any {
                    let name = if name == from { to.to_string() } else { name };
                    if !any.contains(&name) {
                        any.push(name);
                    }
                }
                pill.any = any;
                *word = pill.word();
            }
        }
        put(e, i, &v)?;
    }
    Ok(())
}

/// How many views hold a label.
pub(super) fn holding_label(e: &Engine, name: &str) -> usize {
    all(e)
        .iter()
        .filter(|v| names(v).iter().any(|l| l == name))
        .count()
}

/// Whether a view names one of these objectives.
pub(super) fn naming(e: &Engine, goners: &[u64]) -> bool {
    all(e)
        .iter()
        .any(|v| v.objectives.iter().any(|n| goners.contains(n)))
}

/// Takes deleted objectives off the views naming them, or deletes those views.
pub(super) fn unview(e: &Engine, goners: &[u64], how: &str) -> Result<()> {
    let views = all(e);
    for (i, v) in views.iter().enumerate().rev() {
        if !v.objectives.iter().any(|n| goners.contains(n)) {
            continue;
        }
        if how == "delete" {
            e.board.views().delete(i, 1)?;
            continue;
        }
        let mut left = v.clone();
        left.objectives.retain(|n| !goners.contains(n));
        if left.narrows() {
            put(e, i, &left)?;
        }
    }
    Ok(())
}
