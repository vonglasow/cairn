//! A task open in its form: what it holds, the lists it picks from, and the edit it saves.

use crate::ui::{App, DayData, Form as Sheet, Other, Pill, RuleRow, RuleSeg, StepData, Tick};
use crate::{Board, Held, Node, role};
use cairn_core::catalog;
use cairn_core::engine::Request;
use cairn_core::input::day::Day;
use cairn_text::{Style, refusal};
use cairn_view::calendar::{Calendar, View};
use cairn_view::card::COLUMNS;
use cairn_view::form::{Form, ReadBack, read_back, series_box};
use cairn_view::picker::{Look, Picker, Writes};
use cairn_view::screen::{Click, Screen, month};
use cairn_view::steps;
use cairn_view::theme::{Colours, label_pill};
use serde_json::Value as J;
use slint::{Color, ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

const PRIORITIES: [&str; 4] = ["low", "normal", "high", "critical"];
const TEMPLATE: [&str; 6] = [
    "title",
    "priority",
    "label",
    "estimate",
    "objective",
    "steps",
];

/// A task open in its form: what it holds now, what the node holds, and what ⌘Z brings back.
pub struct Opened {
    pub now: Form,
    pub saved: Form,
    pub was: Form,
    pub undo: Vec<Form>,
    pub calendar: Calendar,
    pub today: Day,
    pub taken: Screen,
    pub asking: bool,
    pub before: Form,
    pub adding: bool,
    pub after: Option<(String, u64)>,
    pub paused: Option<Form>,
    pub refused: Option<Form>,
    pub series: Option<u64>,
    pub of_series: Option<u64>,
    pub whole: Option<bool>,
    pub series_says: String,
    pub ruling: Option<Picker>,
}

fn say(id: &str, args: &[(&str, &str)]) -> String {
    cairn_text::message(id, args).unwrap_or_default()
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn field<'a>(f: &'a Form, name: &str) -> &'a [String] {
    f.fields
        .iter()
        .find(|x| x.name == name)
        .map_or(&[], |x| x.value.as_slice())
}

fn put(f: &mut Form, name: &str, values: &[String]) {
    let v: Vec<&str> = values.iter().map(String::as_str).collect();
    f.set(name, &v);
}

fn first(f: &Form, name: &str) -> String {
    field(f, name).join(",")
}

impl Opened {
    /// The form of a task as `task.show` answers it.
    pub fn of(task: &J, today: Day) -> Option<Opened> {
        let now = Form::filled(catalog::find("task.edit")?, cairn_text::spoken(), task);
        let calendar = Calendar::on(&first(&now, "deadline"), today);
        let occurs = &task["series"];
        let of_series = occurs["series"].as_u64();
        let series_says = match of_series {
            Some(n) => say(
                "desktop-occurrence-of",
                &[
                    ("series", &n.to_string()),
                    ("says", occurs["says"].as_str().unwrap_or_default()),
                ],
            ),
            None => String::new(),
        };
        Some(Opened {
            saved: now.clone(),
            was: now.clone(),
            before: now.clone(),
            now,
            undo: vec![],
            calendar,
            today,
            taken: Screen::default(),
            asking: false,
            adding: false,
            after: None,
            paused: None,
            refused: None,
            series: None,
            of_series,
            whole: None,
            series_says,
            ruling: None,
        })
    }

