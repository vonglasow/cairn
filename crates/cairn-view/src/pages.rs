//! The pages beside the board: the time a period took, and the series.

use cairn_core::input::day::{Day, write_seconds};
pub use cairn_text::Lang;
use serde_json::Value as J;

/// The pages the window shows, in their order, as the settings say: one turned off, the time page hidden or off, and the series while they are off are left out.
pub fn shown<'a>(setting: impl Fn(&str) -> &'a str) -> Vec<&'static str> {
    [
        ("tasks", setting("pages.tasks") != "false"),
        ("objectives", setting("pages.objectives") != "false"),
        ("time", matches!(setting("pages.time"), "" | "on")),
        ("series", setting("series.on") == "true"),
        ("agents", setting("pages.agents") != "false"),
    ]
    .into_iter()
    .filter_map(|(page, on)| on.then_some(page))
    .collect()
}

/// What a page's tab counts: what it shows, and of how many when the search or the filters narrow it.
pub fn count(shown: usize, all: usize) -> String {
    match shown == all {
        true => shown.to_string(),
        false => format!("{shown}/{all}"),
    }
}

/// How much time the Time page shows at once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Scale {
    /// One day.
    Day,
    /// A week, from Monday.
    #[default]
    Week,
    /// A month, a column a week.
    Month,
}

/// The first and last day a scale shows around a day.
pub fn span(of: Day, scale: Scale) -> (Day, Day) {
    match scale {
        Scale::Day => (of, of),
        Scale::Week => {
            let monday = of.plus(-of.since_monday());
            (monday, monday.plus(6))
        }
        Scale::Month => (of.in_month(1, 0), of.in_month(31, 0)),
    }
}

/// The day a step before (`by` < 0) or after the span of `of` shows.
pub fn step(of: Day, scale: Scale, by: i64) -> Day {
    match scale {
        Scale::Day => of.plus(by),
        Scale::Week => of.plus(7 * by),
        Scale::Month => of.in_month(1, by),
    }
}

/// One line of the grid: a task, its minutes in each column, and in all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The task; 0 for the total.
    pub number: u64,
    /// Its title.
    pub title: String,
    /// Its minutes in each column.
    pub minutes: Vec<u64>,
    /// Its minutes in all.
    pub all: u64,
}

/// The time a span took: its columns, a line a task, and the total.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grid {
    /// Each column's first and last day: a day each, or a week each in a month.
    pub columns: Vec<(Day, Day)>,
    /// A line a task, in the order the timesheet first names it.
    pub lines: Vec<Line>,
    /// The total of each column.
    pub total: Line,
}

/// The grid of a timesheet answer over a span, at a scale.
pub fn grid(sheet: &J, scale: Scale, (from, until): (Day, Day)) -> Grid {
    let mut columns = vec![];
    let mut d = from;
    while from.days_until(d) <= from.days_until(until) {
        let end = match scale {
            Scale::Month => d.plus(6 - d.since_monday()),
            _ => d,
        };
        let end = if d.days_until(end) > d.days_until(until) {
            until
        } else {
            end
        };
        columns.push((d, end));
        d = end.plus(1);
    }
    let at = |day: Day| {
        columns
            .iter()
            .position(|(a, b)| a.days_until(day) >= 0 && day.days_until(*b) >= 0)
    };
    let mut lines: Vec<Line> = vec![];
    let days = sheet["days"].as_array().into_iter().flatten();
    for day in days {
        let Some(c) = day["day"].as_str().and_then(Day::parse).and_then(at) else {
            continue;
        };
        for t in day["tasks"].as_array().into_iter().flatten() {
            let number = t["number"].as_u64().unwrap_or_default();
            let minutes = t["minutes"].as_u64().unwrap_or_default();
            let at = match lines.iter().position(|l| l.number == number) {
                Some(at) => at,
                None => {
                    lines.push(Line {
                        number,
                        title: t["title"].as_str().unwrap_or_default().to_string(),
                        minutes: vec![0; columns.len()],
                        all: 0,
                    });
                    lines.len() - 1
                }
            };
            lines[at].minutes[c] += minutes;
            lines[at].all += minutes;
        }
    }
    let total = Line {
        number: 0,
        title: String::new(),
        minutes: (0..columns.len())
            .map(|c| lines.iter().map(|l| l.minutes[c]).sum())
            .collect(),
        all: lines.iter().map(|l| l.all).sum(),
    };
    Grid {
        columns,
        lines,
        total,
    }
}

