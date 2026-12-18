//! The objectives page: the tree, the objective chosen, and what is done to them.

use crate::ui::{App, Fate, GoalLine, GoalTile, Goals, Offer, Pill, TreeRow};
use crate::{Held, Node, colour, refill, role};
use cairn_core::engine::Request;
use cairn_core::input::day::Day;
use cairn_core::refusal::Refusal;
use cairn_text::{Style, refusal};
use cairn_view::card::Card;
use cairn_view::theme::label_pill;
use cairn_view::tree::{self, Hid, Place, Row, Signal, Zone};
use serde_json::Value as J;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

fn say(id: &str, args: &[(&str, &str)]) -> String {
    cairn_text::message(id, args).unwrap_or_default()
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn text(j: &J, k: &str) -> String {
    j[k].as_str().unwrap_or_default().to_string()
}

fn number(o: &J) -> u64 {
    o["number"].as_u64().unwrap_or_default()
}

fn mark(n: &str) -> u64 {
    n.trim_start_matches('#').parse().unwrap_or_default()
}

fn find(all: &[J], n: u64) -> Option<&J> {
    all.iter().find(|o| number(o) == n)
}

fn kids(all: &[J], n: u64) -> Vec<u64> {
    all.iter()
        .filter(|o| o["parent"].as_u64() == Some(n))
        .map(number)
        .collect()
}

fn above(all: &[J], n: u64) -> Vec<u64> {
    let mut out = vec![];
    let mut at = find(all, n).and_then(|o| o["parent"].as_u64());
    while let Some(p) = at.filter(|p| *p != n && !out.contains(p)) {
        out.push(p);
        at = find(all, p).and_then(|o| o["parent"].as_u64());
    }
    out
}

fn path(all: &[J], n: u64) -> String {
    above(all, n)
        .iter()
        .rev()
        .chain([&n])
        .filter_map(|x| find(all, *x))
        .map(|o| text(o, "title"))
        .collect::<Vec<_>>()
        .join(" › ")
}

fn day(d: &str, words: usize, skip: usize) -> String {
    Day::parse(d).map_or(d.to_string(), |d| {
        d.long()
            .split(' ')
            .skip(skip)
            .take(words)
            .collect::<Vec<_>>()
            .join(" ")
    })
}

fn standing(held: &Held, state: &str) -> Pill {
    let k = |p: &str| match held.colours.contains_key(&format!("standing.{state}.{p}")) {
        true => format!("standing.{state}.{p}"),
        false => format!("standing.dropped.{p}"),
    };
    Pill {
        text: state.into(),
        back: role(&held.colours, &k("back")),
        ink: role(&held.colours, &k("ink")),
    }
}

fn label(held: &Held, l: &str) -> Pill {
    let named = held.board.as_ref().and_then(|b| b.labels.get(l).cloned());
    let (back, ink) = label_pill(&held.colours, named.as_deref().unwrap_or_default());
    Pill {
        text: l.into(),
        back: colour(back),
        ink: colour(ink),
    }
}

fn counted(o: &J) -> (u64, u64) {
    let n = |k: &str| o["progress"]["tasks"][k].as_u64().unwrap_or_default();
    (n("done"), n("total"))
}

fn signal(held: &Held, all: &[J], n: u64, today: Day) -> (String, Vec<SharedString>) {
    let hid_line = |h: &Hid| match &h.late {
        Some(d) => say(
            "desktop-objective-hid-late",
            &[
                ("objective", &format!("#{} {}", h.number, h.title)),
                ("day", &day(d, 3, 0)),
            ],
        ),
        None => say(
            "desktop-objective-hid-waits",
            &[
                ("objective", &format!("#{} {}", h.number, h.title)),
                ("on", &format!("#{} {}", h.on.0, h.on.1)),
            ],
        ),
    };
    match tree::signal(all, n, &held.open, today) {
        Signal::Nothing => (String::new(), vec![]),
        Signal::Late(d) => (
            say("desktop-objective-late", &[("day", &day(&d, 2, 1))]),
            vec![],
        ),
        Signal::Waits(t) => (
            say(
                "desktop-objective-waits-on",
                &[("objectives", &t.join(", "))],
            ),
            vec![],
        ),
        Signal::Hides(h) => {
            let first = &h[0];
            let said = match &first.late {
                Some(_) => say(
                    "desktop-objective-hides-late",
                    &[("objective", &format!("#{} {}", first.number, first.title))],
                ),
                None => say(
                    "desktop-objective-hides-waits",
                    &[
                        ("objective", &format!("#{}", first.number)),
                        ("on", &format!("#{}", first.on.0)),
                    ],
                ),
            };
            let said = match h.len() - 1 {
                0 => said,
                more => format!("{said} +{more}"),
            };
            (said, h.iter().map(|x| hid_line(x).into()).collect())
        }
    }
}

fn line(c: &Card, serves: String) -> GoalLine {
    let right = match (serves.is_empty(), c.spent.is_empty()) {
        (true, false) => format!("{} · {}", c.column, c.spent),
        _ => c.column.clone(),
    };
    GoalLine {
        number: format!("#{}", c.number).into(),
        title: c.title.clone().into(),
        right: right.into(),
        serves: serves.into(),
        done: c.column == "done",
    }
}

fn ranked<'a>(cards: impl Iterator<Item = &'a Card>) -> Vec<&'a Card> {
    let mut out: Vec<&Card> = cards.filter(|c| !c.archived).collect();
    out.sort_by_key(|c| match c.column.as_str() {
        "current" => 0,
        "done" => 2,
        _ => 1,
    });
    out
}