    /// The form of a series as `series.show` answers it: what each task it makes holds.
    pub fn series(shown: &J, today: Day) -> Option<Opened> {
        let t = &shown["template"];
        let steps: Vec<J> = t["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|s| serde_json::json!({"title": s}))
            .collect();
        let task = serde_json::json!({
            "number": shown["number"], "title": t["title"], "priority": t["priority"],
            "labels": t["labels"], "estimate": t["estimate"], "objectives": t["objectives"],
            "column": t["arrives"], "steps": steps,
        });
        let mut o = Opened::of(&task, today)?;
        o.series = shown["number"].as_u64();
        Some(o)
    }

    /// The form of a task not made yet, in a column.
    pub fn adding(column: &str, today: Day) -> Option<Opened> {
        let mut o = Opened::of(
            &serde_json::json!({"column": column, "priority": "normal"}),
            today,
        )?;
        o.adding = true;
        Some(o)
    }

    /// What a form adding a task holds, kept for the next window; nothing once it has no title.
    pub fn draft(&self) -> String {
        if !self.adding || first(&self.now, "title").trim().is_empty() {
            return String::new();
        }
        let held: serde_json::Map<String, J> = self
            .now
            .fields
            .iter()
            .filter(|f| !f.value.is_empty())
            .map(|f| (f.name.to_string(), serde_json::json!(f.value)))
            .collect();
        J::Object(held).to_string()
    }

    fn picked_up(&mut self, kept: &str) {
        let Ok(J::Object(held)) = serde_json::from_str::<J>(kept) else {
            return;
        };
        for (name, values) in held {
            let v: Vec<String> = values
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
            put(&mut self.now, &name, &v);
        }
    }

    fn number(&self) -> String {
        first(&self.now, "number")
    }

    /// Takes what the person typed in the form's lines.
    pub fn typed(&mut self, ui: &App) {
        let s = ui.global::<Sheet>();
        for (name, v) in [
            ("title", s.get_title()),
            ("estimate", s.get_estimate()),
            ("spent", s.get_spent()),
            ("reason", s.get_reason()),
            ("desc", s.get_description()),
            ("until", s.get_until()),
        ] {
            put(&mut self.now, name, &[v.to_string()]);
        }
        let reminders = s.get_reminders();
        let reminders: Vec<String> = reminders
            .split([',', ' '])
            .filter(|r| !r.is_empty())
            .map(String::from)
            .collect();
        put(&mut self.now, "remind", &reminders);
        if self.adding && s.get_recurs() {
            put(&mut self.now, "every", &[s.get_rule().to_string()]);
            put(&mut self.now, "from", &[s.get_from().to_string()]);
        }
    }

    /// The edit to send, if the form holds what the node does not.
    pub fn changes(&self) -> Option<Request> {
        if self.series.is_some() {
            let edit = catalog::find("series.edit")?;
            let mut r = self.now.changes(&self.saved)?;
            r.action = edit.name.into();
            r.args.retain(|k, _| edit.args.iter().any(|a| a.name == k));
            return (r.args.len() > 1).then_some(r);
        }
        if !self.adding {
            let r = self.now.changes(&self.saved)?;
            return Some(match self.whole {
                Some(true) => r.yes("series"),
                _ => r,
            });
        }
        let new = catalog::find("task.new")?;
        if first(&self.now, "title").trim().is_empty() {
            return None;
        }
        let mut r = self.now.request();
        r.action = new.name.into();
        r.args.retain(|k, _| new.args.iter().any(|a| a.name == k));
        if r.args.contains_key("steps") {
            r = r.text("steps", &field(&self.now, "steps").join("\n"));
        }
        Some(r)
    }

    /// What the form changed that the series it comes from also holds.
    fn of_the_series(&self) -> Vec<String> {
        TEMPLATE
            .iter()
            .filter(|f| field(&self.now, f) != field(&self.saved, f))
            .map(|f| say(&format!("desktop-occurrence-{f}"), &[]))
            .collect()
    }

    /// Whether saving must first ask if the change is for this one only or the whole series.
    fn asks_whole(&self) -> bool {
        self.of_series.is_some() && self.whole.is_none() && !self.of_the_series().is_empty()
    }

    /// Writes the form in the window.
    pub fn fill(&self, ui: &App, b: &Board, colours: &Colours) {
        let s = ui.global::<Sheet>();
        let f = &self.now;
        s.set_number(self.number().into());
        s.set_series_says(self.series_says.clone().into());
        s.set_series_number(
            self.of_series
                .map(|n| n.to_string())
                .unwrap_or_default()
                .into(),
        );
        s.set_ruling(self.ruling.is_some());
        s.set_rule_rows(model(
            self.ruling.as_ref().map(rule_rows).unwrap_or_default(),
        ));
        s.set_title(first(f, "title").into());
        s.set_focused(
            self.number()
                .parse()
                .is_ok_and(|n: u64| b.focus.contains(&n)),
        );
        s.set_column(first(f, "column").into());
        s.set_priority(first(f, "priority").into());
        s.set_deadline(first(f, "deadline").into());
        s.set_estimate(first(f, "estimate").into());
        s.set_reminders(field(f, "remind").join(" ").into());
        s.set_until(first(f, "until").into());
        s.set_spent(first(f, "spent").into());
        s.set_reason(first(f, "reason").into());
        s.set_description(first(f, "desc").into());
        s.set_refs(model(
            field(f, "ref")
                .iter()
                .map(slint::SharedString::from)
                .collect(),
        ));
        let git = self
            .number()
            .parse::<u64>()
            .ok()
            .and_then(|n| b.cards.iter().find(|c| c.number == n))
            .and_then(|c| c.git.clone());
        let words = git
            .as_ref()
            .map(|g| crate::git_words(g, "desktop-form-git"));
        let (ahead, changes, state) = words.unwrap_or_default();
        s.set_branch(
            git.as_ref()
                .map(|g| g.branch.clone())
                .unwrap_or_default()
                .into(),
        );
        s.set_ahead(ahead.into());
        s.set_changes(changes.into());
        s.set_git_state(state.into());
        s.set_worktree(git.map(|g| g.path).unwrap_or_default().into());
        s.set_labelled(field(f, "label").join(" ").into());
        s.set_labels(model(
            field(f, "label")
                .iter()
                .map(|l| {
                    let (back, ink) =
                        label_pill(colours, b.labels.get(l).map_or("", String::as_str));
                    Pill {
                        text: l.into(),
                        back: crate::colour(back),
                        ink: crate::colour(ink),
                    }
                })
                .collect(),
        ));
        s.set_serves(
            field(f, "objective")
                .iter()
                .filter_map(|n| b.objectives.get(&n.parse().ok()?))
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
                .into(),
        );
        let taken = self.taken.taken();
        let steps: Vec<StepData> = field(f, "steps")
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let (done, title) = steps::read(l);
                StepData {
                    title: title.into(),
                    done,
                    chosen: taken.contains(&(i as u64)),
                }
            })
            .collect();
        let done = steps.iter().filter(|x| x.done).count().to_string();
        s.set_steps_said(
            match steps.len() {
                0 => say("desktop-form-no-steps", &[]),
                n => say(
                    "desktop-form-steps",
                    &[("done", &done), ("all", &n.to_string())],
                ),
            }
            .into(),
        );
        s.set_asking(
            match (self.asking, taken.as_slice()) {
                (false, _) | (_, []) => String::new(),
                (true, [one]) => say(
                    "desktop-ask-steps",
                    &[
                        ("count", "1"),
                        (
                            "step",
                            &steps
                                .get(*one as usize)
                                .map(|x| x.title.to_string())
                                .unwrap_or_default(),
                        ),
                    ],
                ),
                (true, all) => say(
                    "desktop-ask-steps",
                    &[("count", &all.len().to_string()), ("step", "")],
                ),
            }
            .into(),
        );
        s.set_steps(crate::refill(&s.get_steps(), steps));
        let others = |name: &str| {
            model(
                field(f, name)
                    .iter()
                    .map(|n| Other {
                        key: n.into(),
                        said: named(b, n).into(),
                    })
                    .collect(),
            )
        };
        s.set_blockers(others("blocker"));
        s.set_links(others("link"));
        let on = self.calendar.day;
        s.set_days(model(
            month(on)
                .into_iter()
                .map(|d| match d {
                    Some(d) => DayData {
                        said: d.ymd().2.to_string().into(),
                        key: d.to_string().into(),
                        on: d == on,
                        gone: self.today.days_until(d) < 0,
                    },
                    None => DayData::default(),
                })
                .collect(),
        ));
        let (y, m, _) = on.ymd();
        s.set_month(say(&format!("desktop-month-{m}"), &[]).into());
        s.set_year(y.to_string().into());
        s.set_cells(model(cells(self.calendar)));
        s.set_marked(self.calendar.marked().to_string().into());
    }

    /// What the picker of a kind offers, as the person narrows it, and the label it would make.
    pub fn ticks(
        &self,
        kind: &str,
        query: &str,
        b: &Board,
        colours: &Colours,
    ) -> (Vec<Tick>, String) {
        let on = field(&self.now, kind);
        let tick = |key: String, said: String, colour: Color, count: String| Tick {
            on: on.contains(&key),
            key: key.into(),
            said: said.into(),
            colour,
            count: count.into(),
        };
        let none = Color::from_argb_u8(0, 0, 0, 0);
        let all: Vec<Tick> = match kind {
            "label" => b
                .labels
                .iter()
                .filter(|(l, _)| !b.for_objectives.contains(l))
                .map(|(l, c)| {
                    let c = if c.is_empty() {
                        cairn_core::model::colour::of(l)
                    } else {
                        c
                    };
                    let count = b.cards.iter().filter(|x| x.labels.contains(l)).count();
                    tick(
                        l.clone(),
                        l.clone(),
                        role(colours, &format!("label.{c}")),
                        count.to_string(),
                    )
                })
                .collect(),
            "objective" => b
                .objectives
                .iter()
                .map(|(n, t)| tick(n.to_string(), t.clone(), none, String::new()))
                .collect(),
            "blocker" | "link" => {
                let me = self.number();
                let mut cards: Vec<_> = b
                    .cards
                    .iter()
                    .filter(|c| c.number.to_string() != me)
                    .collect();
                cards.sort_by_key(|c| std::cmp::Reverse(c.number));
                cards
                    .iter()
                    .map(|c| {
                        tick(
                            c.number.to_string(),
                            format!("#{} {}", c.number, c.title),
                            none,
                            String::new(),
                        )
                    })
                    .collect()
            }
            "column" => COLUMNS
                .iter()
                .map(|c| tick(c.to_string(), c.to_string(), none, String::new()))
                .collect(),
            "priority" => PRIORITIES
                .iter()
                .map(|p| tick(p.to_string(), p.to_string(), none, String::new()))
                .collect(),
            _ => vec![],
        };
        let q = query.trim().to_lowercase();
        let shown = all
            .into_iter()
            .filter(|t| t.said.to_lowercase().contains(&q))
            .collect();
        let name = cairn_core::model::label::folded(query);
        let offer = match kind == "label" && !name.is_empty() && !b.labels.contains_key(&name) {
            true => say("desktop-form-create", &[("label", &name)]),
            false => String::new(),
        };
        (shown, offer)
    }

    /// Ticks or unticks a value; a column or a priority is one value, and closes the picker.
    pub fn tick(&mut self, kind: &str, key: &str) -> bool {
        let name = kind;
        let mut v = field(&self.now, name).to_vec();
        let one = matches!(kind, "column" | "priority");
        match (one, v.iter().position(|x| x == key)) {
            (true, _) => v = vec![key.to_string()],
            (false, Some(at)) => {
                v.remove(at);
            }
            (false, None) => v.push(key.to_string()),
        }
        if kind == "label" {
            v.sort();
        }
        put(&mut self.now, name, &v);
        one
    }

    /// Adds a step, ticks or unticks one, or deletes one.
    pub fn stepped(&mut self, at: i32, what: &str) {
        let mut v = field(&self.now, "steps").to_vec();
        let at = usize::try_from(at).ok().filter(|a| *a < v.len());
        match (at, what) {
            (None, t) if !t.trim().is_empty() => v.push(format!("[ ] {}", t.trim())),
            (Some(a), "tick") => {
                let (done, title) = steps::read(&v[a]);
                v[a] = format!("[{}] {title}", if done { " " } else { "x" });
            }
            (Some(a), "delete") => {
                v.remove(a);
            }
            _ => {}
        }
        put(&mut self.now, "steps", &v);
    }

    /// The steps as one run, for choosing them as cards are chosen.
    fn runs(&self) -> Vec<Vec<u64>> {
        vec![(0..field(&self.now, "steps").len() as u64).collect()]
    }

    /// Chooses a step, or gathers it with those taken.
    pub fn step_clicked(&mut self, at: i32, how: &str) {
        let how = match how {
            "keep" => return,
            "gather" => Click::Gather,
            "stretch" => Click::Stretch,
            _ => Click::Choose,
        };
        let runs = self.runs();
        if let Ok(at) = u64::try_from(at) {
            self.taken.click(at, how, &runs);
        }
        self.asking = false;
    }

    /// Does what a key asks of the steps taken; true when the steps changed.
    pub fn steps_key(&mut self, key: &str) -> bool {
        let taken: Vec<usize> = self.taken.taken().iter().map(|n| *n as usize).collect();
        let v = field(&self.now, "steps").to_vec();
        let changed = match key {
            "space" if !taken.is_empty() => steps::ticked(&v, &taken),
            "confirm" if self.asking => {
                self.taken = Screen::default();
                steps::without(&v, &taken)
            }
            _ => {
                self.asking = match key {
                    "delete" => !taken.is_empty(),
                    "all" => {
                        self.taken.chosen = (!v.is_empty()).then_some(0);
                        self.taken.gathered = (0..v.len() as u64).collect();
                        false
                    }
                    _ => false,
                };
                return false;
            }
        };
        self.asking = false;
        put(&mut self.now, "steps", &changed);
        true
    }

    /// Renames the step at `at`.
    pub fn step_renamed(&mut self, at: i32, title: &str) {
        let v = field(&self.now, "steps").to_vec();
        if let Ok(at) = usize::try_from(at) {
            put(&mut self.now, "steps", &steps::renamed(&v, at, title));
        }
    }

    /// Drops the step carried, with those taken with it, above or below the step `onto`.
    pub fn steps_dropped(&mut self, carried: i32, onto: i32, above: bool) {
        let (Ok(carried), Ok(onto)) = (u64::try_from(carried), usize::try_from(onto)) else {
            return;
        };
        let mut taken = self.taken.taken();
        if !taken.contains(&carried) {
            taken = vec![carried];
        }
        let taken: Vec<usize> = taken.iter().map(|n| *n as usize).collect();
        let v = field(&self.now, "steps").to_vec();
        put(
            &mut self.now,
            "steps",
            &steps::carried(&v, &taken, onto, above),
        );
        self.taken = Screen::default();
    }

    /// Sets the deadline; an empty one clears it.
    pub fn day(&mut self, said: &str) {
        let was = first(&self.now, "deadline");
        let hour = was.split_once(' ').map(|(_, h)| h);
        let said = match (said.trim(), hour) {
            ("", _) | (_, None) => said.trim().to_string(),
            (d, Some(h)) if !d.contains(':') => format!("{d} {h}"),
            (d, _) => d.to_string(),
        };
        put(&mut self.now, "deadline", std::slice::from_ref(&said));
        if let Some(d) = Day::parse(said.split(' ').next().unwrap_or_default()) {
            self.calendar.day = d;
        }
    }
}

