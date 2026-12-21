//! cairn's window: the board of one workspace, as the node answers it.

mod ui {
    #![allow(
        missing_docs,
        clippy::all,
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::todo
    )]
    slint::include_modules!();
}
mod agents;
mod goals;
mod intro;
mod keys;
mod look;
mod manage;
mod menu;
mod narrow;
mod pages;
mod task;
pub mod tray;

pub use ui::{App, Cards, Form, Manage, Motion, Narrow, Pages, Theme, ThemeRow};
use ui::{CardData, ColumnData, ConflictRow, Fact, Other, Pill, Swatch, Words, WorkspaceData};

use cairn_core::engine::Request;
use cairn_core::refusal::{Reason, Refusal};
use cairn_ipc::{Line, answer_of, ask_line, reach, reach_with, socket};
use cairn_text::{Style, refusal};
use cairn_view::card::{COLUMNS, Card, STALLED, deal};
use cairn_view::filter::Filters;
use cairn_view::screen::{Click, Place, Screen, landing};
use cairn_view::sizes::Sizes;
use cairn_view::theme::{Colours, Rgba, Scheme, label_pill};
use serde_json::Value as J;
use slint::{Color, ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

fn colour(c: Rgba) -> Color {
    Color::from_argb_u8(c.a, c.r, c.g, c.b)
}

fn role(c: &Colours, name: &str) -> Color {
    colour(c.get(name).copied().unwrap_or(Rgba::BLACK))
}

fn dress(t: &Theme, c: &Colours) {
    t.set_back(role(c, "surface.back"));
    t.set_raised(role(c, "surface.raised"));
    t.set_card(role(c, "surface.card"));
    t.set_control(role(c, "surface.control"));
    t.set_rule(role(c, "line.rule"));
    t.set_text(role(c, "ink.text"));
    t.set_low(role(c, "ink.low"));
    t.set_faint(role(c, "ink.faint"));
    t.set_accent(role(c, "accent.base"));
    t.set_late(role(c, "state.late"));
    t.set_wrong(role(c, "state.wrong"));
    t.set_tint(role(c, "surface.tint"));
    t.set_selected(role(c, "line.selected"));
    t.set_done(role(c, "state.done"));
    t.set_glow(role(c, "accent.glow"));
}

struct Node {
    line: Option<Line>,
    socket: String,
    bin: Option<std::path::PathBuf>,
    workspace: Option<String>,
    shown: Vec<String>,
}

impl Node {
    /// Asks about another workspace than the window's.
    fn ask_on(&mut self, r: &Request, workspace: &str) -> Result<J, Refusal> {
        let was = self.workspace.replace(workspace.to_string());
        let got = self.ask(r);
        self.workspace = was;
        got
    }

    fn ask(&mut self, r: &Request) -> Result<J, Refusal> {
        let lost = |e: std::io::Error| Refusal::new(Reason::NodeUnreachable, e.to_string());
        if self.line.is_none() {
            self.line = Some(match &self.bin {
                Some(b) => reach_with(&self.socket, b)?,
                None => reach(&self.socket)?,
            });
        }
        let Some(line) = self.line.as_mut() else {
            return Err(Refusal::new(Reason::NodeUnreachable, ""));
        };
        let mut msg = ask_line(r, self.workspace.as_deref(), "desktop");
        if !self.shown.is_empty() {
            msg["shown"] = std::mem::take(&mut self.shown).into();
        }
        let said = line.ask(&msg);
        if said.is_err() {
            self.line = None;
        }
        answer_of(&said.map_err(lost)?).map(|(_, body)| body)
    }
}

/// What the board shows, read from the node.
struct Board {
    cards: Vec<Card>,
    focus: Vec<u64>,
    labels: BTreeMap<String, String>,
    for_objectives: Vec<String>,
    objectives: BTreeMap<u64, String>,
    tree: Vec<(u64, u64, String)>,
    workspace: String,
    colour: String,
    workspaces: Vec<(String, String, bool, bool)>,
    recent: Vec<(String, u64, bool)>,
    clashes: Vec<String>,
    left: Vec<String>,
    sync: J,
    total: u64,
    views: Vec<(String, u64, Vec<String>)>,
    segments: Vec<cairn_view::filter::Segment>,
    kept: Vec<usize>,
    rules: BTreeMap<u64, String>,
    stopped: Vec<u64>,
    rings: BTreeMap<u64, String>,
    read_only: bool,
    series_list: J,
    objective_list: J,
    columns: BTreeMap<&'static str, (String, bool)>,
    waiting: BTreeMap<String, (i64, String)>,
    conflicts: Vec<cairn_view::card::Conflicted>,
}

fn read(node: &mut Node, filters: &Filters) -> Result<Board, Refusal> {
    let tasks = node.ask(&filters.request())?;
    let total = node.ask(&Request::new("task.list").text("count", "column"))?;
    let views = node.ask(&Request::new("view.list"))?;
    let mut kept = vec![];
    for n in 1..=filters.pills().len() {
        let first = node.ask(&filters.first(n).request())?;
        kept.push(first["tasks"].as_array().map_or(0, Vec::len));
    }
    let labels = node.ask(&Request::new("label.list"))?;
    let objectives = node.ask(&Request::new("objective.list"))?;
    let ws = node.ask(&Request::new("workspace.show"))?;
    let series = node.ask(&Request::new("series.list")).unwrap_or_default();
    let known = node.ask(&Request::new("workspace.list"))?;
    let sync = node.ask(&Request::new("sync.show")).unwrap_or_default();
    let conflicts = node.ask(&Request::new("conflict.list")).unwrap_or_default();
    let settings = node.ask(&Request::new("config.show")).unwrap_or_default();
    let list = |j: &J, k: &str| j[k].as_array().cloned().unwrap_or_default();
    let conflicted: Vec<u64> = list(&conflicts, "conflicts")
        .iter()
        .flat_map(|c| list(c, "tasks"))
        .filter_map(|n| n.as_u64())
        .collect();
    let mut b = Board {
        read_only: ws["read_only"] == true,
        cards: list(&tasks, "tasks")
            .iter()
            .map(|t| Card {
                conflicted: conflicted.contains(&t["number"].as_u64().unwrap_or_default()),
                ..Card::of(t)
            })
            .collect(),
        focus: list(&tasks, "in_focus")
            .iter()
            .filter_map(|n| n.as_u64().or_else(|| n["number"].as_u64()))
            .collect(),
        labels: list(&labels, "labels")
            .iter()
            .map(|l| {
                let s = |k: &str| l[k].as_str().unwrap_or("").to_string();
                (s("label"), s("colour"))
            })
            .collect(),
        for_objectives: list(&labels, "labels")
            .iter()
            .filter(|l| l["scope"] == "objectives")
            .filter_map(|l| l["label"].as_str().map(String::from))
            .collect(),
        tree: list(&objectives, "objectives")
            .iter()
            .map(|o| {
                let n = |k: &str| o[k].as_u64().unwrap_or_default();
                (
                    n("number"),
                    n("parent"),
                    o["title"].as_str().unwrap_or("").to_string(),
                )
            })
            .collect(),
        objectives: {
            let all = list(&objectives, "objectives");
            let title = |o: &J| o["title"].as_str().unwrap_or("").to_string();
            all.iter()
                .map(|o| {
                    let parent = all.iter().find(|p| p["number"] == o["parent"]);
                    let named = match parent {
                        Some(p) => format!("{} › {}", title(p), title(o)),
                        None => title(o),
                    };
                    (o["number"].as_u64().unwrap_or(0), named)
                })
                .collect()
        },
        workspace: ws["workspace"]
            .as_str()
            .or_else(|| ws["folder"].as_str()?.rsplit(['/', '\\']).next())
            .unwrap_or("")
            .to_string(),
        colour: ws["colour"].as_str().unwrap_or("").to_string(),
        workspaces: list(&known, "workspaces")
            .iter()
            .map(|w| {
                let s = |k: &str| w[k].as_str().unwrap_or("").to_string();
                (
                    s("name"),
                    s("colour"),
                    w["default"].as_bool().unwrap_or(false),
                    w["here"].as_bool().unwrap_or(false),
                )
            })
            .collect(),
        clashes: list(&known, "clashes")
            .iter()
            .flat_map(|c| ["name", "there"].map(|k| c[k].as_str().unwrap_or("").to_string()))
            .collect(),
        left: list(&known, "left")
            .iter()
            .filter_map(|l| l["left"].as_str().map(String::from))
            .collect(),
        recent: list(&known, "recent")
            .iter()
            .map(|r| {
                (
                    r["folder"].as_str().unwrap_or("").to_string(),
                    r["opened"].as_u64().unwrap_or(0),
                    r["gone"].as_bool().unwrap_or(false),
                )
            })
            .collect(),
        total: total["total"].as_u64().unwrap_or_default(),
        sync,
        views: list(&views, "views")
            .iter()
            .map(|v| {
                let gone = v["gone"].as_array().into_iter().flatten();
                (
                    v["name"].as_str().unwrap_or("").to_string(),
                    v["keeps"].as_u64().unwrap_or_default(),
                    gone.filter_map(|g| g.as_str().map(String::from)).collect(),
                )
            })
            .collect(),
        segments: vec![],
        kept,
        rules: list(&series, "series")
            .iter()
            .map(|s| {
                let rule = s["rule"].as_str().unwrap_or("").to_string();
                (s["number"].as_u64().unwrap_or_default(), rule)
            })
            .collect(),
        stopped: list(&series, "series")
            .iter()
            .filter(|s| s["state"] == "stopped")
            .filter_map(|s| s["number"].as_u64())
            .collect(),
        rings: BTreeMap::new(),
        series_list: series,
        objective_list: objectives,
        columns: cairn_view::card::named(|k| look::setting(&settings, k).to_string()),
        waiting: list(&tasks, "waiting")
            .iter()
            .map(|w| {
                let s = |k: &str| w[k].as_str().unwrap_or("").to_string();
                (s("column"), (w["count"].as_i64().unwrap_or(0), s("back")))
            })
            .collect(),
        conflicts: vec![],
    };
    b.conflicts = cairn_view::card::conflicts(&conflicts, &b.cards, cairn_text::spoken());
    Ok(b)
}

fn menu(c: Option<&Card>) -> Vec<Other> {
    cairn_view::keys::menu(c, cairn_text::spoken())
        .into_iter()
        .map(|(said, does)| Other {
            key: does.into(),
            said: said.into(),
        })
        .collect()
}

fn card(c: &Card, b: &Board, colours: &Colours, taken: &[u64]) -> CardData {
    let pill = |l: &String| {
        let (back, ink) = label_pill(colours, b.labels.get(l).map_or("", String::as_str));
        Pill {
            text: l.into(),
            back: colour(back),
            ink: colour(ink),
        }
    };
    let (shown, more) = c.pills();
    let facts: Vec<Fact> = c
        .facts(|n| b.objectives.get(&n).cloned())
        .into_iter()
        .map(|f| Fact {
            said: f.said.into(),
            late: f.late,
        })
        .collect();
    let (steps, progress) = match c.steps_done() {
        Some((done, all)) => (format!("{done}/{all}"), done as f32 / all as f32),
        None => (String::new(), -1.0),
    };
    CardData {
        number: format!("#{}", c.number).into(),
        title: c.title.clone().into(),
        edge: role(colours, &format!("priority.{}", c.priority)),
        focus: b.focus.contains(&c.number),
        chosen: taken.contains(&c.number),
        steps: steps.into(),
        progress,
        labels: ModelRc::new(VecModel::from(shown.iter().map(pill).collect::<Vec<_>>())),
        reference: c.refs.first().cloned().unwrap_or_default().into(),
        when: c.when.clone().into(),
        branch: c
            .git
            .as_ref()
            .map(|g| g.branch.clone())
            .unwrap_or_default()
            .into(),
        ahead: c
            .git
            .as_ref()
            .map(|g| git_words(g, "desktop-git").0)
            .unwrap_or_default()
            .into(),
        changes: c
            .git
            .as_ref()
            .map(|g| git_words(g, "desktop-git").1)
            .unwrap_or_default()
            .into(),
        git_state: c
            .git
            .as_ref()
            .map(|g| git_words(g, "desktop-git").2)
            .unwrap_or_default()
            .into(),
        more: match more {
            0 => SharedString::new(),
            n => format!("+{n}").into(),
        },
        facts: ModelRc::new(VecModel::from(facts)),
        every_label: ModelRc::new(VecModel::from(
            c.labels.iter().map(pill).collect::<Vec<_>>(),
        )),
        staged: -1,
        rule: b.rules.get(&c.series).cloned().unwrap_or_default().into(),
        ring: b.rings.get(&c.number).cloned().unwrap_or_default().into(),
        series: match c.series {
            0 => SharedString::new(),
            n => format!("↻{n}").into(),
        },
        described: c.described,
        menu: ModelRc::new(VecModel::from(menu(Some(c)))),
        serves: c
            .objectives
            .iter()
            .filter_map(|n| b.objectives.get(n))
            .map(|t| format!("◇ {t}"))
            .collect::<Vec<_>>()
            .join("\n")
            .into(),
    }
}

/// Tells when a task put in focus serves an objective waiting on one not reached.
fn tell_early(ui: &App, node: &mut Node, held: &Held, taken: &[u64]) {
    let Ok(all) = node.ask(&Request::new("objective.list")) else {
        return;
    };
    let all = all["objectives"].as_array().cloned().unwrap_or_default();
    let served: Vec<u64> = held
        .board
        .iter()
        .flat_map(|b| &b.cards)
        .filter(|c| taken.contains(&c.number))
        .flat_map(|c| c.objectives.clone())
        .collect();
    let told: Vec<String> = cairn_view::tree::early(&all, &served)
        .into_iter()
        .map(|((n, t), (on, o))| {
            cairn_text::message(
                "desktop-told-early",
                &[
                    ("objective", &format!("#{n} {t}")),
                    ("on", &format!("#{on} {o}")),
                ],
            )
            .unwrap_or_default()
        })
        .collect();
    ui.set_told(told.join("\n").into());
}

/// Puts rows in a model it already holds, changing only the rows that differ, so what is drawn of the others stays; a new model otherwise.
pub(crate) fn refill<T: Clone + PartialEq + 'static>(old: &ModelRc<T>, rows: Vec<T>) -> ModelRc<T> {
    let Some(kept) = old.as_any().downcast_ref::<VecModel<T>>() else {
        return ModelRc::new(VecModel::from(rows));
    };
    if kept.row_count() != rows.len() {
        kept.set_vec(rows);
    } else {
        for (i, row) in rows.into_iter().enumerate() {
            if kept.row_data(i).as_ref() != Some(&row) {
                kept.set_row_data(i, row);
            }
        }
    }
    old.clone()
}

