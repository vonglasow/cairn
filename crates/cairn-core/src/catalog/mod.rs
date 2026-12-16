//! Every action, declared once.

mod actions;

pub use actions::ACTIONS;

/// What sort of value an argument carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgKind {
    /// A plain string.
    Text,
    /// A whole number.
    Number,
    /// A calendar day.
    Day,
    /// A length of time.
    Duration,
    /// More than one string.
    List,
    /// Named or not named.
    Bool,
    /// A secret: asked at a prompt, never written on a command line.
    Secret,
}

/// How far an agent may reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Access {
    /// Listing and showing.
    Read,
    /// Also adding and changing.
    Write,
    /// Also what loses work.
    Full,
}

/// What a second call with the same arguments does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Again {
    /// It changes nothing more.
    NothingMore,
    /// It does it again.
    DoesItAgain,
}

/// What an action needs open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    /// A board in the current format.
    Board,
    /// A board in any format.
    BoardBehind,
    /// No board.
    NoBoard,
    /// The settings only.
    Settings,
}

/// One thing an action takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arg {
    /// The name of the flag, the tool field and the form field.
    pub name: &'static str,
    /// What sort of value it carries.
    pub kind: ArgKind,
    /// Given by its place, not by its name.
    pub positional: bool,
    /// Refused when missing.
    pub required: bool,
    /// Given more than once.
    pub repeats: bool,
    /// The only values it takes, when closed.
    pub one_of: &'static [&'static str],
}

/// One thing cairn can be asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Action {
    /// The name, `task.new`: `cairn task new`, the tool `task_new`.
    pub name: &'static str,
    /// What it takes.
    pub args: &'static [Arg],
    /// How far an agent must reach to do it.
    pub access: Access,
    /// What a second call does.
    pub again: Again,
    /// What it needs open.
    pub needs: Needs,
    /// It writes over what is there.
    pub overwrites: bool,
    /// It can reach every task a narrowing reaches.
    pub sweeps: bool,
    /// It puts a task in done.
    pub finishes: bool,
    /// It can run again on the same input.
    pub repeats: bool,
    /// Only a person may do it, never an agent.
    pub person_only: bool,
    /// The shape of its answer.
    pub answer: &'static str,
}

/// The keys each list reads in its filter: arguments the engine takes, never offered alone.
pub const FILTERS: [(&str, &[&str]); 11] = [
    (
        "task.search",
        &[
            "column",
            "priority",
            "label",
            "objective",
            "deadline-before",
            "unblocked",
            "focus",
            "no-focus",
            "archived",
            "with-archived",
            "itself",
        ],
    ),
    (
        "task.archive",
        &[
            "column",
            "priority",
            "label",
            "objective",
            "deadline-before",
            "unblocked",
            "focus",
            "no-focus",
            "archived",
            "with-archived",
            "itself",
        ],
    ),
    (
        "task.label",
        &[
            "column",
            "priority",
            "label",
            "objective",
            "deadline-before",
            "unblocked",
            "focus",
            "no-focus",
            "archived",
            "with-archived",
            "itself",
        ],
    ),
    (
        "task.list",
        &[
            "column",
            "priority",
            "label",
            "objective",
            "deadline-before",
            "unblocked",
            "focus",
            "no-focus",
            "archived",
            "with-archived",
            "itself",
            "search",
            "ref",
            "blocker",
            "number",
            "series",
        ],
    ),
    (
        "view.new",
        &[
            "column",
            "priority",
            "label",
            "objective",
            "deadline-before",
            "unblocked",
            "focus",
            "no-focus",
            "archived",
            "with-archived",
            "itself",
            "search",
        ],
    ),
    (
        "view.edit",
        &[
            "column",
            "priority",
            "label",
            "objective",
            "deadline-before",
            "unblocked",
            "focus",
            "no-focus",
            "archived",
            "with-archived",
            "itself",
            "search",
        ],
    ),
    ("objective.list", &["state", "priority", "label"]),
    ("series.list", &["state", "search"]),
    ("trace.list", &["since", "until", "by"]),
    ("timesheet.show", &["since", "until"]),
    ("label.list", &["for"]),
];