fn named(b: &Board, n: &str) -> String {
    match b.cards.iter().find(|c| c.number.to_string() == n) {
        Some(c) => format!("#{n} {}", c.title),
        None => format!("#{n}"),
    }
}

/// Sends what the form changed; kept, the edit can be undone.
fn save(ui: &App, node: &mut Node, o: &mut Opened, kept: bool) {
    o.typed(ui);
    let s = ui.global::<Sheet>();
    if o.asks_whole() {
        let title = first(&o.saved, "title");
        s.set_whole_title(say("desktop-occurrence-ask", &[("title", &title)]).into());
        let fields = and(&o.of_the_series());
        s.set_whole_says(say("desktop-occurrence-ask-says", &[("fields", &fields)]).into());
        s.set_asking_whole(true);
        return;
    }
    let Some(r) = o.changes() else { return };
    match node.ask(&r) {
        Ok(made) => {
            if o.adding {
                o.adding = false;
                s.set_adding(false);
                let n = made["number"].to_string();
                put(&mut o.now, "number", std::slice::from_ref(&n));
                let column = first(&o.now, "column");
                if let Some((_, after)) = o.after.take().filter(|(c, _)| *c == column) {
                    let _ = node.ask(
                        &Request::new("task.move")
                            .text("number", &n)
                            .text("column", &column)
                            .text("after", &after.to_string()),
                    );
                }
            }
            if kept {
                o.undo.push(o.saved.clone());
            }
            o.saved = o.now.clone();
            o.whole = None;
            s.set_wrong(false);
            s.set_said(say("desktop-form-saved", &[]).into());
        }
        Err(no) => {
            o.refused = Some(o.now.clone());
            s.set_wrong(true);
            s.set_said(refusal(&no, &Style::default()).trim_end().into());
        }
    }
}

