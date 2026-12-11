//! The steps of a task.

use super::task::{Tasks, no, shape, step_named};
use super::{Answer, Context, Engine, In, Result};
use crate::doc::Board;
use crate::model::task::Task;
use crate::refusal::Reason;
use serde_json::json;

fn answer(t: &Task) -> Answer {
    let steps: Vec<_> = t
        .steps
        .iter()
        .enumerate()
        .map(|(i, s)| json!({"place": i + 1, "title": s.title, "done": s.done}))
        .collect();
    Answer {
        shape: "Steps",
        body: json!({"task": t.number, "steps": steps}),
    }
}

fn the_task(e: &Engine, input: &In) -> Result<Task> {
    let tasks = Tasks::of(e);
    Ok(tasks
        .numbered(input.number("number")?.unwrap_or(0))?
        .clone())
}

fn place(t: &Task, input: &In, arg: &str) -> Result<usize> {
    let said = input.text(arg).unwrap_or_default();
    match said.trim().parse::<i64>() {
        Ok(n) if (1..=t.steps.len() as i64).contains(&n) => Ok(n as usize - 1),
        Ok(_) => Err(no(Reason::NoSuchStep, said)),
        Err(_) => Err(no(Reason::NotUnderstood, format!("{arg}: {said:?}"))),
    }
}

fn done(e: &mut Engine, cx: &Context, was: &Task) -> Result<Answer> {
    let tasks = Tasks::of(e);
    let now = tasks
        .0
        .iter()
        .find(|t| t.id == was.id)
        .cloned()
        .unwrap_or_default();
    e.record(
        cx,
        "task.edit",
        &was.id,
        shape(&tasks, was).to_string(),
        shape(&tasks, &now).to_string(),
    )?;
    Ok(answer(&now))
}

pub(super) fn list(e: &mut Engine, input: &In) -> Result<Answer> {
    Ok(answer(&the_task(e, input)?))
}

pub(super) fn new(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let was = the_task(e, input)?;
    let step = step_named(input.text("title").unwrap_or_default(), input.named("done"))?;
    let m = e.board.task(&was.id)?;
    Board::push_step(&m, &step.title)?.insert("done", step.done)?;
    done(e, cx, &was)
}

pub(super) fn edit(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    if input.named("done") && input.named("not-done") {
        return Err(no(Reason::DoneAndNotDone, ""));
    }
    if !["title", "done", "not-done", "to"]
        .iter()
        .any(|a| input.named(a))
    {
        return Err(no(Reason::NothingToChange, ""));
    }
    let was = the_task(e, input)?;
    let at = place(&was, input, "step")?;
    let to = match input.named("to") {
        true => Some(place(&was, input, "to")?),
        false => None,
    };
    let title = match input.text("title") {
        Some(said) => Some(step_named(said, false)?.title),
        None => None,
    };
    let m = e.board.task(&was.id)?;
    if let Some(s) = Board::step(&m, at) {
        if let Some(title) = title {
            s.insert("title", title.as_str())?;
        }
        if input.named("done") || input.named("not-done") {
            s.insert("done", input.named("done"))?;
        }
    }
    if let Some(to) = to.filter(|to| *to != at) {
        Board::steps(&m)?.mov(at, to)?;
    }
    done(e, cx, &was)
}

pub(super) fn delete(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let was = the_task(e, input)?;
    let at = place(&was, input, "step")?;
    Board::steps(&e.board.task(&was.id)?)?.delete(at, 1)?;
    done(e, cx, &was)
}