/// Shows the tree and the objective chosen from the node.
pub fn show(ui: &App, node: &mut Node, held: &mut Held, today: Day) -> Result<(), Refusal> {
    let g = ui.global::<Goals>();
    let all = held
        .board
        .as_ref()
        .map_or(J::Null, |b| b.objective_list.clone());
    let all = all["objectives"].as_array().cloned().unwrap_or_default();
    let narrowed = held.filters.narrows_objectives();
    let rows: Vec<(Row, bool)> = match narrowed {
        false => tree::rows(&all, &held.open)
            .into_iter()
            .map(|r| (r, false))
            .collect(),
        true => tree::kept(&all, &held.filters),
    };
    let chosen = held
        .objective
        .filter(|n| find(&all, *n).is_some())
        .or_else(|| rows.first().map(|r| r.0.number));
    held.objective = chosen;
    let shown: Vec<TreeRow> = rows
        .iter()
        .map(|(r, holds)| {
            let (signal, hides) = signal(held, &all, r.number, today);
            let (done, total) = find(&all, r.number).map(counted).unwrap_or_default();
            TreeRow {
                number: format!("#{}", r.number).into(),
                title: r.title.clone().into(),
                depth: r.depth as i32,
                kids: match r.kids {
                    0 => SharedString::new(),
                    n => format!("· {n}").into(),
                },
                open: held.open.contains(&r.number) || narrowed,
                part: r.percent as f32 / 100.0,
                said: format!("{done}/{total} · {}%", r.percent).into(),
                state: standing(held, &r.state),
                edge: role(&held.colours, &format!("priority.{}", r.priority)),
                label: match r.label.is_empty() {
                    true => Pill::default(),
                    false => label(held, &r.label),
                },
                signal: signal.into(),
                hides: model(hides),
                chosen: Some(r.number) == chosen || held.gathered.contains(&r.number),
                last: r.last,
                holds: *holds,
            }
        })
        .collect();
    g.set_tree(refill(&g.get_tree(), shown));
    held.goals = all.clone();
    held.shown = rows.into_iter().map(|r| r.0).collect();
    let Some(o) = chosen.and_then(|n| find(&all, n)) else {
        g.set_number(SharedString::new());
        return Ok(());
    };
    detail(ui, held, &all, o, today);
    let shown = node.ask(&Request::new("objective.show").text("number", &number(o).to_string()))?;
    g.set_notes(text(&shown, "notes").into());
    g.set_tokens(match shown["tokens_in"].as_u64() {
        None => SharedString::new(),
        Some(i) => {
            let n = |k: &str| shown[k].as_u64().unwrap_or_default();
            let said = say(
                "desktop-tip-tokens-said",
                &[
                    ("in", &cairn_view::agents::tokens(i)),
                    ("out", &cairn_view::agents::tokens(n("tokens_out"))),
                    ("sessions", &n("sessions").to_string()),
                ],
            );
            say("desktop-objective-tokens", &[("said", &said)]).into()
        }
    });
    Ok(())
}

