//! The labels of a board.

use super::task::{Tasks, label_scope, no, shape};
use super::{Answer, Context, Engine, In, Result};
use crate::doc::Board;
use crate::model::objective::Objective;
use crate::model::{colour, label};
use crate::refusal::Reason;
use loro::LoroMap;
use serde_json::{Value as J, json};
use std::collections::BTreeMap;

const SCOPES: [&str; 3] = ["tasks", "objectives", "both"];

#[derive(Default)]
struct Carriers {
    tasks: Vec<u64>,
    objectives: Vec<u64>,
}

fn objective_maps(e: &Engine) -> Vec<LoroMap> {
    Objective::all(&e.board)
        .into_iter()
        .filter_map(|o| e.board.objective(o.id).ok())
        .collect()
}

/// Every label, kept or carried, and what carries it.
fn every(e: &Engine) -> BTreeMap<String, Carriers> {
    let mut held: BTreeMap<String, Carriers> = BTreeMap::new();
    for name in e.board.labels().keys() {
        if meta_of(e, &name).is_some_and(|m| Board::bool(&m, "kept")) {
            held.entry(name.to_string()).or_default();
        }
    }
    for t in Tasks::of(e).0 {
        for name in &t.labels {
            held.entry(name.clone()).or_default().tasks.extend(t.number);
        }
    }
    for m in objective_maps(e) {
        let n = Board::int(&m, "number") as u64;
        for name in Board::members(&m, "labels") {
            held.entry(name).or_default().objectives.push(n);
        }
    }
    held
}

/// The name of every label, kept or carried.
pub(super) fn names(e: &Engine) -> Vec<String> {
    every(e).into_keys().collect()
}

fn meta_of(e: &Engine, name: &str) -> Option<LoroMap> {
    e.board
        .labels()
        .get(name)?
        .into_container()
        .ok()?
        .into_map()
        .ok()
}

pub(super) fn meta(e: &Engine, name: &str) -> Result<LoroMap> {
    Ok(e.board.labels().ensure_mergeable_map(name)?)
}

fn listing(e: &Engine, onto: Option<&str>) -> J {
    let rows: Vec<J> = every(e)
        .into_iter()
        .filter_map(|(name, c)| {
            let scope = label_scope(e, &name);
            if onto.is_some_and(|o| scope != "both" && scope != o) {
                return None;
            }
            let chosen = meta_of(e, &name).and_then(|m| Board::str(&m, "colour"));
            let colour = chosen.unwrap_or_else(|| colour::of(&name).to_string());
            Some(json!({
                "label": name, "tasks": c.tasks.len(), "objectives": c.objectives.len(),
                "colour": colour, "scope": scope,
            }))
        })
        .collect();
    json!({ "labels": rows })
}

/// Every label, its colour when one was chosen and its scope when it is not both, as an export files it.
pub(super) fn filed(e: &Engine) -> Vec<J> {
    every(e)
        .into_keys()
        .map(|name| {
            let mut o = serde_json::Map::new();
            o.insert("label".into(), json!(name));
            if let Some(c) = meta_of(e, &name).and_then(|m| Board::str(&m, "colour")) {
                o.insert("colour".into(), json!(c));
            }
            let scope = label_scope(e, &name);
            if scope != "both" {
                o.insert("scope".into(), json!(scope));
            }
            J::Object(o)
        })
        .collect()
}

fn answer(e: &Engine) -> Answer {
    Answer {
        shape: "List",
        body: listing(e, None),
    }
}

fn named(said: &str) -> Result<String> {
    label::named(said).map_err(|r| no(r, format!("{said:?}")))
}

fn carried(e: &Engine, said: &str) -> Result<(String, Carriers)> {
    let name = named(said)?;
    every(e)
        .remove_entry(&name)
        .ok_or_else(|| no(Reason::NoSuchLabel, name))
}

fn scope_of(said: &str) -> Result<&'static str> {
    let s = said.trim().to_lowercase();
    if s.is_empty() {
        return Ok("both");
    }
    SCOPES
        .into_iter()
        .find(|x| *x == s)
        .ok_or_else(|| no(Reason::NoSuchScope, said))
}