/// Minutes as cairn writes a length: `2h10m`, nothing for none.
pub fn said(minutes: u64) -> String {
    write_seconds(minutes * 60)
}

/// One series as the Series page lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesRow {
    /// Its number.
    pub number: u64,
    /// Its title.
    pub title: String,
    /// active or stopped.
    pub state: String,
    /// Its rule and the next day it makes a task.
    pub says: String,
}

/// The series of a `series.list` answer, as the page lists them.
pub fn series(list: &J, lang: Lang) -> Vec<SeriesRow> {
    let s = |j: &J, k: &str| j[k].as_str().unwrap_or_default().to_string();
    list["series"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| {
            let next = x["next"][0].as_str().filter(|_| x["state"] == "active");
            let next = next.unwrap_or("—");
            let next = cairn_text::message_in(lang, "desktop-series-next", &[("day", next)])
                .unwrap_or_default();
            SeriesRow {
                number: x["number"].as_u64().unwrap_or_default(),
                title: s(x, "title"),
                state: s(x, "state"),
                says: format!("{} · {next}", s(x, "rule")),
            }
        })
        .collect()
}

/// A line of the Series page's list: the head of a state with its count, or a series.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeriesLine {
    /// The state, active or stopped, and how many series are in it.
    Head(String, usize),
    /// A series.
    Row(SeriesRow),
}

/// The series under their state, active first, each state headed with its count; `kept` is all or one state.
pub fn series_lines(rows: Vec<SeriesRow>, kept: &str) -> Vec<SeriesLine> {
    ["active", "stopped"]
        .into_iter()
        .filter(|state| kept == "all" || kept == *state)
        .flat_map(|state| {
            let in_it: Vec<SeriesRow> = rows.iter().filter(|r| r.state == state).cloned().collect();
            let head = (!in_it.is_empty()).then(|| SeriesLine::Head(state.into(), in_it.len()));
            head.into_iter()
                .chain(in_it.into_iter().map(SeriesLine::Row))
        })
        .collect()
}

/// How many tasks a `series.show` answer made, the deleted ones included.
pub fn made(shown: &J) -> usize {
    occurrences_of(shown)
        .filter(|o| o["is"] != "missed")
        .count()
}

/// The tasks of a `series.show` answer still on the board: number, title and column.
pub fn on_the_board(shown: &J) -> Vec<String> {
    let title = shown["title"].as_str().unwrap_or_default();
    occurrences_of(shown)
        .filter(|o| o["archived"] != true)
        .filter(|o| {
            !matches!(
                o["is"].as_str(),
                Some("done" | "missed" | "skipped" | "deleted")
            )
        })
        .map(|o| {
            format!(
                "#{} {title} — {}",
                o["task"],
                o["is"].as_str().unwrap_or_default()
            )
        })
        .collect()
}

fn occurrences_of(shown: &J) -> impl Iterator<Item = &J> {
    shown["occurrences"].as_array().into_iter().flatten()
}

/// One task's time on a day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spent {
    /// The task.
    pub number: u64,
    /// Its title.
    pub title: String,
    /// Its minutes that day.
    pub minutes: u64,
    /// Whether the task was deleted, its time kept.
    pub deleted: bool,
}

/// A day as the week look shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worked {
    /// The day.
    pub day: Day,
    /// The day written `Mon 16/11`.
    pub head: String,
    /// Its minutes in all.
    pub total: u64,
    /// Its tasks, in the order the timesheet names them.
    pub tasks: Vec<Spent>,
    /// What falls on it when it is to come: deadlines first, then occurrences.
    pub ahead: Vec<Ahead>,
}

/// A deadline or an occurrence that falls on a day to come.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ahead {
    /// The task whose deadline it is; none for an occurrence still to make.
    pub number: Option<u64>,
    /// Its title.
    pub title: String,
    /// Its hour, empty for none.
    pub hour: String,
}

