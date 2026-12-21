//! The keys of the window: what each chord does, where it works, how it is drawn, and the palette made from them.

use crate::card::{COLUMNS, Card, STALLED};
use crate::screen::Screen;
use cairn_core::input::filter;
pub use cairn_text::Lang;

/// One key of the map: the chords that press it, what it does, and where it is listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    /// The chords, as [`chord`] writes a press: `cmd+k`, `shift+left`, `g t`.
    pub chords: &'static [&'static str],
    /// How the help and the palette draw it.
    pub caps: &'static str,
    /// What it does.
    pub does: &'static str,
    /// Its group in the help: walk, carry, act, board, window.
    pub group: &'static str,
}

const fn key(
    chords: &'static [&'static str],
    caps: &'static str,
    does: &'static str,
    group: &'static str,
) -> Key {
    Key {
        chords,
        caps,
        does,
        group,
    }
}

/// Every key, in the order the help lists them.
pub const KEYS: &[Key] = &[
    key(&["left", "right", "up", "down"], "←→↑↓", "walk", "walk"),
    key(&["tab", "shift+tab"], "tab ⇧tab", "page", "walk"),
    key(&["g t"], "g t", "tasks", "walk"),
    key(&["g o"], "g o", "objectives", "walk"),
    key(&["g i"], "g i", "time", "walk"),
    key(&["g a"], "g a", "agents", "walk"),
    key(
        &["shift+left", "shift+right", "shift+up", "shift+down"],
        "⇧←→↑↓",
        "carry",
        "carry",
    ),
    key(&["return", "e"], "⏎", "open", "act"),
    key(&["m"], "m", "move", "act"),
    key(&["p"], "p", "priority", "act"),
    key(&["l"], "l", "labels", "act"),
    key(&["t"], "t", "deadline", "act"),
    key(&["f"], "f", "focus", "act"),
    key(&["o"], "o", "linked", "act"),
    key(&["i"], "i", "tip", "act"),
    key(&["x"], "x", "archive", "act"),
    key(&["shift+x"], "⇧X", "archive-column", "act"),
    key(&["shift+c"], "⇧C", "start-session", "act"),
    key(&["r e"], "r e", "its-series", "act"),
    key(&["r s"], "r s", "skip-one", "act"),
    key(&["r x"], "r x", "stop-series", "act"),
    key(&["r r"], "r r", "resume-series", "act"),
    key(&["cmd+backspace", "delete"], "⌘⌫", "delete", "act"),
    key(&["escape"], "esc", "let-go", "act"),
    key(&["1"], "1", "day", "time"),
    key(&["2"], "2", "week", "time"),
    key(&["3"], "3", "month", "time"),
    key(&["cmd+n"], "⌘N", "new", "board"),
    key(&["/", "cmd+f"], "/", "search", "board"),
    key(&["shift+f"], "⇧F", "filter", "board"),
    key(&["backspace"], "⌫", "unfilter", "board"),
    key(&["shift+a"], "⇧A", "archived", "board"),
    key(
        &[
            "cmd+1", "cmd+2", "cmd+3", "cmd+4", "cmd+5", "cmd+6", "cmd+7", "cmd+8", "cmd+9",
        ],
        "⌘1…9",
        "view",
        "board",
    ),
    key(&["cmd+0"], "⌘0", "whole", "board"),
    key(&[], "", "views", "window"),
    key(&["cmd+shift+o"], "⌘⇧O", "workspaces", "window"),
    key(
        &[
            "cmd+shift+1",
            "cmd+shift+2",
            "cmd+shift+3",
            "cmd+shift+4",
            "cmd+shift+5",
            "cmd+shift+6",
            "cmd+shift+7",
            "cmd+shift+8",
            "cmd+shift+9",
        ],
        "⌘⇧1…9",
        "workspace",
        "window",
    ),
    key(&["shift+l"], "⇧L", "labels-all", "window"),
    key(&["shift+b"], "⇧B", "backups", "window"),
    key(&["shift+t"], "⇧T", "trash", "window"),
    key(&["cmd+z"], "⌘Z", "undo", "window"),
    key(&["cmd+shift+z", "cmd+y"], "⇧⌘Z", "redo", "window"),
    key(&["cmd+b"], "⌘B", "back-up", "window"),
    key(&["cmd+,"], "⌘,", "settings", "window"),
    key(&["cmd+shift+d"], "⌘⇧D", "devices", "window"),
    key(&["cmd+e"], "⌘E", "export", "window"),
    key(&["cmd+o"], "⌘O", "import", "window"),
    key(&[], "", "reset-sizes", "window"),
    key(&["cmd+k"], "⌘K", "palette", "window"),
    key(&["?"], "?", "help", "window"),
    key(&["cmd+w"], "⌘W", "hide", "window"),
    key(&["cmd+q"], "⌘Q", "quit", "window"),
];

