//! What narrows the board: the words searched, the filters set, and the views that keep them.

use crate::card::Card;
use cairn_core::engine::Request;
use serde_json::Value as J;

/// The kinds of filter, in the order the menu lists them.
pub const KINDS: [&str; 9] = [
    "column",
    "priority",
    "label",
    "objective",
    "due",
    "unblocked",
    "focus",
    "archived",
    "waiting",
];

/// What the person searched and the filters set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filters {
    /// The words searched.
    pub search: String,
    /// The column kept.
    pub column: Option<String>,
    /// The priority kept.
    pub priority: Option<String>,
    /// The labels a task must all have.
    pub labels: Vec<String>,
    /// The objectives a task must all serve.
    pub objectives: Vec<u64>,
    /// The last day a deadline is kept.
    pub due: Option<String>,
    /// Only the tasks nothing blocks.
    pub unblocked: bool,
    /// Only the tasks in focus.
    pub focus: bool,
    /// The archived tasks in place of the others.
    pub archived: bool,
    /// The tasks hidden until a day to come, in place of the others.
    pub waiting: bool,
}

/// Whether a kind holds one value, a set of values or none.
pub fn chooses(kind: &str) -> bool {
    !matches!(kind, "unblocked" | "focus" | "archived" | "waiting")
}

/// Whether a kind narrows the objectives too, or means nothing to one.
pub fn reaches_objectives(kind: &str) -> bool {
    matches!(kind, "label" | "priority" | "objective")
}

impl Filters {
    /// Whether the objectives page shows less than its whole tree.
    pub fn narrows_objectives(&self) -> bool {
        !self.search.trim().is_empty() || self.pills().iter().any(|(k, _)| reaches_objectives(k))
    }

    /// The request that lists what they keep.
    pub fn request(&self) -> Request {
        let r = match self.search.trim() {
            "" => Request::new("task.list"),
            s => Request::new("task.list").text("filter", s),
        };
        match self.waiting {
            true => self.narrow(r).yes("waiting"),
            false => self.narrow(r),
        }
    }

    fn narrow(&self, mut r: Request) -> Request {
        if let Some(c) = &self.column {
            r = r.text("column", c);
        }
        if let Some(p) = &self.priority {
            r = r.text("priority", p);
        }
        if !self.labels.is_empty() {
            let l: Vec<&str> = self.labels.iter().map(String::as_str).collect();
            r = r.list("label", &l);
        }
        if !self.objectives.is_empty() {
            let o: Vec<String> = self.objectives.iter().map(u64::to_string).collect();
            let o: Vec<&str> = o.iter().map(String::as_str).collect();
            r = r.list("objective", &o);
        }
        if let Some(d) = &self.due {
            r = r.text("deadline-before", d);
        }
        for (on, flag) in [
            (self.unblocked, "unblocked"),
            (self.focus, "focus"),
            (self.archived, "archived"),
        ] {
            if on {
                r = r.yes(flag);
            }
        }
        r
    }

    /// The request that keeps them as a view under a name.
    pub fn saved(&self, name: &str) -> Request {
        self.held(Request::new("view.new").text("name", name))
    }

    /// The request that puts them into the view of that name.
    pub fn edited(&self, name: &str) -> Request {
        self.held(Request::new("view.edit").text("view", name))
    }

    fn held(&self, r: Request) -> Request {
        let r = match self.search.trim() {
            "" => r,
            s => r.text("search", s),
        };
        self.narrow(r)
    }

    /// The name proposed for a view of them: their values, a flag by its kind.
    pub fn proposed(&self) -> String {
        let said: Vec<String> = self
            .pills()
            .into_iter()
            .map(|(k, v)| if v.is_empty() { k.to_string() } else { v })
            .collect();
        said.join(" ")
    }

    /// The places of the pills a view does not hold.
    pub fn beyond(&self, view: &Filters) -> Vec<usize> {
        let held = view.pills();
        self.pills()
            .iter()
            .enumerate()
            .filter(|(_, p)| !held.contains(p))
            .map(|(i, _)| i)
            .collect()
    }