/// Reads back under the rule field what it holds.
fn read_rule(ui: &App, typed: &str, today: Day) {
    let (says, next, wrong) = match read_back(typed, today) {
        ReadBack::Nothing => (String::new(), String::new(), false),
        ReadBack::Wrong => (say("desktop-form-rule-wrong", &[]), String::new(), true),
        ReadBack::Reads { says, next } => (says, next, false),
    };
    let s = ui.global::<Sheet>();
    s.set_rule_says(says.into());
    s.set_rule_next(next.into());
    s.set_rule_wrong(wrong);
}

/// Writes in the form what a choice of the rule's picker made.
fn wrote(ui: &App, o: &mut Opened, w: Writes) {
    let s = ui.global::<Sheet>();
    match w {
        Writes::Nothing => {}
        Writes::Rule(r) => {
            s.set_rule(r.clone().into());
            put(&mut o.now, "every", std::slice::from_ref(&r));
            read_rule(ui, &r, o.today);
        }
        Writes::From(d) => {
            s.set_from(d.clone().into());
            put(&mut o.now, "from", &[d]);
        }
    }
}

/// The rows of the rule's picker: a line with no caption is drawn beside the one above.
fn rule_rows(p: &Picker) -> Vec<RuleRow> {
    let seg = |line: usize, d: &cairn_view::picker::Drawn| RuleSeg {
        line: line as i32,
        walked: d.look == Look::Walked,
        ticked: d.look == Look::Ticked,
        choices: model(d.choices.iter().map(|c| c.into()).collect()),
        on: d.on,
        ticks: model(d.ticked.clone()),
    };
    let mut rows: Vec<RuleRow> = vec![];
    for (line, d) in p.drawn(cairn_text::spoken()).iter().enumerate() {
        match rows.last_mut() {
            Some(r) if d.said.is_empty() => {
                r.b = seg(line, d);
                r.has_b = true;
                r.at = r.at || p.line == line;
            }
            _ => rows.push(RuleRow {
                said: d.said.clone().into(),
                at: p.line == line,
                day: p.day as i32,
                a: seg(line, d),
                b: RuleSeg::default(),
                has_b: false,
            }),
        }
    }
    rows
}

