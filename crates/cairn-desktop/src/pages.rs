//! The pages beside the board: time and series, read from the node; the objectives in `goals`.

use crate::ui::{
    AheadLine, App, CardData, GridRow, Pages, SeriesData, SeriesOccurrence, SubCard, TimeCard,
    TimeDay,
};
use crate::{Held, Node};
use cairn_core::engine::Request;
use cairn_core::input::day::Day;
use cairn_core::refusal::Refusal;
use cairn_text::{Style, refusal};
use cairn_view::calendar::{Calendar, View};
use cairn_view::pages::{
    Scale, SeriesLine, calendar, count, cut, grid, narrowed, on_the_board, said, series,
    series_lines, span, step, worked,
};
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

/// The number in a mark such as `◇12`, `↻3` or `#42`.
pub fn number(mark: &str) -> u64 {
    mark.chars()
        .filter(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap_or_default()
}

fn card(number: String, title: String, said: String) -> SubCard {
    SubCard {
        number: number.into(),
        title: title.into(),
        part: 0.0,
        said: said.into(),
        note: SharedString::new(),
    }
}

fn made(s: &J) -> String {
    s["occurrences"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|o| o["task"].as_u64().is_some_and(|t| t > 0))
        .count()
        .to_string()
}

const FATES: [&str; 3] = ["keep-tasks", "delete-open", "delete-tasks"];

/// Asks what becomes of the tasks a series made, its tasks kept unless told.
fn ask_fates(ui: &App, s: &J) {
    let p = ui.global::<Pages>();
    let made = made(s);
    let open: Vec<String> = s["open"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|n| format!("#{n}"))
        .collect();
    let open_said = match open.is_empty() {
        true => say("desktop-series-fate-none", &[]),
        false => open.join(", "),
    };
    let count = open.len().to_string();
    p.set_fates_title(say("desktop-series-fates", &[("title", &text(s, "title"))]).into());
    p.set_fates_says(
        say(
            "desktop-series-fates-says",
            &[
                ("made", &made),
                ("open", &count),
                ("done", &s["done"].to_string()),
                ("skipped", &s["skipped"].to_string()),
            ],
        )
        .into(),
    );
    let args = [("made", made.as_str()), ("open", open_said.as_str())];
    p.set_fates(model(
        ["keep", "open", "all"]
            .iter()
            .map(|f| {
                let id = format!("desktop-series-fate-{f}");
                card(
                    String::new(),
                    say(&id, &args),
                    say(&format!("{id}-then"), &[]),
                )
            })
            .collect(),
    ));
    p.set_fate(0);
    ui.set_overlay("fates".into());
}

/// The timesheet of the span the time page shows, with what falls on its days to come.
fn sheet(node: &mut Node, held: &Held, (from, until): (Day, Day)) -> Result<J, Refusal> {
    let s = node.ask(
        &Request::new("timesheet.show")
            .text("since", &from.to_string())
            .text("until", &until.to_string()),
    )?;
    let f = &held.filters;
    Ok(
        match (
            &held.board,
            f.pills().is_empty() && f.search.trim().is_empty(),
        ) {
            (Some(b), false) => narrowed(&s, &b.cards.iter().map(|c| c.number).collect::<Vec<_>>()),
            _ => s,
        },
    )
}

/// Counts on each tab what its page shows.
pub fn counts(ui: &App, node: &mut Node, held: &Held, today: Day) -> Result<(), Refusal> {
    let Some(b) = &held.board else { return Ok(()) };
    let mut said = vec![];
    for page in ui.get_pages().iter() {
        said.push(
            match page.as_str() {
                "tasks" => count(b.cards.len(), b.total as usize),
                "objectives" => count(b.tree.len(), b.tree.len()),
                "time" => {
                    let shown = span(held.day.unwrap_or(today), held.scale);
                    let n = grid(
                        &sheet(node, held, span(held.day.unwrap_or(today), held.scale))?,
                        held.scale,
                        shown,
                    )
                    .lines
                    .len();
                    count(n, n)
                }
                "agents" => match held.agents.count {
                    true => held.agents.tab(),
                    false => String::new(),
                },
                _ => {
                    let n = series(&b.series_list, cairn_text::spoken()).len();
                    count(n, n)
                }
            }
            .into(),
        );
    }
    ui.set_counts(model(said));
    Ok(())
}

/// Fills the week look: each day drawn, its cards with their time and their share of the longest.
fn days(p: &Pages, held: &Held, s: &J, drawn: (Day, Day), (today, of): (Day, Day)) {
    let days = worked(s, drawn);
    let longest = days
        .iter()
        .flat_map(|d| &d.tasks)
        .map(|t| t.minutes)
        .max()
        .unwrap_or_default()
        .max(1);
    let face = |n: u64, title: &str| {
        let found = held.board.as_ref().and_then(|b| {
            let c = b.cards.iter().find(|c| c.number == n)?;
            Some(crate::card(c, b, &held.colours, &[]))
        });
        CardData {
            staged: -1,
            ..found.unwrap_or_else(|| CardData {
                number: format!("#{n}").into(),
                title: title.into(),
                ..Default::default()
            })
        }
    };
    let month = of.ymd().1;
    p.set_days(model(
        days.iter()
            .map(|d| {
                let (shown, more) = cut(d.tasks.len() + d.ahead.len(), 3);
                let (spent, ahead) = match held.scale {
                    Scale::Month => (
                        shown.min(d.tasks.len()),
                        shown.saturating_sub(d.tasks.len()),
                    ),
                    _ => (shown.min(d.tasks.len()), d.ahead.len()),
                };
                TimeDay {
                    day: d.day.to_string().into(),
                    head: match held.scale {
                        Scale::Month => d.day.ymd().2.to_string().into(),
                        _ => d.head.clone().into(),
                    },
                    total: match d.total {
                        0 => SharedString::new(),
                        t => said(t).into(),
                    },
                    today: d.day == today,
                    inside: d.day.ymd().1 == month,
                    cards: model(
                        d.tasks
                            .iter()
                            .map(|t| TimeCard {
                                card: match t.deleted {
                                    true => face(
                                        t.number,
                                        &say("desktop-time-deleted", &[("title", &t.title)]),
                                    ),
                                    false => face(t.number, &t.title),
                                },
                                spent: said(t.minutes).into(),
                                share: t.minutes as f32 / longest as f32,
                            })
                            .collect(),
                    ),
                    ahead: model(
                        d.ahead[..ahead]
                            .iter()
                            .map(|a| AheadLine {
                                mark: match a.number {
                                    Some(_) => "⚑",
                                    None => "↻",
                                }
                                .into(),
                                hour: a.hour.clone().into(),
                                title: a.title.clone().into(),
                                number: a
                                    .number
                                    .map(|n| format!("#{n}"))
                                    .unwrap_or_default()
                                    .into(),
                            })
                            .collect(),
                    ),
                    lines: model(
                        d.tasks[..spent]
                            .iter()
                            .map(|t| format!("{}  {}", t.title, said(t.minutes)).into())
                            .collect(),
                    ),
                    more: match more {
                        0 => SharedString::new(),
                        n => say("desktop-time-more", &[("count", &n.to_string())]).into(),
                    },
                }
            })
            .collect(),
    ));
}

/// Shows the page in view from the node.
pub fn show(ui: &App, node: &mut Node, held: &mut Held, today: Day) -> Result<(), Refusal> {
    let p = ui.global::<Pages>();
    crate::narrow::show(ui, held);
    match ui.get_page().as_str() {
        "objectives" => crate::goals::show(ui, node, held, today)?,
        "time" => {
            let (scale, of) = (held.scale, held.day.unwrap_or(today));
            let (from, until) = span(of, scale);
            let week = p.get_look() == "week";
            let drawn = match (week, scale) {
                (true, Scale::Month) => calendar(of),
                _ => (from, until),
            };
            let s = sheet(node, held, drawn)?;
            if week {
                days(&p, held, &s, drawn, (today, of));
            }
            let g = grid(&s, scale, (from, until));
            let short = |d: Day| d.long().split(' ').take(2).collect::<Vec<_>>().join(" ");
            p.set_scale(
                match scale {
                    Scale::Day => "day",
                    Scale::Week => "week",
                    Scale::Month => "month",
                }
                .into(),
            );
            p.set_span(format!("{} – {}", from.long(), until.long()).into());
            let (y, m, _) = of.ymd();
            p.set_month(say(&format!("desktop-month-{m}"), &[]).into());
            p.set_year(y.to_string().into());
            p.set_cells(model(held.grid.map(crate::task::cells).unwrap_or_default()));
            p.set_marked(
                held.grid
                    .map(|c| c.marked().to_string())
                    .unwrap_or_default()
                    .into(),
            );
            p.set_heads(model(
                g.columns
                    .iter()
                    .map(|(a, b)| match scale {
                        Scale::Month => format!("{}–{}", a.ymd().2, b.ymd().2).into(),
                        _ => short(*a).into(),
                    })
                    .collect(),
            ));
            let row = |l: &cairn_view::pages::Line, total: bool| GridRow {
                said: match total {
                    true => say("desktop-time-total", &[]).into(),
                    false => format!("#{} {}", l.number, l.title).into(),
                },
                cells: model(l.minutes.iter().map(|m| said(*m).into()).collect()),
                all: said(l.all).into(),
                total,
            };
            p.set_grid(model(
                std::iter::once(row(&g.total, true))
                    .chain(g.lines.iter().map(|l| row(l, false)))
                    .collect(),
            ));
        }
        "series" => {
            let list = held
                .board
                .as_ref()
                .map_or(J::Null, |b| b.series_list.clone());
            let found = series(&list, cairn_text::spoken());
            let kept = match held.series_kept.as_str() {
                "" => "all",
                k => k,
            };
            let lines = series_lines(found, kept);
            let rows = || {
                lines.iter().filter_map(|l| match l {
                    SeriesLine::Row(r) => Some(r),
                    SeriesLine::Head(..) => None,
                })
            };
            let chosen = held
                .series
                .filter(|n| rows().any(|r| r.number == *n))
                .or_else(|| Some(rows().next()?.number));
            held.series = chosen;
            p.set_kept(kept.into());
            p.set_series(model(
                lines
                    .iter()
                    .map(|l| match l {
                        SeriesLine::Head(state, n) => SeriesData {
                            title: say(&format!("desktop-series-state-{state}"), &[]).into(),
                            count: n.to_string().into(),
                            head: true,
                            ..SeriesData::default()
                        },
                        SeriesLine::Row(r) => SeriesData {
                            number: format!("↻{}", r.number).into(),
                            title: r.title.clone().into(),
                            state: r.state.clone().into(),
                            says: r.says.clone().into(),
                            chosen: Some(r.number) == chosen,
                            ..SeriesData::default()
                        },
                    })
                    .collect(),
            ));
            let Some(n) = chosen else {
                p.set_number(SharedString::new());
                return Ok(());
            };
            let s = node.ask(&Request::new("series.show").text("number", &n.to_string()))?;
            let t = &s["template"];
            let list = |j: &J| -> Vec<String> {
                j.as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            };
            let next = match s["state"] == "active" {
                true => list(&s["next"]).join(", "),
                false => "—".to_string(),
            };
            let template: Vec<String> = [
                text(t, "priority"),
                list(&t["labels"]).join(", "),
                text(t, "estimate"),
                list(&t["steps"]).join(", "),
            ]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect();
            p.set_number(format!("↻{n}").into());
            p.set_title(text(&s, "title").into());
            p.set_says(text(&s, "says").into());
            p.set_next(say("desktop-series-coming", &[("days", &next)]).into());
            p.set_template(said_or_none(&template.join(" · ")).into());
            p.set_stop(
                say(
                    match s["state"] == "active" {
                        true => "desktop-series-stop",
                        false => "desktop-series-resume",
                    },
                    &[],
                )
                .into(),
            );
            let figure = |k: &str| s[k].as_u64().unwrap_or_default().to_string();
            p.set_so_far(
                say(
                    "desktop-series-so-far-says",
                    &[
                        ("made", &cairn_view::pages::made(&s).to_string()),
                        ("done", &figure("done")),
                        ("skipped", &figure("skipped")),
                        ("missed", &figure("missed")),
                    ],
                )
                .into(),
            );
            p.set_spent(match text(&s, "time_spent").as_str() {
                "" => SharedString::new(),
                spent => say("desktop-series-spent", &[("spent", spent)]).into(),
            });
            let now = on_the_board(&s);
            p.set_now(model(match now.is_empty() {
                true => vec![say("desktop-series-none", &[]).into()],
                false => now.into_iter().map(SharedString::from).collect(),
            }));
            p.set_occurrences(model(
                s["occurrences"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|o| SeriesOccurrence {
                        day: text(o, "day").into(),
                        number: match o["task"].as_u64() {
                            Some(t) if t > 0 => format!("#{t}").into(),
                            _ => "—".into(),
                        },
                        title: text(&s, "title").into(),
                        is: text(o, "is").into(),
                        spent: text(o, "time_spent").into(),
                    })
                    .collect(),
            ));
        }
        _ => {}
    }
    Ok(())
}

fn said_or_none(s: &str) -> String {
    if s.is_empty() { "—".into() } else { s.into() }
}

/// Wires the pages' callbacks; each change shows the page again.
pub fn wire(
    ui: &App,
    node: Rc<RefCell<Node>>,
    held: Rc<RefCell<Held>>,
    today: impl Fn(&App) -> Day + Clone + 'static,
) {
    let p = ui.global::<Pages>();
    let again = {
        let (ui, node, held, today) = (ui.as_weak(), node.clone(), held.clone(), today.clone());
        Rc::new(move |change: &dyn Fn(&App, &mut Node, &mut Held)| {
            let Some(ui) = ui.upgrade() else { return };
            let (n, h) = (&mut *node.borrow_mut(), &mut *held.borrow_mut());
            change(&ui, n, h);
            if let Err(no) = show(&ui, n, h, today(&ui)) {
                ui.set_refused(refusal(&no, &Style::default()).trim_end().into());
            }
        })
    };
    p.on_chose({
        let again = again.clone();
        move |mark| again(&|_, _, h| h.series = Some(number(&mark)))
    });
    p.on_narrowed({
        let again = again.clone();
        move |kept| again(&|_, _, h| h.series_kept = kept.to_string())
    });
    p.on_scaled({
        let again = again.clone();
        move |s| {
            again(&|_, _, h| {
                h.grid = None;
                h.scale = match s.as_str() {
                    "day" => Scale::Day,
                    "month" => Scale::Month,
                    _ => Scale::Week,
                }
            })
        }
    });
    p.on_went({
        let again = again.clone();
        move |day, scale| {
            again(&|_, _, h| {
                h.day = Day::parse(&day);
                h.scale = match scale.as_str() {
                    "day" => Scale::Day,
                    "week" => Scale::Week,
                    _ => h.scale,
                }
            })
        }
    });
    p.on_gridded({
        let (again, today) = (again.clone(), today.clone());
        move |k| {
            again(&|ui, _, h| {
                let of = h.day.unwrap_or(today(ui));
                let open = |view| Some(Calendar { day: of, view });
                match (k.as_str(), &mut h.grid) {
                    ("m", _) => h.grid = open(View::Months),
                    ("y", _) => h.grid = open(View::Years),
                    ("‹", Some(c)) => c.page(-1),
                    ("›", Some(c)) => c.page(1),
                    (cell, Some(c)) => {
                        c.pick(cell.parse().unwrap_or_default());
                        if c.view == View::Days {
                            h.day = Some(c.day);
                            h.grid = None;
                        }
                    }
                    _ => {}
                }
            })
        }
    });
    p.on_stepped({
        let (again, today) = (again.clone(), today.clone());
        move |by| {
            again(&|ui, _, h| {
                h.day = Some(step(h.day.unwrap_or(today(ui)), h.scale, i64::from(by)))
            })
        }
    });
    p.on_added({
        let again = again.clone();
        move |said| {
            again(&|ui, n, _| {
                let mut words = said.split_whitespace();
                let (task, time) = (
                    words.next().unwrap_or_default(),
                    words.next().unwrap_or_default(),
                );
                let r = Request::new("timesheet.add")
                    .text("number", &number(task).to_string())
                    .text("time", time);
                let told = match n.ask(&r) {
                    Ok(_) => say("desktop-time-added", &[]),
                    Err(no) => refusal(&no, &Style::default()).trim_end().to_string(),
                };
                ui.global::<Pages>().set_time_said(told.into());
            })
        }
    });
    p.on_key({
        let (node, held, again) = (node.clone(), held.clone(), again.clone());
        let (today, ui) = (today.clone(), ui.as_weak());
        move |c| {
            let Some(n) = held.borrow().series else {
                return false;
            };
            let Ok(s) = node
                .borrow_mut()
                .ask(&Request::new("series.show").text("number", &n.to_string()))
            else {
                return false;
            };
            let active = s["state"] == "active";
            let open = s["occurrences"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|o| !matches!(o["is"].as_str(), Some("done" | "missed" | "skipped")))
                .and_then(|o| o["task"].as_u64());
            if c == "backspace" {
                if let Some(ui) = ui.upgrade() {
                    ask_fates(&ui, &s);
                }
                return true;
            }
            if c == "e" {
                again(&|ui, node, h| crate::task::open_series(ui, node, h, n, today(ui)));
                return true;
            }
            let asked = match (c.as_str(), active, open) {
                ("s", true, Some(t)) => Request::new("task.skip").text("number", &t.to_string()),
                ("x", true, _) => Request::new("series.stop").text("number", &n.to_string()),
                ("r", false, _) => Request::new("series.resume").text("number", &n.to_string()),
                _ => return false,
            };
            again(&|ui, n, _| {
                if let Err(no) = n.ask(&asked) {
                    ui.set_refused(refusal(&no, &Style::default()).trim_end().into());
                }
            });
            true
        }
    });
    p.on_delete({
        let again = again.clone();
        move || {
            again(&|ui, n, h| {
                let Some(s) = h.series else { return };
                match n.ask(&Request::new("series.show").text("number", &s.to_string())) {
                    Ok(shown) => ask_fates(ui, &shown),
                    Err(no) => ui.set_refused(refusal(&no, &Style::default()).trim_end().into()),
                }
            })
        }
    });
    p.on_fated({
        let again = again.clone();
        move || {
            again(&|ui, n, h| {
                let Some(s) = h.series else { return };
                let fate = usize::try_from(ui.global::<Pages>().get_fate()).unwrap_or_default();
                let number = s.to_string();
                let r = Request::new("series.delete")
                    .text("number", &number)
                    .yes(FATES.get(fate).copied().unwrap_or(FATES[0]))
                    .confirmed();
                if fate < 2 {
                    if let Err(no) = n.ask(&r) {
                        ui.set_refused(refusal(&no, &Style::default()).trim_end().into());
                    }
                    return;
                }
                let Ok(shown) = n.ask(&Request::new("series.show").text("number", &number)) else {
                    return;
                };
                crate::question(
                    ui,
                    h,
                    "desktop-ask-series-tasks",
                    &[("count", &made(&shown))],
                    vec![r],
                );
            })
        }
    });
    p.on_stopped(move || {
        again(&|ui, n, h| {
            let Some(s) = h.series else { return };
            let stopped = ui.global::<Pages>().get_stop() == say("desktop-series-stop", &[]);
            let a = if stopped {
                "series.stop"
            } else {
                "series.resume"
            };
            if let Err(no) = n.ask(&Request::new(a).text("number", &s.to_string())) {
                ui.set_refused(refusal(&no, &Style::default()).trim_end().into());
            }
        })
    });
}
