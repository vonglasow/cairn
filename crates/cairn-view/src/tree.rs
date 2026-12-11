//! The objectives as a tree shows them: each row at its depth, a parent folded unless opened.

use crate::filter::Filters;
use cairn_core::engine::Request;
use cairn_core::input::day::Day;
use serde_json::Value as J;

/// One row of the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The objective's number.
    pub number: u64,
    /// Its title.
    pub title: String,
    /// How deep it is: 0 at the root.
    pub depth: usize,
    /// How many objectives are under it.
    pub kids: usize,
    /// How far along it is, in percent.
    pub percent: u64,
    /// active, reached, abandoned or draft.
    pub state: String,
    /// low, normal, high or urgent.
    pub priority: String,
    /// Its first label, or nothing.
    pub label: String,
    /// Whether it is the last under its parent.
    pub last: bool,
    /// Its parent, 0 at the root.
    pub parent: u64,
}

fn number(o: &J) -> u64 {
    o["number"].as_u64().unwrap_or_default()
}

fn parent(o: &J) -> u64 {
    o["parent"].as_u64().unwrap_or_default()
}

fn text(o: &J, k: &str) -> String {
    o[k].as_str().unwrap_or_default().to_string()
}

fn find(all: &[J], n: u64) -> Option<&J> {
    all.iter().find(|o| number(o) == n)
}

fn under(all: &[J], p: u64) -> Vec<u64> {
    all.iter().filter(|o| parent(o) == p).map(number).collect()
}

/// The rows of objectives in their tree; the objectives under a parent not opened are left out.
pub fn rows(all: &[J], open: &[u64]) -> Vec<Row> {
    let (order, depths) = cairn_text::tree(all);
    let mut out = vec![];
    let mut hidden_under: Option<usize> = None;
    for (o, depth) in order.into_iter().zip(depths) {
        match hidden_under {
            Some(d) if depth > d => continue,
            _ => hidden_under = None,
        }
        let n = number(o);
        let kids = under(all, n).len();
        if kids > 0 && !open.contains(&n) {
            hidden_under = Some(depth);
        }
        out.push(Row {
            number: n,
            title: text(o, "title"),
            depth,
            kids,
            percent: o["progress"]["percent"].as_u64().unwrap_or_default(),
            state: text(o, "state"),
            priority: text(o, "priority"),
            label: o["labels"][0].as_str().unwrap_or_default().to_string(),
            last: under(all, parent(o)).last() == Some(&n),
            parent: parent(o),
        });
    }
    out
}

fn below(all: &[J], n: u64) -> Vec<u64> {
    let mut out = vec![n];
    let mut at = 0;
    while let Some(&p) = out.get(at) {
        out.extend(under(all, p));
        at += 1;
    }
    out
}

fn reaches(all: &[J], o: &J, f: &Filters) -> bool {
    let has = |l: &String| {
        o["labels"]
            .as_array()
            .is_some_and(|a| a.iter().any(|x| x.as_str() == Some(l)))
    };
    text(o, "title")
        .to_lowercase()
        .contains(&f.search.trim().to_lowercase())
        && f.labels.iter().all(has)
        && f.priority
            .as_ref()
            .is_none_or(|p| text(o, "priority") == *p)
        && f.objectives
            .iter()
            .all(|&g| below(all, g).contains(&number(o)))
}

/// The rows the filters keep: each objective they reach, and each parent holding one, said with `true`.
pub fn kept(all: &[J], f: &Filters) -> Vec<(Row, bool)> {
    let every: Vec<u64> = all.iter().map(number).collect();
    let reached = |n: u64| find(all, n).is_some_and(|o| reaches(all, o, f));
    rows(all, &every)
        .into_iter()
        .filter_map(|r| match reached(r.number) {
            true => Some((r, false)),
            false => below(all, r.number)
                .into_iter()
                .skip(1)
                .any(reached)
                .then_some((r, true)),
        })
        .collect()
}

/// Where an objective carried would land.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// At the head of a parent's objectives, or of level one.
    First(Option<u64>),
    /// Behind every objective of a parent.
    Under(u64),
    /// Behind every objective of level one.
    Last,
    /// Directly behind an objective, under its parent.
    After(u64),
}

/// The request that puts objective `n` at a place.
pub fn request(n: u64, place: Place) -> Request {
    let r = Request::new("objective.move").text("number", &n.to_string());
    match place {
        Place::First(p) => r
            .text("parent", &p.map_or("none".into(), |p| p.to_string()))
            .yes("first"),
        Place::Under(p) => r.text("parent", &p.to_string()).yes("last"),
        Place::Last => r.text("parent", "none").yes("last"),
        Place::After(a) => r.text("after", &a.to_string()),
    }
}