fn column(
    name: &str,
    (ground, first): (usize, usize),
    cards: &[Card],
    b: &Board,
    colours: &Colours,
    taken: &[u64],
    was: &ModelRc<CardData>,
) -> ColumnData {
    let (named, on) = b.columns.get(name).cloned().unwrap_or_default();
    ColumnData {
        column: name.into(),
        ground: ground as i32,
        name: named.to_uppercase().into(),
        off: !on,
        gutter: false,
        waits: b
            .waiting
            .get(name)
            .map(|(n, back)| {
                cairn_text::message(
                    "desktop-column-waits",
                    &[("count", &n.to_string()), ("day", back)],
                )
                .unwrap_or_default()
            })
            .unwrap_or_default()
            .into(),
        count: cards.len() as i32,
        cards: refill(
            was,
            cards
                .iter()
                .enumerate()
                .map(|(i, c)| CardData {
                    staged: (first + i) as i32,
                    ..card(c, b, colours, taken)
                })
                .collect::<Vec<_>>(),
        ),
    }
}

/// Shows the board as the screen holds it, and gives back each column's cards in order.
fn show(ui: &App, b: &Board, colours: &Colours, screen: &Screen) -> Runs {
    let taken = screen.taken();
    let shown = &b.cards;
    let (columns, band) = deal(shown, &b.focus, true);
    let numbers = |cards: &mut dyn Iterator<Item = &Card>| cards.map(|c| c.number).collect();
    let runs: Runs = columns
        .iter()
        .map(|c| (c.column.to_string(), numbers(&mut c.cards.iter())))
        .chain(STALLED.iter().map(|n| {
            let mut stalled = band.iter().filter(|c| c.column == *n);
            (n.to_string(), numbers(&mut stalled))
        }))
        .collect();
    let laid = screen.carried(&runs.iter().map(|(_, r)| r.clone()).collect::<Vec<_>>());
    let was: Vec<ModelRc<CardData>> = std::iter::once(ui.get_backlog())
        .chain(ui.get_columns().iter())
        .chain(ui.get_band().iter())
        .map(|c| c.cards)
        .collect();
    let mut first = 0;
    let mut columns: Vec<ColumnData> = runs
        .iter()
        .zip(&laid)
        .enumerate()
        .map(|(i, ((n, _), r))| {
            first += r.len();
            let cards: Vec<Card> = r
                .iter()
                .filter_map(|n| shown.iter().find(|c| c.number == *n))
                .map(|c| Card {
                    in_focus: b.focus.contains(&c.number),
                    ..c.clone()
                })
                .collect();
            column(
                n,
                (i, first - r.len()),
                &cards,
                b,
                colours,
                &taken,
                &was.get(i).cloned().unwrap_or_default(),
            )
        })
        .collect();
    let mut band = columns.split_off(COLUMNS.len());
    for i in 0..band.len() {
        band[i].gutter = !band[i].off && band[i + 1..].iter().any(|l| !l.off);
    }
    let backlog = columns.remove(0);
    let say = |k: &str| cairn_text::message(k, &[]).unwrap_or_default();
    let labels = ui.global::<Manage>().get_level() == "labels";
    let panel = match ui.get_overlay().as_str() {
        "backups" => Some(("desktop-backups", ("⏎", "desktop-does-restore"))),
        "trash" => Some(("desktop-trash", ("⏎", "desktop-trash-restore"))),
        "settings" if labels => Some(("desktop-labels", ("n", "desktop-labels-make"))),
        _ => None,
    };
    if let Some((lead, (caps, does))) = panel {
        bar(
            ui,
            &say(lead),
            vec![(caps, "", say(does)), ("esc", "", say("desktop-close"))],
        );
    } else if ui.get_overlay() != "ask" {
        let card = screen
            .chosen
            .and_then(|n| b.cards.iter().find(|c| c.number == n));
        let occurrence = card
            .filter(|c| c.series != 0)
            .map(|c| b.stopped.contains(&c.series));
        let title = card.map_or("", |c| c.title.as_str());
        let (lead, keys) = cairn_view::keys::bar(screen, title, occurrence, cairn_text::spoken());
        bar(ui, &lead, keys);
    }
    if ui.get_backlog() != backlog {
        ui.set_backlog(backlog);
    }
    ui.set_columns(refill(&ui.get_columns(), columns));
    ui.set_band(refill(&ui.get_band(), band));
    let worn = |name: &str, colour: &str| {
        let c = match colour {
            "" => cairn_core::model::colour::of(name),
            c => c,
        };
        let (back, ink) = label_pill(colours, c);
        Pill {
            text: name.into(),
            back: crate::colour(back),
            ink: crate::colour(ink),
        }
    };
    let row = |name: &str, colour: &str, open: &str| WorkspaceData {
        name: name.into(),
        label: worn(name, colour),
        open: open.into(),
        ..WorkspaceData::default()
    };
    let mut known: Vec<WorkspaceData> = b
        .workspaces
        .iter()
        .map(|(n, c, d, h)| WorkspaceData {
            default: *d,
            here: *h,
            clash: b.clashes.contains(n),
            ..row(n, c, n)
        })
        .collect();
    let today = today(ui);
    known.extend(b.recent.iter().map(|(f, at, gone)| {
        let name = f.rsplit(['/', '\\']).next().unwrap_or(f);
        WorkspaceData {
            recent: true,
            day: opened_day(*at, *gone, today).into(),
            ..row(name, "", f)
        }
    }));
    if !known.iter().any(|w| w.name == b.workspace.as_str()) {
        known.insert(0, row(&b.workspace, &b.colour, &here(ui)));
    }
    ui.set_workspaces(ModelRc::new(VecModel::from(known)));
    let left: Vec<SharedString> = b.left.iter().map(SharedString::from).collect();
    ui.set_left_out(ModelRc::new(VecModel::from(left)));
    switched(ui);
    ui.set_workspace(b.workspace.clone().into());
    ui.set_workspace_label(worn(&b.workspace, &b.colour));
    synced(ui, &b.sync);
    conflicted(ui, &b.conflicts);
    ui.set_read_only(b.read_only);
    runs
}

/// Fills the list of conflicts and what the sync badge says of them.
fn conflicted(ui: &App, all: &[cairn_view::card::Conflicted]) {
    let count = all.len().to_string();
    ui.set_conflicts_says(
        cairn_text::message("desktop-conflicts-badge", &[("count", &count)])
            .unwrap_or_default()
            .into(),
    );
    let rows: Vec<ConflictRow> = all
        .iter()
        .map(|c| ConflictRow {
            number: c.number.to_string().into(),
            title: c.title.as_str().into(),
            rule: c.rule.as_str().into(),
        })
        .collect();
    ui.set_conflicts(ModelRc::new(VecModel::from(rows)));
}

