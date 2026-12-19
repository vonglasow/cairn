//! Series: a task that comes back by a rule.

use super::task::{Tasks, apply, duration, no, shape, task_answer};
use super::{Answer, Context, Engine, In, Result};
use crate::input::day::{self, Day, Zone};
use crate::input::text;
use crate::model::rule::Rule;
use crate::model::series::{Act, Series};
use crate::model::task::{Step, Task};
use crate::model::words::{Column, Priority};
use crate::numbers::{self, Number};
use crate::refusal::Reason;
use serde_json::{Value as J, json};
use std::collections::BTreeMap;

const ARRIVALS: [Column; 3] = [Column::Backlog, Column::Todo, Column::Current];
const CHOICES: [&str; 3] = ["keep-tasks", "delete-open", "delete-tasks"];

/// Whether series are on for this board.
pub(super) fn on(e: &Engine) -> bool {
    super::settings::value(e, "series.on") == "true"
}

fn may(e: &Engine) -> Result<()> {
    match on(e) {
        true => Ok(()),
        false => Err(no(
            Reason::SeriesOff,
            "series are off: the board setting series.on turns them on",
        )),
    }
}

fn today(cx: &Context) -> Day {
    Day::of_ms(cx.now_ms, &cx.zone)
}

/// A series read with its rule and its trace.
struct One {
    s: Series,
    rule: Rule,
    acts: Vec<Act>,
}

fn open(t: &Task) -> bool {
    !t.archived && t.column != Column::Done
}

impl One {
    fn of(e: &Engine, s: Series) -> Option<One> {
        let rule = Rule::parse(&s.rule).ok()?;
        let acts = s.acts(&e.board);
        Some(One { s, rule, acts })
    }

    fn active(&self) -> bool {
        self.s.stopped.is_none()
    }

    fn count(&self, did: &str) -> usize {
        self.acts.iter().filter(|a| a.did == did).count()
    }

    fn made(&self) -> Vec<&str> {
        self.acts
            .iter()
            .filter(|a| a.did == "made")
            .map(|a| a.task.as_str())
            .collect()
    }

    fn day_of(&self, task: &str) -> Option<Day> {
        let a = self
            .acts
            .iter()
            .find(|a| a.did == "made" && a.task == task)?;
        Day::parse(&a.day)
    }

    fn last(&self) -> Option<Day> {
        self.acts
            .iter()
            .filter(|a| a.did == "made" || a.did == "missed")
            .filter_map(|a| Day::parse(&a.day))
            .next_back()
    }

    fn room(&self, more: usize) -> bool {
        let times = self.rule.times() as usize;
        times == 0 || self.count("made") + self.count("missed") + more < times
    }

    fn ended(&self) -> bool {
        !self.room(0)
    }

