//! The one door every change of state goes through.

mod conflicts;
mod exchange;
mod focus;
mod labels;
mod listing;
mod migrate;
mod objectives;
pub mod reminders;
mod series;
mod settings;
mod steps;
mod task;
#[cfg(test)]
mod tests;
mod time;
mod trash;
mod undo;
mod views;

use crate::catalog::{self, Access, Action, ArgKind};
use crate::doc::{Board, Entry, Person, Trace};
use crate::hlc::HlcClock;
use crate::input::day::Zone;
use crate::model::words::Surface;
use crate::refusal::{Reason, Refusal};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};

/// A value given to an argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// One string.
    Text(String),
    /// More than one string.
    List(Vec<String>),
    /// Named or not.
    Bool(bool),
}

/// What a surface asks the engine.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Request {
    /// The action, as the catalogue names it.
    pub action: String,
    /// Each argument given.
    pub args: BTreeMap<String, Value>,
    /// The person said yes to what loses work.
    pub confirmed: bool,
}

impl Request {
    /// A request for an action, with no argument.
    pub fn new(action: &str) -> Request {
        Request {
            action: action.to_string(),
            ..Request::default()
        }
    }

    /// The request with one more text argument.
    pub fn text(mut self, name: &str, value: &str) -> Request {
        self.args
            .insert(name.to_string(), Value::Text(value.to_string()));
        self
    }

    /// The request with one more list argument.
    pub fn list(mut self, name: &str, values: &[&str]) -> Request {
        let v = values.iter().map(|s| s.to_string()).collect();
        self.args.insert(name.to_string(), Value::List(v));
        self
    }

    /// The request with a flag named.
    pub fn yes(mut self, name: &str) -> Request {
        self.args.insert(name.to_string(), Value::Bool(true));
        self
    }

    /// The request, confirmed.
    pub fn confirmed(mut self) -> Request {
        self.confirmed = true;
        self
    }
}

/// Where new ids come from.
pub trait IdSource {
    /// An id no other device gives.
    fn next_id(&mut self) -> String;
}

/// Who asks, from where, and when.
pub struct Context<'a> {
    /// The person who asks.
    pub person: String,
    /// The surface they ask from.
    pub surface: Surface,
    /// The wall clock, in ms since 1970.
    pub now_ms: u64,
    /// The time zone of the person, days counted in it.
    pub zone: Zone,
    /// Where new ids come from.
    pub ids: &'a mut dyn IdSource,
    /// The settings this device keeps for itself.
    pub device: BTreeMap<String, String>,
    /// The text of the file the request names, read by the node.
    pub given: Option<String>,
}

/// What the engine answers: the name of its shape, and the shape.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    /// The shape, as the catalogue names it.
    pub shape: &'static str,
    /// The answer, as JSON.
    pub body: serde_json::Value,
}

/// A board, its trace, and the device that works on them.
pub struct Engine {
    /// The board.
    pub board: Board,
    /// The trace.
    pub trace: Trace,
    /// What follows the person to each board.
    pub person_doc: Person,
    hlc: HlcClock,
    device: String,
    notes: Option<String>,
    now_ms: u64,
    zone: Zone,
    person: String,
    local: BTreeMap<String, String>,
    kept: Kept,
    undo: BTreeMap<(String, Surface), undo::Stacks>,
}

/// What the engine read from the board and the trace, kept until they change.
#[derive(Default)]
struct Kept {
    tasks: Mutex<Option<(Vec<u8>, Vec<crate::model::task::Task>)>>,
    entries: Mutex<Option<(Vec<u8>, Vec<crate::doc::Entry>)>>,
    reads: AtomicU32,
}

impl Kept {
    fn read<T: Clone>(
        &self,
        kept: &Mutex<Option<(Vec<u8>, Vec<T>)>>,
        mark: Vec<u8>,
        read: impl FnOnce() -> Vec<T>,
    ) -> Vec<T> {
        let mut k = kept.lock().unwrap_or_else(PoisonError::into_inner);
        match &*k {
            Some((m, v)) if *m == mark => v.clone(),
            _ => {
                self.reads.fetch_add(1, Ordering::Relaxed);
                let v = read();
                *k = Some((mark, v.clone()));
                v
            }
        }
    }
}

type Result<T> = std::result::Result<T, Refusal>;

fn usage(detail: impl Into<String>) -> Refusal {
    Refusal::new(Reason::NotUnderstood, detail)
}

/// The arguments of one request, read against the catalogue.
pub(crate) struct In<'r> {
    req: &'r Request,
}