/// Fills the sync badge of the key bar and the lines its panel shows.
fn synced(ui: &App, sync: &J) {
    let say = |id: &str, args: &[(&str, &str)]| cairn_text::message(id, args).unwrap_or_default();
    let state = sync["state"].as_str().unwrap_or("");
    let waiting = sync["waiting"].as_u64().unwrap_or(0).to_string();
    let w = [("waiting", waiting.as_str())];
    ui.set_sync_state(state.into());
    ui.set_sync_says(say(&format!("desktop-sync-{state}"), &w).into());
    let zone = cairn_core::input::day::Zone::system();
    let peers = sync["peers"].as_array().into_iter().flatten().map(|p| {
        let name = p["name"].as_str().unwrap_or("");
        let met = p["met"]
            .as_str()
            .and_then(cairn_core::input::day::moment_ms);
        match met {
            Some(ms) => say(
                "desktop-sync-met",
                &[
                    ("name", name),
                    ("at", &cairn_core::input::day::clock(ms, &zone)),
                ],
            ),
            None => say("desktop-sync-never", &[("name", name)]),
        }
    });
    let lines: Vec<SharedString> = std::iter::once(say("desktop-sync-waiting", &w))
        .chain(peers)
        .map(SharedString::from)
        .collect();
    ui.set_sync_lines(ModelRc::new(VecModel::from(lines)));
    let here: Vec<Other> = sync["peers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["here"] == true)
        .map(|p| {
            let name = p["name"].as_str().unwrap_or("");
            let initials: String = name
                .split_whitespace()
                .filter_map(|w| w.chars().next())
                .take(2)
                .collect();
            Other {
                key: initials.to_uppercase().into(),
                said: say("desktop-devices-here", &[("name", name)]).into(),
            }
        })
        .collect();
    ui.set_here(ModelRc::new(VecModel::from(here)));
}

/// Each column's word and its cards, in board order.
type Runs = Vec<(String, Vec<u64>)>;

/// What a window last showed, what the person took in it, and what waits on their answer.
#[derive(Default)]
struct Held {
    since: u64,
    board: Option<Board>,
    read_at: Option<String>,
    behind: bool,
    screen: Screen,
    runs: Runs,
    asked: Vec<Request>,
    skipping: Vec<Request>,
    opened: Option<task::Opened>,
    pending: Option<String>,
    waiting: cairn_view::keys::Waiting,
    sought: Option<String>,
    seen: Vec<Card>,
    linked: Option<u64>,
    draft: String,
    kept_draft: String,
    draft_at: Option<task::Place>,
    filters: Filters,
    view: Option<(String, Filters)>,
    part: cairn_view::filter::Part,
    colours: Colours,
    theme: Option<String>,
    sizes: Sizes,
    keep: bool,
    open: Vec<u64>,
    objective: Option<u64>,
    gathered: Vec<u64>,
    goals: Vec<J>,
    shown: Vec<cairn_view::tree::Row>,
    carry_opened: Vec<u64>,
    deleting: Option<goals::Deleting>,
    series: Option<u64>,
    series_kept: String,
    day: Option<cairn_core::input::day::Day>,
    scale: cairn_view::pages::Scale,
    grid: Option<cairn_view::calendar::Calendar>,
    playing: Option<intro::Playing>,
    intro: String,
    page_before: Option<String>,
    agents: agents::Look,
    ways: Vec<J>,
    room: Option<f32>,
}

/// One request per card taken, or one for all of them through `also`.
fn each(taken: &[u64], action: &str, together: bool) -> Vec<Request> {
    let n = |x: &u64| x.to_string();
    match (together, taken.split_first()) {
        (true, Some((first, rest))) => {
            let rest: Vec<String> = rest.iter().map(n).collect();
            let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
            vec![
                Request::new(action)
                    .text("number", &n(first))
                    .list("also", &rest),
            ]
        }
        _ => taken
            .iter()
            .map(|x| Request::new(action).text("number", &n(x)))
            .collect(),
    }
}

/// The moves that put the cards in a column, in a place.
fn opened_day(at: u64, gone: bool, today: cairn_core::input::day::Day) -> String {
    let day = cairn_core::input::day::Day::of_ms(at, &cairn_core::input::day::Zone::system());
    let say = |id: &str, args: &[(&str, &str)]| cairn_text::message(id, args).unwrap_or_default();
    match (gone, day.days_until(today)) {
        (true, _) => say("desktop-recent-gone", &[]),
        (_, ..=0) => say("desktop-recent-today", &[]),
        (_, 1) => say("desktop-recent-yesterday", &[]),
        _ => say("desktop-recent-on", &[("day", &day.long())]),
    }
}

/// Says beside each workspace of the switcher what choosing it does, from the windows open.
fn switched(ui: &App) {
    let here = here(ui);
    let open: Vec<SharedString> = ui.get_windows().iter().collect();
    let rows = ui.get_workspaces();
    let say = |id: &str, args: &[(&str, &str)]| cairn_text::message(id, args).unwrap_or_default();
    for i in 0..rows.row_count() {
        let Some(mut r) = rows.row_data(i) else {
            continue;
        };
        let said = match (r.open == here.as_str(), open.contains(&r.open)) {
            (true, _) => say("desktop-switch-this", &[]),
            (_, true) => say("desktop-switch-forward", &[]),
            _ if r.recent => r.day.to_string(),
            _ => say("desktop-switch-new", &[]),
        };
        let said = match r.default {
            true => say("desktop-switch-default", &[("said", &said)]),
            false => said,
        };
        r.said = match r.here {
            true => say("desktop-switch-here", &[("said", &said)]),
            false => said,
        }
        .into();
        rows.set_row_data(i, r);
    }
}

fn here(ui: &App) -> String {
    match ui.get_opened_on().as_str() {
        "" => ui.get_workspace().to_string(),
        on => on.to_string(),
    }
}

fn moved(moving: &[u64], column: &str, place: Place) -> Vec<Request> {
    each(moving, "task.move", true)
        .into_iter()
        .map(|r| {
            let r = r.text("column", column);
            match place {
                Place::First => r.yes("first"),
                Place::After(n) => r.text("after", &n.to_string()),
                Place::Last => r.yes("last"),
            }
        })
        .collect()
}

fn bar(ui: &App, lead: &str, keys: Vec<(&str, &str, String)>) {
    ui.set_bar_lead(lead.into());
    ui.set_bar(ModelRc::new(VecModel::from(
        keys.into_iter()
            .map(|(caps, does, said)| ui::KeyCap {
                caps: cairn_text::keys(caps).into(),
                does: does.into(),
                said: said.into(),
            })
            .collect::<Vec<_>>(),
    )));
}

/// Asks the person a question, and keeps what a yes sends.
fn question(ui: &App, held: &mut Held, id: &str, args: &[(&str, &str)], asked: Vec<Request>) {
    let say = |k: &str| cairn_text::message(k, args).unwrap_or_default();
    ui.set_ask_title(say(id).into());
    ui.set_ask_says(say(&format!("{id}-says")).into());
    ui.set_ask_yes(say(&format!("{id}-yes")).into());
    ui.set_ask_no("".into());
    ui.set_ask_cancel(say(&format!("{id}-cancel")).into());
    ui.set_overlay("ask".into());
    let cancel = match ui.get_ask_cancel() {
        c if c.is_empty() => say("desktop-cancel"),
        c => c.to_string(),
    };
    bar(
        ui,
        &say(id),
        vec![("⏎", "", say(&format!("{id}-yes"))), ("esc", "", cancel)],
    );
    held.asked = asked;
}

/// Offers to bring in the v1 board of this workspace, when there is one and this board holds no task.
fn offer_v1(ui: &App, node: &mut Node, held: &mut Held) {
    let Ok(shown) = node.ask(&Request::new("migration.show").text("from", "v1")) else {
        return;
    };
    let tasks = shown["holds"]["tasks"].as_u64().unwrap_or_default();
    if tasks > 0 {
        let apply = Request::new("migration.apply")
            .text("from", "v1")
            .confirmed();
        question(
            ui,
            held,
            "desktop-ask-v1",
            &[("tasks", &tasks.to_string())],
            vec![apply],
        );
    }
}

/// Asks once before several cards are deleted, naming what goes with them; the flagged can be left out.
fn several(ui: &App, held: &mut Held, taken: &[u64]) {
    let say = |id: &str| cairn_text::message(id, &[]).unwrap_or_default();
    let (cards, focus) = held
        .board
        .as_ref()
        .map_or((&[][..], &[][..]), |b| (&b.cards[..], &b.focus[..]));
    let flags = cairn_view::keys::flags(cards, focus, taken, cairn_text::spoken());
    let lines: Vec<&str> = flags.iter().map(|(_, l)| l.as_str()).collect();
    let flagged = match lines.is_empty() {
        true => say("desktop-ask-several-none"),
        false => lines.join("\n"),
    };
    let kept: Vec<u64> = taken
        .iter()
        .filter(|n| !flags.iter().any(|(f, _)| f == *n))
        .copied()
        .collect();
    let delete = |n: &[u64]| {
        each(n, "task.delete", true)
            .into_iter()
            .map(Request::confirmed)
            .collect()
    };
    let asked = delete(taken);
    question(
        ui,
        held,
        "desktop-ask-several",
        &[("count", &taken.len().to_string()), ("flagged", &flagged)],
        asked,
    );
    if !flags.is_empty() {
        ui.set_ask_no(say("desktop-ask-skip-flagged").into());
        held.skipping = delete(&kept);
    }
}

/// Sends the requests in turn; one that must be confirmed waits, with those behind it, for the person's answer.
fn send(ui: &App, node: &mut Node, held: &mut Held, mut asked: Vec<Request>) {
    while !asked.is_empty() {
        let r = asked.remove(0);
        match node.ask(&r) {
            Ok(_) if r.action == "backup.restore" => {
                let n = match r.args.get("number") {
                    Some(cairn_core::engine::Value::Text(n)) => n.as_str(),
                    _ => "",
                };
                let said = cairn_text::message("desktop-told-restored", &[("backup", n)]);
                ui.set_told(said.unwrap_or_default().into());
            }
            Ok(gone) if r.action == "task.delete" => {
                let n = gone["deleted"].to_string();
                let said = cairn_text::message("desktop-told-deleted", &[("number", &n)]);
                ui.set_told(said.unwrap_or_default().into());
            }
            Ok(_) => {}
            Err(no) if matches!(no.reason, Reason::StepStillOpen | Reason::NotConfirmed) => {
                let id = match (no.reason, r.action.as_str()) {
                    (Reason::StepStillOpen, _) => "desktop-ask-done",
                    (_, "label.delete") => "desktop-ask-label-delete",
                    (_, "backup.restore") => "desktop-ask-backup-restore",
                    (_, "backup.delete") => "desktop-ask-backup-delete",
                    (_, "trash.purge") => "desktop-ask-task-purge",
                    (_, "trash.empty") => "desktop-ask-trash-empty",
                    (_, "device.remove") => "desktop-ask-device-remove",
                    _ => "desktop-ask-delete",
                };
                let named = r.args.get("label").or(r.args.get("device"));
                let (n, task) = match (r.args.get("number"), named) {
                    (Some(cairn_core::engine::Value::Text(n)), _) => (n.clone(), format!("#{n}")),
                    (_, Some(cairn_core::engine::Value::Text(l))) => (String::new(), l.clone()),
                    _ => Default::default(),
                };
                asked.insert(0, r.confirmed());
                question(ui, held, id, &[("task", &task), ("number", &n)], asked);
                return;
            }
            Err(no) => {
                ui.set_refused(refusal(&no, &Style::default()).trim_end().into());
                return;
            }
        }
    }
}

/// The windows open in this process, one per workspace.
struct Windows {
    open: RefCell<Vec<Window>>,
    colours: Colours,
    socket: String,
    bin: Option<std::path::PathBuf>,
    still: bool,
    inset: f32,
}

struct Window {
    ui: App,
    _timer: slint::Timer,
}

impl Windows {
    fn node(&self, workspace: Option<String>) -> Node {
        Node {
            line: None,
            socket: self.socket.clone(),
            bin: self.bin.clone(),
            workspace,
            shown: vec![],
        }
    }

    /// Brings the window of this workspace forward, or opens one.
    fn open(self: &Rc<Self>, workspace: Option<String>) -> Result<(), slint::PlatformError> {
        if let Some(w) = self.open.borrow().iter().find(|w| {
            workspace
                .as_deref()
                .is_some_and(|n| here(&w.ui) == n || w.ui.get_workspace() == n)
        }) {
            w.ui.invoke_reread();
            return w.ui.show();
        }
        let ui = App::new()?;
        ui.set_less_motion(self.still);
        ui.set_title_inset(self.inset);
        ui.on_dragged({
            let weak = ui.as_weak();
            move || {
                use slint::winit_030::WinitWindowAccessor;
                if let Some(ui) = weak.upgrade() {
                    ui.window().with_winit_window(|w| w.drag_window().ok());
                }
            }
        });
        ui.on_zoomed({
            let weak = ui.as_weak();
            move || {
                if let Some(ui) = weak.upgrade() {
                    ui.window().set_maximized(!ui.window().is_maximized());
                }
            }
        });
        ui.set_opened_on(workspace.clone().unwrap_or_default().into());
        let node = Rc::new(RefCell::new(self.node(workspace)));
        let timer = wire(&ui, node.clone(), &self.colours);
        let me = Rc::downgrade(self);
        ui.on_switching({
            let (me, weak) = (me.clone(), ui.as_weak());
            move || {
                let (Some(me), Some(ui)) = (me.upgrade(), weak.upgrade()) else {
                    return;
                };
                let open: Vec<SharedString> = me
                    .open
                    .borrow()
                    .iter()
                    .map(|w| here(&w.ui).into())
                    .collect();
                ui.set_windows(ModelRc::new(VecModel::from(open)));
                ui.invoke_reread();
                ui.set_overlay("switcher".into());
            }
        });
        ui.on_open_folder({
            let (me, weak) = (me.clone(), ui.as_weak());
            move |folder| {
                let (Some(me), Some(ui)) = (me.upgrade(), weak.upgrade()) else {
                    return;
                };
                let folder = folder.trim().to_string();
                match me
                    .node(Some(folder.clone()))
                    .ask(&Request::new("workspace.show"))
                {
                    Ok(_) => {
                        ui.set_overlay(SharedString::new());
                        let _ = me.open(Some(folder));
                    }
                    Err(no) => {
                        ui.set_folder_refused(refusal(&no, &Style::default()).trim_end().into())
                    }
                }
            }
        });
        ui.on_open_workspace({
            let me = me.clone();
            move |name| {
                if let Some(me) = me.upgrade() {
                    let _ = me.open(Some(name.to_string()));
                }
            }
        });
        ui.on_open_nth({
            let (me, weak) = (me.clone(), ui.as_weak());
            move |n| {
                let name = weak
                    .upgrade()
                    .and_then(|ui| slint::Model::row_data(&ui.get_workspaces(), n as usize));
                if let (Some(me), Some(w)) = (me.upgrade(), name) {
                    let _ = me.open(Some(w.name.to_string()));
                }
            }
        });
        ui.on_add_workspace({
            let (me, weak, node) = (me.clone(), ui.as_weak(), node.clone());
            move |name, folder, notes, colour, switch, here| {
                let Some(ui) = weak.upgrade() else { return };
                let mut r = Request::new("workspace.add")
                    .text("name", &name)
                    .text("folder", &folder);
                if !notes.is_empty() {
                    r = r.text("notes", &notes);
                }
                if !colour.is_empty() {
                    r = r.text("colour", &colour);
                }
                if here {
                    r = r.yes("here");
                }
                match node.borrow_mut().ask(&r) {
                    Ok(_) => {
                        ui.set_add_refused(SharedString::new());
                        ui.invoke_show_added();
                        if let (true, Some(me)) = (switch, me.upgrade()) {
                            let _ = me.open(Some(name.to_string()));
                        }
                    }
                    Err(r) => ui.set_add_refused(refusal(&r, &Style::default()).trim_end().into()),
                }
            }
        });
        let shown = node.borrow_mut().ask(&Request::new("workspace.show"));
        if shown.is_ok_and(|w| w["fresh"] == true) {
            ui.set_overlay("welcome".into());
        }
        ui.show()?;
        self.open.borrow_mut().push(Window { ui, _timer: timer });
        Ok(())
    }
}

/// Fills the window from the node now and every two seconds, and filters it as the person searches.
/// The label colours a person picks from, in the theme's colours.
fn swatches(ui: &App, colours: &Colours) {
    ui.set_swatches(ModelRc::new(VecModel::from(
        cairn_core::model::colour::COLOURS
            .iter()
            .map(|c| Swatch {
                name: (*c).into(),
                colour: role(colours, &format!("label.{c}")),
            })
            .collect::<Vec<_>>(),
    )));
}

fn wire(ui: &App, node: Rc<RefCell<Node>>, colours: &Colours) -> slint::Timer {
    dress(&ui.global::<Theme>(), colours);
    ui.set_version(cairn_core::VERSION.into());
    ui.set_repository(env!("CARGO_PKG_REPOSITORY").into());
    ui.on_copy_repository(|| {
        agents::copy(env!("CARGO_PKG_REPOSITORY"));
    });
    ui.global::<Words>().set_cmd(cairn_text::keys("⌘").into());
    ui.global::<Words>().on_line_key(|text, at, key| {
        match cairn_view::form::line_key(&text, at.max(0) as usize, &key) {
            Some((text, at)) => ui::Edited {
                done: true,
                text: text.into(),
                at: at as i32,
            },
            None => ui::Edited::default(),
        }
    });
    ui.global::<Words>()
        .on_say(|_, id| cairn_text::message(&id, &[]).unwrap_or_default().into());
    ui.global::<Words>().on_with(|_, id, args| {
        let all: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        let pairs: Vec<(&str, &str)> = all
            .chunks(2)
            .filter_map(|p| Some((p.first()?.as_str(), p.get(1)?.as_str())))
            .collect();
        cairn_text::message(&id, &pairs).unwrap_or_default().into()
    });
    swatches(ui, colours);
    let held = Rc::new(RefCell::new(Held {
        since: now_ms(),
        colours: colours.clone(),
        ..Held::default()
    }));
    let redraw = {
        let (ui, held) = (ui.as_weak(), held.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let h = &mut *held.borrow_mut();
            if let Some(b) = &h.board {
                h.runs = show(&ui, b, &h.colours, &h.screen);
                narrow::show(&ui, h);
            }
        }
    };
    let refresh = {
        let (ui, held, redraw, node) = (ui.as_weak(), held.clone(), redraw.clone(), node.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let filters = held.borrow().filters.clone();
            let read = read(&mut node.borrow_mut(), &filters);
            match read {
                Ok(mut b) => {
                    if let [root] = filters.objectives[..] {
                        b.segments = cairn_view::filter::segments(&b.tree, root, &b.cards);
                        let part = held.borrow().part;
                        let part = match b.segments.iter().any(|s| s.part == part) {
                            true => part,
                            false => cairn_view::filter::Part::All,
                        };
                        held.borrow_mut().part = part;
                        b.cards = cairn_view::filter::parted(&b.tree, root, part, &b.cards);
                    }
                    b.rings = agents::look(&ui, &mut node.borrow_mut(), &mut held.borrow_mut());
                    {
                        let h = &mut held.borrow_mut();
                        h.board = Some(b);
                        h.read_at = Some(tray::hour(&jiff::Timestamp::now().to_string()));
                        h.behind = false;
                    }
                    ui.set_refused(SharedString::new());
                    if ui.get_overlay() == "damaged" {
                        ui.set_overlay(SharedString::new());
                    }
                    let shown = node.borrow_mut().ask(&Request::new("config.show"));
                    let worn = shown
                        .map_err(|no| refusal(&no, &Style::default()).trim_end().to_string())
                        .and_then(|s| look::wear(&ui, &mut held.borrow_mut(), &s));
                    if let Err(why) = worn {
                        ui.set_refused(why.into());
                    }
                    redraw();
                    let (n, h) = (&mut *node.borrow_mut(), &mut *held.borrow_mut());
                    task::reread(&ui, n, h);
                    let waits = h.board.as_ref().is_some_and(|b| {
                        let later = ui.global::<Manage>().get_later();
                        b.clashes
                            .iter()
                            .step_by(2)
                            .any(|c| !later.split('\n').any(|l| l == c))
                    });
                    if waits && ui.get_overlay().is_empty() {
                        let _ = manage::fill(&ui, n, &h.colours, "clash");
                    }
                    let shown = pages::show(&ui, n, h, today(&ui))
                        .and_then(|()| pages::counts(&ui, n, h, today(&ui)));
                    if let Err(no) = shown {
                        ui.set_refused(refusal(&no, &Style::default()).trim_end().into());
                    }
                }
                Err(r) if r.reason == cairn_core::refusal::Reason::WorkspaceLocked => {
                    ui.set_overlay("locked".into())
                }
                Err(r) if r.reason == cairn_core::refusal::Reason::BoardDamaged => {
                    let colours = held.borrow().colours.clone();
                    let _ = manage::fill(&ui, &mut node.borrow_mut(), &colours, "damaged");
                }
                Err(r) => {
                    let h = &mut held.borrow_mut();
                    h.behind = h.read_at.is_some();
                    ui.set_refused(behind(&r, h.read_at.as_deref()).into());
                }
            }
        }
    };
    refresh();
    ui.on_reread(refresh.clone());
    intro::wire(ui, held.clone());
    {
        let h = &mut held.borrow_mut();
        let name = h.intro.clone();
        intro::start(ui, h, &name, false);
        offer_v1(ui, &mut node.borrow_mut(), h);
    }
    let sends = {
        let (ui, held, node, refresh) = (ui.as_weak(), held.clone(), node.clone(), refresh.clone());
        move |asked: Vec<Request>| {
            let Some(ui) = ui.upgrade() else { return };
            ui.set_refused(SharedString::new());
            send(&ui, &mut node.borrow_mut(), &mut held.borrow_mut(), asked);
            let refused = ui.get_refused();
            refresh();
            if !refused.is_empty() {
                ui.set_refused(refused);
            }
        }
    };
    let number = |n: &str| n.trim_start_matches('#').parse::<u64>().unwrap_or_default();
    ui.on_searched({
        let (held, refresh) = (held.clone(), refresh.clone());
        move |t| {
            held.borrow_mut().filters.search = t.to_string();
            refresh();
        }
    });
    narrow::wire(ui, node.clone(), held.clone(), refresh.clone());
    manage::wire(
        ui,
        node.clone(),
        held.clone(),
        sends.clone(),
        refresh.clone(),
    );
    look::wire(ui, node.clone(), held.clone(), refresh.clone());
    let cards = ui.global::<Cards>();
    cards.on_click({
        let (ui, held, redraw) = (ui.as_weak(), held.clone(), redraw.clone());
        move |n, gather, stretch| {
            let gone = held
                .borrow()
                .board
                .as_ref()
                .is_some_and(|b| b.cards.iter().all(|c| c.number != number(&n)));
            if let (true, Some(ui)) = (gone, ui.upgrade()) {
                let said = cairn_text::message(
                    "desktop-time-deleted-said",
                    &[("task", n.trim_start_matches('#'))],
                )
                .unwrap_or_default();
                ui.global::<ui::Pages>().set_time_said(said.into());
                return;
            }
            let how = match (gather, stretch) {
                (true, _) => Click::Gather,
                (_, true) => Click::Stretch,
                _ => Click::Choose,
            };
            {
                let mut h = held.borrow_mut();
                let runs: Vec<Vec<u64>> = h.runs.iter().map(|(_, r)| r.clone()).collect();
                h.screen.click(number(&n), how, &runs);
            }
            redraw();
        }
    });
    cards.on_open({
        let (ui, held, node) = (ui.as_weak(), held.clone(), node.clone());
        move |n| {
            let Some(ui) = ui.upgrade() else { return };
            task::open(
                &ui,
                &mut node.borrow_mut(),
                &mut held.borrow_mut(),
                number(&n),
                today(&ui),
            );
        }
    });
    cards.on_rest({
        let (ui, held, node) = (ui.as_weak(), held.clone(), node.clone());
        move |n| {
            let Some(ui) = ui.upgrade() else { return };
            let h = held.borrow();
            let (Some(b), n) = (&h.board, number(&n)) else {
                return;
            };
            let Some(row) = b.cards.iter().find(|c| c.number == n) else {
                return;
            };
            let Ok(shown) = node
                .borrow_mut()
                .ask(&Request::new("task.show").text("number", &n.to_string()))
            else {
                return;
            };
            let rule = b.rules.get(&row.series).map(String::as_str);
            let rows: Vec<ui::TipRow> =
                cairn_view::card::tip(row, &shown, rule, cairn_text::spoken())
                    .into_iter()
                    .map(|t| ui::TipRow {
                        key: t.key.into(),
                        said: t.said.into(),
                        late: t.late,
                    })
                    .collect();
            let cards = ui.global::<Cards>();
            cards.set_tip(ModelRc::new(VecModel::from(rows)));
            cards.set_peeking(true);
        }
    });
    cards.on_series({
        let (ui, held) = (ui.as_weak(), held.clone());
        move |n| {
            let Some(ui) = ui.upgrade() else { return };
            held.borrow_mut().series = Some(pages::number(&n));
            ui.set_page("series".into());
            ui.invoke_turned("series".into());
        }
    });
    task::wire(ui, node.clone(), held.clone(), refresh.clone());
    keys::wire(ui, held.clone(), sends.clone(), redraw.clone());
    pages::wire(ui, node.clone(), held.clone(), today);
    goals::wire(ui, node.clone(), held.clone(), refresh.clone());
    agents::wire(ui, node.clone(), held.clone(), refresh.clone());
    cards.on_act({
        let (ui, node, held, sends) = (ui.as_weak(), node.clone(), held.clone(), sends.clone());
        move |action, column| {
            let taken = held.borrow().screen.taken();
            let focused =
                held.borrow().board.as_ref().is_some_and(|b| {
                    !taken.is_empty() && taken.iter().all(|t| b.focus.contains(t))
                });
            let action = match (action.as_str(), focused) {
                ("focus", true) => "unfocus".to_string(),
                _ => action.to_string(),
            };
            if let (Some(ui), "focus") = (ui.upgrade(), action.as_str()) {
                tell_early(&ui, &mut node.borrow_mut(), &held.borrow(), &taken);
            }
            let asked = match action.as_str() {
                "move" => each(&taken, "task.move", true)
                    .into_iter()
                    .map(|r| r.text("column", &column))
                    .collect(),
                "focus" => each(&taken, "task.focus", false),
                "unfocus" => each(&taken, "task.unfocus", false),
                "archive" => each(&taken, "task.archive", true),
                "archive-column" => {
                    let Some(ui) = ui.upgrade() else { return };
                    let shown = std::iter::once(ui.get_backlog())
                        .chain(ui.get_columns().iter())
                        .chain(ui.get_band().iter())
                        .find(|c| c.column == column)
                        .map_or(column.to_uppercase(), |c| c.name.to_string());
                    let r = Request::new("task.archive").text("column", &column);
                    return question(
                        &ui,
                        &mut held.borrow_mut(),
                        "desktop-ask-archive-column",
                        &[("column", &shown)],
                        vec![r],
                    );
                }
                "delete" if taken.len() > 1 => {
                    let Some(ui) = ui.upgrade() else { return };
                    return several(&ui, &mut held.borrow_mut(), &taken);
                }
                "delete" => each(&taken, "task.delete", true),
                _ => vec![],
            };
            sends(asked);
        }
    });
    cards.on_dropped({
        let (held, sends) = (held.clone(), sends.clone());
        move |carried, column, target, above| {
            let (moving, run) = {
                let h = held.borrow();
                let taken = h.screen.taken();
                let carried = number(&carried);
                let moving = match taken.contains(&carried) {
                    true => taken,
                    false => vec![carried],
                };
                let run = h
                    .runs
                    .iter()
                    .find(|(c, _)| *c == column.as_str())
                    .map(|(_, r)| r.clone())
                    .unwrap_or_default();
                (moving, run)
            };
            let target = (!target.is_empty()).then(|| number(&target));
            let before = match (target, above) {
                (Some(t), true) => Some(t),
                (Some(t), false) => run.iter().skip_while(|n| **n != t).nth(1).copied(),
                (None, _) => None,
            };
            sends(moved(&moving, &column, landing(&run, before, &moving)));
        }
    });
    cards.on_adding({
        let (ui, held) = (ui.as_weak(), held.clone());
        move |column, after| {
            let Some(ui) = ui.upgrade() else { return };
            let after = (!after.is_empty()).then(|| number(&after));
            task::add(
                &ui,
                &mut held.borrow_mut(),
                (Some(column.into()), after),
                None,
                today(&ui),
            );
        }
    });
    ui.on_declined({
        let (ui, held, node, sends) = (ui.as_weak(), held.clone(), node.clone(), sends.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let skipping = std::mem::take(&mut held.borrow_mut().skipping);
            if !skipping.is_empty() {
                held.borrow_mut().asked.clear();
                sends(skipping);
                return;
            }
            let h = &mut *held.borrow_mut();
            let Some(at) = h.draft_at.take() else { return };
            task::forget(&mut node.borrow_mut(), h);
            task::add(&ui, h, at, Some(false), today(&ui));
        }
    });
    ui.on_answered({
        let (ui_, held, sends) = (ui.as_weak(), held.clone(), sends.clone());
        move |yes| {
            if let Some(ui) = ui_.upgrade().filter(|u| !u.get_entry_data().is_empty()) {
                let data = std::path::PathBuf::from(ui.get_entry_data().as_str());
                ui.set_entry_data("".into());
                if let Some(h) = menu::hiding(&data) {
                    let done = match yes {
                        true => h.replaced(&ui.get_entry_starts()),
                        false => h.kept(),
                    };
                    if let Err(e) = done {
                        ui.set_refused(e.to_string().into());
                    }
                }
                return;
            }
            let draft_at = held.borrow_mut().draft_at.take();
            if let (Some(at), Some(ui)) = (draft_at, ui_.upgrade()) {
                if yes {
                    task::add(&ui, &mut held.borrow_mut(), at, Some(true), today(&ui));
                }
                return;
            }
            held.borrow_mut().skipping.clear();
            let asked = std::mem::take(&mut held.borrow_mut().asked);
            let labels = asked.iter().any(|r| r.action == "label.delete");
            if yes {
                sends(asked);
            }
            if let Some(ui) = ui_.upgrade().filter(|_| labels) {
                ui.global::<Manage>().invoke_opened("labels".into());
            }
        }
    });
    let turning = Rc::new(RefCell::new(None));
    ui.on_turned({
        let (held, refresh, turning) = (held.clone(), refresh.clone(), turning.clone());
        move |p| {
            let start = std::time::Instant::now();
            held.borrow_mut().screen.turn(&p);
            refresh();
            *turning.borrow_mut() = Some((p.to_string(), start, start.elapsed()));
        }
    });
    let _ = ui.window().set_rendering_notifier({
        let node = node.clone();
        move |state, _| {
            if !matches!(state, slint::RenderingState::AfterRendering) {
                return;
            }
            let Some((page, start, loaded)) = turning.borrow_mut().take() else {
                return;
            };
            if let Ok(mut n) = node.try_borrow_mut() {
                n.shown.push(turned(&page, loaded, start.elapsed()));
            }
        }
    });
    ui.on_overlaid({
        let redraw = redraw.clone();
        move || redraw()
    });
    ui.on_let_go({
        let held = held.clone();
        move || {
            {
                let h = &mut *held.borrow_mut();
                h.opened = None;
                h.screen.let_go();
            }
            redraw();
        }
    });
    ui.on_quit({
        let node = node.clone();
        move || {
            let _ = node.borrow_mut().ask(&Request::new("node.stop").yes("all"));
            let _ = slint::quit_event_loop();
        }
    });
    let heard = Heard::default();
    listen_to(node.borrow().socket.clone(), Arc::clone(&heard.told));
    {
        use slint::winit_030::WinitWindowAccessor;
        let told = Arc::clone(&heard.told);
        ui.window()
            .on_winit_window_event(move |_, e| woke(&told, e));
    }
    let timer = slint::Timer::default();
    let ui = ui.as_weak();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_secs(2),
        move || {
            if let Some(ui) = ui.upgrade() {
                tick(&ui, &node, &held, &refresh, &heard);
            }
        },
    );
    timer
}