    fn opened<'t>(&self, tasks: &'t Tasks) -> Vec<&'t Task> {
        self.made()
            .into_iter()
            .filter_map(|id| tasks.0.iter().find(|t| t.id == id))
            .filter(|t| open(t))
            .collect()
    }

    fn resumed_on(&self, today: Day) -> Option<Day> {
        if self.rule.after_done() {
            return Some(today);
        }
        let after = self
            .last()
            .map_or(today.plus(-1), |l| l.max(today.plus(-1)));
        self.rule.next(after, self.s.start)
    }

    fn due_from(&self, today: Day) -> Option<Day> {
        if !self.rule.after_done() {
            return self.resumed_on(today);
        }
        match self.last() {
            Some(last) => self.rule.next(last, self.s.start).map(|d| d.max(today)),
            None => self.rule.first(today),
        }
    }

    fn next_days(&self, tasks: &Tasks, today: Day) -> Vec<Day> {
        let first = match self.opened(tasks).first() {
            Some(t) => self.day_of(&t.id),
            None if !self.ended() => self.resumed_on(today),
            None => None,
        };
        let mut next: Vec<Day> = first.into_iter().collect();
        if let (Some(f), false) = (first, self.rule.after_done()) {
            next.extend(self.rule.dates(f, self.s.start, 2));
        }
        next
    }

    fn shape(&self, tasks: &Tasks, today: Day) -> J {
        let made: Vec<&Task> = self
            .made()
            .into_iter()
            .filter_map(|id| tasks.0.iter().find(|t| t.id == id))
            .collect();
        let s = &self.s;
        let mut body = json!({
            "number": s.number, "title": s.title,
            "state": if self.active() { "active" } else { "stopped" },
            "rule": self.rule.words(), "says": self.rule.sentence(s.start),
            "from": s.start.to_string(),
            "next": self.next_days(tasks, today).iter().map(Day::to_string).collect::<Vec<_>>(),
            "ended": self.ended(),
            "template": self.template(),
            "open": self.opened(tasks).iter().filter_map(|t| t.number).collect::<Vec<_>>(),
            "done": made.iter().filter(|t| t.column == Column::Done && t.dropped.is_none()).count(),
            "skipped": self.count("skipped"),
            "missed": self.count("missed"),
            "time_spent": day::write_seconds(made.iter().map(|t| t.spent).sum()),
        });
        if let (Some(d), Some(o)) = (s.stopped, body.as_object_mut()) {
            o.insert("stopped".into(), json!(d.to_string()));
        }
        body
    }

    fn template(&self) -> J {
        let s = &self.s;
        json!({
            "title": s.title, "priority": s.priority.as_str(), "labels": s.labels,
            "steps": s.steps, "estimate": day::write_seconds(s.estimate),
            "objectives": s.objectives, "arrives": s.arrives.as_str(),
        })
    }

    fn occurrences(&self, tasks: &Tasks) -> J {
        let skipped: Vec<&str> = self
            .acts
            .iter()
            .filter(|a| a.did == "skipped")
            .map(|a| a.task.as_str())
            .collect();
        let mut out: Vec<J> = vec![];
        for a in &self.acts {
            match a.did.as_str() {
                "missed" => out.push(json!({"day": a.day, "task": 0, "is": "missed",
                    "archived": false, "time_spent": ""})),
                "made" => out.push(match tasks.0.iter().find(|t| t.id == a.task) {
                    Some(t) => json!({"day": a.day, "task": t.number,
                        "is": if skipped.contains(&a.task.as_str()) { "skipped" } else { t.column.as_str() },
                        "archived": t.archived, "time_spent": day::write_seconds(t.spent)}),
                    None => json!({"day": a.day, "task": 0, "is": "deleted",
                        "archived": false, "time_spent": ""}),
                }),
                _ => {}
            }
        }
        out.reverse();
        out.sort_by(|a, b| b["day"].as_str().cmp(&a["day"].as_str()));
        J::Array(out)
    }

    fn trace(&self, tasks: &Tasks) -> J {
        let acts: Vec<J> = self
            .acts
            .iter()
            .map(|a| {
                let mut o = serde_json::Map::new();
                o.insert("did".into(), json!(a.did));
                if let Some(n) = tasks.number_of(&a.task) {
                    o.insert("task".into(), json!(n));
                }
                for (k, v) in [
                    ("day", &a.day),
                    ("field", &a.field),
                    ("was", &a.was),
                    ("became", &a.became),
                    ("through", &a.through),
                    ("by", &a.by),
                ] {
                    if !v.is_empty() {
                        o.insert(k.into(), json!(v));
                    }
                }
                o.insert("at".into(), json!(day::moment(a.at_ms)));
                J::Object(o)
            })
            .collect();
        J::Array(acts)
    }

    fn occurs(&self, t: &Task) -> J {
        let day = self.day_of(&t.id);
        let then: Vec<String> = match (day, self.rule.after_done()) {
            (Some(d), false) => self
                .rule
                .dates(d, self.s.start, 3)
                .iter()
                .map(Day::to_string)
                .collect(),
            _ => vec![],
        };
        let mut body = json!({
            "series": self.s.number, "rule": self.rule.words(), "often": self.rule.short(),
            "says": self.rule.sentence(self.s.start),
            "day": day.map(|d| d.to_string()).unwrap_or_default(),
            "then": then, "stopped": !self.active(),
        });
        if let (false, Some(o)) = (self.rule.at().is_empty(), body.as_object_mut()) {
            o.insert("at".into(), json!(self.rule.at()));
        }
        body
    }

    fn record(&self, e: &Engine, cx: &Context, through: &str, act: Act) -> Result<()> {
        let act = Act {
            by: cx.person.clone(),
            through: through.to_string(),
            at_ms: cx.now_ms,
            ..act
        };
        self.s.record(&e.board, &act)
    }
}

fn every(e: &Engine) -> Vec<One> {
    Series::all(&e.board)
        .into_iter()
        .filter_map(|s| One::of(e, s))
        .collect()
}