/// Shows the conflicts of a task in its form; the ways out, in the order shown.
fn conflicts(ui: &App, task: &J) -> Vec<J> {
    let all = task["conflicts"].as_array().cloned().unwrap_or_default();
    let said: Vec<(String, Vec<String>)> = all
        .iter()
        .map(|c| cairn_view::card::conflict(c, cairn_text::spoken()))
        .collect();
    let s = ui.global::<Sheet>();
    s.set_conflict(
        said.iter()
            .map(|c| c.0.clone())
            .collect::<Vec<_>>()
            .join("\n")
            .into(),
    );
    let ways: Vec<Other> = said
        .iter()
        .flat_map(|c| c.1.clone())
        .map(|w| Other {
            key: Default::default(),
            said: w.into(),
        })
        .collect();
    s.set_conflict_ways(ModelRc::new(VecModel::from(ways)));
    all.iter()
        .flat_map(|c| c["ways"].as_array().cloned().unwrap_or_default())
        .collect()
}

/// Opens a task in its form.
pub fn open(ui: &App, node: &mut Node, held: &mut Held, n: u64, today: Day) {
    let ask = |node: &mut Node, a: &str| node.ask(&Request::new(a).text("number", &n.to_string()));
    let shown = ask(node, "task.show").and_then(|t| Ok((t, ask(node, "trace.show")?)));
    let (task, trace) = match shown {
        Ok(x) => x,
        Err(no) => return ui.set_refused(refusal(&no, &Style::default()).trim_end().into()),
    };
    let (Some(mut o), Some(b)) = (Opened::of(&task, today), &held.board) else {
        return;
    };
    let of = o.of_series.map(|n| n.to_string());
    if let Some(shown) = of.and_then(|n| {
        node.ask(&Request::new("series.show").text("number", &n))
            .ok()
    }) {
        let lines = series_box(&shown, cairn_text::spoken());
        o.series_says = std::iter::once(o.series_says.clone())
            .chain(lines)
            .collect::<Vec<_>>()
            .join("\n");
    }
    held.ways = conflicts(ui, &task);
    let s = ui.global::<Sheet>();
    s.set_trace(newest_first(&trace).into());
    s.set_notes(task["notes"].as_str().unwrap_or_default().into());
    s.set_tab("details".into());
    s.set_picking("".into());
    s.set_said("".into());
    s.set_wrong(false);
    s.set_adding(false);
    o.fill(ui, b, &held.colours);
    held.screen.open = Some(n);
    held.opened = Some(o);
    ui.set_overlay("task".into());
}

/// Opens a series in the form of a task: saving it changes what the series makes next.
pub fn open_series(ui: &App, node: &mut Node, held: &mut Held, n: u64, today: Day) {
    let shown = node.ask(&Request::new("series.show").text("number", &n.to_string()));
    let shown = match shown {
        Ok(s) => s,
        Err(no) => return ui.set_refused(refusal(&no, &Style::default()).trim_end().into()),
    };
    let (Some(o), Some(b)) = (Opened::series(&shown, today), &held.board) else {
        return;
    };
    let s = ui.global::<Sheet>();
    s.set_trace("".into());
    s.set_notes("".into());
    s.set_tab("details".into());
    s.set_picking("".into());
    s.set_said("".into());
    s.set_wrong(false);
    s.set_adding(false);
    o.fill(ui, b, &held.colours);
    held.opened = Some(o);
    ui.set_overlay("task".into());
}

/// A trace as the form shows it: the last thing done first.
fn newest_first(trace: &J) -> String {
    let said = cairn_text::render(trace, &Style::default());
    let mut acts: Vec<Vec<&str>> = vec![];
    for line in said.lines() {
        match (line.starts_with(' '), acts.last_mut()) {
            (true, Some(act)) => act.push(line),
            _ => acts.push(vec![line]),
        }
    }
    acts.reverse();
    acts.concat().join("\n")
}

/// Reads again the task open, for what was done to it elsewhere: a field the person has not changed takes what the node holds.
pub fn reread(ui: &App, node: &mut Node, held: &mut Held) {
    let Held {
        opened,
        board,
        colours,
        ..
    } = held;
    let Some(o) = opened.as_mut().filter(|o| !o.adding && o.series.is_none()) else {
        return;
    };
    let n = o.number();
    let mut ask = |a: &str| node.ask(&Request::new(a).text("number", &n));
    let (Ok(task), Ok(trace)) = (ask("task.show"), ask("trace.show")) else {
        return;
    };
    let Some(fresh) = Opened::of(&task, o.today) else {
        return;
    };
    ui.global::<Sheet>().set_trace(newest_first(&trace).into());
    if fresh.saved == o.saved {
        return;
    }
    o.typed(ui);
    for f in &mut o.now.fields {
        if f.value == field(&o.saved, f.name) {
            f.value = field(&fresh.saved, f.name).to_vec();
        }
    }
    for f in &fresh.saved.fields {
        if f.value != field(&o.saved, f.name) {
            for old in std::iter::once(&mut o.was).chain(o.undo.iter_mut()) {
                put(old, f.name, &f.value);
            }
        }
    }
    o.saved = fresh.saved;
    if let Some(b) = board {
        o.fill(ui, b, colours);
    }
}

/// What the window's timer does to the form open: keeps a draft, or saves what was typed once the typing paused, never again what was refused.
pub fn tick(ui: &App, node: &mut Node, held: &mut Held) {
    if held.opened.as_ref().is_some_and(|o| o.adding) {
        return keep(ui, node, held);
    }
    let (Some(o), Some(b)) = (held.opened.as_mut(), held.board.as_ref()) else {
        return;
    };
    o.typed(ui);
    if o.asks_whole() {
        return;
    }
    let now = Some(o.now.clone());
    if std::mem::replace(&mut o.paused, now.clone()) != now {
        return;
    }
    if o.refused == now {
        let s = ui.global::<Sheet>();
        s.set_wrong(false);
        s.set_said("".into());
        return;
    }
    save(ui, node, o, true);
    o.fill(ui, b, &held.colours);
}