/// Where shift with up or down puts objective `n` among its siblings; nothing at an end.
pub fn stepped(all: &[J], n: u64, up: bool) -> Option<Place> {
    let o = find(all, n)?;
    let siblings = under(all, parent(o));
    let at = siblings.iter().position(|s| *s == n)?;
    match (up, at) {
        (true, 0) => None,
        (true, 1) => Some(Place::First(Some(parent(o)).filter(|p| *p > 0))),
        (true, _) => Some(Place::After(siblings[at - 2])),
        (false, _) => siblings.get(at + 1).map(|s| Place::After(*s)),
    }
}

/// The part of a row an objective is let go over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    /// Its top quarter.
    Before,
    /// Its middle half.
    Into,
    /// Its bottom quarter.
    After,
}

/// Where `dragged` lands let go over `over` in `zone`, or below every row; nothing when it stays or is refused.
pub fn dropped(all: &[J], dragged: u64, over: Option<u64>, zone: Zone) -> Option<Place> {
    let carried = find(all, dragged)?;
    let Some(over) = over else {
        let stays = parent(carried) == 0 && under(all, 0).last() == Some(&dragged);
        return (!stays).then_some(Place::Last);
    };
    let target = find(all, over)?;
    if below(all, dragged).contains(&over) {
        return None;
    }
    match zone {
        Zone::Into => return Some(Place::Under(over)),
        Zone::After => return Some(Place::After(over)),
        Zone::Before => {}
    }
    let before = under(all, parent(target))
        .into_iter()
        .filter(|s| *s != dragged)
        .take_while(|s| *s != number(target))
        .last();
    Some(match before {
        Some(b) => Place::After(b),
        None => Place::First(Some(parent(target)).filter(|p| *p > 0)),
    })
}

/// The row and zone the pointer aims at: a part of the row's height from its top, and whether it is left of the row's indent.
pub fn aimed(rows: &[Row], at: usize, part: f32, left: bool) -> (Option<u64>, Zone) {
    let Some(r) = rows.get(at) else {
        return (None, Zone::After);
    };
    match part {
        p if p < 0.25 => (Some(r.number), Zone::Before),
        p if p >= 0.75 && r.depth > 0 && r.last && left => (Some(r.parent), Zone::After),
        p if p >= 0.75 => (Some(r.number), Zone::After),
        _ => (Some(r.number), Zone::Into),
    }
}

fn late(o: &J, today: Day) -> bool {
    let done = matches!(o["state"].as_str(), Some("reached" | "abandoned"));
    let due = Day::parse(o["deadline"].as_str().unwrap_or_default());
    !done && due.is_some_and(|d| d < today)
}

/// The first objective `o` waits on that is not reached.
fn unreached<'a>(all: &'a [J], o: &J) -> Option<&'a J> {
    o["waits_on"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| find(all, n.as_u64()?))
        .find(|w| w["state"] != "reached")
}

/// A sub-objective a folded parent hides that wants seeing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hid {
    /// Its number.
    pub number: u64,
    /// Its title.
    pub title: String,
    /// Its deadline, when it is late.
    pub late: Option<String>,
    /// What it waits on, number and title, when it is not late.
    pub on: (u64, String),
}

/// What a parent hides that wants seeing: the late first, then those waiting on one not reached.
pub fn hidden(all: &[J], n: u64, today: Day) -> Vec<Hid> {
    let subs: Vec<&J> = under(all, n)
        .into_iter()
        .filter_map(|c| find(all, c))
        .filter(|o| !matches!(o["state"].as_str(), Some("reached" | "abandoned")))
        .collect();
    let hid = |o: &J, is_late: bool| Hid {
        number: number(o),
        title: text(o, "title"),
        late: is_late.then(|| text(o, "deadline")),
        on: unreached(all, o)
            .map(|w| (number(w), text(w, "title")))
            .unwrap_or_default(),
    };
    let lates = subs.iter().filter(|o| late(o, today)).map(|o| hid(o, true));
    let waits = subs
        .iter()
        .filter(|o| !late(o, today) && unreached(all, o).is_some())
        .map(|o| hid(o, false));
    lates.chain(waits).collect()
}

/// What a row ends with in the late ink.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    /// Nothing.
    Nothing,
    /// Its own deadline is past.
    Late(String),
    /// It waits on these, not reached.
    Waits(Vec<String>),
    /// Folded, it hides these.
    Hides(Vec<Hid>),
}