/// The occurrences still to make from `from` to `until`: day, series, title, hour.
pub(super) fn coming(e: &Engine, today: Day, (from, until): (Day, Day)) -> Vec<(Day, J)> {
    if !on(e) {
        return vec![];
    }
    let tasks = Tasks::of(e);
    let mut out = vec![];
    for o in every(e).iter().filter(|o| o.active() && !o.ended()) {
        let days = match o.rule.after_done() {
            true if o.opened(&tasks).is_empty() => o.due_from(today).into_iter().collect(),
            true => vec![],
            false => {
                let after = o.last().map_or(today.plus(-1), |l| l.max(today.plus(-1)));
                let mut days = vec![];
                let mut at = after;
                while let Some(d) = o.rule.next(at, o.s.start).filter(|d| *d <= until) {
                    if !o.room(days.len()) {
                        break;
                    }
                    days.push(d);
                    at = d;
                }
                days
            }
        };
        out.extend(days.into_iter().filter(|d| *d >= from).map(|d| {
            (
                d,
                json!({"series": o.s.number, "title": o.s.title, "hour": o.rule.at()}),
            )
        }));
    }
    out
}

/// Every series as an export files it.
pub(super) fn filed(e: &Engine) -> Vec<J> {
    let tasks = Tasks::of(e);
    every(e)
        .iter()
        .map(|one| {
            let s = &one.s;
            let mut body = json!({
                "number": s.number, "rule": one.rule.words(), "from": s.start.to_string(),
                "state": if one.active() { "active" } else { "stopped" },
                "template": one.template(), "acts": one.trace(&tasks),
            });
            if let (Some(d), Some(o)) = (s.stopped, body.as_object_mut()) {
                o.insert("stopped".into(), json!(d.to_string()));
            }
            body
        })
        .collect()
}

const DID: [&str; 7] = [
    "made", "missed", "skipped", "changed", "stopped", "resumed", "deleted",
];

/// Writes a series a file holds; its acts name the tasks the file became.
pub(super) fn file_in(
    e: &mut Engine,
    cx: &mut Context,
    f: &J,
    tasks: &BTreeMap<u64, u64>,
    objectives: &BTreeMap<u64, u64>,
) -> Result<()> {
    let what = format!("series {}", f["number"]);
    let wrong = |r: Reason, d: &str| no(r, format!("{what}: {d}"));
    let today = Day::of_ms(cx.now_ms, &cx.zone);
    let day = |said: &str| Day::read(said, today).map_err(|_| wrong(Reason::NotADay, said));
    let said = |v: &J, k: &str| v[k].as_str().unwrap_or("").to_string();
    let words = |v: &J| -> Vec<String> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    };
    let rule = Rule::parse(&said(f, "rule")).map_err(|why| wrong(Reason::NotARule, &why))?;
    let t = &f["template"];
    let mut labels = words(&t["labels"]);
    labels.sort();
    let mut served: Vec<u64> = t["objectives"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|n| objectives.get(&n.as_u64()?).copied())
                .collect()
        })
        .unwrap_or_default();
    served.sort_unstable();
    let s = Series {
        id: cx.ids.next_id(),
        number: match numbers::take(&e.board, &format!("{}/series", e.device))? {
            Number::Given(n) => Some(n),
            Number::Pending => None,
        },
        title: super::task::title(&said(t, "title"))?,
        priority: Priority::from_word(&said(t, "priority")).unwrap_or_default(),
        estimate: match said(t, "estimate").as_str() {
            "" => 0,
            d => duration(d)?,
        },
        arrives: Column::from_word(&said(t, "arrives"))
            .filter(|c| ARRIVALS.contains(c))
            .unwrap_or(Column::Todo),
        rule: rule.words(),
        start: day(&said(f, "from"))?,
        stopped: match said(f, "stopped").as_str() {
            "" => None,
            d => Some(day(d)?),
        },
        labels,
        steps: words(&t["steps"]),
        objectives: served,
    };
    s.write(&e.board, None)?;
    let all = Tasks::of(e);
    for a in f["acts"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        let did = said(a, "did");
        if !DID.contains(&did.as_str()) {
            return Err(wrong(Reason::NotAnExport, &did));
        }
        let on = match said(a, "day").as_str() {
            "" => None,
            d => Some(day(d)?),
        };
        let at_ms = match said(a, "at").as_str() {
            "" => cx.now_ms,
            m => day::moment_ms(m).ok_or_else(|| wrong(Reason::NotAnExport, m))?,
        };
        let task = a["task"]
            .as_u64()
            .and_then(|n| tasks.get(&n))
            .and_then(|m| all.id_of(*m).ok())
            .unwrap_or_default();
        s.record(
            &e.board,
            &Act {
                did: did.clone(),
                task: task.clone(),
                day: on.map(|d| d.to_string()).unwrap_or_default(),
                field: said(a, "field"),
                was: said(a, "was"),
                became: said(a, "became"),
                by: said(a, "by"),
                through: said(a, "through"),
                at_ms,
            },
        )?;
        if let (true, Some(mut t)) = (did == "made", Task::read(&e.board, &task)) {
            let was = t.clone();
            t.series = s.id.clone();
            t.day = on;
            t.write(&e.board, Some(&was))?;
        }
    }
    Ok(())
}

