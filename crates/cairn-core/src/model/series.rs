//! A series, as the board holds it: what its next occurrence is made from, and what happened to it.

use crate::doc::Board;
use crate::input::day::Day;
use crate::model::words::{Column, Priority};
use crate::refusal::Refusal;
use loro::{LoroMap, LoroMovableList, ValueOrContainer};

/// Everything a series carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series {
    /// The id no other series has, on any device.
    pub id: String,
    /// The short number; none until the device has one to give.
    pub number: Option<u64>,
    /// What its occurrences are called.
    pub title: String,
    /// The priority its occurrences carry.
    pub priority: Priority,
    /// How long each occurrence should take, in seconds.
    pub estimate: u64,
    /// The column its occurrences arrive in.
    pub arrives: Column,
    /// Its rule, in the words cairn reads back.
    pub rule: String,
    /// The day it counts from.
    pub start: Day,
    /// The day it was stopped.
    pub stopped: Option<Day>,
    /// The labels its occurrences carry, sorted.
    pub labels: Vec<String>,
    /// The titles of the steps its occurrences carry.
    pub steps: Vec<String>,
    /// The objectives its occurrences serve, sorted.
    pub objectives: Vec<u64>,
}

/// One thing that happened to a series.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Act {
    /// made, missed, skipped, changed, stopped, resumed or deleted.
    pub did: String,
    /// The id of the task it is about.
    pub task: String,
    /// The day it is about.
    pub day: String,
    /// The field changed.
    pub field: String,
    /// What the field was.
    pub was: String,
    /// What the field became.
    pub became: String,
    /// The person who did it.
    pub by: String,
    /// The surface it came through.
    pub through: String,
    /// When, in ms.
    pub at_ms: u64,
}

type Result<T> = std::result::Result<T, Refusal>;

fn map(board: &Board, id: &str) -> Result<LoroMap> {
    Ok(board.series().ensure_mergeable_map(id)?)
}

fn acts(m: &LoroMap) -> Result<LoroMovableList> {
    Ok(m.ensure_mergeable_movable_list("acts")?)
}

impl Series {
    fn read(board: &Board, id: &str) -> Option<Series> {
        let Some(ValueOrContainer::Container(loro::Container::Map(m))) = board.series().get(id)
        else {
            return None;
        };
        if Board::bool(&m, "deleted") {
            return None;
        }
        let number = Board::int(&m, "number");
        let steps = Board::str(&m, "steps").unwrap_or_default();
        Some(Series {
            id: id.to_string(),
            number: (number > 0).then_some(number as u64),
            title: Board::str(&m, "title").unwrap_or_default(),
            priority: Board::str(&m, "priority")
                .and_then(|w| Priority::from_word(&w))
                .unwrap_or_default(),
            estimate: Board::int(&m, "estimate") as u64,
            arrives: Board::str(&m, "arrives")
                .and_then(|w| Column::from_word(&w))
                .unwrap_or(Column::Todo),
            rule: Board::str(&m, "rule").unwrap_or_default(),
            start: Board::str(&m, "start").and_then(|d| Day::parse(&d))?,
            stopped: Board::str(&m, "stopped").and_then(|d| Day::parse(&d)),
            labels: Board::members(&m, "labels"),
            steps: steps
                .split('\n')
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect(),
            objectives: {
                let mut v: Vec<u64> = Board::members(&m, "objectives")
                    .iter()
                    .filter_map(|n| n.parse().ok())
                    .collect();
                v.sort_unstable();
                v
            },
        })
    }

    /// Every series not deleted, by number.
    pub fn all(board: &Board) -> Vec<Series> {
        let mut out: Vec<Series> = board
            .series()
            .keys()
            .filter_map(|id| Series::read(board, &id))
            .collect();
        out.sort_by_key(|s| (s.number.is_none(), s.number, s.id.clone()));
        out
    }

    /// Writes down what differs from `before`.
    pub fn write(&self, board: &Board, before: Option<&Series>) -> Result<()> {
        let m = map(board, &self.id)?;
        let fresh = before.is_none();
        let was = before.cloned().unwrap_or_else(|| Series {
            labels: vec![],
            objectives: vec![],
            ..self.clone()
        });
        let texts = [
            ("title", self.title.clone(), was.title.clone()),
            (
                "priority",
                self.priority.as_str().into(),
                was.priority.as_str().into(),
            ),
            (
                "arrives",
                self.arrives.as_str().into(),
                was.arrives.as_str().into(),
            ),
            ("rule", self.rule.clone(), was.rule.clone()),
            ("start", self.start.to_string(), was.start.to_string()),
            ("steps", self.steps.join("\n"), was.steps.join("\n")),
        ];
        for (k, now, then) in texts {
            if fresh || now != then {
                m.insert(k, now)?;
            }
        }
        for (k, now, then) in [
            ("number", self.number.unwrap_or(0), was.number.unwrap_or(0)),
            ("estimate", self.estimate, was.estimate),
        ] {
            if fresh || now != then {
                m.insert(k, now as i64)?;
            }
        }
        if fresh || self.stopped != was.stopped {
            match self.stopped {
                Some(d) => m.insert("stopped", d.to_string())?,
                None => m.delete("stopped")?,
            }
        }
        let numbers = |v: &[u64]| v.iter().map(u64::to_string).collect::<Vec<_>>();
        let sets = [
            ("labels", self.labels.clone(), was.labels.clone()),
            (
                "objectives",
                numbers(&self.objectives),
                numbers(&was.objectives),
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
        Ok(())
    }

    /// Deletes it; its trace stays.
    pub fn delete(&self, board: &Board) -> Result<()> {
        map(board, &self.id)?.insert("deleted", true)?;
        Ok(())
    }

    /// What happened to it, oldest first; what two devices both did to one day, once.
    pub fn acts(&self, board: &Board) -> Vec<Act> {
        let Ok(list) = map(board, &self.id).and_then(|m| acts(&m)) else {
            return vec![];
        };
        let mut out: Vec<Act> = (0..list.len())
            .filter_map(|i| match list.get(i)? {
                ValueOrContainer::Container(loro::Container::Map(a)) => Some(a),
                _ => None,
            })
            .map(|a| {
                let s = |k| Board::str(&a, k).unwrap_or_default();
                Act {
                    did: s("did"),
                    task: s("task"),
                    day: s("day"),
                    field: s("field"),
                    was: s("was"),
                    became: s("became"),
                    by: s("by"),
                    through: s("through"),
                    at_ms: Board::int(&a, "at") as u64,
                }
            })
            .collect();
        out.sort_by_key(|a| a.at_ms);
        let mut seen = std::collections::BTreeSet::new();
        out.retain(|a| {
            let once = matches!(a.did.as_str(), "made" | "missed" | "skipped");
            !once || seen.insert((a.did.clone(), a.task.clone(), a.day.clone()))
        });
        out
    }

    /// Writes down one more thing that happened to it.
    pub fn record(&self, board: &Board, act: &Act) -> Result<()> {
        let list = acts(&map(board, &self.id)?)?;
        let a = list.insert_container(list.len(), LoroMap::new())?;
        for (k, v) in [
            ("did", &act.did),
            ("task", &act.task),
            ("day", &act.day),
            ("field", &act.field),
            ("was", &act.was),
            ("became", &act.became),
            ("by", &act.by),
            ("through", &act.through),
        ] {
            if !v.is_empty() {
                a.insert(k, v.as_str())?;
            }
        }
        a.insert("at", act.at_ms as i64)?;
        Ok(())
    }
}