/// A press as the map writes it: `cmd+` then `shift+` then the key; ⇧ is left out of a sign it types, and ⌘⇧ with a figure's sign reads the figure.
pub fn chord(key: &str, cmd: bool, shift: bool) -> String {
    let figure = "!@#$%^&*(".find(key).filter(|_| cmd && shift);
    let key = match figure {
        Some(at) => (at + 1).to_string(),
        None => key.to_lowercase(),
    };
    let named = key.chars().count() > 1 || key.chars().all(char::is_alphanumeric);
    format!(
        "{}{}{key}",
        if cmd { "cmd+" } else { "" },
        if shift && named { "shift+" } else { "" }
    )
}

/// The key a chord presses; off the board, only the window's keys and the search.
pub fn find(chord: &str, page: &str) -> Option<&'static Key> {
    KEYS.iter()
        .filter(|k| {
            (page == "tasks" && k.group != "time")
                || k.group == "window"
                || (page == "time" && k.group == "time")
                || matches!(
                    k.does,
                    "page" | "tasks" | "objectives" | "time" | "agents" | "search"
                )
        })
        .find(|k| k.chords.contains(&chord))
}

/// Whether a chord starts a longer one, as `g` starts `g t`.
pub fn starts(chord: &str) -> bool {
    let first = format!("{chord} ");
    KEYS.iter()
        .any(|k| k.chords.iter().any(|c| c.starts_with(&first)))
}

fn say(lang: Lang, id: &str, args: &[(&str, &str)]) -> String {
    cairn_text::message_in(lang, id, args).unwrap_or_default()
}

/// What a deletion of several cards names first, one line each: the steps that go with one, a card left that waits on one, the focus.
pub fn flags(cards: &[Card], focus: &[u64], numbers: &[u64], lang: Lang) -> Vec<(u64, String)> {
    let mut said = vec![];
    for n in numbers {
        let Some(c) = cards.iter().find(|c| c.number == *n) else {
            continue;
        };
        let mut flag = |id: &str, args: &[(&str, &str)]| {
            said.push((*n, format!("#{n}  {} — {}", c.title, say(lang, id, args))));
        };
        let steps = c.progress.map_or(c.steps.len(), |(_, all)| all);
        if steps > 0 {
            flag("desktop-flag-steps", &[("count", &steps.to_string())]);
        }
        for w in cards
            .iter()
            .filter(|w| w.blocked_by.contains(n) && !numbers.contains(&w.number))
        {
            flag("desktop-flag-waits", &[("task", &w.number.to_string())]);
        }
        if focus.contains(n) {
            flag("desktop-flag-focus", &[]);
        }
    }
    said
}

/// What a key does, in the person's language.
pub fn said(k: &Key, lang: Lang) -> String {
    say(lang, &format!("desktop-does-{}", k.does), &[])
}