    /// Each filter set, as its kind and value; a flag has no value.
    pub fn pills(&self) -> Vec<(&'static str, String)> {
        let mut out = vec![];
        out.extend(self.column.iter().map(|c| ("column", c.clone())));
        out.extend(self.priority.iter().map(|p| ("priority", p.clone())));
        out.extend(self.labels.iter().map(|l| ("label", l.clone())));
        out.extend(self.objectives.iter().map(|o| ("objective", o.to_string())));
        out.extend(self.due.iter().map(|d| ("due", d.clone())));
        for (on, flag) in [
            (self.unblocked, "unblocked"),
            (self.focus, "focus"),
            (self.archived, "archived"),
            (self.waiting, "waiting"),
        ] {
            if on {
                out.push((flag, String::new()));
            }
        }
        out
    }

    /// The filters with only the first pills set, and the words searched.
    pub fn first(&self, n: usize) -> Filters {
        let mut f = Filters {
            search: self.search.clone(),
            ..Filters::default()
        };
        for (kind, value) in self.pills().into_iter().take(n) {
            f.toggle(kind, &value);
        }
        f
    }

    /// Sets a value of a kind, or takes it off when it is set; a column or a priority replaces the one before.
    pub fn toggle(&mut self, kind: &str, value: &str) {
        let flip = |o: &mut Option<String>| {
            *o = match o.as_deref() == Some(value) {
                true => None,
                false => Some(value.to_string()),
            }
        };
        match kind {
            "column" => flip(&mut self.column),
            "priority" => flip(&mut self.priority),
            "due" => flip(&mut self.due),
            "label" => match self.labels.iter().position(|l| l == value) {
                Some(at) => drop(self.labels.remove(at)),
                None => self.labels.push(value.to_string()),
            },
            "objective" => {
                let n = value.parse().unwrap_or_default();
                match self.objectives.iter().position(|o| *o == n) {
                    Some(at) => drop(self.objectives.remove(at)),
                    None => self.objectives.push(n),
                }
            }
            "unblocked" => self.unblocked = !self.unblocked,
            "focus" => self.focus = !self.focus,
            "archived" => self.archived = !self.archived,
            "waiting" => self.waiting = !self.waiting,
            _ => {}
        }
    }

    /// Puts a label in the pills: `or` into the last that keeps one of several, `and` as a pill of its own, `not` into the one that leaves out; `off` takes it out of all.
    pub fn label(&mut self, value: &str, how: &str) {
        let parts = |w: &str| -> (bool, Vec<String>) {
            let not = w.starts_with('-');
            let any = w.trim_start_matches('-').split('|').map(String::from);
            (not, any.collect())
        };
        let word = |(not, any): (bool, Vec<String>)| {
            format!("{}{}", if not { "-" } else { "" }, any.join("|"))
        };
        let mut pills: Vec<(bool, Vec<String>)> = self
            .labels
            .iter()
            .map(|w| parts(w))
            .map(|(not, any)| (not, any.into_iter().filter(|l| l != value).collect()))
            .filter(|(_, any): &(bool, Vec<String>)| !any.is_empty())
            .collect();
        let into = |pills: &mut Vec<(bool, Vec<String>)>, not: bool| match pills
            .iter_mut()
            .rev()
            .find(|(n, _)| *n == not)
        {
            Some((_, any)) => any.push(value.to_string()),
            None => pills.push((not, vec![value.to_string()])),
        };
        match how {
            "or" => into(&mut pills, false),
            "not" => into(&mut pills, true),
            "and" => pills.push((false, vec![value.to_string()])),
            _ => {}
        }
        self.labels = pills.into_iter().map(word).collect();
    }

    /// Whether a label is in a pill that keeps it, in one that leaves it out, or in none.
    pub fn label_in(&self, value: &str) -> Option<bool> {
        self.labels.iter().find_map(|w| {
            let not = w.starts_with('-');
            w.trim_start_matches('-')
                .split('|')
                .any(|l| l == value)
                .then_some(!not)
        })
    }

    /// Whether a value of a kind is set.
    pub fn has(&self, kind: &str, value: &str) -> bool {
        self.pills().iter().any(|(k, v)| *k == kind && v == value)
    }

    /// Takes off the last filter in force, or the search once no filter is left; false when nothing narrows.
    pub fn unfilter(&mut self) -> bool {
        match self.pills().last().cloned() {
            Some((k, v)) => self.toggle(k, &v),
            None if !self.search.is_empty() => self.search.clear(),
            None => return false,
        }
        true
    }

    /// Takes off every filter of a kind.
    pub fn without(&mut self, kind: &str) {
        for (k, v) in self.pills().into_iter().filter(|(k, _)| *k == kind) {
            self.toggle(k, &v);
        }
    }

