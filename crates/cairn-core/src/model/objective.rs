//! An objective, as the board's tree holds it.

use crate::doc::Board;
use crate::input::day::Day;
use crate::model::words::{ObjectiveState, Priority};
use crate::refusal::Refusal;
use loro::{TreeID, TreeParentId};

/// Everything an objective carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Objective {
    /// Its node in the tree.
    pub id: TreeID,
    /// The short number; none until the device has one to give.
    pub number: Option<u64>,
    /// What it is called.
    pub title: String,
    /// What it is about.
    pub description: String,
    /// Where it stands.
    pub state: ObjectiveState,
    /// How much it matters.
    pub priority: Priority,
    /// Its labels, sorted.
    pub labels: Vec<String>,
    /// The day it is wanted by.
    pub deadline: Option<Day>,
    /// How long it should take, in seconds.
    pub estimate: u64,
    /// The node it sits under.
    pub parent: Option<TreeID>,
    /// The numbers of the objectives it waits on, sorted.
    pub waits_on: Vec<u64>,
}

type Result<T> = std::result::Result<T, Refusal>;

impl Objective {
    /// An objective for a new node, with the defaults.
    pub fn new(id: TreeID) -> Objective {
        Objective {
            id,
            number: None,
            title: String::new(),
            description: String::new(),
            state: ObjectiveState::Active,
            priority: Priority::Normal,
            labels: vec![],
            deadline: None,
            estimate: 0,
            parent: None,
            waits_on: vec![],
        }
    }

    fn read(board: &Board, id: TreeID, parent: Option<TreeID>) -> Option<Objective> {
        let m = board.objective(id).ok()?;
        let number = Board::int(&m, "number");
        Some(Objective {
            id,
            number: (number > 0).then_some(number as u64),
            title: Board::str(&m, "title").unwrap_or_default(),
            description: board.text(&m, "description"),
            state: Board::str(&m, "state")
                .and_then(|s| ObjectiveState::from_word(&s))
                .unwrap_or(ObjectiveState::Active),
            priority: Board::str(&m, "priority")
                .and_then(|s| Priority::from_word(&s))
                .unwrap_or_default(),
            labels: Board::members(&m, "labels"),
            deadline: Board::str(&m, "deadline").and_then(|d| Day::parse(&d)),
            estimate: Board::int(&m, "estimate") as u64,
            parent,
            waits_on: {
                let mut v: Vec<u64> = Board::members(&m, "waits_on")
                    .iter()
                    .filter_map(|n| n.parse().ok())
                    .collect();
                v.sort_unstable();
                v
            },
        })
    }

    /// Every objective, in the order of the tree: each one, then the ones under it, at any depth.
    pub fn all(board: &Board) -> Vec<Objective> {
        fn under(
            board: &Board,
            at: TreeParentId,
            parent: Option<TreeID>,
            out: &mut Vec<Objective>,
        ) {
            for id in board.objectives().children(at).unwrap_or_default() {
                out.extend(Objective::read(board, id, parent));
                under(board, TreeParentId::Node(id), Some(id), out);
            }
        }
        let mut out = vec![];
        under(board, TreeParentId::Root, None, &mut out);
        out
    }

    /// Writes down what differs from `before`.
    pub fn write(&self, board: &Board, before: Option<&Objective>) -> Result<()> {
        let m = board.objective(self.id)?;
        let fresh = before.is_none();
        let was = before.cloned().unwrap_or_else(|| Objective::new(self.id));
        if fresh || self.number != was.number {
            m.insert("number", self.number.unwrap_or(0) as i64)?;
        }
        if fresh || self.title != was.title {
            m.insert("title", self.title.as_str())?;
        }
        if fresh || self.state != was.state {
            m.insert("state", self.state.as_str())?;
        }
        if fresh || self.priority != was.priority {
            m.insert("priority", self.priority.as_str())?;
        }
        if fresh || self.estimate != was.estimate {
            m.insert("estimate", self.estimate as i64)?;
        }
        if self.deadline != was.deadline {
            match self.deadline {
                Some(d) => m.insert("deadline", d.to_string())?,
                None => m.delete("deadline")?,
            }
        }
        if self.description != was.description {
            board.set_text(&m, "description", &self.description)?;
        }
        let numbers = |v: &[u64]| v.iter().map(u64::to_string).collect::<Vec<_>>();
        let sets = [
            ("labels", self.labels.clone(), was.labels.clone()),
            ("waits_on", numbers(&self.waits_on), numbers(&was.waits_on)),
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objectives_read_back_in_the_order_of_the_tree() {
        let b = Board::new(1).unwrap();
        let tree = b.objectives();
        let one = tree.create(TreeParentId::Root).unwrap();
        let two = tree.create(TreeParentId::Root).unwrap();
        let sub = tree.create(TreeParentId::Node(one)).unwrap();
        for (id, n, t) in [(one, 1, "One"), (two, 2, "Two"), (sub, 3, "Sub")] {
            let mut o = Objective::new(id);
            o.number = Some(n);
            o.title = t.into();
            o.write(&b, None).unwrap();
        }
        let mut o = Objective::read(&b, sub, Some(one)).unwrap();
        let was = o.clone();
        o.labels = vec!["spec".into()];
        o.waits_on = vec![2];
        o.deadline = Day::parse("2026-12-01");
        o.state = ObjectiveState::Reached;
        o.write(&b, Some(&was)).unwrap();
        let all = Objective::all(&b);
        let got: Vec<(&str, Option<TreeID>)> =
            all.iter().map(|o| (o.title.as_str(), o.parent)).collect();
        assert_eq!(got, [("One", None), ("Sub", Some(one)), ("Two", None)]);
        assert_eq!(all[1], o);
    }
}