/// What row `n` ends with in the late ink: its own deadline past, what it waits on, or, folded, what it hides.
pub fn signal(all: &[J], n: u64, open: &[u64], today: Day) -> Signal {
    let Some(o) = find(all, n) else {
        return Signal::Nothing;
    };
    if late(o, today) {
        return Signal::Late(text(o, "deadline"));
    }
    if unreached(all, o).is_some() {
        let titles = o["waits_on"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|n| find(all, n.as_u64()?))
            .filter(|w| w["state"] != "reached")
            .map(|w| text(w, "title"))
            .collect();
        return Signal::Waits(titles);
    }
    match (open.contains(&n), hidden(all, n, today)) {
        (false, h) if !h.is_empty() => Signal::Hides(h),
        _ => Signal::Nothing,
    }
}

/// Each objective served that waits on one not reached, and the first it waits on, as numbers and titles.
pub fn early(all: &[J], served: &[u64]) -> Vec<((u64, String), (u64, String))> {
    served
        .iter()
        .filter_map(|n| find(all, *n))
        .filter_map(|o| {
            let on = unreached(all, o)?;
            Some((
                (number(o), text(o, "title")),
                (number(on), text(on, "title")),
            ))
        })
        .collect()
}

/// When ticking `key` beside those ticked would count a task twice: the one above, and the ticked ones under it it would be counted through.
pub fn twice(parents: &[(u64, u64)], ticked: &[u64], key: u64) -> Option<(u64, Vec<u64>)> {
    let up = |n: u64| parents.iter().find(|(c, _)| *c == n).map(|(_, p)| *p);
    let above = |n: u64| {
        let mut out = vec![];
        let mut at = up(n).filter(|p| *p > 0);
        while let Some(p) = at.filter(|p| !out.contains(p) && *p != n) {
            out.push(p);
            at = up(p).filter(|p| *p > 0);
        }
        out
    };
    if let Some(p) = above(key).into_iter().find(|p| ticked.contains(p)) {
        return Some((p, vec![key]));
    }
    let subs: Vec<u64> = ticked
        .iter()
        .copied()
        .filter(|t| above(*t).contains(&key))
        .collect();
    (!subs.is_empty()).then_some((key, subs))
}

/// Whether every sub-objective of `n` is reached while `n` is not.
pub fn proposed(all: &[J], n: u64) -> bool {
    let subs = under(all, n);
    !subs.is_empty()
        && find(all, n).is_some_and(|o| o["state"] != "reached")
        && subs
            .iter()
            .all(|s| find(all, *s).is_some_and(|o| o["state"] == "reached"))
}