/// Watches the node on a line of its own: each change it tells raises `told`; told to quit, it quits.
fn listen_to(socket: String, told: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        loop {
            if let Ok(mut line) = Line::connect(&socket)
                && line.send(&serde_json::json!({"watch": true})).is_ok()
            {
                told.store(true, Ordering::Relaxed);
                while let Ok(Some(said)) = line.receive() {
                    if said["quit"] == true {
                        let _ = slint::invoke_from_event_loop(|| {
                            let _ = slint::quit_event_loop();
                        });
                        return;
                    }
                    told.store(true, Ordering::Relaxed);
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

/// Ticks of the timer between two reads of the board when the node told nothing: a minute.
const SLOW: u32 = 30;

/// What the node told the window, and the ticks since the window read the board.
#[derive(Default)]
struct Heard {
    told: Arc<AtomicBool>,
    ticks: std::cell::Cell<u32>,
}

/// What the timer does each two seconds, reading at each while the board is behind; nothing while the window is closed.
fn tick(ui: &App, node: &RefCell<Node>, held: &RefCell<Held>, refresh: &dyn Fn(), heard: &Heard) {
    if !ui.window().is_visible() {
        return;
    }
    if ui.get_overlay() == "task" {
        task::tick(ui, &mut node.borrow_mut(), &mut held.borrow_mut());
    }
    let ticks = heard.ticks.get() + 1;
    match heard.told.swap(false, Ordering::Relaxed) || ticks >= SLOW || held.borrow().behind {
        true => {
            heard.ticks.set(0);
            refresh();
        }
        false => heard.ticks.set(ticks),
    }
}

/// Tells the timer to read the board again when the window becomes the active one.
fn woke(
    told: &AtomicBool,
    e: &slint::winit_030::winit::event::WindowEvent,
) -> slint::winit_030::EventResult {
    if matches!(
        e,
        slint::winit_030::winit::event::WindowEvent::Focused(true)
    ) {
        told.store(true, Ordering::Relaxed);
    }
    slint::winit_030::EventResult::Propagate
}

/// What the window says when it cannot read the board: why, and since when the board shown is behind, once it read one.
fn behind(no: &Refusal, at: Option<&str>) -> String {
    let why = refusal(no, &Style::default()).trim_end().to_string();
    match at {
        Some(at) => {
            let said = cairn_text::message("desktop-board-behind", &[("at", at)]);
            format!("{}\n{why}", said.unwrap_or_default())
        }
        None => why,
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn today(ui: &App) -> cairn_core::input::day::Day {
    cairn_core::input::day::Day::parse(&ui.get_today()).unwrap_or_else(|| {
        cairn_core::input::day::Day::of_ms(now_ms(), &cairn_core::input::day::Zone::system())
    })
}

/// Settles the window on a Linux desktop under `data`, and asks before replacing an entry of somebody else's that hides the logo.
pub fn settling(ui: &App, data: &str, starts: &str) {
    let Some(h) = menu::settle_in(std::path::Path::new(data), starts) else {
        return;
    };
    let say = |id: &str, args: &[(&str, &str)]| cairn_text::message(id, args).unwrap_or_default();
    ui.set_entry_data(data.into());
    ui.set_entry_starts(starts.into());
    ui.set_ask_title(say("desktop-ask-logo", &[]).into());
    let icon = if h.icon.is_empty() { "none" } else { &h.icon };
    ui.set_ask_says(say("desktop-ask-logo-says", &[("icon", icon)]).into());
    ui.set_ask_yes(say("desktop-ask-logo-yes", &[]).into());
    ui.set_ask_no("".into());
    ui.set_ask_cancel("".into());
    ui.set_overlay("ask".into());
}

/// Opens the window of the workspace named, else the one the environment names, and runs until the last window closes.
pub fn run(workspace: Option<String>, task: Option<u64>) -> std::process::ExitCode {
    match windowed(workspace, task) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(_) => std::process::ExitCode::FAILURE,
    }
}

fn windowed(workspace: Option<String>, task: Option<u64>) -> Result<(), slint::PlatformError> {
    let windows = Rc::new(Windows {
        open: RefCell::new(vec![]),
        colours: Scheme::shipped("default")
            .map(|s| s.colours())
            .unwrap_or_default(),
        socket: socket(),
        bin: None,
        still: less_motion(),
        inset: if cfg!(target_os = "macos") {
            78.0
        } else {
            16.0
        },
    });
    #[cfg(target_os = "macos")]
    slint::BackendSelector::new()
        .with_winit_window_attributes_hook(|a| {
            use slint::winit_030::winit::platform::macos::WindowAttributesExtMacOS;
            a.with_titlebar_transparent(true)
                .with_fullsize_content_view(true)
                .with_title_hidden(true)
        })
        .select()?;
    let desktop = cfg!(target_os = "linux").then(menu::settled).flatten();
    windows.open(workspace)?;
    if let (Some((data, starts)), Some(w)) = (desktop, windows.open.borrow().first()) {
        settling(&w.ui, &data.display().to_string(), &starts);
    }
    if let (Some(n), Some(w)) = (task, windows.open.borrow().first()) {
        w.ui.global::<Cards>().invoke_open(format!("#{n}").into());
    }
    slint::run_event_loop()
}

/// The debug line of a page turn: how long it took to load from the node and to be drawn.
fn turned(page: &str, loaded: Duration, drawn: Duration) -> String {
    format!(
        "turn {page} loaded {}ms drawn {}ms",
        loaded.as_millis(),
        drawn.as_millis()
    )
}

/// What a git line says: the commits ahead, the changes, and its state, `changed`, `clean` or `gone`; the texts under the prefix.
pub(crate) fn git_words(g: &cairn_view::card::Git, prefix: &str) -> (String, String, String) {
    let n = |k: u64| k.to_string();
    let ahead = match g.ahead {
        0 => String::new(),
        k => cairn_text::message(&format!("{prefix}-ahead"), &[("n", &n(k))]).unwrap_or_default(),
    };
    let state = match (g.there, g.changes) {
        (false, _) => "gone",
        (true, 0) => "clean",
        _ => "changed",
    };
    let changes = match state {
        "changed" => cairn_text::message(&format!("{prefix}-changes"), &[("n", &n(g.changes))]),
        s => cairn_text::message(&format!("{prefix}-{s}"), &[]),
    }
    .unwrap_or_default();
    (ahead, changes, state.to_string())
}

/// Whether the system asks for less motion, as macOS and GNOME say it.
fn less_motion() -> bool {
    let said = |cmd: &str, args: &[&str]| {
        std::process::Command::new(cmd)
            .args(args)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            .unwrap_or_default()
    };
    match std::env::consts::OS {
        "macos" => cairn_view::motion::reduce_motion(&said(
            "defaults",
            &["read", "com.apple.universalaccess", "reduceMotion"],
        )),
        "linux" => cairn_view::motion::animations_off(&said(
            "gsettings",
            &["get", "org.gnome.desktop.interface", "enable-animations"],
        )),
        _ => false,
    }
}

/// Opens a window on a workspace through the node at this socket, started from bin when none answers; the window stays open while the handle lives.
pub fn open(
    workspace: Option<String>,
    socket: String,
    bin: Option<std::path::PathBuf>,
) -> Result<(App, Rc<impl Sized>), slint::PlatformError> {
    let windows = Rc::new(Windows {
        open: RefCell::new(vec![]),
        colours: Scheme::shipped("default")
            .map(|s| s.colours())
            .unwrap_or_default(),
        socket,
        bin,
        still: false,
        inset: 16.0,
    });
    windows.open(workspace)?;
    let ui = windows.open.borrow().first().map(|w| w.ui.clone_strong());
    ui.map(|ui| (ui, windows))
        .ok_or_else(|| slint::PlatformError::Other("no window opened".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{Gallery, Other, StepData};
    use serde_json::json;
    use slint::platform::software_renderer::{
        MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType,
    };
    use slint::platform::{Platform, WindowAdapter, WindowEvent};
    use slint::{PhysicalSize, PlatformError};

    #[test]
    fn a_page_turn_says_how_long_it_took_to_load_and_to_draw() {
        let ms = Duration::from_millis;
        assert_eq!(
            turned("time", ms(40), ms(55)),
            "turn time loaded 40ms drawn 55ms"
        );
    }

    #[test]
    fn an_agent_waiting_is_told_with_what_it_asks() {
        let bin = std::path::Path::new("/bin/cairn");
        let run = |more: &[&str]| -> Vec<String> {
            std::iter::once("/bin/cairn")
                .chain(more.iter().copied())
                .map(String::from)
                .collect()
        };
        let waits = json!({"id": "s1", "name": "spec", "waiting": "input"});
        let n = agents::noted(bin, &waits);
        assert_eq!(
            (n.id.as_str(), n.title.as_str(), n.said.as_str()),
            ("agent s1", "spec waits for you", "input")
        );
        assert_eq!(n.open, run(&["agent", "go", "s1"]));
        assert!(n.buttons.is_empty());
        let allows = json!({"id": "s2", "project": "cairn", "task": {"number": 4, "title": "Spec"},
            "asks": {"tool": "Bash", "on": "cargo test"}});
        let n = agents::noted(bin, &allows);
        assert_eq!(n.said, "#4 Spec");
        assert_eq!(
            n.buttons,
            [
                ("Allow".into(), run(&["agent", "answer", "s2", "allow"])),
                ("Deny".into(), run(&["agent", "answer", "s2", "deny"])),
                ("Go to session".into(), run(&["agent", "go", "s2"])),
            ]
        );
        let asks = json!({"id": "s3", "asks": {"questions": [{"question": "Which?",
            "options": [{"label": "A"}, {"label": "B"}]}]}});
        let n = agents::noted(bin, &asks);
        assert_eq!(
            n.buttons,
            [
                ("A".into(), run(&["agent", "answer", "s3", "--choice", "A"])),
                ("B".into(), run(&["agent", "answer", "s3", "--choice", "B"])),
            ]
        );
    }

    #[test]
    fn a_window_reads_the_board_when_the_node_tells_it_or_once_a_minute() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        let _ = slint::platform::set_platform(Box::new(Pictures(window)));
        let ui = App::new().unwrap();
        let node = RefCell::new(Node {
            line: None,
            socket: "cairn-none.sock".into(),
            bin: Some("/nonexistent".into()),
            workspace: None,
            shown: vec![],
        });
        let held = RefCell::new(Held::default());
        let heard = Heard::default();
        let read = std::cell::Cell::new(0);
        let refresh = || read.set(read.get() + 1);
        heard.told.store(true, Ordering::Relaxed);
        tick(&ui, &node, &held, &refresh, &heard);
        assert_eq!(read.get(), 0);
        ui.show().unwrap();
        tick(&ui, &node, &held, &refresh, &heard);
        assert_eq!(read.get(), 1);
        for _ in 1..SLOW {
            tick(&ui, &node, &held, &refresh, &heard);
        }
        assert_eq!(read.get(), 1);
        tick(&ui, &node, &held, &refresh, &heard);
        assert_eq!(read.get(), 2);
        held.borrow_mut().behind = true;
        tick(&ui, &node, &held, &refresh, &heard);
        assert_eq!(read.get(), 3);
    }

    #[test]
    fn a_window_made_active_reads_the_board_again() {
        use slint::winit_030::winit::event::WindowEvent as Event;
        let told = AtomicBool::new(false);
        woke(&told, &Event::Focused(false));
        assert!(!told.load(Ordering::Relaxed));
        woke(&told, &Event::Focused(true));
        assert!(told.load(Ordering::Relaxed));
    }

    #[test]
    fn a_board_read_no_more_says_since_when() {
        let no = Refusal::new(Reason::NodeUnreachable, "gone");
        assert_eq!(
            behind(&no, None),
            refusal(&no, &Style::default()).trim_end()
        );
        let said = behind(&no, Some("18:42"));
        assert!(
            said.contains("not up to date") && said.contains("18:42"),
            "{said}"
        );
    }

    #[test]
    fn the_window_wears_the_logo() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        let _ = slint::platform::set_platform(Box::new(Pictures(window)));
        let ui = App::new().unwrap();
        assert_eq!(ui.get_logo().size().width, 1024);
    }

    #[test]
    fn the_mac_bundle_wears_the_logo_drawn_to_its_corners() {
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let manifest = include_str!("../../cairn/Cargo.toml");
        let icns = manifest.split('"').find(|s| s.ends_with(".icns")).unwrap();
        let icns = std::fs::read(here.join(icns)).unwrap();
        let mut at = 8;
        let png = loop {
            let size = u32::from_be_bytes(icns[at + 4..at + 8].try_into().unwrap()) as usize;
            if &icns[at..at + 4] == b"ic10" {
                break &icns[at + 8..at + size];
            }
            at += size;
        };
        let mut read = png::Decoder::new(std::io::Cursor::new(png))
            .read_info()
            .unwrap();
        let mut pixels = vec![0; read.output_buffer_size().unwrap()];
        let info = read.next_frame(&mut pixels).unwrap();
        assert_eq!(info.width, 1024);
        assert_eq!(pixels[..3], [0x0C, 0x0D, 0x0F]);
    }

    #[test]
    fn every_word_the_window_shows_comes_from_cairn_text() {
        let ui = [
            include_str!("../ui/app.slint"),
            include_str!("../ui/atoms.slint"),
            include_str!("../ui/molecules.slint"),
            include_str!("../ui/organisms.slint"),
        ]
        .concat();
        let ui = ui.as_str();
        let shown = ["text:", "title:", "hint:", "does:", "label:"];
        let calls = ["Words.say(Words.lang, \"", "Words.with(Words.lang, \""];
        let ids = |t: &str| -> Vec<String> {
            calls
                .iter()
                .flat_map(|c| t.split(c).skip(1))
                .filter_map(|id| id.split('"').next().map(String::from))
                .collect()
        };
        for line in ui.lines() {
            let mut bare = line.to_string();
            for id in ids(line) {
                for c in calls {
                    bare = bare.replace(&format!("{c}{id}\""), "");
                }
            }
            let said = bare.split('"').skip(1).step_by(2);
            if shown.iter().any(|k| line.trim_start().starts_with(k)) {
                for s in said {
                    let word = s
                        .as_bytes()
                        .windows(2)
                        .any(|w| w.iter().all(u8::is_ascii_alphabetic));
                    assert!(!word, "{line}");
                }
            }
        }
        for id in ids(ui).iter().filter(|id| !id.ends_with('-')) {
            assert!(cairn_text::message(id, &[]).is_some(), "{id}");
        }
    }

    struct Pictures(Rc<MinimalSoftwareWindow>);

    impl Platform for Pictures {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
            Ok(self.0.clone())
        }
    }

    fn board() -> Board {
        let task = |n: u64, title: &str, column: &str, priority: &str, more: J| {
            let mut t =
                json!({"number": n, "title": title, "column": column, "priority": priority});
            if let (Some(t), Some(m)) = (t.as_object_mut(), more.as_object()) {
                t.extend(m.clone());
            }
            Card::of(&t)
        };
        Board {
            cards: vec![
                task(
                    57,
                    "Pair a phone",
                    "backlog",
                    "normal",
                    json!({"labels": ["core"]}),
                ),
                task(
                    63,
                    "Encrypt updates and blobs",
                    "backlog",
                    "low",
                    json!({"objectives": [9], "blocks": 1}),
                ),
                task(
                    42,
                    "Write the sync protocol",
                    "todo",
                    "high",
                    json!({"blocks": 2, "due_in": 3, "objectives": [9],
                    "labels": ["core", "sync"], "steps": [{"title": "a", "done": true}, {"title": "b", "done": false}]}),
                ),
                task(
                    40,
                    "Fractional rank",
                    "current",
                    "critical",
                    json!({"time_spent": "4h", "estimate": "6h"}),
                ),
                task(44, "Shared view models", "current", "high", json!({})),
                task(33, "Answer an agent over MCP", "done", "low", json!({})),
                task(
                    3,
                    "Quotas for the client",
                    "blocked",
                    "high",
                    json!({"reason": "waiting on the client"}),
                ),
                task(
                    12,
                    "Release pipeline",
                    "watching",
                    "low",
                    json!({"due_in": 2}),
                ),
            ],
            focus: vec![40],
            labels: BTreeMap::from([
                ("core".into(), "blue".into()),
                ("sync".into(), "teal".into()),
            ]),
            for_objectives: vec![],
            objectives: BTreeMap::from([(9, "Sync".into())]),
            tree: vec![],
            workspace: "cairn".into(),
            colour: "blue".into(),
            total: 0,
            views: vec![],
            segments: vec![],
            kept: vec![],
            rules: BTreeMap::new(),
            stopped: vec![],
            rings: BTreeMap::from([(42, "waiting".to_string())]),
            read_only: false,
            series_list: J::Null,
            objective_list: J::Null,
            columns: cairn_view::card::named(|_| String::new()),
            waiting: BTreeMap::new(),
            conflicts: vec![],
            workspaces: vec![
                ("cairn".into(), "blue".into(), true, false),
                ("garden".into(), "".into(), false, true),
            ],
            recent: vec![],
            clashes: vec![],
            left: vec![],
            sync: J::Null,
        }
    }

    struct Stops(String, std::process::Child);

    impl Drop for Stops {
        fn drop(&mut self) {
            let stopped = Line::connect(&self.0).is_ok_and(|mut line| {
                line.ask(&ask_line(&Request::new("node.stop"), None, "test"))
                    .is_ok()
            });
            if !stopped {
                let _ = self.1.kill();
            }
            let _ = self.1.wait();
        }
    }

    fn the_window_reads_the_board_from_the_node() {
        let id = std::process::id();
        let folder_kept = tempfile::tempdir().unwrap();
        let folder = folder_kept.path().join(format!("cairn-desktop-{id}"));
        let name = format!("cairn{}", std::env::consts::EXE_SUFFIX);
        let exe = std::env::current_exe().unwrap(); // nosemgrep: rust.lang.security.current-exe.current-exe
        let bin = exe
            .ancestors()
            .map(|d| d.join(&name))
            .find(|b| b.is_file())
            .unwrap();
        let socket = folder_kept.path().join("n.sock").display().to_string();
        let home = folder.with_extension("home");
        let started = std::process::Command::new(&bin)
            .args(["node", "--socket", &socket])
            .env("HOME", &home)
            .env("XDG_DATA_HOME", home.join("data"))
            .env("APPDATA", home.join("data"))
            .env("CAIRN_KEYCHAIN", home.join("keys"))
            .env("CAIRN_RELAYS", "off")
            .env_remove("CAIRN_WORKSPACE")
            .spawn()
            .unwrap();
        let mut stops = Stops(socket.clone(), started);
        while Line::connect(&socket).is_err() {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let windows = Rc::new(Windows {
            open: RefCell::new(vec![]),
            colours: Scheme::shipped("default").unwrap().colours(),
            socket,
            bin: Some(bin),
            still: true,
            inset: 16.0,
        });
        let workspace = Some(folder.display().to_string());
        windows
            .node(workspace.clone())
            .ask(&Request::new("task.new").text("title", "Seen in the window"))
            .unwrap();
        windows.open(workspace.clone()).unwrap();
        let ui = windows.open.borrow()[0].ui.clone_strong();
        use slint::Model;
        let said = |ui: &App| -> Vec<String> {
            ui.get_backlog()
                .cards
                .iter()
                .map(|c| c.title.to_string())
                .collect()
        };
        assert_eq!(said(&ui), ["Seen in the window"]);
        let named = format!("cairn-desktop-{id}");
        assert_eq!(ui.get_workspace(), named);
        assert_eq!(ui.get_sync_state(), "alone");
        assert_eq!(ui.get_workspaces().row_count(), 1);
        let chosen = |ui: &App| ui.get_backlog().cards.row_data(0).is_some_and(|c| c.chosen);
        let cards = ui.global::<Cards>();
        cards.invoke_click("#1".into(), false, false);
        assert!(chosen(&ui));
        ui.invoke_let_go();
        assert!(!chosen(&ui));
        cards.invoke_click("#1".into(), false, true);
        ui.invoke_turned("time".into());
        assert!(!chosen(&ui));
        let titles = |c: ColumnData| -> Vec<String> {
            c.cards.iter().map(|c| c.title.to_string()).collect()
        };
        let column = |ui: &App, i: usize| titles(ui.get_columns().row_data(i).unwrap());
        cards.invoke_adding("backlog".into(), "".into());
        let adding = ui.global::<ui::Form>();
        adding.set_title("Second".into());
        adding.invoke_save();
        ui.set_overlay("".into());
        ui.invoke_let_go();
        assert_eq!(said(&ui), ["Seen in the window", "Second"]);
        cards.invoke_dropped("#2".into(), "backlog".into(), "#1".into(), true);
        assert_eq!(said(&ui), ["Second", "Seen in the window"]);
        cards.invoke_dropped("#2".into(), "backlog".into(), "#1".into(), false);
        assert_eq!(said(&ui), ["Seen in the window", "Second"]);
        windows
            .node(workspace.clone())
            .ask(
                &Request::new("step.new")
                    .text("number", "1")
                    .text("title", "a"),
            )
            .unwrap();
        cards.invoke_dropped("#1".into(), "done".into(), "".into(), false);
        assert_eq!(ui.get_overlay(), "ask");
        assert!(ui.get_ask_says().contains("#1"));
        ui.invoke_answered(true);
        assert_eq!(column(&ui, 2), ["Seen in the window"]);
        cards.invoke_click("#2".into(), false, false);
        cards.invoke_act("move".into(), "todo".into());
        assert_eq!(column(&ui, 0), ["Second"]);
        cards.invoke_act("archive".into(), "".into());
        assert!(column(&ui, 0).is_empty());
        cards.invoke_open("#1".into());
        assert_eq!(ui.get_overlay(), "task");
        let form = ui.global::<ui::Form>();
        assert_eq!(form.get_title(), "Seen in the window");
        assert!(form.get_trace().contains("created"));
        let shown = |k: &str| {
            let t = windows
                .node(workspace.clone())
                .ask(&Request::new("task.show").text("number", "1"))
                .unwrap();
            t[k].clone()
        };
        form.set_title("Renamed".into());
        form.invoke_save();
        assert_eq!(shown("title"), "Renamed");
        assert!(form.get_said().contains(&cairn_text::keys("⌘Z")));
        form.invoke_undo();
        assert_eq!(shown("title"), "Seen in the window");
        assert_eq!(form.get_title(), "Seen in the window");
        form.invoke_pick("label".into());
        form.set_query("ux".into());
        form.invoke_queried("ux".into());
        assert!(form.get_offer().contains("ux"));
        form.invoke_create("ux".into());
        assert_eq!(shown("labels"), serde_json::json!(["ux"]));
        form.invoke_pick("priority".into());
        form.invoke_tick("high".into());
        assert_eq!(form.get_picking(), "");
        assert_eq!(shown("priority"), "high");
        form.invoke_stepped(-1, "b".into());
        form.invoke_step_clicked(1, "choose".into());
        form.invoke_steps_dropped(1, 0, true);
        form.invoke_stepped(1, "delete".into());
        assert_eq!(
            shown("steps"),
            serde_json::json!([{"title": "b", "done": false}])
        );
        form.invoke_day("2026-12-01".into());
        assert_eq!(shown("deadline"), "2026-12-01");
        form.invoke_month_moved(1);
        assert!(form.get_month().contains("January"));
        form.invoke_day("someday".into());
        assert!(form.get_wrong());
        form.invoke_day("".into());
        assert!(shown("deadline").as_str().is_none_or(str::is_empty));
        ui.invoke_let_go();
        ui.set_overlay("".into());
        let key = |k: slint::platform::Key| SharedString::from(k);
        assert!(ui.invoke_pressed("?".into(), false, true));
        assert_eq!(ui.get_overlay(), "help");
        ui.set_overlay("".into());
        assert!(ui.invoke_pressed("n".into(), true, false));
        assert_eq!(ui.get_overlay(), "task");
        form.invoke_save();
        assert!(form.get_adding());
        form.set_title("Third".into());
        form.invoke_save();
        assert!(!form.get_adding());
        ui.set_overlay("".into());
        ui.invoke_let_go();
        assert_eq!(said(&ui), ["Third"]);
        assert!(ui.invoke_pressed(key(slint::platform::Key::DownArrow), false, false));
        assert!(ui.invoke_pressed(key(slint::platform::Key::RightArrow), false, true));
        assert_eq!(column(&ui, 0), ["Third"]);
        ui.invoke_released(key(slint::platform::Key::Shift));
        assert!(said(&ui).is_empty());
        assert_eq!(column(&ui, 0), ["Third"]);
        assert!(ui.invoke_pressed("k".into(), true, false));
        ui.invoke_palette_chose("priority".into());
        ui.invoke_palette_chose("priority:high".into());
        assert!(ui.get_bar_lead().contains("Third"));
        assert!(!ui.invoke_pressed("z".into(), false, false));
        let ask = |r: Request| windows.node(workspace.clone()).ask(&r).unwrap();
        ask(Request::new("objective.new").text("title", "Ship"));
        ask(Request::new("task.edit")
            .text("number", "3")
            .list("objective", &["1"]));
        let p = ui.global::<ui::Pages>();
        let turn = |page: &str| {
            ui.set_page(page.into());
            ui.invoke_turned(page.into());
        };
        turn("objectives");
        let g = ui.global::<ui::Goals>();
        assert_eq!(g.get_tree().row_count(), 1);
        assert_eq!(g.get_title(), "Ship");
        assert_eq!(g.get_own().row_data(0).unwrap().title, "Third");
        g.invoke_offered("sub".into());
        g.set_form_title("Spec".into());
        g.invoke_saved();
        g.invoke_fold("#1".into());
        assert_eq!(g.get_tree().row_count(), 2);
        assert!(g.invoke_key("right".into()));
        assert_eq!(g.get_title(), "Spec");
        assert!(g.invoke_key("shift+up".into()));
        assert!(g.invoke_key("left".into()));
        assert!(g.invoke_key("down".into()));
        assert!(!g.invoke_key("q".into()));
        g.invoke_chose("#1".into());
        g.set_carrying("#2".into());
        g.set_over(0);
        g.set_over_part(0.1);
        g.invoke_carried();
        assert_eq!(g.get_landing(), "first");
        g.invoke_held_over();
        g.invoke_dropped();
        assert_eq!(g.get_tree().row_data(0).unwrap().title, "Spec");
        g.invoke_offered("edit".into());
        g.invoke_saved();
        g.invoke_chose("#1".into());
        g.invoke_offered("delete".into());
        assert!(g.get_confirm().is_empty());
        g.invoke_fated("".into(), "detach".into());
        assert_eq!(g.get_confirm(), "Delete #1");
        g.invoke_deleted();
        assert_eq!(g.get_title(), "Spec");
        assert!(g.invoke_key("t".into()));
        assert_eq!(ui.get_page(), "tasks");
        ui.global::<ui::Narrow>()
            .invoke_chose("objective".into(), "2".into());
        turn("objectives");
        turn("time");
        p.invoke_added("#3 30m".into());
        assert_eq!(p.get_time_said(), "Added");
        assert!(p.get_grid().row_data(1).unwrap().said.contains("Third"));
        assert_eq!(p.get_grid().row_data(0).unwrap().all, "30m");
        p.invoke_added("#3 soon".into());
        assert!(p.get_time_said().contains("refused"));
        p.invoke_scaled("month".into());
        p.invoke_stepped(1);
        assert_eq!(p.get_scale(), "month");
        ask(Request::new("config.set")
            .text("key", "series.on")
            .text("value", "true")
            .text("level", "board"));
        ask(Request::new("task.edit")
            .text("number", "3")
            .text("every", "every day"));
        turn("series");
        assert_eq!(p.get_series().row_count(), 2);
        assert_eq!(p.get_stop(), "Stop");
        p.invoke_stopped();
        assert_eq!(p.get_stop(), "Resume");
        turn("tasks");
        cards.invoke_click("#1".into(), false, false);
        cards.invoke_act("delete".into(), "".into());
        assert!(column(&ui, 2).is_empty());
        assert!(ui.get_told().starts_with("#1 "), "{}", ui.get_told());
        let m = ui.global::<ui::Manage>();
        m.invoke_opened("trash".into());
        assert_eq!(
            m.get_trash().row_data(0).unwrap().title,
            "Seen in the window"
        );
        m.invoke_trash_purge("1".into());
        assert_eq!(ui.get_overlay(), "ask");
        ui.invoke_answered(false);
        m.invoke_trash_restore("1".into());
        assert_eq!(m.get_trash().row_count(), 0);
        assert_eq!(column(&ui, 2), ["Seen in the window"]);
        cards.invoke_click("#1".into(), false, false);
        cards.invoke_act("delete".into(), "".into());
        m.invoke_trash_empty();
        ui.invoke_answered(true);
        m.invoke_opened("trash".into());
        assert_eq!(m.get_trash().row_count(), 0);
        ui.set_overlay("".into());
        assert!(column(&ui, 2).is_empty());
        let n = ui.global::<ui::Narrow>();
        let seek = |t: &str| {
            ui.set_search(t.into());
            ui.invoke_searched(t.into());
        };
        seek("third");
        assert_eq!(column(&ui, 0), ["Third"]);
        assert!(n.get_shown().starts_with("1 of "));
        n.invoke_open("label".into());
        assert_eq!(n.get_rows().row_data(0).unwrap().said, "Label");
        n.invoke_chose("priority".into(), "critical".into());
        assert!(column(&ui, 0).is_empty());
        assert_eq!(
            n.get_pills()
                .iter()
                .chain(n.get_folded().iter())
                .next()
                .unwrap()
                .said,
            "Priority: critical"
        );
        n.invoke_save("Critical".into(), 1);
        assert_eq!(n.get_views().row_count(), 1);
        n.invoke_save("Critical".into(), 1);
        assert!(!ui.get_refused().is_empty());
        assert_eq!(n.get_pills().row_count() + n.get_folded().row_count(), 0);
        n.invoke_whole();
        assert!(n.get_shown().is_empty());
        n.invoke_view(1);
        assert_eq!(
            (ui.get_search().as_str(), n.get_view_said().as_str()),
            ("third", "View: Critical")
        );
        n.invoke_open("".into());
        n.invoke_chose("view".into(), "1".into());
        n.invoke_chose("archived".into(), "".into());
        assert_eq!(ui.get_overlay(), "");
        let m = ui.global::<ui::Manage>();
        let value = |key: &str| {
            m.get_settings()
                .iter()
                .find(|s| s.key == key)
                .map(|s| (s.value.to_string(), s.here))
        };
        m.invoke_opened("settings".into());
        assert_eq!(ui.get_overlay(), "settings");
        assert_eq!(m.get_devices().row_count(), 1, "{}", m.get_said());
        m.invoke_opened("clash".into());
        assert_eq!(
            ui.get_overlay(),
            "",
            "no two workspaces of one name: nothing to ask"
        );
        let mut n = windows.node(None);
        n.ask(&Request::new("workspace.add").text("name", "garden"))
            .unwrap();
        m.invoke_rename_workspace("garden".into(), "yard".into());
        assert!(
            m.get_rename_refused().is_empty(),
            "{}",
            m.get_rename_refused()
        );
        let names = |n: &mut Node| {
            let listed = n.ask(&Request::new("workspace.list")).unwrap();
            listed["workspaces"].to_string()
        };
        assert!(names(&mut n).contains("\"yard\""), "{}", names(&mut n));
        n.ask(&Request::new("workspace.add").text("name", "pond"))
            .unwrap();
        m.invoke_rename_workspace("pond".into(), "yard".into());
        assert!(m.get_rename_refused().contains("workspace-known"));
        let here = |n: &mut Node| {
            let listed = n.ask(&Request::new("workspace.list")).unwrap();
            listed["workspaces"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|w| w["name"] == "yard")
                .map(|w| w["here"].clone())
        };
        m.invoke_sync_workspace("yard".into(), true);
        assert_eq!(
            here(&mut n),
            Some(json!(true)),
            "{}",
            m.get_rename_refused()
        );
        m.invoke_sync_workspace("yard".into(), false);
        assert_eq!(
            here(&mut n),
            Some(json!(false)),
            "{}",
            m.get_rename_refused()
        );
        m.invoke_leave_workspace("yard".into(), false);
        assert_eq!(here(&mut n), None, "{}", m.get_rename_refused());
        let left = n.ask(&Request::new("workspace.list")).unwrap()["left"].clone();
        assert_eq!(left, json!([{"left": "yard"}]));
        m.invoke_take_workspace("yard".into());
        assert_eq!(
            here(&mut n),
            Some(json!(false)),
            "{}",
            m.get_rename_refused()
        );
        for gone in ["yard", "pond"] {
            n.ask(&Request::new("workspace.forget").text("name", gone))
                .unwrap();
        }
        m.invoke_opened("devices".into());
        assert_eq!(ui.get_overlay(), "devices");
        assert_eq!(m.get_devices().row_count(), 1);
        assert!(m.get_ticket().is_empty());
        m.invoke_pair();
        assert!(m.get_ticket().starts_with("cairn://join/"));
        assert!(m.get_ticket_left().contains("10:00"));
        assert!(m.get_ticket_code().size().width > 20);
        assert!(m.get_join_typed().is_empty());
        m.set_join_typed("https://example.org/join".into());
        m.invoke_joined(m.get_join_typed());
        assert!(m.get_said().contains("not-a-ticket"));
        assert_eq!(m.get_said_of(), "join");
        m.invoke_opened("devices".into());
        assert!(m.get_join_typed().is_empty());
        assert!(m.get_ticket().is_empty());
        m.invoke_recovered("".into(), "abandon".into());
        assert!(m.get_said().contains("not-the-words"), "{}", m.get_said());
        m.set_level("person".into());
        m.invoke_opened("settings".into());
        assert!(m.get_recovery_made().is_empty());
        m.invoke_recovery_new();
        assert_eq!(
            (ui.get_overlay().as_str(), m.get_words().row_count()),
            ("words", 24)
        );
        m.invoke_opened("settings".into());
        assert!(!m.get_recovery_made().is_empty());
        assert_eq!(m.get_words().row_count(), 0);
        m.set_level("device".into());
        m.invoke_opened("settings".into());
        assert!(!m.get_password());
        m.invoke_password_set("horse".into());
        assert!(m.get_password(), "{}", m.get_said());
        m.invoke_lock_now();
        assert_eq!(ui.get_overlay(), "locked");
        m.invoke_unlock("house".into());
        assert!(m.get_said().contains("wrong-password"));
        let sealed = std::fs::read(folder.join("board.loro")).unwrap();
        std::fs::write(folder.join("board.loro"), &sealed[..sealed.len() / 2]).unwrap();
        m.invoke_unlock("horse".into());
        assert_eq!(
            ui.get_overlay(),
            "damaged",
            "{} | {}",
            m.get_said(),
            ui.get_refused()
        );
        assert!(m.get_damaged_aside().contains("board.damaged-"));
        assert!(!m.get_damaged_back().is_empty());
        m.invoke_opened("backups".into());
        m.invoke_opened("damaged".into());
        std::fs::write(folder.join("board.loro"), &sealed).unwrap();
        ui.invoke_reread();
        assert_eq!(ui.get_overlay(), "");
        m.invoke_opened("settings".into());
        m.invoke_password_remove();
        assert!(!m.get_password());
        m.invoke_opened("settings".into());
        m.set_level("board".into());
        m.invoke_set("archive.days".into(), "7".into());
        assert_eq!(value("archive.days"), Some(("7".into(), true)));
        m.invoke_set("archive.days".into(), "soon".into());
        assert!(!m.get_said().is_empty());
        m.invoke_unset("archive.days".into());
        assert_eq!(value("archive.days"), Some(("14".into(), false)));
        let labels = || {
            m.get_labels()
                .iter()
                .map(|l| l.label.to_string())
                .collect::<Vec<_>>()
        };
        m.invoke_opened("labels".into());
        m.invoke_label_new("infra".into());
        m.invoke_label_rename("infra".into(), "ops".into());
        m.invoke_label_colour("ops".into(), "green".into());
        m.invoke_label_scope("ops".into());
        assert!(labels().contains(&"ops".to_string()));
        m.invoke_label_delete("ops".into());
        assert_eq!(ui.get_overlay(), "ask");
        ui.invoke_answered(true);
        m.invoke_opened("labels".into());
        assert!(!labels().contains(&"ops".to_string()));
        m.invoke_opened("backups".into());
        assert_eq!(m.get_backup_every(), "1d");
        let made = m.get_backups().row_count();
        let first = m.get_backups().row_data(0).unwrap();
        assert_eq!(first.why, "automatic");
        m.invoke_backup_set("backup.every".into(), "off".into());
        assert_eq!(ui.get_overlay(), "backups");
        assert_eq!(m.get_backup_every(), "off");
        m.invoke_backup_new();
        assert_eq!(m.get_backups().row_count(), made + 1);
        let newest = m.get_backups().row_data(0).unwrap();
        assert_eq!(newest.why, "");
        m.invoke_backup_restore(newest.number.clone());
        assert_eq!(ui.get_overlay(), "ask");
        ui.invoke_answered(false);
        m.invoke_backup_delete(newest.number);
        ui.invoke_answered(true);
        m.invoke_opened("backups".into());
        assert_eq!(m.get_backups().row_count(), made);
        assert!(
            m.get_place_said().contains("backups"),
            "{}",
            m.get_place_said()
        );
        m.invoke_place_open();
        assert_eq!(
            (ui.get_overlay().as_str(), m.get_place_kind().as_str()),
            ("place", "here")
        );
        let far = folder.with_extension("far");
        m.set_place_kind("folder".into());
        m.set_place_a(far.display().to_string().into());
        m.invoke_place_try();
        assert_eq!(
            m.get_place_tried(),
            cairn_text::message("desktop-place-reached", &[]).unwrap()
        );
        assert!(!far.join("try.cairn").exists());
        m.set_place_move(true);
        m.invoke_place_save();
        assert_eq!(ui.get_overlay(), "backups");
        assert!(m.get_place_said().contains(&far.display().to_string()));
        assert!(std::fs::read_dir(&far).unwrap().count() >= made);
        m.invoke_place_open();
        assert_eq!(m.get_place_a(), far.display().to_string());
        m.set_place_kind("here".into());
        m.invoke_place_save();
        m.invoke_opened("export".into());
        assert_eq!(ui.get_overlay(), "file");
        let file = folder.join("tasks.json").display().to_string();
        m.invoke_file("export".into(), file.clone().into());
        assert!(m.get_done().contains("written"));
        m.invoke_file("export".into(), file.clone().into());
        assert!(!m.get_said().is_empty());
        m.invoke_file("import".into(), file.into());
        assert!(m.get_done().contains("added"));
        let back = || ui.global::<Theme>().get_back();
        let was = back();
        m.invoke_opened("theme".into());
        assert_eq!(m.get_themes().row_count(), 9);
        m.invoke_theme("~/no-such-scheme.yaml".into());
        assert!(m.get_said().contains("no file"));
        m.invoke_theme("catppuccin-latte".into());
        assert_ne!(back(), was);
        assert!(
            m.get_themes()
                .iter()
                .any(|t| t.on && t.name == "catppuccin-latte")
        );
        ask(Request::new("config.set")
            .text("key", "window.keep_sizes")
            .text("value", "true")
            .text("level", "device"));
        turn("tasks");
        ui.invoke_resized(1, 50.0, 300.0);
        ui.invoke_sized();
        let sizes = ask(Request::new("config.show"))["settings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["key"] == "window.sizes")
            .unwrap()["value"]
            .clone();
        assert_eq!(sizes, "1,1.5,0.5,1,1,1,1,140");
        ui.invoke_evened(1);
        ui.invoke_lifted(20.0);
        assert_eq!(ui.get_band_height(), 120.0);
        m.invoke_opened("update".into());
        assert_eq!(ui.get_overlay(), "update");
        assert!(m.get_said().contains("built-from-source"));
        ui.set_search("nothing like it".into());
        ui.invoke_searched("nothing like it".into());
        assert!(said(&ui).is_empty());
        ui.invoke_open_workspace(named.into());
        ui.invoke_open_nth(0);
        assert_eq!(windows.open.borrow().len(), 1);
        ui.invoke_add_workspace(
            "Not A Name".into(),
            "~/x".into(),
            "".into(),
            "green".into(),
            true,
            false,
        );
        assert!(ui.get_add_refused().contains("not-a-workspace-name"));
        ui.invoke_add_workspace("solo".into(), "".into(), "".into(), "".into(), false, true);
        ui.set_overlay("".into());
        cards.invoke_column_chose("todo".into(), "".into(), "new".into());
        assert_eq!(ui.get_overlay(), "task");
        assert_eq!(adding.get_column(), "todo");
        adding.set_title("Made in todo".into());
        adding.invoke_save();
        ui.set_overlay("".into());
        let made = windows
            .node(workspace.clone())
            .ask(&Request::new("task.search").list("named", &["Made in todo"]))
            .unwrap();
        assert_eq!(made["tasks"][0]["column"], "todo", "{made}");
        let mut node = windows.node(workspace);
        let listed = node.ask(&Request::new("workspace.list")).unwrap();
        assert_eq!(listed["workspaces"][0]["here"], true);
        assert!(ui.invoke_pressed("w".into(), true, false));
        assert!(node.ask(&Request::new("node.status")).is_ok());
        assert!(ui.invoke_pressed("q".into(), true, false));
        stops.1.wait().unwrap();
        assert!(node.ask(&Request::new("no.such")).is_err());
    }

    #[test]
    fn the_window_draws_and_reads_the_node() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Pictures(window.clone()))).unwrap();
        the_tasks_page_draws_as_the_mockup(&window);
        the_components_draw_as_their_pictures(&window);
        the_chip_of_the_sync_popover_can_be_clicked(&window);
        the_window_reads_the_board_from_the_node();
    }

    fn the_chip_of_the_sync_popover_can_be_clicked(window: &MinimalSoftwareWindow) {
        let ui = App::new().unwrap();
        let colours = Scheme::shipped("default").unwrap().colours();
        dress(&ui.global::<Theme>(), &colours);
        ui.global::<Words>()
            .on_say(|_, id| cairn_text::message(&id, &[]).unwrap_or_default().into());
        show(&ui, &board(), &colours, &Screen::default());
        ui.set_sync_state("offline".into());
        ui.set_sync_says("Offline".into());
        ui.set_sync_lines(ModelRc::new(VecModel::from(vec![SharedString::from(
            "No device reached",
        )])));
        window.set_size(PhysicalSize::new(1280, 800));
        ui.show().unwrap();
        let paired = Rc::new(RefCell::new(false));
        ui.global::<Manage>().on_pair({
            let paired = paired.clone();
            move || *paired.borrow_mut() = true
        });
        let button = slint::platform::PointerEventButton::Left;
        for (x, y) in [
            (835.0, 784.0),
            (835.0, 760.0),
            (700.0, 744.0),
            (640.0, 744.0),
        ] {
            let position = slint::LogicalPosition::new(x, y);
            window.dispatch_event(WindowEvent::PointerMoved { position });
        }
        let position = slint::LogicalPosition::new(640.0, 744.0);
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
        assert!(*paired.borrow());
        ui.hide().unwrap();
    }

    fn the_components_draw_as_their_pictures(window: &MinimalSoftwareWindow) {
        let g = Gallery::new().unwrap();
        let colours = Scheme::shipped("default").unwrap().colours();
        dress(&g.global::<Theme>(), &colours);
        g.global::<Words>()
            .on_say(|_, id| cairn_text::message(&id, &[]).unwrap_or_default().into());
        let b = board();
        let first = card(&b.cards[2], &b, &colours, &[]);
        g.set_card(first.clone());
        g.set_pills(first.labels.clone());
        g.set_column(column(
            "backlog",
            (0, 0),
            &b.cards[..2],
            &b,
            &colours,
            &[],
            &ModelRc::default(),
        ));
        g.set_step(StepData {
            title: "Draft the form".into(),
            done: true,
            chosen: false,
        });
        g.set_other(Other {
            key: "#57".into(),
            said: "Pair a phone".into(),
        });
        let shots: [(&str, &str, &str, u32, u32); 20] = [
            ("small", "Small words", "", 240, 60),
            ("heading", "Heading", "", 240, 60),
            ("lbl", "A label", "", 240, 60),
            ("button", "Cancel", "", 200, 70),
            ("button-primary", "Save", "", 200, 70),
            ("chip", "label: core", "3", 220, 70),
            ("chip-solid", "Filter", "", 220, 70),
            ("cap", "⌘K", "", 120, 60),
            ("page", "Tasks", "", 200, 70),
            ("page-chosen", "Tasks", "", 200, 70),
            ("tab", "steps", "⌘2", 200, 70),
            ("field", "Title", "What is it?", 360, 110),
            ("key", "New task", "N", 300, 60),
            ("card", "", "", 320, 200),
            ("chooser", "Labels", "", 420, 100),
            ("step", "", "", 420, 70),
            ("other", "", "", 420, 70),
            ("adder", "Add a step", "", 420, 70),
            ("sheet", "Settings", "", 820, 520),
            ("lane", "", "", 340, 560),
        ];
        g.set_shown("chip-row".into());
        g.set_text("Save as a view…".into());
        window.set_size(PhysicalSize::new(640, 60));
        g.show().unwrap();
        let wide = g.get_chip_wide();
        assert!(
            (60.0..200.0).contains(&wide),
            "a chip in a wide row is {wide} px"
        );
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("pictures");
        let keep = std::env::var_os("CAIRN_PICTURES").is_some();
        for (shown, text, more, w, h) in shots {
            g.set_shown(shown.into());
            g.set_text(text.into());
            g.set_more(more.into());
            window.set_size(PhysicalSize::new(w, h));
            g.show().unwrap();
            let mut pixels = vec![PremultipliedRgbaColor::default(); (w * h) as usize];
            window.request_redraw();
            window.draw_if_needed(|r| {
                r.render(&mut pixels, w as usize);
            });
            let got: Vec<u8> = pixels
                .iter()
                .flat_map(|p| [p.red, p.green, p.blue, p.alpha])
                .collect();
            let file = dir.join(format!("{shown}.png"));
            let write = |to: &std::path::Path| {
                let f = std::fs::File::create(to).unwrap();
                let mut png = png::Encoder::new(std::io::BufWriter::new(f), w, h);
                png.set_color(png::ColorType::Rgba);
                png.write_header().unwrap().write_image_data(&got).unwrap();
            };
            if keep {
                std::fs::create_dir_all(&dir).unwrap();
                write(&file);
                continue;
            }
            let read = std::fs::File::open(&file).map(|f| {
                let mut d = png::Decoder::new(std::io::BufReader::new(f))
                    .read_info()
                    .unwrap();
                let mut buf = vec![0; d.output_buffer_size().unwrap()];
                d.next_frame(&mut buf).unwrap();
                buf
            });
            let off = match &read {
                Ok(want) if want.len() == got.len() => want
                    .chunks(4)
                    .zip(got.chunks(4))
                    .filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > 24))
                    .count(),
                _ => (w * h) as usize,
            };
            // Drawn on macOS: another system takes a sign Figtree lacks from other fonts.
            if cfg!(target_os = "macos") && off * 200 > (w * h) as usize {
                let seen =
                    std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target"))
                        .join(format!("cairn-{shown}.png"));
                write(&seen);
                panic!("{shown}: {off} pixels differ from {file:?}; drawn: {seen:?}");
            }
        }
    }

    fn the_tasks_page_draws_as_the_mockup(window: &MinimalSoftwareWindow) {
        let ui = App::new().unwrap();
        let colours = Scheme::shipped("default").unwrap().colours();
        dress(&ui.global::<Theme>(), &colours);
        ui.set_less_motion(true);
        show(&ui, &board(), &colours, &Screen::default());
        let _timer = wire(
            &ui,
            Rc::new(RefCell::new(Node {
                line: None,
                socket: "cairn-none.sock".into(),
                bin: Some("/nonexistent".into()),
                workspace: None,
                shown: vec![],
            })),
            &colours,
        );
        assert_eq!(ui.get_version(), cairn_core::VERSION);
        assert_eq!(ui.get_repository(), "https://github.com/vonglasow/cairn");
        show(&ui, &board(), &colours, &Screen::default());
        let (w, h) = (1280u32, 800u32);
        window.set_size(PhysicalSize::new(w, h));
        ui.show().unwrap();
        let draw = || {
            let mut pixels = vec![PremultipliedRgbaColor::default(); (w * h) as usize];
            window.draw_if_needed(|r| {
                r.render(&mut pixels, w as usize);
            });
            pixels
                .iter()
                .flat_map(|p| [p.red, p.green, p.blue, p.alpha])
                .collect::<Vec<u8>>()
        };
        let keep = |name: &str, bytes: &[u8]| {
            let out = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target"))
                .join(name);
            let file = std::fs::File::create(&out).unwrap();
            let mut png = png::Encoder::new(std::io::BufWriter::new(file), w, h);
            png.set_color(png::ColorType::Rgba);
            png.write_header().unwrap().write_image_data(bytes).unwrap();
        };
        let bytes = draw();
        let back = role(&colours, "surface.back");
        assert!(
            bytes
                .chunks(4)
                .any(|p| p[..3] != [back.red(), back.green(), back.blue()])
        );
        let got = Rc::new(RefCell::new(vec![]));
        ui.global::<Cards>().on_dropped({
            let got = got.clone();
            move |carried, column, target, above| {
                got.borrow_mut()
                    .push(format!("{carried} {column} {target} {above}"));
            }
        });
        let at = |x: f32, y: f32| slint::LogicalPosition::new(x, y);
        let button = slint::platform::PointerEventButton::Left;
        let drag = |(x, y): (f32, f32), (to_x, to_y): (f32, f32)| {
            window.dispatch_event(WindowEvent::PointerPressed {
                position: at(x, y),
                button,
            });
            for i in 1..=20 {
                let f = i as f32 / 20.0;
                let position = at(x + (to_x - x) * f, y + (to_y - y) * f);
                window.dispatch_event(WindowEvent::PointerMoved { position });
            }
            window.dispatch_event(WindowEvent::PointerReleased {
                position: at(to_x, to_y),
                button,
            });
        };
        drag((100.0, 202.0), (480.0, 207.0));
        drag((100.0, 202.0), (480.0, 392.0));
        keep("cairn-tasks.png", &bytes);
        assert_eq!(*got.borrow(), ["#57 todo #42 true", "#57 todo  false"]);
        let cards = ui.global::<Cards>();
        cards.set_peeking(true);
        window.dispatch_event(WindowEvent::PointerPressed {
            position: at(100.0, 202.0),
            button,
        });
        for x in [110.0, 130.0, 160.0] {
            let position = at(x, 202.0);
            window.dispatch_event(WindowEvent::PointerMoved { position });
        }
        assert!(!cards.get_peeking());
        window.dispatch_event(WindowEvent::PointerReleased {
            position: at(160.0, 202.0),
            button,
        });
        let task = serde_json::json!({"number": 42, "title": "Write the form", "column": "current",
            "priority": "high", "deadline": "2026-12-01", "estimate": "2h", "description": "As the mockup says.",
            "labels": ["desktop"], "objectives": [1], "blocked_by": [57], "linked": [],
            "steps": [{"title": "Draft", "done": true}, {"title": "Wire", "done": false}]});
        let today = cairn_core::input::day::Day::parse("2026-11-19").unwrap();
        task::Opened::of(&task, today)
            .unwrap()
            .fill(&ui, &board(), &colours);
        ui.set_overlay("task".into());
        keep("cairn-task.png", &draw());
    }
}
