//! The trash: a deleted task waits 30 days, then goes for good.

use super::task::no;
use super::{Answer, Context, Engine, In, Result};
use crate::doc::Board;
use crate::input::day::{Day, moment};
use crate::model::task::Task;
use crate::refusal::Reason;
use serde_json::json;

const KEPT_MS: u64 = 30 * 86_400_000;

/// Puts a task in the trash, with the tasks it was linked to.
pub(super) fn put(e: &Engine, cx: &Context, id: &str, links: &[String]) -> Result<()> {
    let m = e.board.task(id)?;
    m.insert("trashed", cx.now_ms as i64)?;
    m.insert("trashed_links", links.join(" "))?;
    Ok(())
}

fn trashed(e: &Engine) -> Vec<(Task, u64)> {
    let mut all: Vec<(Task, u64)> = e
        .board
        .trashed_ids()
        .iter()
        .filter_map(|id| {
            let at = Board::int(&e.board.find_task(id)?, "trashed") as u64;
            Some((Task::read(&e.board, id)?, at))
        })
        .collect();
    all.sort_by_key(|(_, at)| std::cmp::Reverse(*at));
    all
}

fn numbered(e: &Engine, input: &In) -> Result<Task> {
    let n = input.number("number")?.unwrap_or(0);
    trashed(e)
        .into_iter()
        .map(|(t, _)| t)
        .find(|t| t.number == Some(n))
        .ok_or_else(|| no(Reason::NotInTheTrash, n.to_string()))
}

/// The tasks in the trash, the last deleted first.
pub(super) fn list(e: &Engine, cx: &Context) -> Result<Answer> {
    let trash: Vec<_> = trashed(e)
        .into_iter()
        .filter(|(_, at)| at + KEPT_MS > cx.now_ms)
        .map(|(t, at)| {
            json!({
                "number": t.number,
                "title": t.title,
                "steps": t.steps.len(),
                "at": moment(at),
                "until": Day::of_ms(at + KEPT_MS, &cx.zone).to_string(),
            })
        })
        .collect();
    Ok(Answer {
        shape: "Trash",
        body: json!({ "trash": trash }),
    })
}

/// Puts a task back from the trash, whole.
pub(super) fn restore(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let t = numbered(e, input)?;
    let m = e.board.task(&t.id)?;
    let links = Board::str(&m, "trashed_links").unwrap_or_default();
    m.delete("trashed")?;
    m.delete("trashed_links")?;
    let here = e.board.task_ids();
    for other in links.split(' ').filter(|o| here.iter().any(|h| h == o)) {
        e.board.link(&t.id, other)?;
    }
    e.record(cx, "trash.restore", &t.id, String::new(), t.title.clone())?;
    Ok(Answer {
        shape: "Restored",
        body: json!({ "restored": t.number }),
    })
}

fn purge(e: &mut Engine, cx: &Context, gone: Vec<Task>) -> Result<Vec<u64>> {
    let mut numbers = Vec::new();
    for t in gone {
        e.board.drop_task(&t.id)?;
        e.record(cx, "trash.purge", &t.id, t.title.clone(), String::new())?;
        numbers.extend(t.number);
    }
    numbers.sort();
    Ok(numbers)
}

fn purged(numbers: Vec<u64>) -> Answer {
    Answer {
        shape: "Purged",
        body: json!({ "purged": numbers }),
    }
}

/// Deletes one task in the trash for good.
pub(super) fn purge_one(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let t = numbered(e, input)?;
    purge(e, cx, vec![t]).map(purged)
}

/// Deletes every task in the trash for good.
pub(super) fn empty(e: &mut Engine, cx: &mut Context) -> Result<Answer> {
    let all = trashed(e).into_iter().map(|(t, _)| t).collect();
    purge(e, cx, all).map(purged)
}

/// Deletes for good the tasks in the trash for 30 days; their numbers.
pub(super) fn expired(e: &mut Engine, cx: &Context) -> Result<Vec<u64>> {
    let old = trashed(e)
        .into_iter()
        .filter(|(_, at)| at + KEPT_MS <= cx.now_ms)
        .map(|(t, _)| t)
        .collect();
    purge(e, cx, old)
}