    /// The filters a view holds, as `view.show` gives them.
    pub fn of_view(holds: &J) -> Filters {
        let text = |k: &str| holds[k].as_str().map(String::from);
        let list = |k: &str| holds[k].as_array().cloned().unwrap_or_default();
        Filters {
            search: text("search").unwrap_or_default(),
            column: text("column"),
            priority: text("priority"),
            labels: list("label")
                .iter()
                .filter_map(|l| l.as_str().map(String::from))
                .collect(),
            objectives: list("objective").iter().filter_map(J::as_u64).collect(),
            due: text("due_before"),
            unblocked: holds["unblocked"] == true,
            focus: text("focus").as_deref() == Some("in"),
            archived: holds["archived"] == true,
            waiting: false,
        }
    }
}

/// A part of an objective holding others that the board can be cut to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Part {
    /// The objective and all it holds.
    #[default]
    All,
    /// One objective it holds, and all under that one.
    Sub(u64),
    /// Only the tasks serving the objective itself.
    Itself,
}

/// A segment of the bar that cuts the board to a part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    /// The part it cuts to.
    pub part: Part,
    /// The title of a sub-objective; nothing for all and itself.
    pub name: String,
    /// How many cards it keeps.
    pub count: usize,
}

fn below(tree: &[(u64, u64, String)], n: u64) -> Vec<u64> {
    let mut out = vec![n];
    let mut at = 0;
    while let Some(&p) = out.get(at) {
        out.extend(tree.iter().filter(|o| o.1 == p).map(|o| o.0));
        at += 1;
    }
    out
}

/// The cards a part of objective `root` keeps.
pub fn parted(tree: &[(u64, u64, String)], root: u64, part: Part, cards: &[Card]) -> Vec<Card> {
    let reached = match part {
        Part::All => return cards.to_vec(),
        Part::Sub(n) => below(tree, n),
        Part::Itself => vec![root],
    };
    cards
        .iter()
        .filter(|c| c.objectives.iter().any(|o| reached.contains(o)))
        .cloned()
        .collect()
}

/// The segments of objective `root`: all, each objective directly under it keeping a card, then itself when it keeps one; none when it holds no objective.
pub fn segments(tree: &[(u64, u64, String)], root: u64, cards: &[Card]) -> Vec<Segment> {
    let subs: Vec<&(u64, u64, String)> = tree.iter().filter(|o| o.1 == root).collect();
    if subs.is_empty() {
        return vec![];
    }
    let count = |part| parted(tree, root, part, cards).len();
    let all = parted(tree, root, Part::Sub(root), cards).len();
    let mut out = vec![Segment {
        part: Part::All,
        name: String::new(),
        count: all,
    }];
    for (n, _, title) in subs {
        out.push(Segment {
            part: Part::Sub(*n),
            name: title.clone(),
            count: count(Part::Sub(*n)),
        });
    }
    out.push(Segment {
        part: Part::Itself,
        name: String::new(),
        count: count(Part::Itself),
    });
    out.retain(|s| s.count > 0 || s.part == Part::All);
    out
}

/// How many of the cards a value of a kind keeps.
pub fn count(cards: &[Card], kind: &str, value: &str) -> usize {
    cards
        .iter()
        .filter(|c| match kind {
            "column" => c.column == value,
            "priority" => c.priority == value,
            "label" => c.labels.iter().any(|l| l == value),
            "objective" => c.objectives.iter().any(|o| o.to_string() == value),
            _ => true,
        })
        .count()
}