/// The keys an action reads in its filter.
pub fn filter_keys(action: &str) -> &'static [&'static str] {
    FILTERS
        .iter()
        .find(|(a, _)| *a == action)
        .map_or(&[], |(_, k)| k)
}

impl Action {
    /// The arguments a surface offers: all but the keys its filter reads.
    pub fn offered(&self) -> impl Iterator<Item = &Arg> {
        let keys = filter_keys(self.name);
        self.args.iter().filter(move |a| !keys.contains(&a.name))
    }

    /// The words on the command line: `task new`.
    pub fn line(&self) -> String {
        self.name.replace('.', " ")
    }

    /// The name of the MCP tool: `task_new`.
    pub fn tool(&self) -> String {
        self.name.replace('.', "_")
    }
}

/// The action a name declares.
pub fn find(name: &str) -> Option<&'static Action> {
    ACTIONS.iter().find(|a| a.name == name)
}

/// Whether an action is offered: one that belongs to pages only while one of
/// them is shown, one of a series only while series are on, the rest always.
pub fn offered(a: &Action, shown: &[&str], series: bool) -> bool {
    let group = a.name.split_once('.').map_or(a.name, |(g, _)| g);
    if (group == "series" || a.name == "task.skip") && !series {
        return false;
    }
    let pages: &[&str] = match group {
        "task" | "series" | "step" => &["tasks"],
        "objective" => &["objectives"],
        "label" => &["tasks", "objectives"],
        "timesheet" => &["time"],
        _ => return true,
    };
    pages.iter().any(|p| shown.contains(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_action_is_offered_while_one_of_its_pages_is_shown() {
        let all = ["tasks", "objectives", "time"];
        let cases = [
            ("task.new", &all[..], false, true),
            ("task.new", &["objectives"][..], false, false),
            ("label.new", &["objectives"][..], false, true),
            ("timesheet.show", &["tasks", "objectives"][..], false, false),
            ("objective.list", &["objectives"][..], false, true),
            ("series.list", &all[..], false, false),
            ("series.list", &all[..], true, true),
            ("workspace.list", &[][..], false, true),
        ];
        for (name, shown, series, want) in cases {
            let a = find(name).unwrap();
            assert_eq!(offered(a, shown, series), want, "{name} {shown:?} {series}");
        }
    }
    use std::collections::HashSet;

    #[test]
    fn a_list_offers_its_filter_and_not_the_keys_it_reads() {
        let offered = |n: &str| -> Vec<&str> {
            find(n).map_or(vec![], |a| a.offered().map(|x| x.name).collect())
        };
        assert_eq!(offered("objective.list"), ["filter"]);
        assert_eq!(offered("agent.list"), ["listening"]);
        assert!(!offered("trash.list").contains(&"filter"));
        assert!(offered("task.archive").contains(&"filter"));
        assert!(!offered("task.list").contains(&"column"));
        assert!(offered("task.list").contains(&"fields"));
        assert!(offered("view.new").contains(&"filter"));
        assert!(!offered("view.new").contains(&"label"));
        assert!(offered("trace.list").contains(&"filter"));
        assert!(!offered("trace.show").contains(&"filter"));
        for (action, keys) in FILTERS {
            let a = find(action).unwrap();
            for k in keys {
                assert!(a.args.iter().any(|x| x.name == *k), "{action} {k}");
            }
        }
    }

    #[test]
    fn each_name_is_declared_once() {
        let mut seen = HashSet::new();
        for a in ACTIONS {
            assert!(seen.insert(a.name), "{} twice", a.name);
            let mut args = HashSet::new();
            for arg in a.args {
                assert!(args.insert(arg.name), "{} takes {} twice", a.name, arg.name);
            }
        }
    }

    #[test]
    fn names_read_as_commands_and_tools() {
        let a = find("task.new").unwrap();
        assert_eq!(a.line(), "task new");
        assert_eq!(a.tool(), "task_new");
        assert_eq!(find("upgrade").unwrap().line(), "upgrade");
    }
}