fn set_scope(e: &Engine, name: &str, c: &Carriers, scope: &str) -> Result<()> {
    if scope == "objectives" && !c.tasks.is_empty() || scope == "tasks" && !c.objectives.is_empty()
    {
        return Err(no(Reason::LabelOutOfScope, name));
    }
    meta(e, name)?.insert("scope", scope)?;
    Ok(())
}

/// Puts `to` in place of `name` on every task and objective carrying it; no `to` takes it off.
fn relabel(e: &mut Engine, cx: &Context, name: &str, to: Option<&str>) -> Result<()> {
    let tasks = Tasks::of(e);
    for was in &tasks.0 {
        if !was.labels.iter().any(|l| l == name) {
            continue;
        }
        let mut t = was.clone();
        t.labels.retain(|l| l != name);
        if let Some(to) = to.filter(|to| !t.labels.iter().any(|l| l == to)) {
            t.labels.push(to.to_string());
            t.labels.sort();
        }
        t.write(&e.board, Some(was))?;
        let after = shape(&tasks, &t).to_string();
        e.record(
            cx,
            "task.edit",
            &t.id,
            shape(&tasks, was).to_string(),
            after,
        )?;
    }
    for m in objective_maps(e) {
        if Board::members(&m, "labels").iter().any(|l| l == name) {
            Board::remove(&m, "labels", name)?;
            if let Some(to) = to {
                Board::add(&m, "labels", to)?;
            }
        }
    }
    Ok(())
}

pub(super) fn list(e: &mut Engine, input: &In) -> Result<Answer> {
    let onto = match input.text("for") {
        Some(f) if f == "tasks" || f == "objectives" => Some(f),
        Some(f) => return Err(no(Reason::NoSuchScope, f)),
        None => None,
    };
    Ok(Answer {
        shape: "List",
        body: listing(e, onto),
    })
}

pub(super) fn new(e: &mut Engine, input: &In) -> Result<Answer> {
    let name = named(input.text("label").unwrap_or_default())?;
    let scope = input.text("scope").map(scope_of).transpose()?;
    let c = every(e).remove(&name).unwrap_or_default();
    meta(e, &name)?.insert("kept", true)?;
    if let Some(scope) = scope {
        set_scope(e, &name, &c, scope)?;
    }
    Ok(answer(e))
}

pub(super) fn colour(e: &mut Engine, input: &In) -> Result<Answer> {
    let (name, _) = carried(e, input.text("label").unwrap_or_default())?;
    let said = input.text("colour").unwrap_or_default();
    let chosen = colour::parse(said).ok_or_else(|| no(Reason::NoSuchColour, said))?;
    meta(e, &name)?.insert("colour", chosen)?;
    Ok(answer(e))
}

pub(super) fn scope(e: &mut Engine, input: &In) -> Result<Answer> {
    let (name, c) = carried(e, input.text("label").unwrap_or_default())?;
    let scope = scope_of(input.text("scope").unwrap_or_default())?;
    set_scope(e, &name, &c, scope)?;
    Ok(answer(e))
}

pub(super) fn delete(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let (name, _) = carried(e, input.text("label").unwrap_or_default())?;
    relabel(e, cx, &name, None)?;
    e.board.labels().delete(&name)?;
    let mut a = answer(e);
    let held = super::views::holding_label(e, &name);
    if let (true, Some(o)) = (held > 0, a.body.as_object_mut()) {
        let views = if held == 1 {
            "view holds"
        } else {
            "views hold"
        };
        let said = format!("{held} {views} the label {name}; it narrows nothing there now");
        o.insert("warnings".into(), json!([said]));
    }
    Ok(a)
}

pub(super) fn rename(e: &mut Engine, input: &In, cx: &mut Context) -> Result<Answer> {
    let (name, _) = carried(e, input.text("label").unwrap_or_default())?;
    let to = named(input.text("to").unwrap_or_default())?;
    if to != name {
        let merged = every(e).contains_key(&to);
        relabel(e, cx, &name, Some(&to))?;
        super::views::relabel(e, &name, &to)?;
        let old = meta(e, &name)?;
        let new = meta(e, &to)?;
        for key in ["colour", "scope"] {
            if let (false, Some(v)) = (merged, Board::str(&old, key)) {
                new.insert(key, v)?;
            }
        }
        if Board::bool(&old, "kept") {
            new.insert("kept", true)?;
        }
        e.board.labels().delete(&name)?;
    }
    Ok(answer(e))
}