fn by_id(e: &Engine, id: &str) -> Option<One> {
    every(e).into_iter().find(|o| o.s.id == id)
}

fn numbered(e: &Engine, input: &In) -> Result<One> {
    may(e)?;
    let said = input.text("number").unwrap_or_default();
    let n = said.trim().trim_start_matches('↻').parse::<u64>().ok();
    every(e)
        .into_iter()
        .find(|o| n.is_some() && o.s.number == n)
        .ok_or_else(|| no(Reason::NoSuchSeries, said))
}

fn occurrence(e: &Engine, t: &Task) -> Result<One> {
    by_id(e, &t.series).ok_or_else(|| no(Reason::NoOccurrence, t.number.unwrap_or(0).to_string()))
}

/// Counts a dropped occurrence of a series as skipped.
pub(super) fn dropped(e: &mut Engine, cx: &Context, t: &Task) -> Result<()> {
    let Some(one) = by_id(e, &t.series) else {
        return Ok(());
    };
    let act = Act {
        did: "skipped".into(),
        task: t.id.clone(),
        day: one.day_of(&t.id).map(|d| d.to_string()).unwrap_or_default(),
        ..Act::default()
    };
    one.record(e, cx, surface(cx), act)
}

fn surface(cx: &Context) -> &'static str {
    cx.surface.as_str()
}

/// Makes the occurrence of a series for a day.
fn occur(e: &mut Engine, cx: &Context, one: &One, on: Day, through: &str) -> Result<Task> {
    let tasks = Tasks::of(e);
    let s = &one.s;
    let mut t = Task {
        id: format!("{}/{on}", s.id),
        title: s.title.clone(),
        priority: s.priority,
        labels: s
            .labels
            .iter()
            .filter(|l| super::task::label_scope(e, l) != "objectives")
            .cloned()
            .collect(),
        deadline: Some(on),
        hour: crate::input::day::hour(one.rule.at()),
        estimate: s.estimate,
        objectives: s.objectives.clone(),
        steps: s
            .steps
            .iter()
            .map(|title| Step {
                title: title.clone(),
                done: false,
            })
            .collect(),
        column: s.arrives,
        rank: tasks.last_rank(s.arrives, ""),
        created_ms: cx.now_ms,
        column_since_ms: cx.now_ms,
        series: s.id.clone(),
        day: Some(on),
        ..Task::default()
    };
    t.number = match numbers::take(&e.board, &e.device)? {
        Number::Given(n) => Some(n),
        Number::Pending => None,
    };
    t.write(&e.board, None)?;
    let body = shape(&Tasks::of(e), &t).to_string();
    e.record(cx, "task.new", &t.id, String::new(), body)?;
    if let Some(n) = s.number {
        e.record(cx, "task.series", &t.id, String::new(), format!("↻{n}"))?;
    }
    let act = Act {
        did: "made".into(),
        task: t.id.clone(),
        day: on.to_string(),
        ..Act::default()
    };
    one.record(e, cx, through, act)?;
    Ok(t)
}

/// Each series and whether it has an occurrence open.
pub(super) fn opened(e: &Engine) -> BTreeMap<String, bool> {
    let tasks = Tasks::of(e);
    every(e)
        .iter()
        .map(|o| (o.s.id.clone(), o.active() && !o.opened(&tasks).is_empty()))
        .collect()
}

fn made(s: &Series, t: &Task, on: Day, missed: &[Day]) -> J {
    let mut body = json!({"series": s.number, "task": t.number, "day": on.to_string()});
    if let (false, Some(o)) = (missed.is_empty(), body.as_object_mut()) {
        let missed: Vec<String> = missed.iter().map(Day::to_string).collect();
        o.insert("missed".into(), json!(missed));
    }
    body
}