impl In<'_> {
    fn text(&self, name: &str) -> Option<&str> {
        match self.req.args.get(name)? {
            Value::Text(s) => Some(s),
            Value::List(v) => v.last().map(String::as_str),
            Value::Bool(_) => None,
        }
    }

    fn list(&self, name: &str) -> Option<Vec<String>> {
        match self.req.args.get(name)? {
            Value::Text(s) => Some(vec![s.clone()]),
            Value::List(v) => Some(v.clone()),
            Value::Bool(_) => None,
        }
    }

    fn named(&self, name: &str) -> bool {
        self.req.args.contains_key(name)
    }

    fn number(&self, name: &str) -> Result<Option<u64>> {
        let Some(s) = self.text(name) else {
            return Ok(None);
        };
        match s.trim().parse::<u64>() {
            Ok(n) if n > 0 => Ok(Some(n)),
            _ => Err(usage(format!("{name}: {s:?}"))),
        }
    }
}

fn check(action: &Action, req: &Request) -> Result<()> {
    for (name, value) in &req.args {
        let Some(arg) = action.args.iter().find(|a| a.name == name) else {
            return Err(usage(format!("--{name}")));
        };
        let fits = match (arg.kind, value) {
            (ArgKind::Bool, Value::Bool(_)) => true,
            (ArgKind::List, Value::List(_) | Value::Text(_)) => true,
            (ArgKind::Bool | ArgKind::List, _) => false,
            (_, Value::List(_)) => arg.repeats,
            (_, Value::Text(_)) => true,
            _ => false,
        };
        if !fits {
            return Err(usage(format!("--{name}")));
        }
    }
    if let Some(a) = action
        .args
        .iter()
        .find(|a| a.required && !req.args.contains_key(a.name))
    {
        return Err(usage(format!("{} is missing", a.name)));
    }
    if action.access == Access::Full && !req.confirmed {
        return Err(Refusal::new(Reason::NotConfirmed, action.name));
    }
    Ok(())
}

impl Engine {
    /// An engine over a board and its trace, on this device.
    pub fn new(
        board: Board,
        trace: Trace,
        peer: u64,
        device: &str,
        notes: Option<String>,
    ) -> Engine {
        Engine {
            board,
            trace,
            person_doc: Person::default(),
            hlc: HlcClock::new(peer),
            device: device.to_string(),
            notes,
            now_ms: 0,
            zone: Zone::UTC,
            person: String::new(),
            local: BTreeMap::new(),
            kept: Kept::default(),
            undo: BTreeMap::new(),
        }
    }

    /// Takes the numbers left under the name of an older build, and numbers what waited for one.
    pub fn number_what_waits(&mut self) -> Result<()> {
        use crate::model::{objective::Objective, series::Series, task::Task};
        use crate::numbers::{Number, OLD_NAME, adopt, take};
        let range = |kind: &str| format!("{}{kind}", self.device);
        for kind in ["", "/objective", "/series"] {
            adopt(&self.board, &format!("{OLD_NAME}{kind}"), &range(kind))?;
        }
        let next = |kind: &str| -> Result<Option<u64>> {
            Ok(match take(&self.board, &range(kind))? {
                Number::Given(n) => Some(n),
                Number::Pending => None,
            })
        };
        for mut t in Task::all(&self.board)
            .into_iter()
            .filter(|t| t.number.is_none())
        {
            let was = t.clone();
            t.number = next("")?;
            t.write(&self.board, Some(&was))?;
        }
        for mut o in Objective::all(&self.board)
            .into_iter()
            .filter(|o| o.number.is_none())
        {
            let was = o.clone();
            o.number = next("/objective")?;
            o.write(&self.board, Some(&was))?;
        }
        for mut s in Series::all(&self.board)
            .into_iter()
            .filter(|s| s.number.is_none())
        {
            let was = s.clone();
            s.number = next("/series")?;
            s.write(&self.board, Some(&was))?;
        }
        Ok(())
    }

    fn tasks(&self) -> Vec<crate::model::task::Task> {
        let k = &self.kept;
        k.read(&k.tasks, self.board.mark(), || {
            crate::model::task::Task::all(&self.board)
        })
    }

    fn entries(&self) -> Vec<crate::doc::Entry> {
        let k = &self.kept;
        k.read(&k.entries, self.trace.mark(), || self.trace.entries())
    }

    /// A copy of the engine whose changes stay apart from the board.
    fn trial(&self) -> Engine {
        Engine {
            board: self.board.fork(),
            trace: self.trace.fork(),
            person_doc: self.person_doc.fork(),
            hlc: self.hlc.clone(),
            device: self.device.clone(),
            notes: self.notes.clone(),
            now_ms: self.now_ms,
            zone: self.zone.clone(),
            person: self.person.clone(),
            local: self.local.clone(),
            kept: Kept::default(),
            undo: BTreeMap::new(),
        }
    }

    /// The value in force for a setting.
    pub fn setting(&self, name: &str) -> String {
        settings::value(self, name)
    }

