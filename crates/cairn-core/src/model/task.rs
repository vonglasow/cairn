//! A task, as the board holds it.

use crate::doc::Board;
use crate::input::day::Day;
use crate::model::words::{Column, Priority};
use crate::refusal::Refusal;

/// One step of a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// What the step is called.
    pub title: String,
    /// Whether it is done.
    pub done: bool,
}

/// Everything a task carries.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Task {
    /// The id no other task has, on any device.
    pub id: String,
    /// The short number; none until the device has one to give.
    pub number: Option<u64>,
    /// What it is called.
    pub title: String,
    /// What it is.
    pub description: String,
    /// The column it stands in.
    pub column: Column,
    /// Its place in the column.
    pub rank: String,
    /// How much it matters.
    pub priority: Priority,
    /// Its labels, sorted.
    pub labels: Vec<String>,
    /// Its references to things outside cairn, prefix:suffix, sorted.
    pub refs: Vec<String>,
    /// The ids of the tasks in its way, sorted.
    pub blockers: Vec<String>,
    /// The ids of the tasks it is linked to, sorted.
    pub links: Vec<String>,
    /// The numbers of the objectives it serves, sorted.
    pub objectives: Vec<u64>,
    /// What is in its way that is not a task.
    pub reason: String,
    /// The last day it may be done.
    pub deadline: Option<Day>,
    /// The hour of its deadline, in minutes from midnight.
    pub hour: Option<u16>,
    /// Its reminders, in seconds before its deadline, the soonest last.
    pub reminders: Vec<u64>,
    /// How long it should take, in seconds.
    pub estimate: u64,
    /// How long was spent on it, in seconds, as the trace counts it; never written.
    pub spent: u64,
    /// Kept, and off the columns.
    pub archived: bool,
    /// When it was made, in ms.
    pub created_ms: u64,
    /// When it came into its column, in ms.
    pub column_since_ms: u64,
    /// Its steps, in order.
    pub steps: Vec<Step>,
    /// The id of the series it is an occurrence of; empty for none.
    pub series: String,
    /// The day its series made it for.
    pub day: Option<Day>,
    /// Given up: the column it left for done.
    pub dropped: Option<Column>,
    /// Why it was given up; kept when it comes back.
    pub dropped_why: String,
    /// Hidden from the board until a day, or seconds before its deadline; empty for never.
    pub until: String,
}

type Result<T> = std::result::Result<T, Refusal>;

fn word<T: Copy + Default>(m: &loro::LoroMap, key: &str, from: fn(&str) -> Option<T>) -> T {
    Board::str(m, key)
        .and_then(|w| from(&w))
        .unwrap_or_default()
}

impl Task {
    /// The day it comes back on the board, when it is hidden until one.
    pub fn back(&self) -> Option<Day> {
        match self.until.parse::<u64>() {
            Ok(secs) => self.deadline.map(|d| d.plus(-((secs / 86_400) as i64))),
            Err(_) => Day::parse(&self.until),
        }
    }