/// Lets go of the draft kept.
pub fn forget(node: &mut Node, held: &mut Held) {
    let r = Request::new("config.set")
        .text("key", "window.draft")
        .text("value", "")
        .text("level", "device");
    if node.ask(&r).is_ok() {
        held.kept_draft.clear();
    }
}

/// Keeps what a form adding a task holds for the next window, or lets go of it once the form holds nothing.
pub fn keep(ui: &App, node: &mut Node, held: &mut Held) {
    let draft = match held.opened.as_mut() {
        Some(o) => {
            o.typed(ui);
            o.draft()
        }
        None => String::new(),
    };
    if draft == held.kept_draft {
        return;
    }
    let r = Request::new("config.set")
        .text("key", "window.draft")
        .text("value", &draft)
        .text("level", "device");
    if node.ask(&r).is_ok() {
        held.kept_draft = draft;
    }
}

/// Where a new task goes: a column, and the card it goes after.
pub type Place = (Option<String>, Option<u64>);

/// Opens the form of a new task, in the column given, of the chosen card, or the first; a draft kept is asked about first, or picked up, or left.
pub fn add(ui: &App, held: &mut Held, at: Place, draft: Option<bool>, today: Day) {
    let Some(b) = &held.board else { return };
    if draft.is_none() && !held.kept_draft.is_empty() {
        let kept = serde_json::from_str::<J>(&held.kept_draft).unwrap_or_default();
        let title = kept["title"][0].as_str().unwrap_or_default();
        crate::question(ui, held, "desktop-ask-draft", &[("title", title)], vec![]);
        ui.set_ask_no(say("desktop-ask-draft-no", &[]).into());
        held.draft_at = Some(at);
        return;
    }
    let (column, after) = at;
    let column = column.unwrap_or_else(|| {
        held.screen
            .chosen
            .and_then(|n| b.cards.iter().find(|c| c.number == n))
            .map_or(COLUMNS[0], |c| c.column.as_str())
            .to_string()
    });
    let Some(mut o) = Opened::adding(&column, today) else {
        return;
    };
    o.after = after.map(|a| (column, a));
    if draft == Some(true) {
        let kept = held.kept_draft.clone();
        o.picked_up(&kept);
    }
    if let Some(n) = held.objective.filter(|_| ui.get_page() == "objectives") {
        o.tick("objective", &n.to_string());
    }
    let s = ui.global::<Sheet>();
    s.set_trace("".into());
    s.set_notes("".into());
    s.set_tab("details".into());
    s.set_picking("".into());
    s.set_said("".into());
    s.set_wrong(false);
    s.set_adding(true);
    s.set_leaving(false);
    s.set_recurs(ui.get_pages().iter().any(|p| p == "series"));
    s.set_rule(first(&o.now, "every").into());
    s.set_from(first(&o.now, "from").into());
    s.set_rule_says("".into());
    s.set_rule_next("".into());
    s.set_rule_wrong(false);
    o.fill(ui, b, &held.colours);
    held.screen.open = None;
    held.opened = Some(o);
    ui.set_overlay("task".into());
}

/// The cells a calendar's grid offers: the twelve months, or twelve years.
pub(crate) fn cells(calendar: Calendar) -> Vec<Other> {
    let months = calendar.view == View::Months;
    calendar
        .cells()
        .into_iter()
        .map(|c| Other {
            key: c.to_string().into(),
            said: match months {
                true => say(&format!("desktop-month-short-{c}"), &[]),
                false => c.to_string(),
            }
            .into(),
        })
        .collect()
}

