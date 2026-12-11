//! Undo and redo: an act of this person through this surface, played back.

use super::task::no;
use super::{Answer, Context, Engine, In, Result};
use crate::refusal::Reason;
use loro::Frontiers;
use serde_json::json;

const KEPT: usize = 100;

/// One act: when, the board before and after it, and its action.
pub(super) struct Act {
    at: u64,
    before: Frontiers,
    after: Frontiers,
    action: String,
}

/// The acts that may be undone, and those undone that may be redone.
#[derive(Default)]
pub(super) struct Stacks {
    back: Vec<Act>,
    forth: Vec<Act>,
}

/// Keeps an act that changed the board, so it may be undone.
pub(super) fn done(e: &mut Engine, cx: &Context, action: &str, before: Frontiers) {
    let after = e.board.stand();
    if after == before {
        return;
    }
    let s = e.undo.entry((cx.person.clone(), cx.surface)).or_default();
    s.forth.clear();
    s.back.push(Act {
        at: cx.now_ms,
        before,
        after,
        action: action.to_string(),
    });
    if s.back.len() > KEPT {
        s.back.remove(0);
    }
}

/// Undoes the last act kept, or, `forth`, redoes the last one undone.
pub(super) fn undo(e: &mut Engine, input: &In, cx: &mut Context, forth: bool) -> Result<Answer> {
    let since = input.number("since")?.unwrap_or(0);
    let s = e.undo.entry((cx.person.clone(), cx.surface)).or_default();
    let (from, to) = match forth {
        true => (&mut s.forth, &mut s.back),
        false => (&mut s.back, &mut s.forth),
    };
    let Some(last) = from.last().filter(|a| a.at >= since) else {
        let why = if forth {
            Reason::NothingToRedo
        } else {
            Reason::NothingToUndo
        };
        return Err(no(why, ""));
    };
    let before = e.board.stand();
    if !e.board.play_back(&last.before, &last.after)? {
        return Err(no(Reason::ChangedSince, last.action.clone()));
    }
    let action = from.pop().map(|a| a.action).unwrap_or_default();
    to.push(Act {
        at: cx.now_ms,
        before,
        after: e.board.stand(),
        action: action.clone(),
    });
    let (said, key) = match forth {
        true => ("trace.redo", "redone"),
        false => ("trace.undo", "undone"),
    };
    e.record(cx, said, "", String::new(), action.clone())?;
    Ok(Answer {
        shape: if forth { "Redone" } else { "Undone" },
        body: json!({ key: action }),
    })
}