    /// The task the board holds under this id.
    pub fn read(board: &Board, id: &str) -> Option<Task> {
        let m = board.find_task(id)?;
        let number = Board::int(&m, "number");
        let steps = Board::steps(&m)
            .map(|l| {
                (0..l.len())
                    .filter_map(|i| Board::step(&m, i))
                    .map(|s| Step {
                        title: Board::str(&s, "title").unwrap_or_default(),
                        done: Board::bool(&s, "done"),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Some(Task {
            id: id.to_string(),
            number: (number > 0).then_some(number as u64),
            title: Board::str(&m, "title").unwrap_or_default(),
            description: board.text(&m, "description"),
            column: word(&m, "column", Column::from_word),
            rank: Board::str(&m, "rank").unwrap_or_default(),
            priority: word(&m, "priority", Priority::from_word),
            labels: Board::members(&m, "labels"),
            refs: Board::members(&m, "refs"),
            blockers: Board::members(&m, "blockers"),
            links: board.links_of(id),
            objectives: Board::members(&m, "objectives")
                .iter()
                .filter_map(|n| n.parse().ok())
                .collect::<std::collections::BTreeSet<u64>>()
                .into_iter()
                .collect(),
            reason: Board::str(&m, "reason").unwrap_or_default(),
            deadline: Board::str(&m, "deadline").and_then(|d| Day::parse(&d)),
            hour: Board::str(&m, "hour").and_then(|h| crate::input::day::hour(&h)),
            reminders: {
                let mut r: Vec<u64> = Board::members(&m, "reminders")
                    .iter()
                    .filter_map(|s| s.parse().ok())
                    .collect();
                r.sort_unstable_by(|a, b| b.cmp(a));
                r
            },
            estimate: Board::int(&m, "estimate") as u64,
            spent: 0,
            archived: Board::bool(&m, "archived"),
            created_ms: Board::int(&m, "created") as u64,
            column_since_ms: Board::int(&m, "column_since") as u64,
            steps,
            series: Board::str(&m, "series").unwrap_or_default(),
            day: Board::str(&m, "day").and_then(|d| Day::parse(&d)),
            dropped: Board::str(&m, "dropped").and_then(|w| Column::from_word(&w)),
            dropped_why: Board::str(&m, "dropped_why").unwrap_or_default(),
            until: Board::str(&m, "until").unwrap_or_default(),
        })
    }

    /// Every task the board holds.
    pub fn all(board: &Board) -> Vec<Task> {
        board
            .task_ids()
            .iter()
            .filter_map(|id| Task::read(board, id))
            .collect()
    }

    /// Writes down what differs from `before`, so changes made at once on two devices merge field by field.
    pub fn write(&self, board: &Board, before: Option<&Task>) -> Result<()> {
        let empty = Task::default();
        let was = before.unwrap_or(&empty);
        let m = board.task(&self.id)?;
        let texts = [
            ("title", &self.title, &was.title),
            ("rank", &self.rank, &was.rank),
            ("reason", &self.reason, &was.reason),
            ("series", &self.series, &was.series),
            ("dropped_why", &self.dropped_why, &was.dropped_why),
            ("until", &self.until, &was.until),
        ];
        for (k, now, then) in texts {
            if now != then || before.is_none() {
                m.insert(k, now.as_str())?;
            }
        }
        let words = [
            ("column", self.column.as_str(), was.column.as_str()),
            ("priority", self.priority.as_str(), was.priority.as_str()),
        ];
        for (k, now, then) in words {
            if now != then || before.is_none() {
                m.insert(k, now)?;
            }
        }
        let ints = [
            ("number", self.number.unwrap_or(0), was.number.unwrap_or(0)),
            ("estimate", self.estimate, was.estimate),
            ("created", self.created_ms, was.created_ms),
            ("column_since", self.column_since_ms, was.column_since_ms),
        ];
        for (k, now, then) in ints {
            if now != then || before.is_none() {
                m.insert(k, now as i64)?;
            }
        }
        if self.dropped != was.dropped {
            match self.dropped {
                Some(c) => m.insert("dropped", c.as_str())?,
                None => m.delete("dropped")?,
            }
        }
        if self.archived != was.archived || before.is_none() {
            m.insert("archived", self.archived)?;
        }
        for (k, now, then) in [
            ("deadline", self.deadline, was.deadline),
            ("day", self.day, was.day),
        ] {
            if now != then {
                match now {
                    Some(d) => m.insert(k, d.to_string())?,
                    None => m.delete(k)?,
                }
            }
        }
        if self.hour != was.hour {
            match self.hour {
                Some(h) => m.insert("hour", crate::input::day::write_hour(h))?,
                None => m.delete("hour")?,
            }
        }
        if self.description != was.description {
            board.set_text(&m, "description", &self.description)?;
        }
        let objectives = |v: &[u64]| v.iter().map(u64::to_string).collect::<Vec<_>>();
        let sets = [
            ("labels", self.labels.clone(), was.labels.clone()),
            ("refs", self.refs.clone(), was.refs.clone()),
            ("blockers", self.blockers.clone(), was.blockers.clone()),
            (
                "reminders",
                self.reminders.iter().map(u64::to_string).collect(),
                was.reminders.iter().map(u64::to_string).collect(),
            ),
            (
                "objectives",
                objectives(&self.objectives),
                objectives(&was.objectives),
            ),
        ];
        for (k, now, then) in sets {
            for gone in then.iter().filter(|x| !now.contains(x)) {
                Board::remove(&m, k, gone)?;
            }
            for new in now.iter().filter(|x| !then.contains(x)) {
                Board::add(&m, k, new)?;
            }
        }
        let same_titles = self.steps.len() == was.steps.len()
            && self
                .steps
                .iter()
                .zip(&was.steps)
                .all(|(a, b)| a.title == b.title);
        if same_titles {
            for (i, step) in self.steps.iter().enumerate() {
                if step.done != was.steps[i].done
                    && let Some(s) = Board::step(&m, i)
                {
                    s.insert("done", step.done)?;
                }
            }
        } else {
            let list = Board::steps(&m)?;
            if !list.is_empty() {
                list.delete(0, list.len())?;
            }
            for step in &self.steps {
                Board::push_step(&m, &step.title)?.insert("done", step.done)?;
            }
        }
        for gone in was.links.iter().filter(|x| !self.links.contains(x)) {
            board.unlink(&self.id, gone)?;
        }
        for new in self.links.iter().filter(|x| !was.links.contains(x)) {
            board.link(&self.id, new)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> Task {
        Task {
            id: "01A".into(),
            number: Some(3),
            title: "Write the spec".into(),
            description: "what\nit is".into(),
            column: Column::Todo,
            rank: "m".into(),
            priority: Priority::High,
            labels: vec!["docs".into(), "spec".into()],
            refs: vec!["ado:74337".into()],
            blockers: vec!["01B".into()],
            links: vec!["01C".into()],
            objectives: vec![2, 10],
            reason: "the client".into(),
            deadline: Day::parse("2026-12-01"),
            hour: Some(14 * 60),
            reminders: vec![86_400, 0],
            estimate: 5400,
            spent: 0,
            archived: true,
            created_ms: 1,
            column_since_ms: 2,
            steps: vec![Step {
                title: "draft".into(),
                done: false,
            }],
            series: "01S".into(),
            day: Day::parse("2026-11-30"),
            dropped: Some(Column::Current),
            dropped_why: "not needed".into(),
            until: "1296000".into(),
        }
    }

    #[test]
    fn a_task_reads_back_as_written() {
        let b = Board::new(1).unwrap();
        full().write(&b, None).unwrap();
        assert_eq!(Task::read(&b, "01A").unwrap(), full());
    }

    #[test]
    fn a_change_writes_only_what_differs() {
        let b = Board::new(1).unwrap();
        full().write(&b, None).unwrap();
        let mut t = full();
        t.labels = vec!["spec".into(), "team".into()];
        t.links = vec![];
        t.deadline = None;
        t.objectives = vec![2];
        t.steps[0].done = true;
        t.steps.push(Step {
            title: "review".into(),
            done: true,
        });
        t.title = "Ship".into();
        t.write(&b, Some(&full())).unwrap();
        assert_eq!(Task::read(&b, "01A").unwrap(), t);
        assert_eq!(Task::all(&b).len(), 1);
    }
}
