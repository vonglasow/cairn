//! The settings: each key, the levels it may be set at, its default, and how its value reads.

use crate::input::day::{self, Day};
use crate::model::colour;
use crate::refusal::Reason;

/// Where a value is set; the most precise answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// This device only.
    Device,
    /// The person, on whatever device.
    Person,
    /// The board, for every person.
    Board,
}

impl Level {
    /// Every level, the most precise first.
    pub const ALL: [Level; 3] = [Level::Device, Level::Person, Level::Board];

    /// The word a person types.
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Device => "device",
            Level::Person => "person",
            Level::Board => "board",
        }
    }

    /// The level a word names.
    pub fn from_word(w: &str) -> Option<Level> {
        Level::ALL.into_iter().find(|l| l.as_str() == w)
    }
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    Bool,
    Words(&'static [&'static str]),
    Duration,
    Day,
    Number,
    Percent(u32, u32),
    Colour,
    Text,
    Kept,
    Period,
    Place,
}

/// One key of the settings.
#[derive(Debug, Clone, Copy)]
pub struct Key {
    /// Its name, dotted under its table.
    pub name: &'static str,
    kind: Kind,
    /// The levels it may be set at.
    pub levels: &'static [Level],
    /// What answers when no level says it.
    pub default: &'static str,
    wrong: Reason,
}

const D: Level = Level::Device;
const P: Level = Level::Person;
const B: Level = Level::Board;