/// Makes the next occurrence of each series an act left with none open.
pub(super) fn followed(
    e: &mut Engine,
    cx: &Context,
    before: &BTreeMap<String, bool>,
) -> Result<Vec<J>> {
    if !before.values().any(|was| *was) {
        return Ok(vec![]);
    }
    let after = opened(e);
    let mut out = vec![];
    for (id, was) in before {
        if !was || after.get(id) != Some(&false) {
            continue;
        }
        let Some(one) = by_id(e, id).filter(One::active) else {
            continue;
        };
        let today = today(cx);
        let mut missed = vec![];
        let mut next = one.rule.next(today, one.s.start);
        if !one.rule.after_done() {
            let last = one.last().unwrap_or(one.s.start.plus(-1));
            next = one.rule.next(last, one.s.start);
            while let Some(d) = next.filter(|d| *d < today && one.room(missed.len())) {
                missed.push(d);
                next = one.rule.next(d, one.s.start);
            }
        }
        for d in &missed {
            let act = Act {
                did: "missed".into(),
                day: d.to_string(),
                ..Act::default()
            };
            one.record(e, cx, surface(cx), act)?;
        }
        match next.filter(|_| one.room(missed.len())) {
            Some(on) => {
                let t = occur(e, cx, &one, on, surface(cx))?;
                out.push(made(&one.s, &t, on, &missed));
            }
            None if !missed.is_empty() => {
                let mut body = json!({"series": one.s.number, "task": 0, "day": ""});
                if let Some(o) = body.as_object_mut() {
                    let missed: Vec<String> = missed.iter().map(Day::to_string).collect();
                    o.insert("missed".into(), json!(missed));
                }
                out.push(body);
            }
            None => {}
        }
    }
    Ok(out)
}

/// Makes today's occurrence of each series due today with none open.
pub(super) fn due(e: &mut Engine, cx: &Context) -> Result<()> {
    let tasks = Tasks::of(e);
    let today = today(cx);
    let due: Vec<One> = every(e)
        .into_iter()
        .filter(|o| o.active() && !o.ended() && o.opened(&tasks).is_empty())
        .filter(|o| o.due_from(today) == Some(today))
        .collect();
    for one in &due {
        occur(e, cx, one, today, "series")?;
    }
    Ok(())
}

/// The series number of every occurrence, by task id.
pub(super) fn numbers(e: &Engine) -> BTreeMap<String, u64> {
    let mut out = BTreeMap::new();
    if !on(e) {
        return out;
    }
    for one in every(e) {
        for id in one.made() {
            out.insert(id.to_string(), one.s.number.unwrap_or(0));
        }
    }
    out
}

/// The ids of the occurrences a listing asks for: of one series, or of every one for 0.
pub(super) fn occurrences_in(e: &Engine, input: &In) -> Result<Option<Vec<String>>> {
    let Some(said) = input.text("series") else {
        return Ok(None);
    };
    may(e)?;
    let n = said
        .trim()
        .trim_start_matches('↻')
        .parse::<u64>()
        .map_err(|_| no(Reason::NoSuchSeries, said))?;
    let all = every(e);
    if n != 0 && !all.iter().any(|o| o.s.number == Some(n)) {
        return Err(no(Reason::NoSuchSeries, said));
    }
    Ok(Some(
        all.iter()
            .filter(|o| n == 0 || o.s.number == Some(n))
            .flat_map(|o| o.made().into_iter().map(String::from))
            .collect(),
    ))
}

/// The series a task is an occurrence of, as its answer says it.
pub(super) fn occurs(e: &Engine, t: &Task) -> Option<J> {
    if !on(e) {
        return None;
    }
    by_id(e, &t.series).map(|o| o.occurs(t))
}

fn named_every(input: &In) -> Result<bool> {
    let named = input.named("every");
    if !named && (input.named("after-done") || input.named("from")) {
        return Err(no(
            Reason::EveryRequired,
            "--after-done and --from go with --every, the rule they belong to",
        ));
    }
    Ok(named)
}

fn rule_of(input: &In) -> Result<Rule> {
    let mut said = input.list("every").unwrap_or_default().join(" ");
    if input.named("after-done") {
        said += " after done";
    }
    Rule::parse(&said).map_err(|why| no(Reason::NotARule, why))
}

fn from_of(input: &In, cx: &Context) -> Result<Day> {
    match input.text("from") {
        Some(said) => Day::parse(said).ok_or_else(|| no(Reason::NotADay, said)),
        None => Ok(today(cx)),
    }
}

