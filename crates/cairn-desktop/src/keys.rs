//! The window's keys: a press becomes a key of the map, and the key does what the mouse would.

use crate::ui::{
    Agents, App, Cards, Form, Goals, HelpColumn, HelpGroup, KeyCap, Manage, Narrow, Pages,
    PaletteRow,
};
use crate::{Held, each, moved};
use cairn_core::engine::Request;
use cairn_view::keys::{KEYS, Waiting, at_once, chord, find, help, palette, spread, starts};
use cairn_view::screen::{Click, Way};
use slint::platform::Key;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

fn say(id: &str) -> String {
    cairn_text::message(id, &[]).unwrap_or_default()
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

/// The name the map gives a key Slint sends as a character.
fn name(text: &str) -> String {
    let named = [
        (Key::LeftArrow, "left"),
        (Key::RightArrow, "right"),
        (Key::UpArrow, "up"),
        (Key::DownArrow, "down"),
        (Key::Tab, "tab"),
        (Key::Backtab, "tab"),
        (Key::Return, "return"),
        (Key::Escape, "escape"),
        (Key::Backspace, "backspace"),
        (Key::Delete, "delete"),
        (Key::Shift, "shift"),
    ];
    named
        .iter()
        .find(|(k, _)| SharedString::from(*k) == text)
        .map_or(text.to_string(), |(_, n)| n.to_string())
}

fn turn(ui: &App, page: &str) {
    ui.set_page(page.into());
    ui.invoke_turned(page.into());
}

/// Fills the palette for what is typed and what it waits for.
fn listed(ui: &App, held: &Held) -> Option<String> {
    let b = held.board.as_ref()?;
    let objectives: Vec<(u64, String)> =
        b.objectives.iter().map(|(n, t)| (*n, t.clone())).collect();
    let typed = ui.get_palette_typed();
    let cards = match held.sought {
        Some(_) => &held.seen,
        None => &b.cards,
    };
    let rows = palette(
        &typed,
        held.waiting,
        cards,
        &objectives,
        held.screen.chosen,
        cairn_text::spoken(),
    );
    let at_once = at_once(held.waiting, &typed, &rows);
    let mut last = "";
    let rows: Vec<PaletteRow> = rows
        .iter()
        .map(|r| {
            let heading = match (held.waiting, r.group == last) {
                (Waiting::Nothing | Waiting::Search, false) => {
                    say(&format!("desktop-palette-{}", r.group))
                }
                _ => String::new(),
            };
            last = r.group;
            PaletteRow {
                heading: heading.into(),
                said: r.said.clone().into(),
                caps: cairn_text::keys(r.caps).into(),
                does: r.does.clone().into(),
            }
        })
        .collect();
    ui.set_palette_rows(model(rows));
    at_once
}

/// Wires the keys, the palette and the help.
pub fn wire(
    ui: &App,
    held: Rc<RefCell<Held>>,
    sends: impl Fn(Vec<Request>) + Clone + 'static,
    redraw: impl Fn() + Clone + 'static,
) {
    let groups: Vec<HelpGroup> = help(cairn_text::spoken())
        .into_iter()
        .map(|(title, lines)| HelpGroup {
            title: title.into(),
            lines: model(
                lines
                    .into_iter()
                    .map(|(caps, said)| KeyCap {
                        caps: cairn_text::keys(caps).into(),
                        said: said.into(),
                        ..Default::default()
                    })
                    .collect(),
            ),
        })
        .collect();
    let heights: Vec<usize> = groups.iter().map(|g| g.lines.row_count() + 2).collect();
    let columns = |n: usize| {
        let mut columns = vec![vec![]; n];
        for (g, c) in groups.iter().zip(spread(&heights, n)) {
            columns[c].push(g.clone());
        }
        model(
            columns
                .into_iter()
                .filter(|c| !c.is_empty())
                .map(|groups| HelpColumn {
                    groups: model(groups),
                })
                .collect(),
        )
    };
    ui.set_help(columns(3));
    ui.set_help_wide(columns(4));
    let wait = {
        let held = held.clone();
        move |ui: &App, w: Waiting| {
            {
                let h = &mut *held.borrow_mut();
                h.waiting = w;
                h.sought = (w == Waiting::Search).then(|| ui.get_search().to_string());
                h.seen = h
                    .board
                    .as_ref()
                    .map(|b| b.cards.clone())
                    .unwrap_or_default();
            }
            ui.set_palette_typed(match w {
                Waiting::Title => held.borrow().draft.clone().into(),
                _ => SharedString::new(),
            });
            ui.set_palette_at(0);
            ui.set_palette_hint(
                say(match w {
                    Waiting::Title => "desktop-palette-title",
                    Waiting::Reason => "desktop-palette-reason",
                    Waiting::Search => "desktop-search",
                    _ => "desktop-bar-palette",
                })
                .into(),
            );
            listed(ui, &held.borrow());
            ui.set_overlay("palette".into());
        }
    };
    let run = {
        let (held, redraw, sends) = (held.clone(), redraw.clone(), sends.clone());
        Rc::new(move |ui: &App, does: &str, c: &str| {
            if ui.get_pages().row_count() == 0 && !matches!(does, "settings" | "help" | "quit") {
                return;
            }
            let chosen = held.borrow().screen.chosen;
            let cards = ui.global::<Cards>();
            let open = |n: u64| cards.invoke_open(format!("#{n}").into());
            let runs: Vec<Vec<u64>> = held.borrow().runs.iter().map(|(_, r)| r.clone()).collect();
            let tipped = cards.get_tipped();
            cards.set_tipped(SharedString::new());
            cards.set_peeking(false);
            match (does, chosen) {
                ("tip", Some(n)) if tipped != format!("#{n}") => {
                    cards.set_tipped(format!("#{n}").into());
                    cards.invoke_rest(format!("#{n}").into());
                }
                ("walk", _) => {
                    if let Some(w) = Way::of(c) {
                        held.borrow_mut().screen.walk(w, &runs);
                    }
                    redraw();
                }
                ("carry", _) => {
                    if let Some(w) = Way::of(c) {
                        held.borrow_mut().screen.carry(w, &runs);
                    }
                    redraw();
                }
                ("page", _) => {
                    let pages: Vec<SharedString> = ui.get_pages().iter().collect();
                    let at = pages.iter().position(|p| ui.get_page() == *p).unwrap_or(0);
                    let by = if c.starts_with("shift") {
                        pages.len().saturating_sub(1)
                    } else {
                        1
                    };
                    if let Some(p) = pages.get((at + by) % pages.len().max(1)) {
                        turn(ui, p);
                    }
                }
                ("tasks" | "objectives" | "time" | "agents", _)
                    if ui.get_pages().iter().any(|p| p == does) =>
                {
                    turn(ui, does)
                }
                ("start-session", Some(n)) => ui.global::<Agents>().invoke_begin(n as i32),
                ("skip-one" | "stop-series" | "resume-series" | "its-series", Some(n)) => {
                    let series = held
                        .borrow()
                        .board
                        .as_ref()
                        .and_then(|b| b.cards.iter().find(|c| c.number == n))
                        .map_or(0, |c| c.series);
                    let number = |x: u64| x.to_string();
                    match (does, series) {
                        (_, 0) => {}
                        ("skip-one", _) => {
                            sends(vec![Request::new("task.skip").text("number", &number(n))])
                        }
                        ("its-series", s) => {
                            held.borrow_mut().series = Some(s);
                            turn(ui, "series");
                        }
                        ("stop-series", s) => {
                            sends(vec![Request::new("series.stop").text("number", &number(s))])
                        }
                        (_, s) => sends(vec![
                            Request::new("series.resume").text("number", &number(s)),
                        ]),
                    }
                }
                ("open", Some(n)) => open(n),
                ("labels" | "deadline", Some(n)) => {
                    open(n);
                    let f = ui.global::<Form>();
                    let at = ui
                        .window()
                        .size()
                        .to_logical(ui.window().scale_factor())
                        .width
                        / 2.0
                        - 160.0;
                    f.set_pick_at(slint::LogicalPosition::new(at, 240.0));
                    f.set_query(SharedString::new());
                    f.invoke_pick(
                        if does == "labels" {
                            "label"
                        } else {
                            "deadline"
                        }
                        .into(),
                    );
                }
                ("move", Some(_)) => wait(ui, Waiting::Column),
                ("drop", Some(_)) => wait(ui, Waiting::Reason),
                ("undrop", Some(_)) => {
                    let taken = held.borrow().screen.taken();
                    sends(crate::each(&taken, "task.undrop", false))
                }
                ("priority", Some(_)) => wait(ui, Waiting::Priority),
                ("new", _) => crate::task::add(
                    ui,
                    &mut held.borrow_mut(),
                    (None, None),
                    None,
                    crate::today(ui),
                ),
                ("linked", Some(n)) => {
                    held.borrow_mut().linked = Some(n);
                    wait(ui, Waiting::Title);
                }
                ("focus" | "unfocus" | "archive" | "delete", Some(_)) => {
                    cards.invoke_act(does.into(), "".into())
                }
                ("archive-column", Some(n)) => {
                    let column = held
                        .borrow()
                        .runs
                        .iter()
                        .find(|(_, r)| r.contains(&n))
                        .map(|(c, _)| c.clone());
                    if let Some(c) = column {
                        cards.invoke_act(does.into(), c.into());
                    }
                }
                ("filter", _) => {
                    ui.global::<Narrow>().invoke_open("".into());
                    ui.set_overlay("filter".into());
                }
                ("archived", _) => ui.global::<Narrow>().invoke_chose(does.into(), "".into()),
                ("unfilter", Some(_)) => cards.invoke_act("delete".into(), "".into()),
                ("unfilter", _) => ui.global::<Narrow>().invoke_unfiltered(),
                ("whole", _) => ui.global::<Narrow>().invoke_whole(),
                ("views", _) => {
                    let n = ui.global::<Narrow>();
                    n.set_view_at(0);
                    n.set_renaming(false);
                    ui.set_overlay("views".into());
                }
                ("view", _) => {
                    let n = c.chars().last().and_then(|d| d.to_digit(10)).unwrap_or(1);
                    ui.global::<Narrow>().invoke_view(n as i32);
                }
                ("reset-sizes", _) => ui.invoke_reset_sizes(),
                ("day" | "week" | "month", _) => ui.global::<Pages>().invoke_scaled(does.into()),
                ("settings" | "devices" | "backups" | "trash" | "export" | "import", _) => {
                    ui.global::<Manage>().invoke_opened(does.into())
                }
                ("labels-all", _) => ui.global::<Manage>().invoke_opened("labels".into()),
                ("undo" | "redo", _) => {
                    let since = held.borrow().since.to_string();
                    sends(vec![
                        Request::new(&format!("trace.{does}")).text("since", &since),
                    ]);
                }
                ("back-up", _) => ui.global::<Manage>().invoke_backup_new(),
                ("let-go", _) => ui.invoke_let_go(),
                ("search", _) => {
                    wait(ui, Waiting::Search);
                    ui.set_palette_typed(ui.get_search());
                    listed(ui, &held.borrow());
                }
                ("workspaces", _) => ui.invoke_switching(),
                ("workspace", _) => {
                    let n = c.chars().last().and_then(|d| d.to_digit(10)).unwrap_or(1);
                    ui.invoke_open_nth(n as i32 - 1);
                }
                ("palette", _) => wait(ui, Waiting::Nothing),
                ("help", _) => ui.set_overlay("help".into()),
                ("hide", _) => {
                    let _ = slint::quit_event_loop();
                }
                ("quit", _) => ui.invoke_quit(),
                _ => {}
            }
        })
    };
    ui.on_pressed({
        let (ui, held, run) = (ui.as_weak(), held.clone(), run.clone());
        move |text, cmd, shift| {
            let Some(ui) = ui.upgrade() else { return false };
            let c = chord(&name(&text), cmd, shift);
            let pending = held.borrow_mut().pending.take();
            let c = pending.map_or(c.clone(), |p| format!("{p} {c}"));
            if ui.get_page() == "series" && ui.global::<Pages>().invoke_key(c.clone().into()) {
                return true;
            }
            if starts(&c) {
                held.borrow_mut().pending = Some(c);
                return true;
            }
            if ui.get_page() == "objectives" && ui.global::<Goals>().invoke_key(c.clone().into()) {
                return true;
            }
            if ui.get_page() == "agents" && ui.global::<Agents>().invoke_key(c.clone().into()) {
                return true;
            }
            let Some(k) = find(&c, &ui.get_page()) else {
                return false;
            };
            run(&ui, k.does, &c);
            true
        }
    });
    ui.global::<Cards>()
        .set_board_menu(model(crate::menu(None)));
    ui.global::<Cards>().on_menu_chose({
        let (ui, held, run) = (ui.as_weak(), held.clone(), run.clone());
        move |n, does| {
            let Some(ui) = ui.upgrade() else { return };
            if let Ok(n) = n.trim_start_matches('#').parse() {
                let h = &mut *held.borrow_mut();
                let runs: Vec<Vec<u64>> = h.runs.iter().map(|(_, r)| r.clone()).collect();
                h.screen.click(n, Click::Menu, &runs);
            }
            run(&ui, does.as_str(), "");
        }
    });
    ui.global::<Cards>().on_column_chose({
        let (ui, run) = (ui.as_weak(), run.clone());
        move |column, after, does| {
            let Some(ui) = ui.upgrade() else { return };
            if does == "new" {
                ui.global::<Cards>().invoke_adding(column, after);
            } else {
                run(&ui, does.as_str(), "");
            }
        }
    });
    ui.on_bar_chose({
        let (ui, run) = (ui.as_weak(), run.clone());
        move |does| {
            let Some(ui) = ui.upgrade() else { return };
            if let Some(k) = KEYS.iter().find(|k| k.does == does.as_str()) {
                run(&ui, k.does, k.chords.first().copied().unwrap_or_default());
            }
        }
    });
    ui.on_released({
        let (held, sends, redraw) = (held.clone(), sends.clone(), redraw.clone());
        move |text| {
            if name(&text) != "shift" {
                return;
            }
            let asked = {
                let h = &mut *held.borrow_mut();
                let runs: Vec<Vec<u64>> = h.runs.iter().map(|(_, r)| r.clone()).collect();
                let card = h.screen.carry.map(|c| c.card);
                match (card, h.screen.dropped(&runs)) {
                    (Some(card), Some((r, place))) => moved(&[card], &h.runs[r].0, place),
                    _ => return,
                }
            };
            sends(asked);
            redraw();
        }
    });
    ui.on_palette_changed({
        let (ui, held) = (ui.as_weak(), held.clone());
        move |typed| {
            let Some(ui) = ui.upgrade() else { return };
            {
                let h = &mut *held.borrow_mut();
                if h.waiting == Waiting::Nothing && typed.starts_with('/') {
                    h.waiting = Waiting::Search;
                    h.sought = Some(ui.get_search().to_string());
                }
            }
            if held.borrow().waiting == Waiting::Search {
                let sought = typed.strip_prefix('/').unwrap_or(&typed);
                ui.set_search(sought.into());
                ui.invoke_searched(sought.into());
            }
            let taken = {
                let h = &mut *held.borrow_mut();
                if h.waiting == Waiting::Title {
                    h.draft = typed.to_string();
                }
                listed(&ui, h)
            };
            if let Some(does) = taken {
                ui.invoke_palette_chose(does.into());
            }
        }
    });
    ui.on_palette_left({
        let (ui, held) = (ui.as_weak(), held.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let sought = held.borrow().sought.clone();
            if let Some(s) = &sought {
                ui.set_search(s.as_str().into());
                ui.invoke_searched(s.as_str().into());
            }
            if ui.get_palette_typed().starts_with('/') {
                {
                    let h = &mut *held.borrow_mut();
                    (h.waiting, h.sought) = (Waiting::Nothing, None);
                }
                ui.set_palette_typed(SharedString::new());
                ui.set_palette_at(0);
                listed(&ui, &held.borrow());
                return;
            }
            held.borrow_mut().sought = None;
            ui.set_overlay("".into());
        }
    });
    ui.on_palette_chose({
        let (ui, held, run) = (ui.as_weak(), held.clone(), run.clone());
        move |does| {
            let Some(ui) = ui.upgrade() else { return };
            let (verb, value) = does.split_once(':').unwrap_or((&does, ""));
            if verb == "complete" {
                ui.set_palette_typed(value.into());
                ui.set_search(value.into());
                ui.invoke_searched(value.into());
                listed(&ui, &held.borrow());
                return;
            }
            ui.set_overlay("".into());
            let sought = held.borrow_mut().sought.take();
            let kept = match (verb, sought) {
                ("search", _) => Some(value.to_string()),
                (_, before) => before,
            };
            if let Some(k) = kept {
                ui.set_search(k.as_str().into());
                ui.invoke_searched(k.into());
            }
            let taken = held.borrow().screen.taken();
            match verb {
                "search" => {}
                "open" => {
                    let n = value.parse().unwrap_or_default();
                    {
                        let s = &mut held.borrow_mut().screen;
                        s.gathered.clear();
                        s.chosen = Some(n);
                    }
                    ui.global::<Cards>().invoke_open(format!("#{n}").into());
                }
                "edit" => {
                    let mut parts = value.splitn(3, ':');
                    if let (Some(n), Some(field), Some(v)) =
                        (parts.next(), parts.next(), parts.next())
                    {
                        sends(vec![
                            Request::new("task.edit").text("number", n).text(field, v),
                        ]);
                    }
                }
                "objective" => turn(&ui, "objectives"),
                "keep-view" => {
                    let n = ui.global::<Narrow>();
                    n.invoke_save(value.into(), (n.get_views().row_count() as i32 + 1).min(9));
                }
                "move" if !value.is_empty() => {
                    ui.global::<Cards>().invoke_act("move".into(), value.into())
                }
                "drop" => sends(
                    each(&taken, "task.drop", false)
                        .into_iter()
                        .map(|r| r.text("reason", ui.get_palette_typed().trim()))
                        .collect(),
                ),
                "priority" if !value.is_empty() => sends(
                    each(&taken, "task.edit", true)
                        .into_iter()
                        .map(|r| r.text("priority", value))
                        .collect(),
                ),
                "new" => {
                    held.borrow_mut().draft.clear();
                    let title = ui.get_palette_typed().trim().to_string();
                    let mut r = Request::new("task.new").text("title", &title);
                    if let Some(l) = held.borrow().linked {
                        r = r.list("link", &[&l.to_string()]);
                    }
                    if let Some(o) = held
                        .borrow()
                        .objective
                        .filter(|_| ui.get_page() == "objectives")
                    {
                        r = r.list("objective", &[&o.to_string()]);
                    }
                    sends(vec![r]);
                }
                _ => run(&ui, verb, ""),
            }
        }
    });
}