/// Wires the form's callbacks: each change is shown at once and saved; typing is saved by the window's timer.
pub fn wire(
    ui: &App,
    node: Rc<RefCell<Node>>,
    held: Rc<RefCell<Held>>,
    refresh: impl Fn() + Clone + 'static,
) {
    let s = ui.global::<Sheet>();
    let with = {
        let (ui, node, held, refresh) = (ui.as_weak(), node.clone(), held.clone(), refresh.clone());
        move |f: &dyn Fn(&App, &mut Node, &mut Opened, &Board, &Colours) -> bool| {
            let Some(ui) = ui.upgrade() else { return };
            let colours = held.borrow().colours.clone();
            let saved = {
                let h = &mut *held.borrow_mut();
                let (Some(o), Some(b)) = (h.opened.as_mut(), h.board.as_ref()) else {
                    return;
                };
                o.typed(&ui);
                let send = f(&ui, &mut node.borrow_mut(), o, b, &colours);
                if send {
                    save(&ui, &mut node.borrow_mut(), o, true);
                }
                o.fill(&ui, b, &colours);
                send
            };
            if saved {
                refresh();
            }
        }
    };
    let picked = |ui: &App, o: &Opened, b: &Board, colours: &Colours| {
        let s = ui.global::<Sheet>();
        let (ticks, offer) = o.ticks(&s.get_picking(), &s.get_query(), b, colours);
        s.set_ticks(crate::refill(&s.get_ticks(), ticks));
        s.set_offer(offer.into());
    };
    s.on_pick({
        let with = with.clone();
        move |kind| {
            with(&|ui, _, o, b, c| {
                o.typed(ui);
                let s = ui.global::<Sheet>();
                s.set_picking(kind.clone());
                o.before = o.now.clone();
                if kind == "deadline" {
                    o.calendar = Calendar::on(&first(&o.now, "deadline"), o.today);
                }
                s.set_refused_pick("".into());
                s.set_refused_why("".into());
                picked(ui, o, b, c);
                let on = s.get_ticks().iter().position(|t| t.on).unwrap_or(0);
                s.set_at(on as i32);
                false
            })
        }
    });
    s.on_queried({
        let with = with.clone();
        move |_| {
            with(&|ui, _, o, b, c| {
                picked(ui, o, b, c);
                false
            })
        }
    });
    s.on_tick({
        let with = with.clone();
        move |key| {
            with(&|ui, _, o, b, c| {
                let s = ui.global::<Sheet>();
                let (twice, why) = counted_twice(o, b, &s.get_picking(), &key);
                s.set_refused_pick(twice.into());
                s.set_refused_why(why.into());
                if !s.get_refused_pick().is_empty() {
                    return true;
                }
                if o.tick(&s.get_picking(), &key) {
                    s.set_picking("".into());
                }
                picked(ui, o, b, c);
                true
            })
        }
    });
    s.on_create({
        let (with, node, refresh) = (with.clone(), node.clone(), refresh.clone());
        move |label| {
            let r = Request::new("label.new").text("label", label.trim());
            if node.borrow_mut().ask(&r).is_ok() {
                refresh();
            }
            with(&|ui, _, o, b, c| {
                o.tick("label", &cairn_core::model::label::folded(&label));
                ui.global::<Sheet>().set_query("".into());
                picked(ui, o, b, c);
                true
            })
        }
    });
    s.on_stepped({
        let with = with.clone();
        move |at, what| {
            with(&|_, _, o, _, _| {
                o.stepped(at, &what);
                true
            })
        }
    });
    s.on_step_clicked({
        let with = with.clone();
        move |at, how| {
            with(&|_, _, o, _, _| {
                o.step_clicked(at, &how);
                false
            })
        }
    });
    s.on_steps_key({
        let with = with.clone();
        move |key| with(&|_, _, o, _, _| o.steps_key(&key))
    });
    s.on_step_renamed({
        let with = with.clone();
        move |at, title| {
            with(&|_, _, o, _, _| {
                o.step_renamed(at, &title);
                true
            })
        }
    });
    s.on_steps_dropped({
        let with = with.clone();
        move |carried, onto, above| {
            with(&|_, _, o, _, _| {
                o.steps_dropped(carried, onto, above);
                true
            })
        }
    });
    s.on_conflict_way({
        let (ui, node, held, refresh) = (ui.as_weak(), node.clone(), held.clone(), refresh.clone());
        move |i| {
            let Some(ui) = ui.upgrade() else { return };
            let Some(w) = held.borrow().ways.get(i as usize).cloned() else {
                return;
            };
            if let Err(no) = node.borrow_mut().ask(&cairn_ipc::request_of(&w)) {
                return ui.set_refused(refusal(&no, &Style::default()).trim_end().into());
            }
            refresh();
            let n = held.borrow().opened.as_ref().map(|o| o.number());
            if let Some(n) = n {
                let shown = node
                    .borrow_mut()
                    .ask(&Request::new("task.show").text("number", &n));
                if let Ok(t) = shown {
                    held.borrow_mut().ways = conflicts(&ui, &t);
                }
            }
        }
    });
    s.on_unlinked({
        let with = with.clone();
        move |kind, key| {
            with(&|_, _, o, _, _| {
                o.tick(&kind, &key);
                true
            })
        }
    });
    s.on_day({
        let with = with.clone();
        move |said| {
            with(&|ui, _, o, _, _| {
                o.day(&said);
                ui.global::<Sheet>().set_picking("".into());
                true
            })
        }
    });
    s.on_pick_key({
        let with = with.clone();
        move |key| {
            with(&|ui, _, o, _, _| {
                let s = ui.global::<Sheet>();
                if s.get_picking() != "deadline" {
                    s.set_picking("".into());
                    o.now = o.before.clone();
                    return true;
                }
                match key.as_str() {
                    "enter" if o.calendar.view == View::Days => {
                        o.day(&o.calendar.day.to_string());
                        s.set_picking("".into());
                        return true;
                    }
                    "enter" | "esc" if o.calendar.back() => {}
                    "esc" => s.set_picking("".into()),
                    k => {
                        o.calendar.key(k, o.today);
                    }
                }
                false
            })
        }
    });
    s.on_cell({
        let with = with.clone();
        move |cell| {
            with(&|_, _, o, _, _| {
                o.calendar.pick(cell.parse().unwrap_or_default());
                false
            })
        }
    });
    s.on_month_moved({
        let with = with.clone();
        move |n| {
            with(&|_, _, o, _, _| {
                o.calendar.page(i64::from(n));
                false
            })
        }
    });
    s.on_save({
        let (with, ui, node, held) = (with.clone(), ui.as_weak(), node.clone(), held.clone());
        move || {
            with(&|_, _, _, _, _| true);
            if let Some(ui) = ui.upgrade() {
                keep(&ui, &mut node.borrow_mut(), &mut held.borrow_mut());
            }
        }
    });
    s.on_ruled({
        let (ui, held) = (ui.as_weak(), held.clone());
        move |typed| {
            let Some(ui) = ui.upgrade() else { return };
            let Some(o) = held.borrow_mut().opened.as_mut().map(|o| {
                o.ruling = None;
                o.today
            }) else {
                return;
            };
            ui.global::<Sheet>().set_ruling(false);
            read_rule(&ui, &typed, o);
        }
    });
    s.on_rule_open({
        let with = with.clone();
        move || {
            with(&|ui, _, o, _, _| {
                let s = ui.global::<Sheet>();
                o.ruling = Some(Picker::open(&s.get_rule(), &s.get_from(), o.today));
                false
            })
        }
    });
    s.on_rule_pick({
        let with = with.clone();
        move |line, at| {
            with(&|ui, _, o, _, _| {
                if let Some(w) = o
                    .ruling
                    .as_mut()
                    .map(|p| p.pick(line as usize, i64::from(at)))
                {
                    wrote(ui, o, w);
                }
                false
            })
        }
    });
    s.on_rule_step({
        let with = with.clone();
        move |line, by| {
            with(&|ui, _, o, _, _| {
                if let Some(w) = o
                    .ruling
                    .as_mut()
                    .map(|p| p.step(line as usize, i64::from(by)))
                {
                    wrote(ui, o, w);
                }
                false
            })
        }
    });
    s.on_rule_key({
        let with = with.clone();
        move |key| {
            let taken = std::cell::Cell::new(false);
            with(&|ui, _, o, _, _| {
                match key.as_str() {
                    "enter" => o.ruling = None,
                    "esc" => {
                        let Some(p) = o.ruling.take() else {
                            return false;
                        };
                        let (rule, from) = p.was();
                        wrote(ui, o, Writes::Rule(rule.to_string()));
                        wrote(ui, o, Writes::From(from.to_string()));
                    }
                    k => match o.ruling.as_mut().and_then(|p| p.key(k)) {
                        Some(w) => wrote(ui, o, w),
                        None => return false,
                    },
                }
                taken.set(true);
                false
            });
            taken.get()
        }
    });
    s.on_whole({
        let with = with.clone();
        move |all| {
            with(&|ui, _, o, _, _| {
                ui.global::<Sheet>().set_asking_whole(false);
                o.whole = Some(all);
                true
            })
        }
    });
    s.on_skip({
        let (ui, node, held, refresh) = (ui.as_weak(), node.clone(), held.clone(), refresh.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let n = match held.borrow().opened.as_ref() {
                Some(o) => o.number(),
                None => return,
            };
            let told = node
                .borrow_mut()
                .ask(&Request::new("task.skip").text("number", &n));
            match told {
                Ok(_) => {
                    ui.set_overlay("".into());
                    ui.invoke_let_go();
                    refresh();
                }
                Err(no) => {
                    let s = ui.global::<Sheet>();
                    s.set_wrong(true);
                    s.set_said(refusal(&no, &Style::default()).trim_end().into());
                }
            }
        }
    });
    s.on_close({
        let (ui, node, held) = (ui.as_weak(), node.clone(), held.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let adding = held.borrow().opened.as_ref().is_some_and(|o| o.adding);
            match adding {
                true => keep(&ui, &mut node.borrow_mut(), &mut held.borrow_mut()),
                false => ui.global::<Sheet>().invoke_save(),
            }
        }
    });
    s.on_undo({
        let with = with.clone();
        move || {
            with(&|ui, node, o, b, c| {
                if let Some(was) = o.undo.pop() {
                    o.now = was;
                    o.fill(ui, b, c);
                    save(ui, node, o, false);
                }
                false
            })
        }
    });
    s.on_cancel({
        let (with, node, held) = (with.clone(), node.clone(), held.clone());
        move || {
            if held.borrow().opened.as_ref().is_some_and(|o| o.adding) {
                return forget(&mut node.borrow_mut(), &mut held.borrow_mut());
            }
            with(&|ui, node, o, b, c| {
                o.now = o.was.clone();
                o.fill(ui, b, c);
                save(ui, node, o, false);
                true
            })
        }
    });
    s.on_open_notes({
        let ui = ui.as_weak();
        move || {
            let Some(ui) = ui.upgrade() else { return };
            open_folder(&ui.global::<Sheet>().get_notes());
        }
    });
}