/// The help: each group's title, then its keys drawn and said.
pub fn help(lang: Lang) -> Vec<(String, Vec<(&'static str, String)>)> {
    let mut groups: Vec<(&str, Vec<(&'static str, String)>)> = vec![];
    for k in KEYS.iter().filter(|k| !k.chords.is_empty()) {
        let line = (k.caps, said(k, lang));
        match groups.iter_mut().find(|(g, _)| *g == k.group) {
            Some((_, lines)) => lines.push(line),
            None => groups.push((k.group, vec![line])),
        }
    }
    groups
        .into_iter()
        .map(|(g, lines)| (say(lang, &format!("desktop-keys-{g}"), &[]), lines))
        .collect()
}

/// The column of each help group, in reading order, so the tallest column is as short as it can be.
pub fn spread(heights: &[usize], columns: usize) -> Vec<usize> {
    let n = heights.len();
    let sum = |a: usize, b: usize| heights[a..b].iter().sum::<usize>();
    // tallest[j][i]: the least tallest column for the first i groups in j columns; cut[j][i]: where the last one starts.
    let mut tallest = vec![vec![usize::MAX; n + 1]; columns + 1];
    let mut cut = vec![vec![0; n + 1]; columns + 1];
    tallest[0][0] = 0;
    for j in 1..=columns {
        for i in 0..=n {
            for k in 0..=i {
                let t = tallest[j - 1][k].max(sum(k, i));
                if tallest[j - 1][k] != usize::MAX && t <= tallest[j][i] {
                    (tallest[j][i], cut[j][i]) = (t, k);
                }
            }
        }
    }
    let mut column = vec![0; n];
    let mut i = n;
    for j in (1..=columns).rev() {
        let k = cut[j][i];
        column[k..i].fill(j - 1);
        i = k;
    }
    column
}

/// One line of the palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Its group: actions, tasks, objectives.
    pub group: &'static str,
    /// What it says.
    pub said: String,
    /// The key that does the same, drawn.
    pub caps: &'static str,
    /// What choosing it does: a key's `does`, `open:42`, `objective:6`, `move:todo`, `priority:high`, `new`.
    pub does: String,
}

/// What the palette waits for after an action that needs a value: a column, a priority, or a title.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Waiting {
    /// An action, a number or a title.
    #[default]
    Nothing,
    /// The column to move to.
    Column,
    /// The priority to set.
    Priority,
    /// The title of a new task.
    Title,
    /// A search: what is typed narrows the board.
    Search,
    /// Why the tasks taken are dropped; not required.
    Reason,
}

const AT_MOST: usize = 5;

/// The lines of the menu a right click opens, said and done: a card's, or the board's where there is no card.
pub fn menu(card: Option<&Card>, lang: Lang) -> Vec<(String, &'static str)> {
    let does: Vec<(&str, &'static str)> = match card {
        Some(c) => {
            let focus = if c.in_focus {
                ("unfocus", "unfocus")
            } else {
                ("focus", "focus")
            };
            let skip = (c.series != 0).then_some(("skip-one", "skip-one"));
            [
                ("open", "open"),
                ("linked", "linked"),
                ("move", "move"),
                ("priority", "priority"),
                ("labels", "labels"),
                ("archive", "archive"),
                focus,
            ]
            .into_iter()
            .chain(skip)
            .chain([
                match c.dropped {
                    Some(_) => ("undrop", "undrop"),
                    None => ("drop", "drop"),
                },
                ("delete", "delete"),
            ])
            .collect()
        }
        None => [
            "new",
            "search",
            "archived",
            "help",
            "back-up",
            "backups",
            "trash",
            "labels-all",
            "export",
            "import",
        ]
        .into_iter()
        .map(|d| (d, d))
        .collect(),
    };
    does.into_iter()
        .map(|(id, d)| (say(lang, &format!("desktop-menu-{id}"), &[]), d))
        .collect()
}

fn every_column() -> Vec<&'static str> {
    [&COLUMNS[..3], STALLED.as_slice(), &COLUMNS[3..]].concat()
}

/// The filter keys, or a key's values, that complete the last word of a search.
fn completions(typed: &str, cards: &[Card]) -> Vec<Row> {
    let (before, last) = typed.rsplit_once(' ').unwrap_or(("", typed));
    let before = if before.is_empty() {
        String::new()
    } else {
        format!("{before} ")
    };
    let row = |done: String| Row {
        group: "search",
        said: done.trim_end().to_string(),
        caps: "",
        does: format!("complete:{before}{done}"),
    };
    let Some((key, part)) = last.split_once(':') else {
        if last.len() < 2 {
            return vec![];
        }
        return filter::keys("task.list")
            .into_iter()
            .filter(|(k, _)| k.starts_with(last) && *k != last)
            .map(|(k, flag)| {
                row(if flag {
                    format!("{k} ")
                } else {
                    format!("{k}:")
                })
            })
            .collect();
    };
    let labels: Vec<&str> = cards
        .iter()
        .flat_map(|c| c.labels.iter().map(String::as_str))
        .collect();
    let values: Vec<&str> = match key {
        "column" => every_column(),
        "priority" => vec!["low", "normal", "high", "critical"],
        "label" => labels,
        _ => vec![],
    };
    let mut seen = vec![];
    values
        .into_iter()
        .filter(|v| v.starts_with(part) && *v != part)
        .filter(|v| {
            let new = !seen.contains(v);
            seen.push(v);
            new
        })
        .map(|v| row(format!("{key}:{v} ")))
        .collect()
}