/// What a key does to the tree: the objective chosen and the parents opened after it; nothing for another key.
pub fn folding(all: &[J], chosen: u64, key: &str, open: &[u64]) -> Option<(u64, Vec<u64>)> {
    let o = find(all, chosen)?;
    let kids = under(all, chosen);
    let mut open = open.to_vec();
    let opened = |open: &mut Vec<u64>, n: u64| {
        if !open.contains(&n) {
            open.push(n);
        }
    };
    let up = parent(o);
    let chosen = match key {
        "right" if !kids.is_empty() && !open.contains(&chosen) => {
            opened(&mut open, chosen);
            chosen
        }
        "right" => kids.first().copied().unwrap_or(chosen),
        "left" if up != 0 => up,
        "left" => {
            open.retain(|p| *p != chosen);
            chosen
        }
        "z" if up != 0 => {
            open.retain(|p| *p != up);
            up
        }
        "z" if open.contains(&chosen) => {
            open.retain(|p| *p != chosen);
            chosen
        }
        "z" if !kids.is_empty() => {
            opened(&mut open, chosen);
            chosen
        }
        "z" => chosen,
        "alt+right" => {
            for p in all
                .iter()
                .map(number)
                .filter(|p| !under(all, *p).is_empty())
            {
                opened(&mut open, p);
            }
            chosen
        }
        "alt+left" => {
            open.clear();
            if up != 0 { up } else { chosen }
        }
        _ => return None,
    };
    Some((chosen, open))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn goals() -> Vec<J> {
        vec![
            json!({"number": 1, "title": "Home", "parent": null, "state": "active", "priority": "high",
                   "labels": ["iot"], "progress": {"percent": 30}}),
            json!({"number": 2, "title": "Enclosure", "parent": 1, "state": "active"}),
            json!({"number": 3, "title": "Firmware", "parent": 1, "waits_on": [2]}),
            json!({"number": 4, "title": "Docs", "parent": 1, "deadline": "2026-11-06"}),
            json!({"number": 5, "title": "Garden", "parent": null}),
            json!({"number": 6, "title": "Tidy", "parent": null}),
        ]
    }

    #[test]
    fn rows_follow_the_tree_and_a_parent_is_folded_unless_opened() {
        let all = goals();
        let said = |r: &[Row]| {
            r.iter()
                .map(|r| (r.number, r.depth, r.kids))
                .collect::<Vec<_>>()
        };
        assert_eq!(said(&rows(&all, &[])), [(1, 0, 3), (5, 0, 0), (6, 0, 0)]);
        assert_eq!(
            said(&rows(&all, &[1])),
            [
                (1, 0, 3),
                (2, 1, 0),
                (3, 1, 0),
                (4, 1, 0),
                (5, 0, 0),
                (6, 0, 0)
            ]
        );
        let first = &rows(&all, &[])[0];
        assert_eq!(
            (
                first.percent,
                first.state.as_str(),
                first.priority.as_str(),
                first.label.as_str()
            ),
            (30, "active", "high", "iot")
        );
        assert!(rows(&all, &[1])[3].last && !rows(&all, &[1])[2].last);
    }

    #[test]
    fn an_objective_moves_among_its_siblings_and_lands_where_it_is_dropped() {
        let all = goals();
        let cases: [(&str, Option<Place>, Option<Place>); 15] = [
            ("down", stepped(&all, 1, false), Some(Place::After(5))),
            (
                "up to the head",
                stepped(&all, 5, true),
                Some(Place::First(None)),
            ),
            ("up", stepped(&all, 6, true), Some(Place::After(1))),
            ("stops at the head", stepped(&all, 1, true), None),
            ("stops at the end", stepped(&all, 4, false), None),
            (
                "sub up",
                stepped(&all, 3, true),
                Some(Place::First(Some(1))),
            ),
            (
                "above the first",
                dropped(&all, 6, Some(1), Zone::Before),
                Some(Place::First(None)),
            ),
            (
                "above",
                dropped(&all, 1, Some(6), Zone::Before),
                Some(Place::After(5)),
            ),
            (
                "below",
                dropped(&all, 5, Some(6), Zone::After),
                Some(Place::After(6)),
            ),
            (
                "onto a parent",
                dropped(&all, 6, Some(1), Zone::Into),
                Some(Place::Under(1)),
            ),
            (
                "onto a sub",
                dropped(&all, 6, Some(2), Zone::Into),
                Some(Place::Under(2)),
            ),
            (
                "a parent onto another",
                dropped(&all, 1, Some(5), Zone::Into),
                Some(Place::Under(5)),
            ),
            (
                "a parent into its sub",
                dropped(&all, 1, Some(3), Zone::Into),
                None,
            ),
            (
                "a parent onto its sub",
                dropped(&all, 1, Some(2), Zone::Before),
                None,
            ),
            ("below every row", dropped(&all, 6, None, Zone::After), None),
        ];
        for (what, got, want) in cases {
            assert_eq!(got, want, "{what}");
        }
        let open = rows(&all, &[1]);
        assert_eq!(aimed(&open, 3, 0.9, true), (Some(1), Zone::After));
        assert_eq!(aimed(&open, 3, 0.9, false), (Some(4), Zone::After));
        assert_eq!(aimed(&open, 0, 0.5, false), (Some(1), Zone::Into));
        assert_eq!(aimed(&open, 0, 0.1, false), (Some(1), Zone::Before));
        assert_eq!(aimed(&open, 9, 0.1, false), (None, Zone::After));
    }

    #[test]
    fn a_row_says_in_the_late_ink_what_is_late_or_waits_and_a_fold_what_it_hides() {
        let all = goals();
        let today = Day::parse("2026-11-10").unwrap();
        let hid = |n: u64, title: &str, late: Option<&str>, on: (u64, &str)| Hid {
            number: n,
            title: title.into(),
            late: late.map(String::from),
            on: (on.0, on.1.into()),
        };
        assert_eq!(
            signal(&all, 1, &[], today),
            Signal::Hides(vec![
                hid(4, "Docs", Some("2026-11-06"), (0, "")),
                hid(3, "Firmware", None, (2, "Enclosure")),
            ])
        );
        assert_eq!(signal(&all, 1, &[1], today), Signal::Nothing);
        let mut deep = all.clone();
        deep.push(json!({"number": 7, "title": "Lid", "parent": 2, "deadline": "2026-11-01"}));
        assert_eq!(
            signal(&deep, 2, &[1], today),
            Signal::Hides(vec![hid(7, "Lid", Some("2026-11-01"), (0, ""))])
        );
        assert_eq!(
            signal(&all, 4, &[1], today),
            Signal::Late("2026-11-06".into())
        );
        assert_eq!(
            signal(&all, 3, &[1], today),
            Signal::Waits(vec!["Enclosure".into()])
        );
        let mut reached = all.clone();
        reached[1]["state"] = json!("reached");
        reached[2]["state"] = json!("reached");
        reached[3]["state"] = json!("reached");
        assert!(proposed(&reached, 1) && !proposed(&all, 1) && !proposed(&all, 5));
        let said = |e: Vec<((u64, String), (u64, String))>| {
            e.into_iter().map(|(a, b)| (a.0, b.0)).collect::<Vec<_>>()
        };
        assert_eq!(said(early(&all, &[3, 4])), [(3, 2)]);
        assert_eq!(said(early(&reached, &[3])), []);
        let parents = [(1, 0), (2, 1), (3, 1), (5, 0), (7, 2)];
        assert_eq!(twice(&parents, &[1], 7), Some((1, vec![7])));
        assert_eq!(twice(&parents, &[7], 1), Some((1, vec![7])));
        assert_eq!(twice(&parents, &[2, 3], 1), Some((1, vec![2, 3])));
        assert_eq!(twice(&parents, &[1], 3), Some((1, vec![3])));
        assert_eq!(twice(&parents, &[2], 5), None);
        assert_eq!(twice(&parents, &[2], 3), None);
    }

    #[test]
    fn the_arrows_fold_open_and_walk_the_tree() {
        let all = goals();
        type Case<'a> = (&'a str, u64, &'a [u64], Option<(u64, Vec<u64>)>);
        let cases: [Case; 9] = [
            ("right opens", 1, &[], Some((1, vec![1]))),
            ("right again goes in", 1, &[1], Some((2, vec![1]))),
            ("left goes up", 3, &[1], Some((1, vec![1]))),
            ("left folds", 1, &[1], Some((1, vec![]))),
            ("z folds the parent", 3, &[1], Some((1, vec![]))),
            ("z opens", 1, &[], Some((1, vec![1]))),
            ("alt right opens all", 5, &[], Some((5, vec![1]))),
            ("alt left folds all", 2, &[1], Some((1, vec![]))),
            ("another key", 1, &[], None),
        ];
        let keys = [
            "right",
            "right",
            "left",
            "left",
            "z",
            "z",
            "alt+right",
            "alt+left",
            "t",
        ];
        for ((what, chosen, open, want), key) in cases.into_iter().zip(keys) {
            assert_eq!(folding(&all, chosen, key, open), want, "{what}");
        }
    }

    #[test]
    fn the_filters_keep_the_objectives_they_reach_and_the_parents_holding_them() {
        let all = goals();
        let f = |search: &str, kind: &str, value: &str| {
            let mut f = Filters {
                search: search.into(),
                ..Filters::default()
            };
            if !kind.is_empty() {
                f.toggle(kind, value);
            }
            f
        };
        let cases = [
            (
                "nothing keeps all",
                f("", "", ""),
                vec![
                    (1, false),
                    (2, false),
                    (3, false),
                    (4, false),
                    (5, false),
                    (6, false),
                ],
            ),
            (
                "a search keeps a parent",
                f("firm", "", ""),
                vec![(1, true), (3, false)],
            ),
            ("a label", f("", "label", "iot"), vec![(1, false)]),
            ("a priority", f("", "priority", "high"), vec![(1, false)]),
            (
                "an objective and its subs",
                f("", "objective", "1"),
                vec![(1, false), (2, false), (3, false), (4, false)],
            ),
            (
                "a sub-objective under its parent",
                f("", "objective", "3"),
                vec![(1, true), (3, false)],
            ),
            (
                "a column means nothing to one",
                f("", "column", "todo"),
                vec![
                    (1, false),
                    (2, false),
                    (3, false),
                    (4, false),
                    (5, false),
                    (6, false),
                ],
            ),
        ];
        for (what, f, want) in cases {
            let got: Vec<(u64, bool)> = kept(&all, &f)
                .into_iter()
                .map(|(r, h)| (r.number, h))
                .collect();
            assert_eq!(got, want, "{what}");
        }
    }
}
