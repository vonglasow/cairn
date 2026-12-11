//! Reminders: the moments before a deadline when a task is to be recalled.

use crate::doc::Board;
use crate::input::day::Zone;
use crate::model::task::Task;
use crate::model::words::Column;

/// A reminder due: the task, and how long before its deadline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    /// The task's number.
    pub number: u64,
    /// The task's title.
    pub title: String,
    /// How long before the deadline, as said.
    pub before: String,
}

/// The reminders due after `from` and up to `to`, in ms; a deadline with no hour counts from 09:00.
pub fn due(board: &Board, zone: &Zone, from: u64, to: u64) -> Vec<Due> {
    let mut out = vec![];
    for t in Task::all(board) {
        let (Some(n), Some(d)) = (t.number, t.deadline) else {
            continue;
        };
        if t.archived || t.column == Column::Done {
            continue;
        }
        let at = d.start_ms(zone) + u64::from(t.hour.unwrap_or(9 * 60)) * 60_000;
        for r in &t.reminders {
            let when = at.saturating_sub(r * 1000);
            if from < when && when <= to {
                out.push(Due {
                    number: n,
                    title: t.title.clone(),
                    before: super::task::before(*r),
                });
            }
        }
    }
    out
}