/// The value a waiting action takes at once: the one row whose words start with what is typed.
pub fn at_once(waiting: Waiting, typed: &str, rows: &[Row]) -> Option<String> {
    let typed = typed.trim().to_lowercase();
    let mut fits = rows
        .iter()
        .filter(|r| r.said.to_lowercase().starts_with(&typed));
    match (waiting, fits.next(), fits.next()) {
        (Waiting::Column | Waiting::Priority, Some(r), None) if !typed.is_empty() => {
            Some(r.does.clone())
        }
        _ => None,
    }
}

/// The palette's lines for what is typed: an action of the moment, a task or an objective; or the values a waiting action takes.
pub fn palette(
    typed: &str,
    waiting: Waiting,
    cards: &[Card],
    objectives: &[(u64, String)],
    chosen: Option<u64>,
    lang: Lang,
) -> Vec<Row> {
    let words: Vec<String> = typed.split_whitespace().map(str::to_lowercase).collect();
    let holds = |t: &str| {
        let t = t.to_lowercase();
        words.iter().all(|w| t.contains(w.as_str()))
    };
    let value = |does: &str, v: &str| Row {
        group: "actions",
        said: v.to_string(),
        caps: "",
        does: format!("{does}:{v}"),
    };
    let values = |does: &str, all: &[&str]| -> Vec<Row> {
        all.iter()
            .filter(|v| holds(v))
            .map(|v| value(does, v))
            .collect()
    };
    match waiting {
        Waiting::Column => {
            let own = cards
                .iter()
                .find(|c| Some(c.number) == chosen)
                .map(|c| c.column.as_str());
            let columns: Vec<&str> = every_column()
                .into_iter()
                .filter(|c| Some(*c) != own)
                .collect();
            return values("move", &columns);
        }
        Waiting::Priority => return values("priority", &["low", "normal", "high", "critical"]),
        Waiting::Title if typed.trim().is_empty() => return vec![],
        Waiting::Title => {
            return vec![Row {
                group: "actions",
                said: say(lang, "desktop-palette-make", &[("title", typed.trim())]),
                caps: "⏎",
                does: "new".into(),
            }];
        }
        Waiting::Reason => {
            return vec![Row {
                group: "actions",
                said: say(
                    lang,
                    "desktop-palette-drop",
                    &[(
                        "reason",
                        Some(typed.trim())
                            .filter(|t| !t.is_empty())
                            .unwrap_or("none"),
                    )],
                ),
                caps: "⏎",
                does: "drop".into(),
            }];
        }
        Waiting::Nothing | Waiting::Search => {}
    }
    let mut rows = vec![];
    let named = typed
        .trim()
        .get(..9)
        .filter(|h| h.eq_ignore_ascii_case("view new "));
    if let Some(name) = named.and_then(|_| typed.trim().get(9..)) {
        rows.push(Row {
            group: "actions",
            said: say(lang, "desktop-palette-keep-view", &[("name", name.trim())]),
            caps: "⏎",
            does: format!("keep-view:{}", name.trim()),
        });
    }
    let number = typed.trim().trim_start_matches('#').parse::<u64>().ok();
    if let Some(c) = number.and_then(|n| cards.iter().find(|c| c.number == n)) {
        rows.push(Row {
            group: "tasks",
            said: say(
                lang,
                "desktop-palette-open",
                &[("task", &format!("#{}", c.number)), ("title", &c.title)],
            ),
            caps: "",
            does: format!("open:{}", c.number),
        });
    }
    if waiting == Waiting::Search && !typed.ends_with(' ') {
        rows.extend(completions(typed, cards));
    }
    if waiting == Waiting::Search && !words.is_empty() {
        rows.push(Row {
            group: "search",
            said: say(
                lang,
                "desktop-palette-keep-search",
                &[("sought", typed.trim())],
            ),
            caps: "⏎",
            does: format!("search:{}", typed.trim()),
        });
    }
    let offered = KEYS
        .iter()
        .filter(|_| waiting == Waiting::Nothing)
        .filter(|k| !matches!(k.does, "walk" | "carry" | "let-go" | "page" | "palette"))
        .filter(|k| chosen.is_some() || k.group != "act");
    rows.extend(offered.filter_map(|k| {
        let said = said(k, lang);
        holds(&said).then_some(Row {
            group: "actions",
            said,
            caps: k.caps,
            does: k.does.to_string(),
        })
    }));
    if words.is_empty() {
        return rows;
    }
    let named = words
        .iter()
        .find_map(|w| w.strip_prefix('#')?.parse::<u64>().ok())
        .filter(|n| cards.iter().any(|c| c.number == *n));
    if let (Some(n), Waiting::Nothing) = (named.or(chosen), waiting) {
        let task = format!("#{n}");
        let columns = every_column();
        let commands = [
            ("column", "move", columns.as_slice()),
            (
                "priority",
                "priority",
                ["low", "normal", "high", "critical"].as_slice(),
            ),
        ];
        for (field, id, values) in commands {
            let bare = say(
                lang,
                &format!("desktop-palette-{id}-bare"),
                &[("task", &task)],
            );
            if holds(&bare) {
                continue;
            }
            for v in values {
                let said = say(
                    lang,
                    &format!("desktop-palette-{id}-to"),
                    &[("task", &task), ("value", v)],
                );
                if holds(&said) {
                    rows.push(Row {
                        group: "actions",
                        said,
                        caps: "",
                        does: format!("edit:{n}:{field}:{v}"),
                    });
                }
            }
        }
    }
    let found = cards
        .iter()
        .filter(|c| Some(c.number) != number && holds(&c.title))
        .take(AT_MOST);
    rows.extend(found.map(|c| Row {
        group: "tasks",
        said: format!("#{}  {}", c.number, c.title),
        caps: "",
        does: format!("open:{}", c.number),
    }));
    let found = objectives.iter().filter(|(_, t)| holds(t)).take(AT_MOST);
    rows.extend(found.map(|(n, t)| Row {
        group: "objectives",
        said: format!("◇{n}  {t}"),
        caps: "",
        does: format!("objective:{n}"),
    }));
    rows
}