/// A series about to begin: its rule, the day it counts from, and its first day.
pub(super) struct Begun {
    pub(super) rule: Rule,
    from: Day,
    /// Its first day.
    pub(super) day: Day,
}

/// The series a new task begins, when it names a rule.
pub(super) fn beginning(e: &Engine, input: &In, cx: &Context) -> Result<Option<Begun>> {
    if !named_every(input)? {
        return Ok(None);
    }
    may(e)?;
    let rule = rule_of(input)?;
    let from = from_of(input, cx)?;
    let day = rule.first(from).ok_or_else(|| {
        no(
            Reason::SeriesEndsBefore,
            "the rule ends before its first day",
        )
    })?;
    Ok(Some(Begun { rule, from, day }))
}

fn template(id: String, t: &Task) -> Series {
    Series {
        id,
        number: None,
        title: t.title.clone(),
        priority: t.priority,
        estimate: t.estimate,
        arrives: match ARRIVALS.contains(&t.column) {
            true => t.column,
            false => Column::Todo,
        },
        rule: String::new(),
        start: Day::of_ms(0, &Zone::UTC),
        stopped: None,
        labels: t.labels.clone(),
        steps: t.steps.iter().map(|s| s.title.clone()).collect(),
        objectives: t.objectives.clone(),
    }
}

/// Begins a series whose first occurrence is a task.
pub(super) fn begin(e: &mut Engine, cx: &mut Context, t: &mut Task, b: &Begun) -> Result<()> {
    let mut s = template(cx.ids.next_id(), t);
    s.rule = b.rule.words();
    s.start = b.from;
    s.number = match numbers::take(&e.board, &format!("{}/series", e.device))? {
        Number::Given(n) => Some(n),
        Number::Pending => None,
    };
    s.write(&e.board, None)?;
    let was = t.clone();
    t.series = s.id.clone();
    t.day = Some(b.day);
    t.write(&e.board, Some(&was))?;
    let act = Act {
        did: "made".into(),
        task: t.id.clone(),
        day: b.day.to_string(),
        ..Act::default()
    };
    One::of(e, s).map_or(Ok(()), |one| one.record(e, cx, surface(cx), act))
}

/// The series an edited task begins, or changes along with it.
pub(super) fn repeating(e: &Engine, input: &In, t: &Task, cx: &Context) -> Result<Option<Begun>> {
    let every = named_every(input)?;
    if !every && !input.named("series") {
        return Ok(None);
    }
    may(e)?;
    let of = occurrence(e, t);
    if input.named("series") {
        of.as_ref().map_err(Clone::clone)?;
    }
    if let (true, Ok(one)) = (every, &of) {
        let n = one.s.number.unwrap_or(0);
        return Err(no(
            Reason::AlreadyAnOccurrence,
            format!(
                "task {} is already an occurrence of ↻{n}",
                t.number.unwrap_or(0)
            ),
        ));
    }
    if !every {
        return Ok(None);
    }
    beginning(e, input, cx)
}

/// Lays over the series of a task what the request names of the task.
pub(super) fn follows_task(e: &mut Engine, cx: &Context, input: &In, t: &Task) -> Result<()> {
    let one = occurrence(e, t)?;
    let from = template(one.s.id.clone(), t);
    let mut now = one.s.clone();
    if input.named("title") {
        now.title = from.title;
    }
    if input.named("priority") {
        now.priority = from.priority;
    }
    if input.named("label") {
        now.labels = from.labels;
    }
    if input.named("estimate") {
        now.estimate = from.estimate;
    }
    if input.named("steps") {
        now.steps = from.steps;
    }
    if input.named("objective") {
        now.objectives = from.objectives;
    }
    kept(e, cx, &one, now)
}