/// How many pills fit in the room, from their widths; the rest fold into one chip that takes `more`.
pub fn fold(widths: &[f32], room: f32, more: f32) -> usize {
    if widths.iter().sum::<f32>() <= room {
        return widths.len();
    }
    let mut used = more;
    widths
        .iter()
        .take_while(|w| {
            used += *w;
            used <= room
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_goes_into_a_pill_with_or_and_or_not() {
        let mut f = Filters::default();
        let steps = [
            ("core", "and", vec!["core"]),
            ("sync", "or", vec!["core|sync"]),
            ("wip", "not", vec!["core|sync", "-wip"]),
            ("draft", "not", vec!["core|sync", "-wip|draft"]),
            ("docs", "and", vec!["core|sync", "-wip|draft", "docs"]),
            ("sync", "not", vec!["core", "-wip|draft|sync", "docs"]),
            ("core", "off", vec!["-wip|draft|sync", "docs"]),
            ("ops", "or", vec!["-wip|draft|sync", "docs|ops"]),
        ];
        for (value, how, want) in steps {
            f.label(value, how);
            assert_eq!(f.labels, want, "{how} {value}");
        }
        assert_eq!(
            (f.label_in("ops"), f.label_in("wip"), f.label_in("core")),
            (Some(true), Some(false), None)
        );
    }

    #[test]
    fn a_label_a_priority_an_objective_or_a_search_narrows_the_objectives_and_nothing_else() {
        let cases = [
            ("", "", false),
            ("plan", "", true),
            ("", "label", true),
            ("", "priority", true),
            ("", "objective", true),
            ("", "column", false),
            ("", "due", false),
            ("", "unblocked", false),
            ("", "focus", false),
            ("", "archived", false),
            ("", "waiting", false),
        ];
        for (search, kind, want) in cases {
            let mut f = Filters {
                search: search.into(),
                ..Filters::default()
            };
            if !kind.is_empty() {
                f.toggle(kind, "1");
            }
            assert_eq!(f.narrows_objectives(), want, "{search} {kind}");
        }
    }

    #[test]
    fn the_last_filter_goes_first_then_the_search_and_a_kind_goes_whole() {
        let mut f = Filters {
            search: "spec".into(),
            ..Filters::default()
        };
        f.toggle("priority", "high");
        f.toggle("label", "backend");
        f.toggle("label", "sprint");
        f.toggle("focus", "");
        let pills = |f: &Filters| f.pills().len();
        assert!(f.unfilter());
        assert!(!f.has("focus", ""));
        f.without("label");
        assert_eq!(f.pills(), [("priority", "high".to_string())]);
        assert!(f.unfilter());
        assert_eq!((pills(&f), f.search.as_str()), (0, "spec"));
        assert!(f.unfilter());
        assert_eq!(f.search, "");
        assert!(!f.unfilter());
    }
    use cairn_core::engine::Value;
    use serde_json::json;

    #[test]
    fn the_tasks_hidden_until_a_day_are_listed_on_their_own_and_kept_out_of_a_view() {
        let mut f = Filters::default();
        f.toggle("waiting", "");
        assert_eq!(
            args(&f.request()),
            [("waiting".to_string(), "true".to_string())]
        );
        assert_eq!(f.pills(), [("waiting", String::new())]);
        assert!(!args(&f.saved("later")).iter().any(|(k, _)| k == "waiting"));
    }

    fn args(r: &Request) -> Vec<(String, String)> {
        r.args
            .iter()
            .map(|(k, v)| {
                let v = match v {
                    Value::Text(t) => t.clone(),
                    Value::List(l) => l.join(","),
                    Value::Bool(b) => b.to_string(),
                };
                (k.clone(), v)
            })
            .collect()
    }

    fn pairs(p: &[(&str, &str)]) -> Vec<(String, String)> {
        p.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn the_pills_that_do_not_fit_fold_into_one_chip() {
        let cases: [(&[f32], f32, usize); 6] = [
            (&[], 0.0, 0),
            (&[50.0, 50.0], 100.0, 2),
            (&[50.0, 50.0, 50.0], 100.0, 1),
            (&[50.0, 50.0, 50.0], 140.0, 2),
            (&[50.0], 10.0, 0),
            (&[50.0, 50.0], 99.0, 1),
        ];
        for (widths, room, fit) in cases {
            assert_eq!(fold(widths, room, 40.0), fit, "{widths:?} in {room}");
        }
    }

    #[test]
    fn words_search_and_filters_narrow_the_listing() {
        let mut f = Filters::default();
        assert_eq!(f.request().action, "task.list");
        f.search = "  pack  spec column:todo ".into();
        f.toggle("label", "core");
        f.toggle("priority", "high");
        f.toggle("unblocked", "");
        let r = f.request();
        assert_eq!(r.action, "task.list");
        assert_eq!(
            args(&r),
            pairs(&[
                ("filter", "pack  spec column:todo"),
                ("label", "core"),
                ("priority", "high"),
                ("unblocked", "true")
            ])
        );
        assert_eq!(
            f.pills(),
            [
                ("priority", "high".to_string()),
                ("label", "core".to_string()),
                ("unblocked", String::new())
            ]
        );
        assert_eq!(args(&f.first(1).request()).len(), 2);
    }

    #[test]
    fn a_value_set_again_is_taken_off_and_a_column_replaces_the_one_before() {
        let mut f = Filters::default();
        f.toggle("column", "todo");
        f.toggle("column", "done");
        f.toggle("objective", "3");
        f.toggle("label", "a");
        f.toggle("label", "a");
        assert_eq!(
            f.pills(),
            [
                ("column", "done".to_string()),
                ("objective", "3".to_string())
            ]
        );
        assert!(f.has("objective", "3") && !f.has("label", "a"));
        f.toggle("column", "done");
        assert_eq!(f.column, None);
    }

    #[test]
    fn a_view_gives_back_the_filters_it_was_saved_with() {
        let mut f = Filters {
            search: "spec".into(),
            ..Filters::default()
        };
        f.toggle("label", "core");
        f.toggle("focus", "");
        f.toggle("due", "2026-12-01");
        let saved = f.saved("Release");
        assert_eq!(saved.action, "view.new");
        assert_eq!(
            args(&saved),
            pairs(&[
                ("deadline-before", "2026-12-01"),
                ("focus", "true"),
                ("label", "core"),
                ("name", "Release"),
                ("search", "spec")
            ])
        );
        let holds =
            json!({"label": ["core"], "search": "spec", "focus": "in", "due_before": "2026-12-01"});
        assert_eq!(Filters::of_view(&holds), f);
    }

    #[test]
    fn a_count_says_how_many_cards_a_value_keeps() {
        let card = |column: &str, labels: &[&str]| Card {
            column: column.into(),
            labels: labels.iter().map(|l| l.to_string()).collect(),
            ..Card::default()
        };
        let cards = [card("todo", &["core"]), card("done", &["core", "sync"])];
        assert_eq!(
            [
                count(&cards, "label", "core"),
                count(&cards, "label", "sync"),
                count(&cards, "column", "todo"),
                count(&cards, "column", "current"),
            ],
            [2, 1, 1, 0]
        );
    }

    #[test]
    fn a_view_proposes_its_values_for_a_name_and_folds_the_pills_it_holds() {
        let mut f = Filters::default();
        f.toggle("label", "backend");
        assert_eq!(f.proposed(), "backend");
        f.toggle("priority", "high");
        f.toggle("focus", "");
        assert_eq!(f.proposed(), "high backend focus");
        let mut held = Filters::default();
        held.toggle("priority", "high");
        assert_eq!(f.beyond(&held), [1, 2]);
        assert_eq!(f.beyond(&f.clone()), Vec::<usize>::new());
        let edited = f.edited("High");
        assert_eq!(edited.action, "view.edit");
        assert_eq!(
            args(&edited),
            pairs(&[
                ("focus", "true"),
                ("label", "backend"),
                ("priority", "high"),
                ("view", "High")
            ])
        );
    }

    #[test]
    fn an_objective_holding_others_is_cut_into_all_each_part_and_itself() {
        let tree = [
            (1, 0, "Home".to_string()),
            (2, 1, "Enclosure".to_string()),
            (3, 2, "Vents".to_string()),
            (4, 1, "Firmware".to_string()),
            (5, 0, "Garden".to_string()),
        ];
        let card = |number: u64, objectives: &[u64]| Card {
            number,
            objectives: objectives.to_vec(),
            ..Card::default()
        };
        let cards = [card(1, &[3]), card(2, &[1]), card(3, &[2]), card(4, &[5])];
        let said = |s: &[Segment]| {
            s.iter()
                .map(|s| (s.part, s.name.clone(), s.count))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            said(&segments(&tree, 1, &cards)),
            [
                (Part::All, String::new(), 3),
                (Part::Sub(2), "Enclosure".into(), 2),
                (Part::Itself, String::new(), 1),
            ]
        );
        assert!(segments(&tree, 5, &cards).is_empty());
        let kept = |part| {
            parted(&tree, 1, part, &cards)
                .iter()
                .map(|c| c.number)
                .collect::<Vec<_>>()
        };
        assert_eq!(kept(Part::All), [1, 2, 3, 4]);
        assert_eq!(kept(Part::Sub(2)), [1, 3]);
        assert_eq!(kept(Part::Itself), [2]);
    }
}