/// Opens a notes folder in the file manager, made first when missing.
pub(crate) fn open_folder(folder: &str) {
    let tool = match std::env::consts::OS {
        "macos" => "open",
        "windows" => "explorer",
        _ => "xdg-open",
    };
    let _ = std::fs::create_dir_all(folder);
    let _ = std::process::Command::new(tool).arg(folder).spawn();
}

fn and(names: &[String]) -> String {
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => say(
            "desktop-and",
            &[("first", &rest.join(", ")), ("last", last)],
        ),
        _ => names.join(""),
    }
}

/// Why ticking an objective would count the task twice, and how to put it there; nothing when it would not.
fn counted_twice(o: &Opened, b: &Board, kind: &str, key: &str) -> (String, String) {
    let ticked: Vec<u64> = field(&o.now, kind)
        .iter()
        .filter_map(|k| k.parse().ok())
        .collect();
    let key: u64 = key.parse().unwrap_or_default();
    let parents: Vec<(u64, u64)> = b.tree.iter().map(|(n, p, _)| (*n, *p)).collect();
    let found = (kind == "objective" && !ticked.contains(&key))
        .then(|| cairn_view::tree::twice(&parents, &ticked, key))
        .flatten();
    let Some((parent, subs)) = found else {
        return (String::new(), String::new());
    };
    let title = |n: u64| {
        b.tree
            .iter()
            .find(|t| t.0 == n)
            .map(|t| t.2.clone())
            .unwrap_or_default()
    };
    let named: Vec<String> = subs.iter().map(|n| format!("#{n} {}", title(*n))).collect();
    let twice = say(
        "desktop-form-counted-twice",
        &[
            ("task", &format!("#{}", o.number())),
            ("parent", &format!("#{parent} {}", title(parent))),
            ("subs", &and(&named)),
        ],
    );
    let why = match parent == key {
        true => say(
            "desktop-form-untick-subs",
            &[
                (
                    "subs",
                    &and(&subs.iter().map(|n| title(*n)).collect::<Vec<_>>()),
                ),
                ("parent", &title(parent)),
            ],
        ),
        false => say(
            "desktop-form-untick-parent",
            &[("parent", &title(parent)), ("objective", &title(key))],
        ),
    };
    (twice, why)
}