fn kept(e: &mut Engine, cx: &Context, one: &One, now: Series) -> Result<()> {
    now.write(&e.board, Some(&one.s))?;
    let was = &one.s;
    let numbers = |v: &[u64]| {
        let v: Vec<String> = v.iter().map(u64::to_string).collect();
        v.join(", ")
    };
    let fields = [
        ("title", was.title.clone(), now.title.clone()),
        (
            "priority",
            was.priority.as_str().into(),
            now.priority.as_str().into(),
        ),
        ("labels", was.labels.join(", "), now.labels.join(", ")),
        ("steps", was.steps.join("; "), now.steps.join("; ")),
        (
            "estimate",
            day::write_seconds(was.estimate),
            day::write_seconds(now.estimate),
        ),
        (
            "objectives",
            numbers(&was.objectives),
            numbers(&now.objectives),
        ),
        ("rule", was.rule.clone(), now.rule.clone()),
        ("from", was.start.to_string(), now.start.to_string()),
        (
            "column",
            was.arrives.as_str().into(),
            now.arrives.as_str().into(),
        ),
    ];
    for (field, was, became) in fields {
        if was != became {
            let act = Act {
                did: "changed".into(),
                field: field.into(),
                was,
                became,
                ..Act::default()
            };
            one.record(e, cx, surface(cx), act)?;
        }
    }
    Ok(())
}

fn answer(e: &Engine, id: &str, cx: &Context, whole: bool) -> Result<Answer> {
    let one = by_id(e, id).ok_or_else(|| no(Reason::NoSuchSeries, id))?;
    let tasks = Tasks::of(e);
    let mut body = one.shape(&tasks, today(cx));
    if let (true, Some(o)) = (whole, body.as_object_mut()) {
        o.insert("occurrences".into(), one.occurrences(&tasks));
        o.insert("acts".into(), one.trace(&tasks));
    }
    Ok(Answer {
        shape: "Series",
        body,
    })
}

pub(super) fn list(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    may(e)?;
    let tasks = Tasks::of(e);
    let words: Vec<String> = input
        .text("search")
        .unwrap_or_default()
        .split_whitespace()
        .map(String::from)
        .collect();
    let rows: Vec<J> = every(e)
        .iter()
        .map(|o| o.shape(&tasks, today(cx)))
        .filter(|s| input.text("state").is_none_or(|w| s["state"] == w))
        .filter(|s| {
            let said: Vec<String> = ["title", "rule", "says"]
                .iter()
                .map(|k| s[k].as_str().unwrap_or_default().to_string())
                .chain([format!("↻{}", s["number"])])
                .collect();
            words.is_empty() || text::reaches(&said, &words)
        })
        .collect();
    Ok(Answer {
        shape: "SeriesListed",
        body: json!({ "series": rows }),
    })
}

pub(super) fn show(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let one = numbered(e, input)?;
    answer(e, &one.s.id, cx, true)
}

pub(super) fn edit(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let one = numbered(e, input)?;
    let every = named_every(input)?;
    let fields = [
        "title",
        "priority",
        "label",
        "estimate",
        "objective",
        "steps",
    ];
    let changes = fields.iter().any(|f| input.named(f));
    let arrives = match input.text("column") {
        Some(said) => Some(
            Column::from_word(said)
                .filter(|c| ARRIVALS.contains(c))
                .ok_or_else(|| no(Reason::NotAnArrival, said))?,
        ),
        None => None,
    };
    if !changes && !every && arrives.is_none() {
        return Err(no(Reason::NothingToChange, ""));
    }
    let mut now = one.s.clone();
    if changes {
        let tasks = Tasks::of(e);
        let mut t = Task {
            title: now.title.clone(),
            priority: now.priority,
            labels: now.labels.clone(),
            estimate: now.estimate,
            objectives: now.objectives.clone(),
            steps: now
                .steps
                .iter()
                .map(|title| Step {
                    title: title.clone(),
                    done: false,
                })
                .collect(),
            ..Task::default()
        };
        apply(e, &tasks, &mut t, input, cx, false)?;
        let from = template(now.id.clone(), &t);
        now = Series {
            arrives: now.arrives,
            rule: now.rule,
            start: now.start,
            stopped: now.stopped,
            number: now.number,
            ..from
        };
    }
    if let Some(c) = arrives {
        now.arrives = c;
    }
    if every {
        now.rule = rule_of(input)?.words();
        now.start = match input.named("from") {
            true => from_of(input, cx)?,
            false => now.start,
        };
    }
    let id = now.id.clone();
    kept(e, cx, &one, now)?;
    answer(e, &id, cx, false)
}

pub(super) fn stop(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let one = numbered(e, input)?;
    if let Some(d) = one.s.stopped {
        return Err(no(
            Reason::SeriesStopped,
            format!(
                "↻{} is already stopped, since {d}",
                one.s.number.unwrap_or(0)
            ),
        ));
    }
    let mut now = one.s.clone();
    now.stopped = Some(today(cx));
    now.write(&e.board, Some(&one.s))?;
    let act = Act {
        did: "stopped".into(),
        ..Act::default()
    };
    one.record(e, cx, surface(cx), act)?;
    answer(e, &one.s.id, cx, false)
}