/// The key bar for what the screen holds, the title of the chosen card, and whether it comes back, its series stopped: what it says first, then the keys that work.
pub fn bar(
    screen: &Screen,
    title: &str,
    occurrence: Option<bool>,
    lang: Lang,
) -> (String, Vec<(&'static str, &'static str, String)>) {
    let does = |id: &str| say(lang, &format!("desktop-does-{id}"), &[]);
    let line = |caps: &'static str, id: &'static str| (caps, id, does(id));
    if let Some(c) = &screen.carry {
        let lead = say(
            lang,
            "desktop-bar-carrying",
            &[("task", &format!("#{}", c.card))],
        );
        let keys = vec![
            ("← →", "", say(lang, "desktop-bar-column", &[])),
            ("↑ ↓", "", say(lang, "desktop-bar-place", &[])),
            ("⇧", "", say(lang, "desktop-bar-drop", &[])),
            ("esc", "", say(lang, "desktop-bar-back", &[])),
        ];
        return (lead, keys);
    }
    if screen.gathered.len() > 1 {
        let n = screen.gathered.len().to_string();
        let lead = say(lang, "desktop-bar-gathered", &[("count", &n)]);
        let keys = vec![
            line("m", "move"),
            line("f", "focus"),
            line("x", "archive"),
            line("⌘⌫", "delete"),
            line("esc", "let-go"),
        ];
        return (lead, keys);
    }
    let lead = match screen.chosen.filter(|_| !title.is_empty()) {
        Some(n) => say(
            lang,
            "desktop-bar-chosen",
            &[("task", &format!("#{n}")), ("title", title)],
        ),
        None => say(lang, "desktop-bar-palette", &[]),
    };
    let keys = match screen.chosen {
        Some(_) => {
            let mut keys = vec![
                line("⏎", "open"),
                line("m", "move"),
                line("x", "archive"),
                line("⌘⌫", "delete"),
                line("esc", "let-go"),
            ];
            if let Some(stopped) = occurrence {
                keys.extend([line("r e", "its-series"), line("r s", "skip-one")]);
                keys.push(match stopped {
                    true => line("r r", "resume-series"),
                    false => line("r x", "stop-series"),
                });
            }
            keys
        }
        None => [
            ("⌘N", "new"),
            ("/", "search"),
            ("⇧F", "filter"),
            ("⇧A", "archived"),
            ("?", "help"),
            ("⌘E", "export"),
            ("⌘O", "import"),
        ]
        .into_iter()
        .map(|(caps, id)| (caps, id, say(lang, &format!("desktop-offer-{id}"), &[])))
        .collect(),
    };
    (lead, keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::Carry;

    #[test]
    fn the_help_groups_spread_in_reading_order_so_no_column_is_much_taller() {
        let groups = [8, 3, 19, 5, 9, 17];
        assert_eq!(spread(&groups, 4), [0, 0, 1, 2, 2, 3]);
        assert_eq!(spread(&groups, 3), [0, 0, 1, 1, 2, 2]);
        assert_eq!(spread(&[4, 4], 3), [0, 1]);
    }

    #[test]
    fn several_deleted_name_what_goes_with_them_first() {
        let card = |v: serde_json::Value| Card::of(&v);
        let cards = [
            card(
                serde_json::json!({"number": 1, "title": "Ship it", "steps": [{"title": "a", "done": false}]}),
            ),
            card(serde_json::json!({"number": 2, "title": "Other"})),
            card(serde_json::json!({"number": 3, "title": "Later", "blocked_by": [2]})),
            card(serde_json::json!({"number": 4, "title": "Now"})),
        ];
        assert_eq!(
            flags(&cards, &[4], &[1, 2, 4], Lang::En),
            [
                (1, "#1  Ship it — its 1 step goes with it".to_string()),
                (2, "#2  Other — task 3 waits on it".to_string()),
                (4, "#4  Now — it is in focus".to_string()),
            ]
        );
        assert!(flags(&cards, &[], &[2, 3], Lang::En).is_empty());
    }

    #[test]
    fn a_right_click_offers_what_can_be_done_to_what_is_under_it() {
        let said = |card: Option<&Card>| -> Vec<String> {
            menu(card, Lang::En).into_iter().map(|(s, _)| s).collect()
        };
        let card = Card {
            number: 1,
            ..Card::default()
        };
        assert_eq!(
            said(Some(&card)),
            [
                "Open",
                "New linked task",
                "Move to…",
                "Priority…",
                "Labels…",
                "Archive",
                "Focus",
                "Drop…",
                "Delete…"
            ]
        );
        let held = Card {
            in_focus: true,
            series: 3,
            ..card
        };
        assert_eq!(
            said(Some(&held))[6..],
            ["Unfocus", "Skip this one", "Drop…", "Delete…"]
        );
        let dropped = Card {
            dropped: Some(String::new()),
            ..Card::default()
        };
        assert!(said(Some(&dropped)).contains(&"Bring back".to_string()));
        assert_eq!(
            said(None),
            [
                "New",
                "Search",
                "Archived",
                "Help",
                "New backup",
                "Backups",
                "Trash",
                "Labels",
                "Export",
                "Import"
            ]
        );
        assert!(
            menu(None, Lang::En)
                .iter()
                .all(|(_, d)| KEYS.iter().any(|k| k.does == *d))
        );
    }

    #[test]
    fn a_press_reads_as_its_chord_and_finds_its_key() {
        let cases = [
            (("k", true, false), "cmd+k", Some("palette")),
            (("K", true, true), "cmd+shift+k", None),
            (("O", true, true), "cmd+shift+o", Some("workspaces")),
            (("#", true, true), "cmd+shift+3", Some("workspace")),
            (("?", false, true), "?", Some("help")),
            (("left", false, true), "shift+left", Some("carry")),
            (("tab", false, true), "shift+tab", Some("page")),
            (("x", false, false), "x", Some("archive")),
            (("X", false, true), "shift+x", Some("archive-column")),
            (("F", false, true), "shift+f", Some("filter")),
            (("A", false, true), "shift+a", Some("archived")),
            (("2", true, false), "cmd+2", Some("view")),
            ((",", true, false), "cmd+,", Some("settings")),
            (("L", false, true), "shift+l", Some("labels-all")),
            (("backspace", true, false), "cmd+backspace", Some("delete")),
            (("f", true, false), "cmd+f", Some("search")),
            (("C", false, true), "shift+c", Some("start-session")),
            (("D", true, true), "cmd+shift+d", Some("devices")),
        ];
        for ((key, cmd, shift), written, does) in cases {
            let c = chord(key, cmd, shift);
            assert_eq!(c, written);
            assert_eq!(find(&c, "tasks").map(|k| k.does), does, "{c}");
        }
        assert!(find("x", "objectives").is_none());
        assert_eq!(find("cmd+k", "objectives").map(|k| k.does), Some("palette"));
        assert_eq!(
            find("shift+tab", "objectives").map(|k| k.does),
            Some("page")
        );
        assert_eq!(
            find("g o", "objectives").map(|k| k.does),
            Some("objectives")
        );
        assert_eq!(find("g a", "objectives").map(|k| k.does), Some("agents"));
        for (c, does) in [
            ("r s", "skip-one"),
            ("r e", "its-series"),
            ("r x", "stop-series"),
            ("r r", "resume-series"),
        ] {
            assert_eq!(find(c, "tasks").map(|k| k.does), Some(does));
        }
        assert!(starts("r"));
        assert!(find("left", "objectives").is_none());
        assert_eq!(find("/", "objectives").map(|k| k.does), Some("search"));
        assert!(starts("g") && !starts("x"));
        assert_eq!(find("g t", "tasks").map(|k| k.does), Some("tasks"));
        assert_eq!(find("2", "time").map(|k| k.does), Some("week"));
        assert!(find("2", "tasks").is_none());
    }

    #[test]
    fn every_key_is_said_once_and_the_help_lists_them_by_group() {
        let mut chords: Vec<&str> = KEYS.iter().flat_map(|k| k.chords.iter().copied()).collect();
        let all = chords.len();
        chords.sort_unstable();
        chords.dedup();
        assert_eq!(chords.len(), all);
        let help = help(Lang::En);
        assert_eq!(help.len(), 6);
        for (title, lines) in &help {
            assert!(!title.is_empty());
            assert!(
                lines
                    .iter()
                    .all(|(caps, said)| !caps.is_empty() && !said.is_empty())
            );
        }
    }

    #[test]
    fn the_palette_finds_an_action_a_number_a_title_and_a_value() {
        let card = |n: u64, t: &str| Card {
            number: n,
            title: t.into(),
            ..Card::default()
        };
        let cards = [
            Card {
                column: "todo".into(),
                ..card(32, "Drag a card between columns")
            },
            card(87, "Move the notes folder"),
        ];
        let objectives = [(6, "Remove friction".to_string())];
        let does = |typed: &str, waiting: Waiting, chosen: Option<u64>| -> Vec<String> {
            palette(typed, waiting, &cards, &objectives, chosen, Lang::En)
                .into_iter()
                .map(|r| r.does)
                .collect()
        };
        assert_eq!(
            does("mov", Waiting::Nothing, Some(32)),
            ["move", "open:87", "objective:6"]
        );
        assert_eq!(
            does("mov", Waiting::Nothing, None),
            ["open:87", "objective:6"]
        );
        assert_eq!(does("87", Waiting::Nothing, None)[0], "open:87");
        assert_eq!(does("friction", Waiting::Nothing, None), ["objective:6"]);
        assert_eq!(does("reset sizes", Waiting::Nothing, None), ["reset-sizes"]);
        assert!(does("", Waiting::Nothing, None).contains(&"new".to_string()));
        assert_eq!(
            does("mov", Waiting::Search, Some(32)),
            ["search:mov", "open:87", "objective:6"]
        );
        assert_eq!(does("87", Waiting::Search, None), ["open:87", "search:87"]);
        assert_eq!(does("#87", Waiting::Search, None)[0], "open:87");
        assert!(does("", Waiting::Search, None).is_empty());
        assert_eq!(does("col", Waiting::Search, None)[0], "complete:column:");
        assert_eq!(
            does("pack du", Waiting::Search, None)[0],
            "complete:pack due:"
        );
        assert_eq!(does("foc", Waiting::Search, None)[0], "complete:focus ");
        assert_eq!(
            does("column:pa", Waiting::Search, None)[0],
            "complete:column:paused "
        );
        assert_eq!(does("pa", Waiting::Column, Some(32)), ["move:paused"]);
        assert_eq!(does("hi", Waiting::Priority, Some(32)), ["priority:high"]);
        assert_eq!(
            does("", Waiting::Column, Some(32)),
            [
                "move:backlog",
                "move:current",
                "move:blocked",
                "move:watching",
                "move:paused",
                "move:done"
            ]
        );
        let rows = |typed: &str| palette(typed, Waiting::Column, &cards, &[], Some(32), Lang::En);
        assert_eq!(
            at_once(Waiting::Column, "d", &rows("d")).as_deref(),
            Some("move:done")
        );
        assert_eq!(at_once(Waiting::Column, "b", &rows("b")), None);
        assert_eq!(at_once(Waiting::Nothing, "87", &rows("87")), None);
        assert_eq!(
            does("view new Urgent", Waiting::Nothing, None)[0],
            "keep-view:Urgent"
        );
        assert_eq!(does("views…", Waiting::Nothing, None), ["views"]);
        assert_eq!(does("whole board", Waiting::Nothing, None), ["whole"]);
        assert_eq!(
            does("move to done", Waiting::Nothing, Some(32))[0],
            "edit:32:column:done"
        );
        assert_eq!(
            does("priority of #87 high", Waiting::Nothing, None)[0],
            "edit:87:priority:high"
        );
        assert!(
            !does("move", Waiting::Nothing, Some(32))
                .iter()
                .any(|d| d.starts_with("edit:"))
        );
        assert_eq!(does("Call", Waiting::Title, None), ["new"]);
        assert!(does(" ", Waiting::Title, None).is_empty());
        assert_eq!(does("", Waiting::Reason, Some(1)), ["drop"]);
        assert_eq!(does("not needed", Waiting::Reason, Some(1)), ["drop"]);
    }

    #[test]
    fn the_key_bar_follows_what_is_held() {
        let mut s = Screen::default();
        let (lead, keys) = bar(&s, "", None, Lang::En);
        assert!(lead.contains("Command"));
        let offered: Vec<(&str, &str, &str)> =
            keys.iter().map(|k| (k.0, k.1, k.2.as_str())).collect();
        assert_eq!(
            offered,
            [
                ("⌘N", "new", "New"),
                ("/", "search", "Search"),
                ("⇧F", "filter", "Filter"),
                ("⇧A", "archived", "Archived"),
                ("?", "help", "Help"),
                ("⌘E", "export", "Export"),
                ("⌘O", "import", "Import"),
            ]
        );
        s.chosen = Some(32);
        assert_eq!(
            bar(&s, "Write the spec", None, Lang::En).0,
            "#32 · Write the spec"
        );
        let does: Vec<&str> = bar(&s, "", None, Lang::En).1.iter().map(|k| k.1).collect();
        assert_eq!(does, ["open", "move", "archive", "delete", "let-go"]);
        assert_eq!(bar(&s, "", None, Lang::En).1[0].2, "edit");
        let caps = |stopped: bool| -> Vec<(&str, String)> {
            bar(&s, "", Some(stopped), Lang::En)
                .1
                .into_iter()
                .map(|k| (k.0, k.2))
                .skip(5)
                .collect()
        };
        assert_eq!(
            caps(false),
            [
                ("r e", "Open the series".into()),
                ("r s", "Skip this one".into()),
                ("r x", "Stop the series".into())
            ]
        );
        assert_eq!(caps(true)[2], ("r r", "Resume the series".into()));
        s.gathered = vec![1, 2];
        assert!(bar(&s, "", None, Lang::En).0.contains('2'));
        s.carry = Some(Carry {
            card: 32,
            run: 0,
            at: 0,
        });
        assert!(bar(&s, "", None, Lang::En).0.contains("#32"));
    }
}