/// Every key, in the order a person reads them.
pub const KEYS: &[Key] = &[
    Key {
        name: "language",
        kind: Kind::Words(&["system", "en", "fr"]),
        levels: &[P],
        default: "system",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "window.theme",
        kind: Kind::Text,
        levels: &[D, P],
        default: "default",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "window.intro",
        kind: Kind::Words(&[
            "ripple",
            "deck",
            "spring",
            "accordion",
            "sweep",
            "flap",
            "pull",
            "particles",
            "dolly",
            "blueprint",
            "stones",
        ]),
        levels: &[D, P],
        default: "ripple",
        wrong: Reason::ConfigIntro,
    },
    Key {
        name: "window.keep_sizes",
        kind: Kind::Bool,
        levels: &[D, P],
        default: "false",
        wrong: Reason::ConfigWindow,
    },
    Key {
        name: "window.ghost",
        kind: Kind::Percent(20, 90),
        levels: &[D, P],
        default: "60",
        wrong: Reason::ConfigGhost,
    },
    Key {
        name: "window.time",
        kind: Kind::Words(&["week", "table"]),
        levels: &[D, P],
        default: "week",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "window.sizes",
        kind: Kind::Kept,
        levels: &[D],
        default: "",
        wrong: Reason::ConfigWindow,
    },
    Key {
        name: "window.draft",
        kind: Kind::Kept,
        levels: &[D],
        default: "",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "sync.server",
        kind: Kind::Text,
        levels: &[D],
        default: "",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "workspace.name",
        kind: Kind::Text,
        levels: &[B],
        default: "",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "workspace.colour",
        kind: Kind::Colour,
        levels: &[B],
        default: "",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "columns.backlog.name",
        kind: Kind::Text,
        levels: &[B],
        default: "",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "columns.todo.name",
        kind: Kind::Text,
        levels: &[B],
        default: "",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "columns.current.name",
        kind: Kind::Text,
        levels: &[B],
        default: "",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "columns.blocked.name",
        kind: Kind::Text,
        levels: &[B],
        default: "",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "columns.blocked.on",
        kind: Kind::Bool,
        levels: &[B],
        default: "true",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "columns.watching.name",
        kind: Kind::Text,
        levels: &[B],
        default: "",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "columns.watching.on",
        kind: Kind::Bool,
        levels: &[B],
        default: "true",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "columns.paused.name",
        kind: Kind::Text,
        levels: &[B],
        default: "",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "columns.paused.on",
        kind: Kind::Bool,
        levels: &[B],
        default: "true",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "columns.done.name",
        kind: Kind::Text,
        levels: &[B],
        default: "",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "pages.tasks",
        kind: Kind::Bool,
        levels: &[D, P, B],
        default: "true",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "pages.objectives",
        kind: Kind::Bool,
        levels: &[D, P, B],
        default: "true",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "pages.time",
        kind: Kind::Words(&["on", "hidden", "off"]),
        levels: &[D, P, B],
        default: "on",
        wrong: Reason::ConfigTimeMode,
    },
    Key {
        name: "pages.agents",
        kind: Kind::Bool,
        levels: &[D, P, B],
        default: "true",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "agents.notify",
        kind: Kind::Bool,
        levels: &[D, P],
        default: "true",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "agents.count",
        kind: Kind::Bool,
        levels: &[D, P],
        default: "true",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "agents.permissions",
        kind: Kind::Bool,
        levels: &[D, P],
        default: "false",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "agents.silent",
        kind: Kind::Duration,
        levels: &[D, P],
        default: "10m",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "agents.todo",
        kind: Kind::Bool,
        levels: &[D],
        default: "false",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "agents.todo_label",
        kind: Kind::Text,
        levels: &[D, B],
        default: "",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "agents.todo_agent",
        kind: Kind::Text,
        levels: &[D],
        default: "claude",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "agents.todo_folder",
        kind: Kind::Text,
        levels: &[D],
        default: "",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "agents.todo_terminal",
        kind: Kind::Text,
        levels: &[D],
        default: "",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "agents.todo_at_once",
        kind: Kind::Number,
        levels: &[D],
        default: "1",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "agents.todo_access",
        kind: Kind::Words(&["write", "full"]),
        levels: &[D],
        default: "write",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "series.on",
        kind: Kind::Bool,
        levels: &[B],
        default: "false",
        wrong: Reason::ConfigRecurrence,
    },
    Key {
        name: "git.on",
        kind: Kind::Bool,
        levels: &[B],
        default: "false",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "time.weekends",
        kind: Kind::Words(&["shown", "hidden"]),
        levels: &[D, P],
        default: "shown",
        wrong: Reason::ConfigWeekends,
    },
    Key {
        name: "time.todo",
        kind: Kind::Bool,
        levels: &[B],
        default: "false",
        wrong: Reason::ConfigValue,
    },
    Key {
        name: "time.deleted",
        kind: Kind::Words(&["kept", "taken"]),
        levels: &[B],
        default: "kept",
        wrong: Reason::ConfigTime,
    },
    Key {
        name: "focus.session",
        kind: Kind::Duration,
        levels: &[P, B],
        default: "",
        wrong: Reason::ConfigFocus,
    },
    Key {
        name: "archive.start",
        kind: Kind::Day,
        levels: &[B],
        default: "",
        wrong: Reason::ConfigArchive,
    },
    Key {
        name: "archive.days",
        kind: Kind::Number,
        levels: &[B],
        default: "14",
        wrong: Reason::ConfigArchive,
    },
    Key {
        name: "backup.every",
        kind: Kind::Period,
        levels: &[B],
        default: "1d",
        wrong: Reason::ConfigBackup,
    },
    Key {
        name: "backup.kept",
        kind: Kind::Number,
        levels: &[B],
        default: "14",
        wrong: Reason::ConfigBackup,
    },
    Key {
        name: "backup.age",
        kind: Kind::Period,
        levels: &[B],
        default: "30d",
        wrong: Reason::ConfigBackup,
    },
    Key {
        name: "backup.to",
        kind: Kind::Place,
        levels: &[B],
        default: "",
        wrong: Reason::ConfigBackup,
    },
    Key {
        name: "approach.label",
        kind: Kind::Text,
        levels: &[P, B],
        default: "",
        wrong: Reason::ConfigValue,
    },
];

/// The key with this name.
pub fn key(name: &str) -> Option<&'static Key> {
    KEYS.iter().find(|k| k.name == name)
}