pub(super) fn resume(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let one = numbered(e, input)?;
    if one.active() {
        return Err(no(
            Reason::SeriesActive,
            format!("↻{} is not stopped", one.s.number.unwrap_or(0)),
        ));
    }
    let mut now = one.s.clone();
    now.stopped = None;
    now.write(&e.board, Some(&one.s))?;
    let act = Act {
        did: "resumed".into(),
        ..Act::default()
    };
    one.record(e, cx, surface(cx), act)?;
    let one = by_id(e, &one.s.id).ok_or_else(|| no(Reason::NoSuchSeries, ""))?;
    let mut made_now = vec![];
    if one.opened(&Tasks::of(e)).is_empty()
        && !one.ended()
        && let Some(on) = one.resumed_on(today(cx))
    {
        let t = occur(e, cx, &one, on, surface(cx))?;
        made_now.push(made(&one.s, &t, on, &[]));
    }
    let mut a = answer(e, &one.s.id, cx, false)?;
    if let (false, Some(o)) = (made_now.is_empty(), a.body.as_object_mut()) {
        o.insert("made".into(), J::Array(made_now));
    }
    Ok(a)
}

pub(super) fn delete(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let one = numbered(e, input)?;
    let tasks = Tasks::of(e);
    let there: Vec<&Task> = one
        .made()
        .into_iter()
        .filter_map(|id| tasks.0.iter().find(|t| t.id == id))
        .collect();
    let open: Vec<&Task> = one.opened(&tasks);
    let chosen: Vec<&str> = CHOICES.into_iter().filter(|c| input.named(c)).collect();
    let n = one.s.number.unwrap_or(0);
    let [choice] = chosen[..] else {
        let open_said = match open.is_empty() {
            true => "deletes none, as none is open".to_string(),
            false => format!(
                "keeps the done and deletes {}",
                open.iter()
                    .filter_map(|t| t.number)
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        };
        let k = there.len();
        return Err(no(
            Reason::SeriesDeleteAsks,
            format!(
                "↻{n} made {k} tasks. Say what becomes of them: --keep-tasks keeps all {k} as ordinary tasks, --delete-open {open_said}, --delete-tasks deletes all {k} as well"
            ),
        ));
    };
    let gone: Vec<String> = there
        .iter()
        .filter(|t| choice == "delete-tasks" || choice == "delete-open" && open.contains(t))
        .map(|t| t.id.clone())
        .collect();
    let kept: Vec<u64> = there
        .iter()
        .filter(|t| !gone.contains(&t.id))
        .filter_map(|t| t.number)
        .collect();
    let deleted: Vec<u64> = tasks.numbers_of(&gone);
    super::task::remove(e, cx, &gone)?;
    one.s.delete(&e.board)?;
    let act = Act {
        did: "deleted".into(),
        became: choice.into(),
        ..Act::default()
    };
    one.record(e, cx, surface(cx), act)?;
    Ok(Answer {
        shape: "Deleted",
        body: json!({"deleted": n, "kept": kept, "tasks_deleted": deleted}),
    })
}

pub(super) fn skip(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    may(e)?;
    let tasks = Tasks::of(e);
    let n = input.number("number")?.unwrap_or(0);
    let was = tasks.numbered(n)?.clone();
    let one = occurrence(e, &was)?;
    if !one.active() {
        return Err(no(
            Reason::SeriesStopped,
            format!(
                "↻{} is stopped: nothing would come after #{n}",
                one.s.number.unwrap_or(0)
            ),
        ));
    }
    if !open(&was) {
        return Err(no(Reason::OccurrenceNotOpen, n.to_string()));
    }
    let mut t = was.clone();
    t.archived = true;
    t.write(&e.board, Some(&was))?;
    super::focus::let_go(e, cx, &t.id)?;
    e.record(
        cx,
        "task.archive",
        &t.id,
        shape(&tasks, &was).to_string(),
        shape(&tasks, &t).to_string(),
    )?;
    let act = Act {
        did: "skipped".into(),
        task: t.id.clone(),
        day: one.day_of(&t.id).map(|d| d.to_string()).unwrap_or_default(),
        ..Act::default()
    };
    one.record(e, cx, surface(cx), act)?;
    Ok(task_answer(shape(&Tasks::of(e), &t)))
}