    /// Does what a request asks, or says why not.
    pub fn ask(&mut self, req: &Request, cx: &mut Context) -> Result<Answer> {
        let action = catalog::find(&req.action).ok_or_else(|| usage(req.action.clone()))?;
        check(action, req)?;
        self.now_ms = cx.now_ms;
        self.zone = cx.zone.clone();
        self.person = cx.person.clone();
        self.local = cx.device.clone();
        if !action.name.starts_with("config.") {
            settings::readable(self)?;
        }
        let input = In { req };
        let follows = series::on(self);
        listing::sweep(self, cx)?;
        if follows {
            series::due(self, cx)?;
        }
        listing::bring_due(self, cx)?;
        let before = match follows && action.access != Access::Read {
            true => series::opened(self),
            false => BTreeMap::new(),
        };
        let stood = (action.access != Access::Read && !action.name.starts_with("trace."))
            .then(|| self.board.stand());
        let mut answer = match action.name {
            "task.new" => task::new(self, &input, cx),
            "task.show" => task::show(self, &input),
            "task.edit" => task::edit(self, &input, cx),
            "task.delete" => task::delete(self, &input, cx),
            "trash.list" => trash::list(self, cx),
            "trash.restore" => trash::restore(self, &input, cx),
            "trash.purge" => trash::purge_one(self, &input, cx),
            "trash.empty" => trash::empty(self, cx),
            "conflict.list" => conflicts::list(self),
            "task.list" => listing::list(self, &input, cx),
            "task.search" => listing::search(self, &input, cx),
            "task.archive" => listing::archive(self, &input, cx),
            "task.unarchive" => listing::unarchive(self, &input, cx),
            "task.label" => listing::label(self, &input, cx),
            "view.list" => views::list(self, cx),
            "view.new" => views::new(self, &input, cx),
            "view.show" => views::show(self, &input, cx),
            "view.edit" => views::edit(self, &input, cx),
            "view.delete" => views::delete(self, &input),
            "task.move" => focus::move_(self, &input, cx),
            "task.focus" => focus::focus(self, &input, cx),
            "task.unfocus" => focus::unfocus(self, &input, cx),
            "step.list" => steps::list(self, &input),
            "step.new" => steps::new(self, &input, cx),
            "step.edit" => steps::edit(self, &input, cx),
            "step.delete" => steps::delete(self, &input, cx),
            "objective.new" => objectives::new(self, &input, cx),
            "objective.show" => objectives::show(self, &input),
            "objective.edit" => objectives::edit(self, &input, cx),
            "objective.list" => objectives::list(self, &input),
            "objective.search" => objectives::search(self, &input),
            "objective.move" => objectives::move_(self, &input, cx),
            "objective.delete" => objectives::delete(self, &input, cx),
            "label.list" => labels::list(self, &input),
            "label.new" => labels::new(self, &input),
            "label.colour" => labels::colour(self, &input),
            "label.scope" => labels::scope(self, &input),
            "label.delete" => labels::delete(self, &input, cx),
            "label.rename" => labels::rename(self, &input, cx),
            "task.skip" => series::skip(self, &input, cx),
            "task.drop" => task::drop_(self, &input, cx),
            "task.undrop" => task::undrop(self, &input, cx),
            "trace.show" => time::trace_show(self, &input),
            "trace.list" => time::trace_list(self, &input),
            "trace.undo" => undo::undo(self, &input, cx, false),
            "trace.redo" => undo::undo(self, &input, cx, true),
            "timesheet.show" => time::show(self, &input, cx),
            "timesheet.add" => time::add(self, &input, cx),
            "objective.report" => time::report(self, &input),
            "series.list" => series::list(self, &input, cx),
            "series.show" => series::show(self, &input, cx),
            "series.edit" => series::edit(self, &input, cx),
            "series.stop" => series::stop(self, &input, cx),
            "series.resume" => series::resume(self, &input, cx),
            "series.delete" => series::delete(self, &input, cx),
            "task.export" => exchange::export(self, &input, cx),
            "task.import" => exchange::import(self, &input, cx),
            "migration.list" => Ok(migrate::list(self)),
            "migration.show" => migrate::show(self, &input, cx),
            "migration.apply" => migrate::apply(self, &input, cx),
            "config.show" => settings::show(self),
            "config.set" => settings::set(self, &input),
            "config.unset" => settings::unset(self, &input),
            other => Err(usage(other)),
        }?;
        if let Some(was) = stood {
            undo::done(self, cx, action.name, was);
        }
        let made = series::followed(self, cx, &before)?;
        if let (false, Some(o)) = (made.is_empty(), answer.body.as_object_mut()) {
            let all = o.entry("made").or_insert_with(|| serde_json::json!([]));
            if let Some(a) = all.as_array_mut() {
                a.extend(made);
            }
        }
        Ok(answer)
    }

    fn record(
        &mut self,
        cx: &Context,
        action: &str,
        target: &str,
        before: String,
        after: String,
    ) -> Result<()> {
        let at = self.hlc.tick(cx.now_ms);
        self.trace.record(&Entry {
            at,
            person: cx.person.clone(),
            device: self.device.clone(),
            surface: cx.surface,
            action: action.to_string(),
            target: target.to_string(),
            before,
            after,
        })
    }
}