fn detail(ui: &App, held: &Held, all: &[J], o: &J, today: Day) {
    let g = ui.global::<Goals>();
    let n = number(o);
    let subs = kids(all, n);
    let named =
        |x: u64| find(all, x).map_or(format!("#{x}"), |w| format!("#{x} {}", text(w, "title")));
    let parent = o["parent"].as_u64();
    let mut facts = match parent {
        Some(p) => vec![say(
            "desktop-objective-sub-of",
            &[("objective", &format!("#{p} {}", path(all, p)))],
        )],
        None if subs.is_empty() => vec![say("desktop-objective-level-one", &[])],
        None => vec![
            say("desktop-objective-level-one", &[]),
            say(
                "desktop-objective-subs",
                &[("count", &subs.len().to_string())],
            ),
        ],
    };
    if !text(o, "deadline").is_empty() {
        facts.push(say(
            "desktop-objective-deadline-on",
            &[("day", &day(&text(o, "deadline"), 4, 0))],
        ));
    }
    g.set_number(format!("#{n}").into());
    g.set_title(text(o, "title").into());
    g.set_facts(facts.join(" · ").into());
    g.set_state(standing(held, &text(o, "state")));
    g.set_labels(model(
        o["labels"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(J::as_str)
            .map(|l| label(held, l))
            .collect(),
    ));
    let offer = |does: &str, caps: &str| Offer {
        does: does.into(),
        said: say(&format!("desktop-objective-{does}"), &[]).into(),
        caps: cairn_text::keys(caps).into(),
    };
    let mut offers = vec![offer("show", "t"), offer("sub", ""), offer("notes", "")];
    offers.extend([offer("edit", "⏎"), offer("delete", "⌘⌫")]);
    g.set_offers(model(offers));
    let (done, total) = counted(o);
    let percent = o["progress"]["percent"].as_u64().unwrap_or_default();
    g.set_counted(match total {
        0 => SharedString::new(),
        _ => say(
            "desktop-objective-counted",
            &[
                ("done", &done.to_string()),
                ("all", &total.to_string()),
                ("percent", &percent.to_string()),
            ],
        )
        .into(),
    });
    g.set_part(if total > 0 {
        done as f32 / total as f32
    } else {
        0.0
    });
    let cards: Vec<Card> = held
        .board
        .as_ref()
        .map(|b| b.cards.clone())
        .unwrap_or_default();
    let own = ranked(cards.iter().filter(|c| c.objectives.contains(&n)));
    let under =
        ranked(cards.iter().filter(|c| {
            !c.objectives.contains(&n) && subs.iter().any(|s| c.objectives.contains(s))
        }));
    let left = own
        .iter()
        .chain(&under)
        .filter(|c| c.column != "done")
        .count();
    g.set_figures(
        say(
            "desktop-objective-figures",
            &[
                (
                    "spent",
                    &match text(o, "time_spent") {
                        s if s.is_empty() => "0".to_string(),
                        s => s,
                    },
                ),
                ("left", &left.to_string()),
            ],
        )
        .into(),
    );
    g.set_note(match subs.is_empty() {
        true => SharedString::new(),
        false => say("desktop-objective-whole", &[]).into(),
    });
    g.set_proposed(match tree::proposed(all, n) {
        true => say("desktop-objective-proposed", &[]).into(),
        false => SharedString::new(),
    });
    let listed = |k: &str| -> Vec<String> {
        o[k].as_array()
            .into_iter()
            .flatten()
            .filter_map(J::as_u64)
            .map(named)
            .collect()
    };
    let waits: Vec<SharedString> = [
        ("waits_on", "desktop-objective-waits"),
        ("waited_on_by", "desktop-objective-waited"),
    ]
    .into_iter()
    .filter_map(|(k, id)| {
        let l = listed(k);
        (!l.is_empty()).then(|| say(id, &[("objectives", &l.join(", "))]).into())
    })
    .collect();
    g.set_waits(model(waits));
    g.set_tiles(model(
        subs.iter()
            .filter_map(|s| find(all, *s))
            .map(|s| {
                let (d, t) = counted(s);
                let p = s["progress"]["percent"].as_u64().unwrap_or_default();
                let warn = match tree::signal(all, number(s), &[], today) {
                    Signal::Waits(t) => say(
                        "desktop-objective-waits-on",
                        &[("objectives", &t.join(", "))],
                    ),
                    Signal::Late(d) => say("desktop-objective-late", &[("day", &day(&d, 2, 1))]),
                    _ => String::new(),
                };
                GoalTile {
                    number: format!("#{}", number(s)).into(),
                    title: text(s, "title").into(),
                    state: standing(held, &text(s, "state")),
                    counts: format!("{d}/{t} · {p}%").into(),
                    part: p as f32 / 100.0,
                    warn: warn.into(),
                }
            })
            .collect(),
    ));
    g.set_own_head(match subs.is_empty() {
        true => say("desktop-objective-own", &[]).into(),
        false => say("desktop-objective-itself", &[("title", &text(o, "title"))]).into(),
    });
    g.set_own(model(own.iter().map(|c| line(c, String::new())).collect()));
    g.set_subs_head(match subs.is_empty() {
        true => SharedString::new(),
        false => say("desktop-objective-in-subs", &[]).into(),
    });
    g.set_in_subs(model(
        under
            .iter()
            .map(|c| {
                let serves: Vec<String> = subs
                    .iter()
                    .filter(|s| c.objectives.contains(s))
                    .filter_map(|s| find(all, *s).map(|x| text(x, "title")))
                    .collect();
                line(c, serves.join(", "))
            })
            .collect(),
    ));
}

/// The place a drag would land, and what the tag beside it says.
fn landing(held: &Held, g: &Goals) -> Option<(u64, Place)> {
    let dragged = mark(&g.get_carrying());
    let (over, zone) = tree::aimed(
        &held.shown,
        usize::try_from(g.get_over()).unwrap_or(usize::MAX),
        g.get_over_part(),
        g.get_over_left(),
    );
    let over = over.filter(|_| g.get_over() >= 0);
    let zone = if over.is_none() { Zone::After } else { zone };
    tree::dropped(&held.goals, dragged, over, zone).map(|p| (dragged, p))
}

fn landing_said(p: Place) -> String {
    match p {
        Place::Under(n) => say("desktop-landing-under", &[("objective", &n.to_string())]),
        Place::First(None) => say("desktop-landing-first", &[]),
        Place::First(Some(n)) => say(
            "desktop-landing-first-under",
            &[("objective", &n.to_string())],
        ),
        Place::After(n) => say("desktop-landing-after", &[("objective", &n.to_string())]),
        Place::Last => say("desktop-landing-last", &[]),
    }
}

/// The deletion of an objective as asked so far: what becomes of each sub-objective, and of the tasks.
#[derive(Default, Clone)]
pub struct Deleting {
    number: u64,
    also: Vec<u64>,
    fates: Vec<(u64, String, String)>,
    tasks_fate: String,
}

fn asked(ui: &App, held: &Held, d: &Deleting) {
    let g = ui.global::<Goals>();
    g.set_fates(model(
        d.fates
            .iter()
            .map(|(n, t, f)| Fate {
                number: format!("#{n}").into(),
                title: t.into(),
                fate: f.into(),
            })
            .collect(),
    ));
    let chosen = d.fates.iter().all(|f| !f.2.is_empty());
    let gone: Vec<u64> = std::iter::once(d.number)
        .chain(d.also.iter().copied())
        .chain(d.fates.iter().filter(|f| f.2 == "delete").map(|f| f.0))
        .collect();
    let tasks: Vec<u64> = held
        .board
        .iter()
        .flat_map(|b| &b.cards)
        .filter(|c| c.objectives.iter().any(|o| gone.contains(o)))
        .map(|c| c.number)
        .collect();
    g.set_tasks_asked(match (chosen, tasks.is_empty()) {
        (true, false) => tasks
            .iter()
            .map(|t| format!("#{t}"))
            .collect::<Vec<_>>()
            .join(", ")
            .into(),
        _ => SharedString::new(),
    });
    g.set_tasks_fate(d.tasks_fate.clone().into());
    let ready = chosen && (tasks.is_empty() || !d.tasks_fate.is_empty());
    let gone: Vec<String> = gone.iter().map(|n| format!("#{n}")).collect();
    let said = match gone.split_last() {
        Some((last, rest)) if !rest.is_empty() => say(
            "desktop-objective-delete-these",
            &[("objectives", &rest.join(", ")), ("last", last)],
        ),
        _ => say(
            "desktop-objective-delete-one",
            &[("objective", &gone.join(""))],
        ),
    };
    g.set_confirm(if ready {
        said.into()
    } else {
        SharedString::new()
    });
}

fn deletion(d: &Deleting, tasks: &[u64]) -> Request {
    let of = |f: &str| -> Vec<String> {
        d.fates
            .iter()
            .filter(|x| x.2 == f)
            .map(|x| x.0.to_string())
            .collect()
    };
    let (keep, delete) = (of("keep"), of("delete"));
    let mut r = Request::new("objective.delete")
        .text("number", &d.number.to_string())
        .confirmed();
    if !d.also.is_empty() {
        let also: Vec<String> = d.also.iter().map(u64::to_string).collect();
        r = r.list("also", &also.iter().map(String::as_str).collect::<Vec<_>>());
    }
    if !keep.is_empty() {
        r = r.list("keep", &keep.iter().map(String::as_str).collect::<Vec<_>>());
    }
    if !delete.is_empty() {
        r = r.list(
            "delete",
            &delete.iter().map(String::as_str).collect::<Vec<_>>(),
        );
    }
    if !tasks.is_empty() {
        r = r.text("tasks", &d.tasks_fate);
    }
    r
}

/// Wires the tree, the detail, the deletion and the form.
pub fn wire(
    ui: &App,
    node: Rc<RefCell<Node>>,
    held: Rc<RefCell<Held>>,
    refresh: impl Fn() + Clone + 'static,
) {
    let g = ui.global::<Goals>();
    let ask = {
        let (ui, node, refresh) = (ui.as_weak(), node.clone(), refresh.clone());
        Rc::new(move |r: Request| {
            let Some(ui) = ui.upgrade() else { return };
            let told = node.borrow_mut().ask(&r);
            if let Err(no) = told {
                ui.set_refused(refusal(&no, &Style::default()).trim_end().into());
            }
            refresh();
        })
    };
    let again = {
        let (held, refresh) = (held.clone(), refresh.clone());
        Rc::new(move |change: &dyn Fn(&mut Held)| {
            change(&mut held.borrow_mut());
            refresh();
        })
    };
    let chose = {
        let again = again.clone();
        move |n: u64| {
            again(&|h| {
                h.objective = Some(n);
                h.gathered.clear();
                for p in above(&h.goals, n) {
                    if !h.open.contains(&p) {
                        h.open.push(p);
                    }
                }
            })
        }
    };
    g.on_chose({
        let (ui, chose) = (ui.as_weak(), chose.clone());
        move |n| {
            if let Some(ui) = ui.upgrade() {
                ui.global::<Goals>().set_walked(-1);
            }
            chose(mark(&n))
        }
    });
    g.on_gathered({
        let again = again.clone();
        move |n| {
            let n = mark(&n);
            again(&|h| match h.objective {
                Some(o) if o == n => {}
                Some(_) => match h.gathered.iter().position(|x| *x == n) {
                    Some(at) => drop(h.gathered.remove(at)),
                    None => h.gathered.push(n),
                },
                None => h.objective = Some(n),
            })
        }
    });
    g.on_fold({
        let again = again.clone();
        move |n| {
            let n = mark(&n);
            again(&|h| match h.open.iter().position(|x| *x == n) {
                Some(at) => drop(h.open.remove(at)),
                None => h.open.push(n),
            })
        }
    });
    g.on_carried({
        let (ui, held) = (ui.as_weak(), held.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let g = ui.global::<Goals>();
            let said = landing(&held.borrow(), &g).map(|(_, p)| landing_said(p));
            g.set_landing(said.unwrap_or_default().into());
        }
    });
    g.on_held_over({
        let (ui, again) = (ui.as_weak(), again.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let at = usize::try_from(ui.global::<Goals>().get_over()).unwrap_or(usize::MAX);
            again(&|h| {
                if let Some(r) = h.shown.get(at).filter(|r| r.kids > 0) {
                    let n = r.number;
                    if !h.open.contains(&n) {
                        h.open.push(n);
                        h.carry_opened.push(n);
                    }
                }
            })
        }
    });
    g.on_dropped({
        let (ui, held, ask) = (ui.as_weak(), held.clone(), ask.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let g = ui.global::<Goals>();
            let landed = landing(&held.borrow(), &g);
            g.set_landing(SharedString::new());
            {
                let h = &mut *held.borrow_mut();
                let into = match landed {
                    Some((_, Place::Under(p))) => Some(p),
                    Some((_, Place::First(Some(p)))) => Some(p),
                    Some((_, Place::After(a))) => {
                        find(&h.goals, a).and_then(|o| o["parent"].as_u64())
                    }
                    _ => None,
                };
                let opened = std::mem::take(&mut h.carry_opened);
                h.open.retain(|p| !opened.contains(p) || Some(*p) == into);
                if let Some((n, _)) = landed {
                    h.objective = Some(n);
                }
            }
            match landed {
                Some((n, p)) => ask(tree::request(n, p)),
                None => ask(Request::new("objective.list")),
            }
        }
    });
    g.on_opened({
        let (ui, held) = (ui.as_weak(), held.clone());
        move |n| {
            let Some(ui) = ui.upgrade() else { return };
            match n.is_empty() {
                true => ui.invoke_bar_chose("new".into()),
                false => {
                    held.borrow_mut().screen.chosen = Some(mark(&n));
                    ui.global::<crate::ui::Cards>().invoke_open(n);
                }
            }
        }
    });
    let offered = {
        let (ui, held, again) = (ui.as_weak(), held.clone(), again.clone());
        Rc::new(move |does: &str| {
            let Some(ui) = ui.upgrade() else { return };
            let Some(n) = held.borrow().objective else {
                return;
            };
            match does {
                "show" => {
                    again(&|h| {
                        h.filters.objectives = vec![n];
                        h.filters.search.clear();
                    });
                    ui.set_page("tasks".into());
                    ui.invoke_turned("tasks".into());
                }
                "notes" => crate::task::open_folder(&ui.global::<Goals>().get_notes()),
                "delete" => {
                    let d = {
                        let h = held.borrow();
                        let also: Vec<u64> =
                            h.gathered.iter().copied().filter(|g| *g != n).collect();
                        let named: Vec<u64> = std::iter::once(n).chain(also.clone()).collect();
                        Deleting {
                            number: n,
                            also,
                            fates: named
                                .iter()
                                .flat_map(|o| kids(&h.goals, *o))
                                .filter(|k| !named.contains(k))
                                .map(|k| {
                                    let t = find(&h.goals, k).map(|o| text(o, "title"));
                                    (k, t.unwrap_or_default(), String::new())
                                })
                                .collect(),
                            ..Deleting::default()
                        }
                    };
                    let named = {
                        let h = held.borrow();
                        std::iter::once(d.number)
                            .chain(d.also.iter().copied())
                            .map(|o| {
                                let t = find(&h.goals, o).map(|x| text(x, "title"));
                                format!("#{o} {}", t.unwrap_or_default())
                            })
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    ui.global::<Goals>().set_asked(
                        say("desktop-objective-delete-asked", &[("objective", &named)]).into(),
                    );
                    asked(&ui, &held.borrow(), &d);
                    held.borrow_mut().deleting = Some(d);
                    ui.set_overlay("goal-delete".into());
                }
                "edit" | "sub" => {
                    let h = held.borrow();
                    let f = ui.global::<Goals>();
                    let o = find(&h.goals, n).cloned().unwrap_or_default();
                    let new = does == "sub";
                    let up = if new { Some(n) } else { o["parent"].as_u64() };
                    let parents: Vec<SharedString> =
                        std::iter::once(say("desktop-objective-none", &[]))
                            .chain(
                                h.goals
                                    .iter()
                                    .map(number)
                                    .filter(|p| new || *p != n && !above(&h.goals, *p).contains(&n))
                                    .map(|p| path(&h.goals, p)),
                            )
                            .map(SharedString::from)
                            .collect();
                    f.set_form_number(if new {
                        SharedString::new()
                    } else {
                        format!("#{n}").into()
                    });
                    f.set_form_title(if new {
                        SharedString::new()
                    } else {
                        text(&o, "title").into()
                    });
                    f.set_form_desc(if new {
                        SharedString::new()
                    } else {
                        text(&o, "description").into()
                    });
                    f.set_form_deadline(if new {
                        SharedString::new()
                    } else {
                        text(&o, "deadline").into()
                    });
                    f.set_form_parent(
                        up.filter(|p| find(&h.goals, *p).is_some())
                            .map_or(say("desktop-objective-none", &[]), |p| path(&h.goals, p))
                            .into(),
                    );
                    f.set_parents(model(parents));
                    ui.set_overlay("goal-form".into());
                }
                _ => {}
            }
        })
    };
    g.on_offered({
        let offered = offered.clone();
        move |does| offered(&does)
    });
    g.on_fated({
        let (ui, held) = (ui.as_weak(), held.clone());
        move |who, fate| {
            let Some(ui) = ui.upgrade() else { return };
            let h = &mut *held.borrow_mut();
            let Some(mut d) = h.deleting.clone() else {
                return;
            };
            match who.is_empty() {
                true => d.tasks_fate = fate.to_string(),
                false => {
                    for f in d.fates.iter_mut().filter(|f| f.0 == mark(&who)) {
                        f.2 = fate.to_string();
                    }
                }
            }
            asked(&ui, h, &d);
            h.deleting = Some(d);
        }
    });
    g.on_deleted({
        let (ui, held, ask) = (ui.as_weak(), held.clone(), ask.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let Some(d) = held.borrow_mut().deleting.take() else {
                return;
            };
            let tasks = ui.global::<Goals>().get_tasks_asked();
            ui.set_overlay("".into());
            let tasks: Vec<u64> = tasks.split(", ").map(mark).filter(|n| *n > 0).collect();
            ask(deletion(&d, &tasks));
        }
    });
    g.on_saved({
        let (ui, held, ask) = (ui.as_weak(), held.clone(), ask.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let f = ui.global::<Goals>();
            let editing = f.get_form_number();
            let parent = {
                let h = held.borrow();
                h.goals
                    .iter()
                    .map(number)
                    .find(|p| path(&h.goals, *p) == f.get_form_parent().as_str())
                    .map_or("none".to_string(), |p| p.to_string())
            };
            let mut r = match editing.is_empty() {
                true => Request::new("objective.new"),
                false => Request::new("objective.edit").text("number", &mark(&editing).to_string()),
            }
            .text("title", f.get_form_title().trim())
            .text("desc", &f.get_form_desc())
            .text("parent", &parent);
            if !f.get_form_deadline().trim().is_empty() {
                r = r.text("deadline", f.get_form_deadline().trim());
            }
            ui.set_overlay("".into());
            ask(r);
        }
    });
    g.on_key({
        let (ui, held, ask, again, chose, offered) = (
            ui.as_weak(),
            held.clone(),
            ask.clone(),
            again.clone(),
            chose.clone(),
            offered.clone(),
        );
        move |c| {
            let Some(ui) = ui.upgrade() else { return false };
            let g = ui.global::<Goals>();
            if g.get_walked() >= 0 {
                return walk(&g, &c);
            }
            if c == "tab" && held.borrow().objective.is_some() {
                g.set_walked(0);
                return true;
            }
            let (chosen, shown, goals, open) = {
                let h = held.borrow();
                (
                    h.objective,
                    h.shown.clone(),
                    h.goals.clone(),
                    h.open.clone(),
                )
            };
            let Some(n) = chosen else { return false };
            let at = shown.iter().position(|r| r.number == n).unwrap_or(0);
            match c.as_str() {
                "down" | "up" => {
                    let to = match c.as_str() {
                        "down" => (at + 1).min(shown.len().saturating_sub(1)),
                        _ => at.saturating_sub(1),
                    };
                    if let Some(r) = shown.get(to) {
                        chose(r.number);
                    }
                }
                "shift+up" | "shift+down" => {
                    if let Some(p) = tree::stepped(&goals, n, c == "shift+up") {
                        ask(tree::request(n, p));
                    }
                }
                "t" => offered("show"),
                "enter" | "e" => offered("edit"),
                "cmd+backspace" => offered("delete"),
                k => match tree::folding(&goals, n, k, &open) {
                    Some((to, open)) => again(&|h| {
                        h.objective = Some(to);
                        h.open = open.clone();
                    }),
                    None => return false,
                },
            }
            true
        }
    });
}

fn walk(g: &Goals, c: &str) -> bool {
    let work: Vec<SharedString> = g
        .get_own()
        .iter()
        .chain(g.get_in_subs().iter())
        .map(|l| l.number)
        .chain(std::iter::once(SharedString::new()))
        .collect();
    let last = i32::try_from(work.len()).unwrap_or(i32::MAX) - 1;
    let at = g.get_walked().min(last);
    match c {
        "down" => g.set_walked((at + 1).min(last)),
        "up" => g.set_walked((at - 1).max(0)),
        "return" => {
            g.set_walked(-1);
            let n = usize::try_from(at).ok().and_then(|a| work.get(a));
            g.invoke_opened(n.cloned().unwrap_or_default());
        }
        "shift+tab" | "esc" => g.set_walked(-1),
        "tab" => {
            g.set_walked(-1);
            return false;
        }
        _ => return false,
    }
    true
}
