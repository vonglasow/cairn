//! Conflicts: what a merge left that breaks a rule, read from the board, never kept.

use super::objectives::Objectives;
use super::task::Tasks;
use super::{Answer, Engine, Result};
use crate::model::task::Task;
use serde_json::{Value as J, json};
use std::collections::BTreeSet;

fn way(action: &str, args: J) -> J {
    json!({ "action": action, "args": args })
}

fn edit(n: u64, field: &str, gone: u64) -> J {
    way(
        "task.edit",
        json!({ "number": n.to_string(), field: [format!("-{gone}")] }),
    )
}

fn conflict(rule: &str, mut tasks: Vec<u64>, ways: Vec<J>) -> J {
    tasks.sort_unstable();
    json!({ "rule": rule, "tasks": tasks, "ways": ways })
}

fn reaches(tasks: &Tasks, from: &str, to: &str) -> bool {
    let (mut seen, mut next) = (BTreeSet::new(), vec![from.to_string()]);
    while let Some(one) = next.pop() {
        if !seen.insert(one.clone()) {
            continue;
        }
        if let Some(t) = tasks.0.iter().find(|t| t.id == one) {
            if t.blockers.iter().any(|b| b == to) {
                return true;
            }
            next.extend(t.blockers.iter().cloned());
        }
    }
    false
}

fn cycles(tasks: &Tasks) -> Vec<J> {
    let mut placed = BTreeSet::new();
    let mut out = vec![];
    for t in &tasks.0 {
        if placed.contains(&t.id) || !reaches(tasks, &t.id, &t.id) {
            continue;
        }
        let members: Vec<&Task> = tasks
            .0
            .iter()
            .filter(|u| {
                u.id == t.id || (reaches(tasks, &t.id, &u.id) && reaches(tasks, &u.id, &t.id))
            })
            .collect();
        let mut ways = vec![];
        for a in &members {
            placed.insert(a.id.clone());
            for b in members.iter().filter(|b| a.blockers.contains(&b.id)) {
                if let (Some(x), Some(y)) = (a.number, b.number) {
                    ways.push(edit(x, "blocker", y));
                }
            }
        }
        let numbers = members.iter().filter_map(|m| m.number).collect();
        out.push(conflict("blocking-cycle", numbers, ways));
    }
    out
}

/// Every conflict on the board.
pub(super) fn all(e: &Engine) -> Vec<J> {
    let tasks = Tasks::of(e);
    let objectives = Objectives::of(e);
    let known: BTreeSet<u64> = objectives.0.iter().filter_map(|o| o.number).collect();
    let mut out = cycles(&tasks);
    for t in &tasks.0 {
        let Some(n) = t.number else { continue };
        for p in &t.objectives {
            if let Some(below) = t
                .objectives
                .iter()
                .find(|c| objectives.above(**c).contains(p))
            {
                let ways = vec![edit(n, "objective", *p), edit(n, "objective", *below)];
                out.push(conflict("counted-twice", vec![n], ways));
            }
            if !known.contains(p) {
                out.push(conflict(
                    "serves-deleted",
                    vec![n],
                    vec![edit(n, "objective", *p)],
                ));
            }
        }
        for b in &t.blockers {
            if tasks.number_of(b).is_some() {
                continue;
            }
            let Some(gone) = Task::read(&e.board, b).and_then(|g| g.number) else {
                continue;
            };
            let back = way("trash.restore", json!({ "number": gone.to_string() }));
            out.push(conflict(
                "waits-on-deleted",
                vec![n, gone],
                vec![edit(n, "blocker", gone), back],
            ));
        }
    }
    out
}

/// The conflicts a task is in.
pub(super) fn of(e: &Engine, n: u64) -> Vec<J> {
    all(e)
        .into_iter()
        .filter(|c| c["tasks"].as_array().is_some_and(|t| t.contains(&json!(n))))
        .collect()
}

/// Every conflict on the board, with the ways out of each.
pub(super) fn list(e: &Engine) -> Result<Answer> {
    Ok(Answer {
        shape: "Conflicts",
        body: json!({ "conflicts": all(e) }),
    })
}
