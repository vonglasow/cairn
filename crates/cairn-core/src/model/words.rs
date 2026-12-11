//! The closed lists of words a notion takes.

macro_rules! words {
    ($(#[$doc:meta])* $ty:ident { $($(#[$vdoc:meta])* $name:ident = $word:literal,)* }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $ty {
            $($(#[$vdoc])* $name,)*
        }

        impl $ty {
            /// Every word, in its order.
            pub const ALL: &[$ty] = &[$($ty::$name),*];

            /// The word a person types.
            pub fn as_str(self) -> &'static str {
                match self { $($ty::$name => $word,)* }
            }

            /// The value a word names.
            pub fn from_word(word: &str) -> Option<$ty> {
                match word { $($word => Some($ty::$name),)* _ => None }
            }
        }
    };
}

words! {
    /// Where a task stands.
    #[derive(Default)]
    Column {
        /// Not started, not planned.
        #[default]
        Backlog = "backlog",
        /// Planned next.
        Todo = "todo",
        /// Worked on.
        Current = "current",
        /// Finished.
        Done = "done",
        /// Something is in the way.
        Blocked = "blocked",
        /// Followed, someone else acts.
        Watching = "watching",
        /// Stopped for now.
        Paused = "paused",
    }
}

impl Column {
    /// Whether the column is in the band of stopped work.
    pub fn in_band(self) -> bool {
        matches!(self, Column::Blocked | Column::Watching | Column::Paused)
    }
}

words! {
    /// How much a task or an objective matters.
    #[derive(Default)]
    Priority {
        /// Less than most.
        Low = "low",
        /// As most.
        #[default]
        Normal = "normal",
        /// More than most.
        High = "high",
        /// Before everything.
        Critical = "critical",
    }
}

words! {
    /// Where an objective stands.
    ObjectiveState {
        /// Worked towards.
        Active = "active",
        /// Kept, not worked towards now.
        OnHold = "on-hold",
        /// Done with.
        Reached = "reached",
        /// Given up.
        Dropped = "dropped",
    }
}

words! {
    /// How a person reaches cairn.
    Surface {
        /// The desktop app.
        Desktop = "desktop",
        /// The phone app.
        Phone = "phone",
        /// The command line.
        CommandLine = "command-line",
        /// An agent over MCP.
        Agent = "agent",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_word_reads_back() {
        for &c in Column::ALL {
            assert_eq!(Column::from_word(c.as_str()), Some(c));
        }
        for &p in Priority::ALL {
            assert_eq!(Priority::from_word(p.as_str()), Some(p));
        }
        for &s in ObjectiveState::ALL {
            assert_eq!(ObjectiveState::from_word(s.as_str()), Some(s));
        }
        for &s in Surface::ALL {
            assert_eq!(Surface::from_word(s.as_str()), Some(s));
        }
    }

    #[test]
    fn the_words_are_v1() {
        let cases: [(&[&str], Vec<&str>); 4] = [
            (
                &[
                    "backlog", "todo", "current", "done", "blocked", "watching", "paused",
                ],
                Column::ALL.iter().map(|c| c.as_str()).collect(),
            ),
            (
                &["low", "normal", "high", "critical"],
                Priority::ALL.iter().map(|p| p.as_str()).collect(),
            ),
            (
                &["active", "on-hold", "reached", "dropped"],
                ObjectiveState::ALL.iter().map(|s| s.as_str()).collect(),
            ),
            (
                &["desktop", "phone", "command-line", "agent"],
                Surface::ALL.iter().map(|s| s.as_str()).collect(),
            ),
        ];
        for (want, got) in cases {
            assert_eq!(got, want);
        }
    }

    #[test]
    fn the_band_is_the_stopped_columns() {
        let band: Vec<Column> = Column::ALL
            .iter()
            .copied()
            .filter(|c| c.in_band())
            .collect();
        assert_eq!(band, [Column::Blocked, Column::Watching, Column::Paused]);
        assert_eq!(Column::from_word("state"), None);
        assert_eq!(Priority::default(), Priority::Normal);
    }
}