impl Key {
    /// The kind of value it takes, as a word.
    pub fn kind(&self) -> &'static str {
        match self.kind {
            Kind::Bool => "bool",
            Kind::Words(_) => "words",
            Kind::Duration | Kind::Period => "duration",
            Kind::Place => "text",
            Kind::Day => "day",
            Kind::Number => "number",
            Kind::Percent(..) => "percent",
            Kind::Colour => "colour",
            Kind::Text => "text",
            Kind::Kept => "kept",
        }
    }

    /// The values it may take, when they are few.
    pub fn choices(&self) -> &'static [&'static str] {
        match self.kind {
            Kind::Words(w) => w,
            Kind::Colour => &colour::COLOURS,
            _ => &[],
        }
    }

    /// The value as it is kept, or the reason it reads as nothing this key takes.
    pub fn read(&self, said: &str) -> Result<String, Reason> {
        let s = said.trim();
        let ok = match self.kind {
            Kind::Bool => matches!(s, "true" | "false"),
            Kind::Words(w) => w.contains(&s),
            Kind::Duration => s.is_empty() || day::seconds(s).is_ok(),
            Kind::Period => crate::model::backup::period(s).is_some(),
            Kind::Place => crate::model::backup::place(s).is_some(),
            Kind::Day => s.is_empty() || Day::parse(s).is_some(),
            Kind::Number => s.parse::<u32>().is_ok_and(|n| n > 0),
            Kind::Percent(low, high) => s.parse::<u32>().is_ok_and(|n| (low..=high).contains(&n)),
            Kind::Colour => s.is_empty() || colour::parse(s).is_some(),
            Kind::Text | Kind::Kept => !s.contains('\n'),
        };
        match ok {
            true => Ok(match self.kind {
                Kind::Colour => colour::parse(s).unwrap_or_default().to_string(),
                _ => s.to_string(),
            }),
            false => Err(self.wrong),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_default_reads_as_its_key_takes_it() {
        for k in KEYS {
            assert_eq!(k.read(k.default).as_deref(), Ok(k.default), "{}", k.name);
            assert!(!k.levels.is_empty(), "{}", k.name);
        }
        assert_eq!(
            key("pages.time").unwrap().read("maybe"),
            Err(Reason::ConfigTimeMode)
        );
        assert_eq!(
            key("window.ghost").unwrap().read("101"),
            Err(Reason::ConfigGhost)
        );
        for (said, kept) in [("10", false), ("20", true), ("90", true), ("95", false)] {
            assert_eq!(
                key("window.ghost").unwrap().read(said).is_ok(),
                kept,
                "{said}"
            );
        }
        assert_eq!(
            key("archive.days").unwrap().read("0"),
            Err(Reason::ConfigArchive)
        );
        assert_eq!(
            key("window.intro").unwrap().read("flap").as_deref(),
            Ok("flap")
        );
        assert_eq!(
            key("window.intro").unwrap().read("on"),
            Err(Reason::ConfigIntro)
        );
        assert_eq!(key("window.time").unwrap().default, "week");
        assert_eq!(key("window.keep_sizes").unwrap().default, "false");
        assert_eq!(
            key("window.time").unwrap().read("table").as_deref(),
            Ok("table")
        );
        assert_eq!(
            key("window.time").unwrap().read("grid"),
            Err(Reason::ConfigValue)
        );
        assert_eq!(key("window.sizes").unwrap().levels, [Level::Device]);
        assert_eq!(key("window.sizes").unwrap().kind(), "kept");
        assert_eq!(key("window.draft").unwrap().levels, [Level::Device]);
        assert_eq!(key("window.draft").unwrap().kind(), "kept");
        assert_eq!(key("language").unwrap().read("fr").as_deref(), Ok("fr"));
        assert_eq!(
            key("language").unwrap().read("de"),
            Err(Reason::ConfigValue)
        );
        assert_eq!(key("language").unwrap().levels, [Level::Person]);
        assert_eq!(Level::from_word("galaxy"), None);
        let agents = [
            ("pages.agents", "true"),
            ("agents.notify", "true"),
            ("agents.count", "true"),
            ("agents.permissions", "false"),
            ("agents.silent", "10m"),
            ("agents.todo", "false"),
            ("agents.todo_label", ""),
            ("agents.todo_agent", "claude"),
            ("agents.todo_folder", ""),
            ("agents.todo_terminal", ""),
            ("agents.todo_at_once", "1"),
            ("agents.todo_access", "write"),
        ];
        for (k, d) in agents {
            assert_eq!(key(k).map(|k| k.default), Some(d), "{k}");
        }
        assert_eq!(
            key("agents.silent").unwrap().read("soon"),
            Err(Reason::ConfigValue)
        );
        assert_eq!(
            key("agents.permissions").unwrap().levels,
            [Level::Device, Level::Person]
        );
        assert_eq!(key("agents.todo").unwrap().levels, [Level::Device]);
        assert_eq!(
            key("agents.todo_access").unwrap().read("read"),
            Err(Reason::ConfigValue)
        );
    }
}
