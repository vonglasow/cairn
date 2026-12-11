//! The intro: the board arriving as the window first draws, and the chooser that plays each one.

use crate::ui::{App, CardData, Flown, IntroRow, Manage, Motion, Posed, Speck, Stone};
use crate::{Held, role};
use cairn_view::motion::{self, DEFAULT, INTROS, Part, Pose, Scene, Slot, Stage, Staged};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

/// An intro playing: its name, the instant it first drew, and where the board's things stand.
#[derive(Default)]
pub struct Playing {
    name: String,
    born: Option<f64>,
    cards: Vec<Option<Slot>>,
    grounds: Vec<Option<Slot>>,
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn slot(x: f32, y: f32, w: f32, h: f32) -> Slot {
    Slot {
        x: x.into(),
        y: y.into(),
        w: w.into(),
        h: h.into(),
    }
}

fn put(at: &mut Vec<Option<Slot>>, i: i32, s: Slot) {
    let Ok(i) = usize::try_from(i) else { return };
    if at.len() <= i {
        at.resize(i + 1, None);
    }
    at[i] = Some(s);
}

/// The intro the board arrives by: the one the chooser is on, else the one the settings name.
fn shown(ui: &App, h: &Held) -> String {
    let m = ui.global::<Motion>();
    match ui.get_overlay() == "intros" {
        true => INTROS
            .get(m.get_intro_at() as usize)
            .unwrap_or(&DEFAULT)
            .to_string(),
        false => h.intro.clone(),
    }
}

/// Plays the intro named from its first frame, unless the system asks for less motion or the board holds no task.
pub fn start(ui: &App, h: &mut Held, name: &str, now: bool) {
    let m = ui.global::<Motion>();
    if ui.get_less_motion() || ui.get_page() != "tasks" || h.runs.iter().all(|(_, r)| r.is_empty())
    {
        return stop(ui, h);
    }
    let kept = h.playing.take().unwrap_or_default();
    h.playing = Some(Playing {
        name: name.to_string(),
        born: now.then(|| m.invoke_clock() as f64),
        ..kept
    });
    m.set_camera(m.get_rest());
    m.set_name(name.into());
    m.set_playing(true);
}

/// Ends the intro: the still board.
pub fn stop(ui: &App, h: &mut Held) {
    h.playing = None;
    let m = ui.global::<Motion>();
    m.set_playing(false);
    m.set_beating(false);
    m.set_flying(model(vec![]));
    m.set_specks(model(vec![]));
    m.set_stones(model(vec![]));
}

fn cards(ui: &App) -> Vec<(usize, usize, CardData)> {
    std::iter::once(ui.get_backlog())
        .chain(ui.get_columns().iter())
        .chain(ui.get_band().iter())
        .flat_map(|c| {
            let ground = c.ground.max(0) as usize;
            c.cards
                .iter()
                .enumerate()
                .map(move |(row, d)| (ground, row, d))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn stage(ui: &App, h: &Held, p: &Playing) -> (Stage, Vec<CardData>) {
    let size = ui.window().size().to_logical(ui.window().scale_factor());
    let mut s = Stage {
        wide: size.width.into(),
        high: size.height.into(),
        grounds: p.grounds.iter().map(|g| g.unwrap_or_default()).collect(),
        ..Stage::default()
    };
    let mut rows = vec![0; s.grounds.len()];
    let mut seen = vec![];
    let current = h.runs.iter().position(|(c, _)| c == "current");
    for (ground, _, d) in cards(ui) {
        let (Some(Some(at)), Some(g)) =
            (p.cards.get(d.staged.max(0) as usize), s.grounds.get(ground))
        else {
            continue;
        };
        if at.y >= g.y + g.h || at.y + at.h <= g.y {
            continue;
        }
        let priority = h
            .board
            .iter()
            .flat_map(|b| &b.cards)
            .find(|c| format!("#{}", c.number) == d.number.as_str())
            .map(|c| c.priority.to_string())
            .unwrap_or_default();
        if d.focus && s.lead.is_none() {
            s.lead = Some(s.cards.len());
            s.mark = Some(slot(0.0, 0.0, 9.0, 9.0)).map(|m| Slot {
                x: at.x + at.w - 21.0,
                y: at.y + 14.0,
                ..m
            });
        }
        s.cards.push(Staged {
            slot: *at,
            ground,
            row: rows[ground],
            priority,
            focus: d.focus,
            letters: d.title.chars().count(),
        });
        rows[ground] += 1;
        seen.push(d);
    }
    if s.lead.is_none() {
        s.lead = s
            .cards
            .iter()
            .position(|c| Some(c.ground) == current)
            .or((!s.cards.is_empty()).then_some(0));
    }
    (s, seen)
}

fn posed(p: &Pose, title: &str) -> Posed {
    let draft = p.draft;
    Posed {
        seen: p.seen as f32,
        dx: p.dx as f32,
        dy: p.dy as f32,
        grow: p.grow as f32,
        wide: p.wide as f32,
        high: p.high as f32,
        turn: p.turn as f32,
        px: p.pivot_x as f32,
        py: p.pivot_y as f32,
        glare: p.glare as f32,
        shade: p.shade as f32,
        lift: p.lift as f32,
        soft: p.soft as f32,
        drafted: draft.is_some(),
        fill: draft.map_or(1.0, |d| d.fill as f32),
        stripe: draft.map_or(1.0, |d| d.stripe as f32),
        facts: draft.map_or(1.0, |d| d.facts as f32),
        typed: draft.is_some_and(|d| d.typed >= 0),
        title: draft
            .map(|d| {
                title
                    .chars()
                    .take(d.typed.max(0) as usize)
                    .collect::<String>()
            })
            .unwrap_or_default()
            .into(),
    }
}

fn draw(ui: &App, h: &Held, s: &Stage, seen: &[CardData], sc: &Scene) {
    let m = ui.global::<Motion>();
    let rest = m.get_rest();
    let total = cards(ui).len();
    let mut all = vec![rest.clone(); total];
    for (i, d) in seen.iter().enumerate() {
        let mut p = posed(&sc.cards[i], &d.title);
        if sc.cards[i].free {
            p.seen = 0.0;
        }
        if let Some(at) = all.get_mut(d.staged.max(0) as usize) {
            *at = p;
        }
    }
    m.set_cards(model(all));
    m.set_grounds(model(sc.grounds.iter().map(|g| posed(g, "")).collect()));
    m.set_camera(posed(&sc.camera, ""));
    m.set_top(posed(&sc.top, ""));
    m.set_bar(posed(&sc.bar, ""));
    m.set_flying(model(
        sc.order
            .iter()
            .map(|i| {
                let at = s.cards[*i].slot;
                Flown {
                    x: at.x as f32,
                    y: at.y as f32,
                    w: at.w as f32,
                    h: at.h as f32,
                    card: seen[*i].clone(),
                    pose: posed(&sc.cards[*i], &seen[*i].title),
                }
            })
            .collect(),
    ));
    let wave = sc.wave.unwrap_or(motion::Wave {
        x: 0.0,
        y: 0.0,
        radius: 0.0,
        seen: 0.0,
    });
    m.set_wave_at(slint::LogicalPosition::new(wave.x as f32, wave.y as f32));
    m.set_wave_radius(wave.radius as f32);
    m.set_wave_seen(wave.seen as f32);
    let sweep = sc.sweep.unwrap_or(motion::Sweep {
        x: 0.0,
        wide: 0.0,
        tilt: 0.0,
        seen: 0.0,
    });
    m.set_sweep_x(sweep.x as f32);
    m.set_sweep_wide(sweep.wide as f32);
    m.set_sweep_tilt(sweep.tilt as f32);
    m.set_sweep_seen(sweep.seen as f32);
    let c = &h.colours;
    m.set_specks(model(
        sc.grains
            .iter()
            .map(|g| Speck {
                x: g.x as f32,
                y: g.y as f32,
                side: g.side as f32,
                seen: g.seen as f32,
                ink: match g.part {
                    Part::Stripe => seen[g.card].edge,
                    Part::Title if s.cards[g.card].focus => role(c, "ink.on_tint"),
                    Part::Title => role(c, "ink.text"),
                    Part::Edge => role(c, "line.edge"),
                },
            })
            .collect(),
    ));
    m.set_stones(model(match sc.stones {
        false => vec![],
        true => stones(c, s, seen, sc.progress),
    }));
    m.set_beating(sc.beat.is_some());
    if let Some(b) = sc.beat {
        m.set_beat_at(slint::LogicalPosition::new(
            (b.mark.x + b.mark.w / 2.0) as f32,
            (b.mark.y + b.mark.h / 2.0) as f32,
        ));
        m.set_beat_dot(b.dot as f32);
        m.set_beat_dot_seen(b.dot_seen as f32);
        m.set_beat_ring(b.ring as f32);
        m.set_beat_ring_seen(b.ring_seen as f32);
    }
}

fn stones(
    c: &cairn_view::theme::Colours,
    s: &Stage,
    seen: &[CardData],
    progress: f64,
) -> Vec<Stone> {
    let mut out = vec![];
    for (k, (card, d)) in s.cards.iter().zip(seen).enumerate() {
        let (fall, fade) = motion::arriving(progress, k, s.cards.len());
        let drop = motion::dropped(card.slot, fall);
        let number = d.number.trim_start_matches('#').parse().unwrap_or(0);
        for (i, stone) in motion::stones_of(card.slot, number).iter().enumerate() {
            let xs = stone.iter().map(|p| p.0);
            let ys = stone.iter().map(|p| p.1 + drop);
            let (x0, x1) = (
                xs.clone().fold(f64::MAX, f64::min),
                xs.fold(f64::MIN, f64::max),
            );
            let (y0, y1) = (
                ys.clone().fold(f64::MAX, f64::min),
                ys.fold(f64::MIN, f64::max),
            );
            let commands = stone
                .iter()
                .enumerate()
                .map(|(j, p)| format!("{} {} {}", if j == 0 { "M" } else { "L" }, p.0, p.1 + drop))
                .collect::<Vec<_>>()
                .join(" ")
                + " Z";
            out.push(Stone {
                x: x0 as f32,
                y: y0 as f32,
                w: (x1 - x0).max(1.0) as f32,
                h: (y1 - y0).max(1.0) as f32,
                commands: commands.into(),
                light: role(c, &format!("stones.{}.light", i % 3)),
                dark: role(c, &format!("stones.{}.dark", i % 3)),
                seen: (1.0 - fade) as f32,
            });
        }
    }
    out
}

/// Draws the board at this instant of its intro, `t` the window's clock in ms; the still board once it is over.
fn frame(ui: &App, h: &mut Held, t: f64) {
    let Some(p) = h.playing.as_mut() else {
        return stop(ui, h);
    };
    let born = *p.born.get_or_insert(t);
    let name = p.name.clone();
    let Some(p) = h.playing.as_ref() else { return };
    let (s, seen) = stage(ui, h, p);
    let m = ui.global::<Motion>();
    m.set_asking(!m.get_asking());
    if ui.get_overlay() == "intros" {
        rows(ui, h, &s);
    }
    match motion::staging(&name, t - born, &s) {
        Some(sc) => draw(ui, h, &s, &seen, &sc),
        None => stop(ui, h),
    }
}

fn rows(ui: &App, h: &Held, s: &Stage) {
    let rows: Vec<IntroRow> = INTROS
        .iter()
        .map(|n| IntroRow {
            name: (*n).into(),
            says: cairn_text::message(&format!("desktop-intro-{n}"), &[])
                .unwrap_or_default()
                .into(),
            lasts: format!("{:.1} s", motion::lasts(n, s) / 1000.0).into(),
            on: h.intro == *n,
        })
        .collect();
    let m = ui.global::<Motion>();
    if m.get_intros().iter().ne(rows.iter().cloned()) {
        m.set_intros(model(rows));
    }
}

/// Opens the intro chooser on the intro in force, and plays it.
pub fn choose(ui: &App, h: &mut Held) {
    let m = ui.global::<Motion>();
    m.set_intro_at(INTROS.iter().position(|n| *n == h.intro).unwrap_or(0) as i32);
    m.set_intros_title(
        cairn_text::message("desktop-intro-title", &[("workspace", &ui.get_workspace())])
            .unwrap_or_default()
            .into(),
    );
    if ui.get_page() != "tasks" {
        h.page_before = Some(ui.get_page().to_string());
        ui.set_page("tasks".into());
    }
    let s = h
        .playing
        .as_ref()
        .map(|p| stage(ui, h, p).0)
        .unwrap_or_default();
    rows(ui, h, &s);
    ui.set_overlay("intros".into());
    let name = shown(ui, h);
    start(ui, h, &name, true);
}

/// Wires the window's clock, the places the board reports, and the chooser.
pub fn wire(ui: &App, held: Rc<RefCell<Held>>) {
    let m = ui.global::<Motion>();
    let with = |f: fn(&App, &mut Held)| {
        let (ui, held) = (ui.as_weak(), held.clone());
        move || {
            if let Some(ui) = ui.upgrade() {
                f(&ui, &mut held.borrow_mut());
            }
        }
    };
    m.on_frame({
        let (ui, held) = (ui.as_weak(), held.clone());
        move |t| {
            if let Some(ui) = ui.upgrade() {
                frame(&ui, &mut held.borrow_mut(), t as f64);
            }
        }
    });
    m.on_placed({
        let held = held.clone();
        move |i, x, y, w, hi| {
            if let Some(p) = held.borrow_mut().playing.as_mut() {
                put(&mut p.cards, i, slot(x, y, w, hi));
            }
        }
    });
    m.on_grounded({
        let held = held.clone();
        move |i, x, y, w, hi| {
            if let Some(p) = held.borrow_mut().playing.as_mut() {
                put(&mut p.grounds, i, slot(x, y, w, hi));
            }
        }
    });
    m.on_walked({
        let (ui, held) = (ui.as_weak(), held.clone());
        move |step| {
            let Some(ui) = ui.upgrade() else { return };
            let m = ui.global::<Motion>();
            let at = (m.get_intro_at() + step).clamp(0, INTROS.len() as i32 - 1);
            m.set_intro_at(at);
            let h = &mut held.borrow_mut();
            let name = shown(&ui, h);
            start(&ui, h, &name, true);
        }
    });
    m.on_replayed({
        let (ui, held) = (ui.as_weak(), held.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let h = &mut held.borrow_mut();
            let name = shown(&ui, h);
            start(&ui, h, &name, true);
        }
    });
    m.on_stopped(with(|ui, h| {
        stop(ui, h);
        if let (true, Some(page)) = (ui.get_overlay() == "intros", h.page_before.take()) {
            ui.set_page(page.into());
        }
    }));
    m.on_kept({
        let (ui, held) = (ui.as_weak(), held.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let name = {
                let h = &mut held.borrow_mut();
                let name = shown(&ui, h);
                stop(&ui, h);
                if let Some(page) = h.page_before.take() {
                    ui.set_page(page.into());
                }
                name
            };
            ui.global::<Manage>()
                .invoke_set("window.intro".into(), SharedString::from(name));
        }
    });
}