/// A timesheet answer with only the tasks kept, each day's minutes counted again.
pub fn narrowed(sheet: &J, kept: &[u64]) -> J {
    let mut out = sheet.clone();
    for day in out["days"].as_array_mut().into_iter().flatten() {
        let tasks: Vec<J> = day["tasks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|t| t["number"].as_u64().is_some_and(|n| kept.contains(&n)))
            .cloned()
            .collect();
        let minutes: u64 = tasks.iter().filter_map(|t| t["minutes"].as_u64()).sum();
        day["minutes"] = minutes.into();
        day["tasks"] = tasks.into();
    }
    out
}

/// Each day from the first to the last, with the time a timesheet answer gives it.
pub fn worked(sheet: &J, (from, until): (Day, Day)) -> Vec<Worked> {
    let days = sheet["days"].as_array().cloned().unwrap_or_default();
    (0..=from.days_until(until))
        .map(|i| from.plus(i))
        .map(|d| {
            let on = days
                .iter()
                .find(|j| j["day"].as_str().and_then(Day::parse) == Some(d));
            let (_, m, n) = d.ymd();
            let coming = sheet["coming"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|j| j["day"].as_str().and_then(Day::parse) == Some(d));
            let each = |key: &str, number: bool| {
                coming
                    .and_then(|j| j[key].as_array())
                    .into_iter()
                    .flatten()
                    .map(move |a| Ahead {
                        number: a["number"].as_u64().filter(|_| number),
                        title: a["title"].as_str().unwrap_or_default().to_string(),
                        hour: a["hour"].as_str().unwrap_or_default().to_string(),
                    })
            };
            let name = d.long().split(' ').next().unwrap_or_default().to_string();
            Worked {
                day: d,
                head: format!("{name} {n:02}/{m:02}"),
                total: on.and_then(|j| j["minutes"].as_u64()).unwrap_or_default(),
                tasks: on
                    .and_then(|j| j["tasks"].as_array())
                    .into_iter()
                    .flatten()
                    .map(|t| Spent {
                        number: t["number"].as_u64().unwrap_or_default(),
                        title: t["title"].as_str().unwrap_or_default().to_string(),
                        minutes: t["minutes"].as_u64().unwrap_or_default(),
                        deleted: t["deleted"] == true,
                    })
                    .collect(),
                ahead: each("deadlines", true)
                    .chain(each("occurrences", false))
                    .collect(),
            }
        })
        .collect()
}

/// The six weeks a month is drawn on, from the Monday of its first week.
pub fn calendar(of: Day) -> (Day, Day) {
    let first = of.in_month(1, 0);
    let monday = first.plus(-first.since_monday());
    (monday, monday.plus(41))
}

/// How many of `n` tasks a cell with room for `room` lines names, and how many more it counts on its last line.
pub fn cut(n: usize, room: usize) -> (usize, usize) {
    match n > room {
        true => (room.saturating_sub(1), n - room.saturating_sub(1)),
        false => (n, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_tab_counts_what_it_shows_and_of_how_many_when_narrowed() {
        let cases = [
            ((62, 62), "62"),
            ((5, 62), "5/62"),
            ((0, 0), "0"),
            ((0, 62), "0/62"),
        ];
        for ((shown, all), said) in cases {
            assert_eq!(count(shown, all), said, "{shown} of {all}");
        }
    }

    #[test]
    fn the_pages_shown_follow_the_settings() {
        type Said<'a> = &'a [(&'a str, &'a str)];
        let cases: [(Said, &[&str]); 6] = [
            (&[], &["tasks", "objectives", "time", "agents"]),
            (
                &[("series.on", "true")],
                &["tasks", "objectives", "time", "series", "agents"],
            ),
            (
                &[("pages.time", "hidden")],
                &["tasks", "objectives", "agents"],
            ),
            (
                &[("pages.tasks", "false"), ("pages.time", "off")],
                &["objectives", "agents"],
            ),
            (
                &[("pages.objectives", "false")],
                &["tasks", "time", "agents"],
            ),
            (
                &[("pages.agents", "false")],
                &["tasks", "objectives", "time"],
            ),
        ];
        for (set, want) in cases {
            let said = |k: &str| set.iter().find(|(n, _)| *n == k).map_or("", |(_, v)| *v);
            assert_eq!(shown(said), want, "{set:?}");
        }
    }

    fn day(s: &str) -> Day {
        Day::parse(s).unwrap()
    }

    #[test]
    fn a_scale_spans_a_day_a_week_from_monday_or_a_month_and_steps_by_it() {
        let wed = day("2026-11-18");
        let cases = [
            (Scale::Day, ("2026-11-18", "2026-11-18"), "2026-11-17"),
            (Scale::Week, ("2026-11-16", "2026-11-22"), "2026-11-11"),
            (Scale::Month, ("2026-11-01", "2026-11-30"), "2026-10-01"),
        ];
        for (scale, (a, b), before) in cases {
            assert_eq!(span(wed, scale), (day(a), day(b)));
            assert_eq!(step(wed, scale, -1), day(before));
        }
    }

    #[test]
    fn the_grid_sums_each_task_by_column_and_in_all() {
        let sheet = json!({"days": [
            {"day": "2026-11-16", "minutes": 130, "tasks": [
                {"number": 1, "title": "Spec", "minutes": 120}, {"number": 72, "title": "Plants", "minutes": 10}]},
            {"day": "2026-11-17", "minutes": 90, "tasks": [{"number": 1, "title": "Spec", "minutes": 90}]},
            {"day": "2026-11-30", "minutes": 5, "tasks": [{"number": 1, "title": "Spec", "minutes": 5}]}
        ]});
        let week = grid(&sheet, Scale::Week, span(day("2026-11-18"), Scale::Week));
        assert_eq!(week.columns.len(), 7);
        assert_eq!(week.lines[0].minutes[..2], [120, 90]);
        assert_eq!((week.lines[0].all, week.lines[1].number), (210, 72));
        assert_eq!((week.total.minutes[0], week.total.all), (130, 220));
        let month = grid(&sheet, Scale::Month, span(day("2026-11-18"), Scale::Month));
        assert_eq!(month.columns[0], (day("2026-11-01"), day("2026-11-01")));
        assert_eq!(month.columns.len(), 6);
        assert_eq!(month.lines[0].minutes[2..], [0, 210, 0, 5]);
        assert_eq!(said(130), "2h10m");
    }

    #[test]
    fn the_week_look_gives_each_day_its_head_its_total_and_its_tasks() {
        let sheet = json!({"days": [
            {"day": "2026-11-16", "minutes": 130, "tasks": [
                {"number": 1, "title": "Spec", "minutes": 120}, {"number": 72, "title": "Plants", "minutes": 10, "deleted": true}]},
            {"day": "2026-11-18", "minutes": 90, "tasks": [{"number": 1, "title": "Spec", "minutes": 90}]}
        ]});
        let days = worked(&sheet, span(day("2026-11-18"), Scale::Week));
        assert!(days[0].tasks[1].deleted && !days[0].tasks[0].deleted);
        assert_eq!(days.len(), 7);
        assert_eq!((days[0].head.as_str(), days[0].total), ("Mon 16/11", 130));
        assert_eq!(days[0].tasks[1].number, 72);
        assert_eq!((days[1].total, days[1].tasks.len()), (0, 0));
        assert_eq!(days[2].tasks[0].minutes, 90);
        assert_eq!(days[6].head, "Sun 22/11");
        assert_eq!(
            calendar(day("2026-11-18")),
            (day("2026-10-26"), day("2026-12-06"))
        );
        let coming = json!({"days": [], "coming": [{"day": "2026-11-20",
            "deadlines": [{"number": 4, "title": "Invoice", "hour": "14:00"}],
            "occurrences": [{"series": 2, "title": "Stand-up", "hour": "10:30"}]}]});
        let days = worked(&coming, span(day("2026-11-18"), Scale::Week));
        assert_eq!(
            days[4].ahead,
            vec![
                Ahead {
                    number: Some(4),
                    title: "Invoice".into(),
                    hour: "14:00".into()
                },
                Ahead {
                    number: None,
                    title: "Stand-up".into(),
                    hour: "10:30".into()
                },
            ]
        );
        assert!(days[3].ahead.is_empty());
        let cases = [((3, 4), (3, 0)), ((4, 4), (4, 0)), ((6, 4), (3, 3))];
        for ((n, room), want) in cases {
            assert_eq!(cut(n, room), want, "{n} in {room}");
        }
    }

    #[test]
    fn a_series_says_its_rule_and_its_next_day_while_active() {
        let list = json!({"series": [
            {"number": 3, "title": "Water", "state": "active", "rule": "every 10 days", "next": ["2026-11-28"]},
            {"number": 4, "title": "Gutters", "state": "stopped", "rule": "every 6 months", "next": ["2027-01-01"]}
        ]});
        let rows = series(&list, Lang::En);
        assert_eq!(rows[0].says, "every 10 days · next 2026-11-28");
        assert_eq!(rows[1].says, "every 6 months · next —");
        assert_eq!(rows[1].state, "stopped");
    }

    #[test]
    fn the_series_are_listed_under_their_state_with_a_count_and_narrowed_to_one() {
        let rows = |states: &[&str]| -> Vec<SeriesRow> {
            states
                .iter()
                .enumerate()
                .map(|(i, s)| SeriesRow {
                    number: i as u64 + 1,
                    title: format!("s{}", i + 1),
                    state: s.to_string(),
                    says: String::new(),
                })
                .collect()
        };
        let read = |lines: Vec<SeriesLine>| -> Vec<String> {
            lines
                .into_iter()
                .map(|l| match l {
                    SeriesLine::Head(state, n) => format!("{state} {n}"),
                    SeriesLine::Row(r) => r.title,
                })
                .collect()
        };
        let cases = [
            (
                vec!["active", "stopped", "active"],
                "all",
                vec!["active 2", "s1", "s3", "stopped 1", "s2"],
            ),
            (
                vec!["active", "stopped"],
                "stopped",
                vec!["stopped 1", "s2"],
            ),
            (vec!["active"], "all", vec!["active 1", "s1"]),
            (vec![], "all", vec![]),
        ];
        for (states, kept, want) in cases {
            assert_eq!(
                read(series_lines(rows(&states), kept)),
                want,
                "{states:?} {kept}"
            );
        }
    }

    #[test]
    fn a_series_says_what_it_did_and_what_is_on_the_board() {
        let shown = json!({"title": "Stand-up", "done": 3, "skipped": 1, "missed": 2,
            "occurrences": [
                {"day": "2026-12-04", "task": 9, "is": "todo", "archived": false},
                {"day": "2026-12-03", "task": 8, "is": "done", "archived": false},
                {"day": "2026-12-02", "task": 0, "is": "missed", "archived": false},
                {"day": "2026-12-01", "task": 7, "is": "skipped", "archived": true},
                {"day": "2026-11-30", "task": 0, "is": "deleted", "archived": false}]});
        assert_eq!(made(&shown), 4);
        assert_eq!(on_the_board(&shown), vec!["#9 Stand-up — todo"]);
    }

    #[test]
    fn a_sheet_narrowed_keeps_the_tasks_kept_and_its_totals_follow() {
        let sheet = json!({"days": [
            {"day": "2026-09-29", "minutes": 180, "tasks": [
                {"number": 1, "title": "Write", "minutes": 60},
                {"number": 2, "title": "Review", "minutes": 120}]},
            {"day": "2026-09-30", "minutes": 30, "tasks": [
                {"number": 2, "title": "Review", "minutes": 30}]}]});
        let cases = [
            ("one kept", vec![1], vec![(60, vec![1]), (0, vec![])]),
            (
                "both kept",
                vec![1, 2],
                vec![(180, vec![1, 2]), (30, vec![2])],
            ),
            ("none kept", vec![], vec![(0, vec![]), (0, vec![])]),
        ];
        for (what, kept, want) in cases {
            let n = narrowed(&sheet, &kept);
            let got: Vec<(u64, Vec<u64>)> = n["days"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|d| {
                    (
                        d["minutes"].as_u64().unwrap_or_default(),
                        d["tasks"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|t| t["number"].as_u64())
                            .collect(),
                    )
                })
                .collect();
            assert_eq!(got, want, "{what}");
        }
    }
}
