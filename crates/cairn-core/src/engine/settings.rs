//! The settings in force: device, person and board, the most precise answering.

use super::task::Tasks;
use super::{Answer, Engine, In, Result};
use crate::doc::{Board, Person};
use crate::model::settings::{self, KEYS, Key, Level};
use crate::model::words::Column;
use crate::refusal::{Reason, Refusal};
use loro::{LoroMap, ValueOrContainer};
use serde_json::json;

const PEOPLE: &str = "people";

fn people_of(m: &LoroMap) -> Option<LoroMap> {
    match m.get(PEOPLE)? {
        ValueOrContainer::Container(loro::Container::Map(m)) => Some(m),
        _ => None,
    }
}

fn person_map(e: &Engine) -> Option<LoroMap> {
    let people = match e.person_doc.settings().get(PEOPLE)? {
        ValueOrContainer::Container(loro::Container::Map(m)) => m,
        _ => return None,
    };
    match people.get(&e.person)? {
        ValueOrContainer::Container(loro::Container::Map(m)) => Some(m),
        _ => None,
    }
}

fn written(m: &LoroMap) -> Vec<(String, String)> {
    m.keys()
        .filter(|k| k.as_str() != PEOPLE)
        .map(|k| {
            let v = Board::str(m, &k).unwrap_or_default();
            (k.to_string(), v)
        })
        .collect()
}

fn stored(e: &Engine, level: Level) -> Vec<(String, String)> {
    match level {
        Level::Device => e.local.clone().into_iter().collect(),
        Level::Person => person_map(e).map(|m| written(&m)).unwrap_or_default(),
        Level::Board => written(&e.board.settings()),
    }
}

fn at(e: &Engine, key: &Key, level: Level) -> Option<String> {
    stored(e, level)
        .into_iter()
        .find(|(k, _)| k == key.name)
        .map(|(_, v)| v)
}

fn in_force(e: &Engine, key: &Key) -> (String, &'static str) {
    key.levels
        .iter()
        .find_map(|&l| at(e, key, l).map(|v| (v, l.as_str())))
        .unwrap_or_else(|| (key.default.to_string(), "default"))
}

/// The value in force for a key.
pub(super) fn value(e: &Engine, name: &str) -> String {
    settings::key(name)
        .map(|k| in_force(e, k).0)
        .unwrap_or_default()
}

/// Refuses when a value written at any level reads as nothing its key takes.
pub(super) fn readable(e: &Engine) -> Result<()> {
    for level in Level::ALL {
        for (k, v) in stored(e, level) {
            let Some(key) = settings::key(&k).filter(|key| key.levels.contains(&level)) else {
                continue;
            };
            key.read(&v).map_err(|why| Refusal::new(why, k))?;
        }
    }
    Ok(())
}

/// Every setting in force and where it comes from, and what is written that no key takes.
pub(super) fn show(e: &Engine) -> Result<Answer> {
    let all: Vec<_> = KEYS
        .iter()
        .map(|k| {
            let (value, from) = in_force(e, k);
            let levels: Vec<_> = k.levels.iter().map(|l| l.as_str()).collect();
            json!({"key": k.name, "value": value, "from": from, "levels": levels,
                "kind": k.kind(), "choices": k.choices()})
        })
        .collect();
    let unknown: Vec<_> = Level::ALL
        .into_iter()
        .flat_map(|l| {
            stored(e, l)
                .into_iter()
                .filter(move |(k, _)| !settings::key(k).is_some_and(|key| key.levels.contains(&l)))
                .map(move |(k, _)| json!({"key": k, "level": l.as_str()}))
        })
        .collect();
    Ok(Answer {
        shape: "Config",
        body: json!({"settings": all, "unknown": unknown}),
    })
}

fn aimed(input: &In) -> Result<(&'static Key, Level)> {
    let name = input.text("key").unwrap_or_default();
    let key = settings::key(name).ok_or_else(|| Refusal::new(Reason::ConfigNotAKey, name))?;
    let level = match input.text("level") {
        Some(w) => Level::from_word(w).ok_or_else(|| super::usage(format!("level: {w:?}")))?,
        None => *key.levels.last().unwrap_or(&Level::Board),
    };
    if !key.levels.contains(&level) {
        return Err(Refusal::new(Reason::ConfigStoreKey, name));
    }
    Ok((key, level))
}

pub(super) fn person_mut(e: &Engine) -> Result<LoroMap> {
    let people = e.person_doc.settings().ensure_mergeable_map(PEOPLE)?;
    Ok(people.ensure_mergeable_map(&e.person)?)
}

impl Engine {
    /// Takes the person document, and moves into it the person settings the board still holds.
    pub fn take_person(&mut self, person: Person) -> Result<()> {
        if let Some(kept) = people_of(&self.board.settings()) {
            let to = person.settings().ensure_mergeable_map(PEOPLE)?;
            for name in kept.keys() {
                let Some(ValueOrContainer::Container(loro::Container::Map(from))) = kept.get(&name)
                else {
                    continue;
                };
                let into = to.ensure_mergeable_map(&name)?;
                for (k, v) in written(&from) {
                    if Board::str(&into, &k).is_none() {
                        into.insert(&k, v.as_str())?;
                    }
                }
            }
            self.board.settings().delete(PEOPLE)?;
        }
        self.person_doc = person;
        Ok(())
    }
}

fn changed(key: &Key, value: &str, level: Level, set: bool) -> Answer {
    Answer {
        shape: "ConfigChanged",
        body: json!({"key": key.name, "value": value, "level": level.as_str(), "set": set}),
    }
}

/// Sets a key at a level; the device keeps its own.
pub(super) fn set(e: &mut Engine, input: &In) -> Result<Answer> {
    let (key, level) = aimed(input)?;
    let value = key
        .read(input.text("value").unwrap_or_default())
        .map_err(|why| Refusal::new(why, key.name))?;
    if let Some(c) = key
        .name
        .strip_prefix("columns.")
        .and_then(|k| k.strip_suffix(".on"))
        && value == "false"
        && Tasks::of(e).0.iter().any(|t| t.column.as_str() == c)
    {
        return Err(Refusal::new(Reason::ColumnNotEmpty, c));
    }
    match level {
        Level::Device => {}
        Level::Person => person_mut(e)?.insert(key.name, value.as_str())?,
        Level::Board => e.board.settings().insert(key.name, value.as_str())?,
    }
    Ok(changed(key, &value, level, true))
}

/// Takes a key out of a level, so the level under it answers.
pub(super) fn unset(e: &mut Engine, input: &In) -> Result<Answer> {
    let (key, level) = aimed(input)?;
    if at(e, key, level).is_none() {
        return Err(Refusal::new(Reason::ConfigNotSet, key.name));
    }
    match level {
        Level::Device => {
            e.local.remove(key.name);
        }
        Level::Person => person_mut(e)?.delete(key.name)?,
        Level::Board => e.board.settings().delete(key.name)?,
    }
    Ok(changed(key, &in_force(e, key).0, level, false))
}

/// The column a word names, refused when the board deleted it.
pub(super) fn open_column(e: &Engine, said: &str) -> Result<Column> {
    let c = Column::from_word(said).ok_or_else(|| Refusal::new(Reason::NotAState, said))?;
    match value(e, &format!("columns.{said}.on")) == "false" {
        true => Err(Refusal::new(Reason::ColumnDeleted, said)),
        false => Ok(c),
    }
}
