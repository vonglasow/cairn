//! The search, the filters and the views over the board.

use crate::ui::{App, FilterRow, KeyCap, Narrow};
use crate::{Held, Node, today};
use cairn_core::engine::Request;
use cairn_text::{Style, refusal};
use cairn_view::card::{COLUMNS, STALLED};
use cairn_view::filter::{Filters, KINDS, Part, chooses, count, reaches_objectives};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

fn say(id: &str, args: &[(&str, &str)]) -> String {
    cairn_text::message(id, args).unwrap_or_default()
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

/// What a pill says: its kind, and its value as the board names it.
fn pill(held: &Held, kind: &str, value: &str) -> String {
    let kind_said = say(&format!("desktop-filter-{kind}"), &[]);
    let titled = held.board.as_ref().and_then(|b| {
        let n: u64 = value.parse().ok()?;
        let named = format!("#{n} {}", b.objectives.get(&n)?);
        Some(match b.tree.iter().any(|(_, p, _)| *p == n) {
            true => say("desktop-filter-with-subs", &[("objective", &named)]),
            false => named,
        })
    });
    let value = match kind {
        "label" => {
            let any: Vec<&str> = value.trim_start_matches('-').split('|').collect();
            let any = any.join(&format!(" {} ", say("desktop-filter-or", &[])));
            match value.starts_with('-') {
                true => say("desktop-filter-not", &[("labels", &any)]),
                false => any,
            }
        }
        _ => value.to_string(),
    };
    let value = value.as_str();
    match (kind, value) {
        (_, "") => kind_said,
        ("objective", _) => say(
            "desktop-filter-pill",
            &[("kind", &kind_said), ("value", &titled.unwrap_or_default())],
        ),
        _ => say(
            "desktop-filter-pill",
            &[("kind", &kind_said), ("value", value)],
        ),
    }
}

/// The places among the filters' pills of those drawn: those the view in force does not hold.
fn drawn(held: &Held) -> Vec<usize> {
    match &held.view {
        Some((_, v)) => held.filters.beyond(v),
        None => (0..held.filters.pills().len()).collect(),
    }
}

fn drawn_pill(held: &Held, i: i32) -> Option<(&'static str, String)> {
    let at = *drawn(held).get(i as usize)?;
    held.filters.pills().get(at).cloned()
}

/// The width the "+N" chip takes in the header, its spacing included.
const MORE: f32 = 66.0;

/// The width a solid pill takes in the header, its spacing included, from its words.
fn wide(said: &str, caps: &str) -> f32 {
    said.chars().count() as f32 * 7.5 + caps.chars().count() as f32 * 6.5 + 52.0
}

/// Folds the pills again when the room the header leaves them changes.
pub fn roomed(ui: &App, held: &RefCell<Held>, free: f32) {
    let n = ui.global::<Narrow>();
    let shown: f32 = n.get_pills().iter().map(|c| wide(&c.said, &c.caps)).sum();
    let more = if n.get_folded().row_count() > 0 {
        MORE
    } else {
        0.0
    };
    let room = free + shown + more;
    let Ok(mut h) = held.try_borrow_mut() else {
        return;
    };
    if h.room.is_none_or(|r| (r - room).abs() > 4.0) {
        h.room = Some(room);
        show(ui, &h);
    }
}

/// Fills the pills, the views and the count the search shows.
pub fn show(ui: &App, held: &Held) {
    let Some(b) = &held.board else { return };
    let n = ui.global::<Narrow>();
    let f = &held.filters;
    let pills = f.pills();
    let at = drawn(held);
    let caps: Vec<KeyCap> = at
        .iter()
        .filter_map(|&i| Some((pills.get(i)?, b.kept.get(i)?)))
        .map(|((k, v), kept)| KeyCap {
            caps: kept.to_string().into(),
            said: pill(held, k, v).into(),
            ..Default::default()
        })
        .collect();
    let widths: Vec<f32> = caps.iter().map(|c| wide(&c.said, &c.caps)).collect();
    let fit = held
        .room
        .map_or(caps.len(), |r| cairn_view::filter::fold(&widths, r, MORE));
    let objectives = ui.get_page() == "objectives";
    let nots: Vec<bool> = at
        .iter()
        .filter_map(|&i| pills.get(i))
        .map(|(k, v)| *k == "label" && v.starts_with('-'))
        .collect();
    n.set_pills(model(caps[..fit].to_vec()));
    n.set_folded(model(caps[fit..].to_vec()));
    n.set_faint(model(
        at.iter()
            .filter_map(|&i| pills.get(i))
            .take(fit)
            .map(|(k, _)| objectives && !reaches_objectives(k))
            .collect(),
    ));
    n.set_nots(model(nots[..fit.min(nots.len())].to_vec()));
    n.set_folded_nots(model(nots[fit.min(nots.len())..].to_vec()));
    n.set_views(model(
        b.views
            .iter()
            .enumerate()
            .map(|(i, (name, _, gone))| KeyCap {
                caps: match i < 9 {
                    true => cairn_text::keys(&format!("⌘{}", i + 1)).into(),
                    false => SharedString::new(),
                },
                said: name.into(),
                does: match gone.is_empty() {
                    true => SharedString::new(),
                    false => say("desktop-view-gone", &[("what", &gone.join(", "))]).into(),
                },
            })
            .collect(),
    ));
    let (said, changed) = match &held.view {
        Some((name, v)) => (
            say(
                "desktop-filter-pill",
                &[("kind", &say("desktop-filter-view", &[])), ("value", name)],
            ),
            v != f,
        ),
        None => (String::new(), false),
    };
    n.set_view_said(said.into());
    n.set_changed(changed);
    n.set_segments(model(
        b.segments
            .iter()
            .map(|s| KeyCap {
                caps: s.count.to_string().into(),
                said: match s.part {
                    Part::All => say("desktop-part-all", &[]),
                    Part::Sub(_) => s.name.clone(),
                    Part::Itself => say("desktop-part-itself", &[]),
                }
                .into(),
                ..Default::default()
            })
            .collect(),
    ));
    let part = b.segments.iter().position(|s| s.part == held.part);
    n.set_part_at(part.unwrap_or_default() as i32);
    let narrowed = !pills.is_empty() || !f.search.trim().is_empty();
    n.set_shown(match narrowed {
        true => say(
            "desktop-filter-shown",
            &[
                ("shown", &b.cards.len().to_string()),
                ("all", &b.total.to_string()),
            ],
        )
        .into(),
        false => SharedString::new(),
    });
    let holds: Vec<String> = pills.iter().map(|(k, v)| pill(held, k, v)).collect();
    n.set_holds(match holds.is_empty() {
        true => say("desktop-filter-nothing", &[]).into(),
        false => holds.join(" · ").into(),
    });
}

fn row(kind: &str, value: &str, said: String) -> FilterRow {
    FilterRow {
        kind: kind.into(),
        value: value.into(),
        said: said.into(),
        caps: SharedString::new(),
        count: SharedString::new(),
        on: false,
        not: false,
        more: false,
    }
}

/// Fills the menu: the views and the kinds, or the values of one kind with how many each keeps; the line at `on` chosen.
fn rows(ui: &App, held: &Held, kind: &str, on: &str) {
    let Some(b) = &held.board else { return };
    let f = &held.filters;
    let mut out = vec![];
    if kind.is_empty() {
        if !b.views.is_empty() {
            out.push(row("", "", say("desktop-filter-views", &[])));
        }
        for (i, (name, keeps, _)) in b.views.iter().enumerate().take(9) {
            let place = (i + 1).to_string();
            out.push(FilterRow {
                caps: cairn_text::keys(&format!("⌘{place}")).into(),
                count: keeps.to_string().into(),
                ..row("view", &place, name.clone())
            });
        }
        out.push(row("", "", say("desktop-filter-by", &[])));
        for k in KINDS {
            let said = say(&format!("desktop-filter-{k}"), &[]);
            out.push(match chooses(k) {
                true => FilterRow {
                    more: true,
                    ..row(k, k, said)
                },
                false => FilterRow {
                    on: f.has(k, ""),
                    caps: if k == "archived" { "⇧A" } else { "" }.into(),
                    ..row(k, "", said)
                },
            });
        }
    } else if let Some(level) = kind.strip_prefix("objective") {
        let up: u64 = level.trim_start_matches(':').parse().unwrap_or_default();
        let title = |n: u64| b.tree.iter().find(|o| o.0 == n).map(|o| o.2.clone());
        out.push(row(
            "",
            "",
            title(up).unwrap_or_else(|| say("desktop-filter-objective", &[])),
        ));
        if let Some(t) = title(up) {
            out.push(FilterRow {
                on: f.has("objective", &up.to_string()),
                ..row(
                    "objective",
                    &up.to_string(),
                    say("desktop-filter-all-of", &[("objective", &t)]),
                )
            });
        }
        for (n, _, t) in b.tree.iter().filter(|o| o.1 == up) {
            let value = n.to_string();
            let more = b.tree.iter().any(|o| o.1 == *n);
            out.push(FilterRow {
                on: f.has("objective", &value),
                more,
                count: count(&b.cards, "objective", &value).to_string().into(),
                ..match more {
                    true => row("objective", &format!("objective:{n}"), t.clone()),
                    false => row("objective", &value, t.clone()),
                }
            });
        }
    } else {
        out.push(row("", "", say(&format!("desktop-filter-{kind}"), &[])));
        let today = today(ui);
        let values: Vec<(String, String)> = match kind {
            "column" => COLUMNS
                .iter()
                .chain(&STALLED)
                .map(|c| (c.to_string(), c.to_string()))
                .collect(),
            "priority" => ["low", "normal", "high", "critical"]
                .iter()
                .map(|p| (p.to_string(), p.to_string()))
                .collect(),
            "label" => b.labels.keys().map(|l| (l.clone(), l.clone())).collect(),
            _ => [("today", 0), ("week", 7), ("month", 30)]
                .iter()
                .map(|(w, days)| {
                    let day = today.plus(*days).to_string();
                    let said = say(&format!("desktop-filter-{w}"), &[("day", &day)]);
                    (day, said)
                })
                .collect(),
        };
        for (value, said) in values {
            let (on, not) = match kind {
                "label" => (
                    f.label_in(&value) == Some(true),
                    f.label_in(&value) == Some(false),
                ),
                _ => (f.has(kind, &value), false),
            };
            out.push(FilterRow {
                on,
                not,
                count: match kind {
                    "due" => SharedString::new(),
                    _ => count(&b.cards, kind, &value).to_string().into(),
                },
                ..row(kind, &value, said)
            });
        }
    }
    let at = out
        .iter()
        .position(|r| !on.is_empty() && (r.value == on || (r.more && r.kind == on)))
        .or_else(|| out.iter().position(|r| !r.kind.is_empty()))
        .unwrap_or_default();
    let n = ui.global::<Narrow>();
    n.set_kind(kind.into());
    n.set_at(at as i32);
    n.set_rows(model(out));
}

fn row_at(ui: &App) -> Option<FilterRow> {
    let n = ui.global::<Narrow>();
    n.get_rows().row_data(n.get_at() as usize)
}

/// Wires the pills, the filter menu, the views and the dialog that saves one.
pub fn wire(
    ui: &App,
    node: Rc<RefCell<Node>>,
    held: Rc<RefCell<Held>>,
    refresh: impl Fn() + Clone + 'static,
) {
    let n = ui.global::<Narrow>();
    n.on_roomed({
        let (ui, held) = (ui.as_weak(), held.clone());
        move |free| {
            if let Some(ui) = ui.upgrade() {
                roomed(&ui, &held, free);
            }
        }
    });
    let refused = |ui: &App, no: &cairn_core::refusal::Refusal| {
        ui.set_refused(refusal(no, &Style::default()).trim_end().into());
    };
    let view = {
        let (ui, node, held, refresh) = (ui.as_weak(), node.clone(), held.clone(), refresh.clone());
        move |place: i32| {
            let Some(ui) = ui.upgrade() else { return };
            let name = held
                .borrow()
                .board
                .as_ref()
                .and_then(|b| b.views.get(place as usize - 1).map(|v| v.0.clone()));
            let Some(name) = name else { return };
            let shown = node
                .borrow_mut()
                .ask(&Request::new("view.show").text("view", &name));
            match shown {
                Ok(v) => {
                    let f = Filters::of_view(&v["holds"]);
                    ui.set_search(f.search.clone().into());
                    {
                        let h = &mut held.borrow_mut();
                        h.view = Some((name, f.clone()));
                        h.part = Part::All;
                        h.filters = f;
                    }
                    ui.set_overlay("".into());
                    refresh();
                }
                Err(no) => refused(&ui, &no),
            }
        }
    };
    n.on_view(view.clone());
    n.on_open({
        let (ui, held) = (ui.as_weak(), held.clone());
        move |kind| {
            if let Some(ui) = ui.upgrade() {
                rows(&ui, &held.borrow(), &kind, "");
            }
        }
    });
    n.on_chose({
        let (ui, held, refresh) = (ui.as_weak(), held.clone(), refresh.clone());
        move |kind, value| {
            let Some(ui) = ui.upgrade() else { return };
            if kind == "view" {
                return view(value.parse().unwrap_or(1));
            }
            {
                let f = &mut held.borrow_mut().filters;
                match (kind.as_str(), f.label_in(&value)) {
                    ("label", Some(_)) => f.label(&value, "off"),
                    ("label", None) => f.label(&value, "and"),
                    _ => f.toggle(&kind, &value),
                }
            }
            refresh();
            match chooses(&kind) {
                true => rows(&ui, &held.borrow(), &kind, &value),
                false => ui.set_overlay("".into()),
            }
        }
    });
    n.on_walked({
        let ui = ui.as_weak();
        move |by| {
            let Some(ui) = ui.upgrade() else { return };
            let n = ui.global::<Narrow>();
            let all: Vec<FilterRow> = n.get_rows().iter().collect();
            let mut at = n.get_at();
            for _ in 0..all.len() {
                at += by;
                match all.get(at as usize) {
                    Some(r) if !r.kind.is_empty() => return n.set_at(at),
                    Some(_) => {}
                    None => return,
                }
            }
        }
    });
    n.on_took({
        let (ui, held, refresh) = (ui.as_weak(), held.clone(), refresh.clone());
        move |stay| {
            let Some(ui) = ui.upgrade() else { return };
            let Some(r) = row_at(&ui) else { return };
            let n = ui.global::<Narrow>();
            match (r.more, stay && !chooses(&r.kind) && r.kind != "view") {
                (true, _) => rows(&ui, &held.borrow(), &r.value, ""),
                (false, true) => {
                    held.borrow_mut().filters.toggle(&r.kind, &r.value);
                    refresh();
                    rows(&ui, &held.borrow(), "", &r.kind);
                }
                (false, false) => n.invoke_chose(r.kind, r.value),
            }
        }
    });
    n.on_joined({
        let (ui, held, refresh) = (ui.as_weak(), held.clone(), refresh.clone());
        move |how| {
            let Some(ui) = ui.upgrade() else { return };
            let Some(r) = row_at(&ui).filter(|r| r.kind == "label") else {
                return;
            };
            held.borrow_mut().filters.label(&r.value, &how);
            refresh();
            rows(&ui, &held.borrow(), "label", &r.value);
        }
    });
    n.on_back({
        let (ui, held) = (ui.as_weak(), held.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let kind = ui.global::<Narrow>().get_kind();
            let h = held.borrow();
            let up = kind
                .strip_prefix("objective:")
                .and_then(|n| n.parse::<u64>().ok())
                .and_then(|n| {
                    h.board
                        .as_ref()?
                        .tree
                        .iter()
                        .find(|o| o.0 == n)
                        .map(|o| o.1)
                });
            match (kind.is_empty(), up) {
                (true, _) => ui.set_overlay("".into()),
                (_, Some(0)) => rows(&ui, &h, "objective", &kind),
                (_, Some(p)) => rows(&ui, &h, &format!("objective:{p}"), &kind),
                (_, None) => rows(&ui, &h, "", &kind),
            }
        }
    });
    n.on_cleared({
        let (ui, held, refresh) = (ui.as_weak(), held.clone(), refresh.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let Some(r) = row_at(&ui) else { return };
            let kind = ui.global::<Narrow>().get_kind();
            {
                let f = &mut held.borrow_mut().filters;
                match kind.is_empty() {
                    true => f.without(&r.kind),
                    false if r.kind == "label" => f.label(&r.value, "off"),
                    false if r.on => f.toggle(&r.kind, &r.value),
                    false => {}
                }
            }
            refresh();
            let on = if kind.is_empty() { &r.kind } else { &r.value };
            rows(&ui, &held.borrow(), &kind, on);
        }
    });
    n.on_cleared_all({
        let (ui, held, refresh) = (ui.as_weak(), held.clone(), refresh.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            {
                let h = &mut held.borrow_mut();
                h.filters = Filters::default();
                h.view = None;
                h.part = Part::All;
            }
            ui.set_search(SharedString::new());
            refresh();
            if ui.get_overlay() == "filter" {
                let kind = ui.global::<Narrow>().get_kind();
                rows(&ui, &held.borrow(), &kind, "");
            }
        }
    });
    n.on_unfiltered({
        let (ui, held, refresh) = (ui.as_weak(), held.clone(), refresh.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let search = {
                let f = &mut held.borrow_mut().filters;
                f.unfilter();
                f.search.clone()
            };
            ui.set_search(search.into());
            refresh();
        }
    });
    n.on_picked({
        let (ui, held) = (ui.as_weak(), held.clone());
        move |i| {
            let Some(ui) = ui.upgrade() else { return };
            let Some((k, v)) = drawn_pill(&held.borrow(), i) else {
                return;
            };
            match chooses(k) {
                true => rows(&ui, &held.borrow(), k, &v),
                false => rows(&ui, &held.borrow(), "", k),
            }
            ui.set_overlay("filter".into());
        }
    });
    n.on_lettered({
        let (ui, held) = (ui.as_weak(), held.clone());
        move |letter| {
            let Some(ui) = ui.upgrade() else { return };
            let n = ui.global::<Narrow>();
            let found = n.get_rows().iter().enumerate().find(|(_, r)| {
                KINDS.contains(&r.kind.as_str())
                    && r.said.to_lowercase().starts_with(letter.as_str())
            });
            match found {
                Some((_, r)) if r.more => rows(&ui, &held.borrow(), &r.value, ""),
                Some((i, _)) => n.set_at(i as i32),
                None => {}
            }
        }
    });
    n.on_dropped({
        let (held, refresh) = (held.clone(), refresh.clone());
        move |i| {
            {
                let h = &mut held.borrow_mut();
                if let Some((k, v)) = drawn_pill(h, i) {
                    h.filters.toggle(k, &v);
                }
            }
            refresh();
        }
    });
    n.on_save({
        let (ui, node, held, refresh) = (ui.as_weak(), node.clone(), held.clone(), refresh.clone());
        move |name, place| {
            let Some(ui) = ui.upgrade() else { return };
            let (saved, last) = {
                let h = held.borrow();
                let last = h.board.as_ref().map_or(0, |b| b.views.len()) + 1;
                (h.filters.saved(name.trim()), last)
            };
            let name = name.trim().to_string();
            let mut asked = vec![saved];
            if place as usize != last {
                asked.push(
                    Request::new("view.edit")
                        .text("view", &name)
                        .text("place", &place.to_string()),
                );
            }
            for r in asked {
                if let Err(no) = node.borrow_mut().ask(&r) {
                    return refused(&ui, &no);
                }
            }
            {
                let h = &mut held.borrow_mut();
                h.view = Some((name, h.filters.clone()));
                h.part = Part::All;
            }
            ui.set_overlay("".into());
            refresh();
        }
    });
    views(ui, node, held, refresh);
}

fn views(
    ui: &App,
    node: Rc<RefCell<Node>>,
    held: Rc<RefCell<Held>>,
    refresh: impl Fn() + Clone + 'static,
) {
    let n = ui.global::<Narrow>();
    let refused = |ui: &App, no: &cairn_core::refusal::Refusal| {
        ui.set_refused(refusal(no, &Style::default()).trim_end().into());
    };
    n.on_whole({
        let (ui, held, refresh) = (ui.as_weak(), held.clone(), refresh.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            {
                let h = &mut held.borrow_mut();
                h.filters = Filters::default();
                h.view = None;
                h.part = Part::All;
            }
            ui.set_search(SharedString::new());
            ui.set_overlay("".into());
            refresh();
        }
    });
    n.on_keep({
        let (ui, held) = (ui.as_weak(), held.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let h = held.borrow();
            let n = ui.global::<Narrow>();
            n.set_name(h.filters.proposed().into());
            n.set_of_view(false);
            let last = h.board.as_ref().map_or(0, |b| b.views.len()) + 1;
            n.set_place(last.min(9) as i32);
            ui.set_overlay("save".into());
        }
    });
    n.on_view_picked({
        let ui = ui.as_weak();
        move || {
            let Some(ui) = ui.upgrade() else { return };
            ui.global::<Narrow>().set_of_view(true);
            ui.set_overlay("save".into());
        }
    });
    n.on_save_to_view({
        let (ui, node, held, refresh) = (ui.as_weak(), node.clone(), held.clone(), refresh.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let Some(name) = held.borrow().view.as_ref().map(|v| v.0.clone()) else {
                return;
            };
            let edited = held.borrow().filters.edited(&name);
            if let Err(no) = node.borrow_mut().ask(&edited) {
                return refused(&ui, &no);
            }
            {
                let h = &mut held.borrow_mut();
                h.view = Some((name, h.filters.clone()));
            }
            ui.set_overlay("".into());
            refresh();
        }
    });
    n.on_parted({
        let (held, refresh) = (held.clone(), refresh.clone());
        move |i| {
            {
                let h = &mut held.borrow_mut();
                let part = h.board.as_ref().and_then(|b| b.segments.get(i as usize));
                h.part = part.map_or(Part::All, |s| s.part);
            }
            refresh();
        }
    });
    let asks = {
        let (ui, node, held, refresh) = (ui.as_weak(), node.clone(), held.clone(), refresh.clone());
        move |r: &dyn Fn(&str, usize) -> Option<Request>| {
            let Some(ui) = ui.upgrade() else { return };
            let n = ui.global::<Narrow>();
            let at = n.get_view_at().max(0) as usize;
            let name = held
                .borrow()
                .board
                .as_ref()
                .and_then(|b| b.views.get(at).map(|v| v.0.clone()));
            let Some(asked) = name.and_then(|name| r(&name, at)) else {
                return;
            };
            if let Err(no) = node.borrow_mut().ask(&asked) {
                return refused(&ui, &no);
            }
            refresh();
            let left = held.borrow().board.as_ref().map_or(0, |b| b.views.len());
            n.set_view_at(n.get_view_at().min(left as i32 - 1).max(0));
        }
    };
    n.on_view_moved({
        let (ui, asks) = (ui.as_weak(), asks.clone());
        move |by| {
            let Some(ui) = ui.upgrade() else { return };
            let n = ui.global::<Narrow>();
            let to = n.get_view_at() + by;
            if to < 0 || to >= n.get_views().row_count() as i32 {
                return;
            }
            asks(&|name, _| {
                let place = (to + 1).to_string();
                Some(
                    Request::new("view.edit")
                        .text("view", name)
                        .text("place", &place),
                )
            });
            n.set_view_at(to);
        }
    });
    n.on_view_renamed({
        let (ui, asks) = (ui.as_weak(), asks.clone());
        move |text| {
            let Some(ui) = ui.upgrade() else { return };
            ui.global::<Narrow>().set_renaming(false);
            asks(&|name, _| {
                Some(
                    Request::new("view.edit")
                        .text("view", name)
                        .text("name", text.trim()),
                )
            });
        }
    });
    n.on_view_deleted({
        let held = held.clone();
        move || {
            asks(&|name, _| {
                let h = &mut held.borrow_mut();
                if h.view.as_ref().is_some_and(|v| v.0 == name) {
                    h.view = None;
                }
                Some(Request::new("view.delete").text("view", name))
            });
        }
    });
}
