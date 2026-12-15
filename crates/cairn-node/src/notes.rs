//! The notes of a board on disk, kept as the board says: each note by its path and the hash of what it holds.

use crate::pair::Shared;
use crate::store::sum;
use cairn_core::refusal::{Reason, Refusal};
use cairn_core::sync::{Hashes, Note, Text, is_text, notes, texts};
use serde_json::{Value as J, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Mutex;

/// What this device saw of a note: the hash, and the length and time of the file it was read from.
type Seen = BTreeMap<String, (String, u64, u64)>;

const SEEN: &str = "notes-seen.json";

/// The stand of the board each text note here was last written from, by path, in hexadecimal.
const BASES: &str = "notes-bases.json";

type Bases = BTreeMap<String, Vec<u8>>;

fn bases(folder: &Path) -> Bases {
    let j: J = fs::read(folder.join(BASES))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let unhex = |h: &str| {
        (0..h.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(h.get(i..i + 2)?, 16).ok())
            .collect::<Option<Vec<u8>>>()
    };
    let kept = j.as_object().into_iter().flatten();
    kept.filter_map(|(p, v)| Some((p.clone(), unhex(v.as_str()?)?)))
        .collect()
}

fn keep_bases(folder: &Path, b: &Bases) -> Result<(), Refusal> {
    let hex = |v: &[u8]| v.iter().map(|x| format!("{x:02x}")).collect::<String>();
    let j: serde_json::Map<String, J> = b.iter().map(|(p, v)| (p.clone(), json!(hex(v)))).collect();
    crate::store::write(&folder.join(BASES), J::Object(j).to_string().as_bytes())
}

/// Writes here the words the board holds for a text note, and keeps the stand they come from.
fn written(
    s: &Shared,
    path: &str,
    at: Vec<u8>,
    now: &mut Seen,
    b: &mut Bases,
) -> Result<(), Refusal> {
    let Some(words) = s.board.note_text(path) else {
        return Ok(());
    };
    let to = s.notes.join(path);
    if fs::read(&to).ok().as_deref() != Some(words.as_bytes()) {
        if let Some(d) = to.parent() {
            fs::create_dir_all(d).map_err(|e| failed(d, e))?;
        }
        crate::store::write(&to, words.as_bytes())?;
    }
    let hash = sum(words.as_bytes());
    if let Ok(meta) = fs::metadata(&to) {
        let (len, at) = stamp(&meta);
        now.insert(path.to_string(), (hash.clone(), len, at));
    }
    s.board.hold_note(path, &hash)?;
    b.insert(path.to_string(), at);
    Ok(())
}

/// One meeting at a time reads and writes the notes and what was seen of them.
static ONE: Mutex<()> = Mutex::new(());

fn failed(at: &Path, e: impl std::fmt::Display) -> Refusal {
    Refusal::new(Reason::StoreUnusable, format!("{}: {e}", at.display()))
}

fn seen(folder: &Path) -> Seen {
    let read = fs::read(folder.join(SEEN)).ok();
    let j: J = read
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let kept = j.as_object().into_iter().flatten().filter_map(|(p, v)| {
        let n = |i: usize| v.get(i).and_then(J::as_u64);
        Some((p.clone(), (v.get(0)?.as_str()?.to_string(), n(1)?, n(2)?)))
    });
    kept.collect()
}

fn keep(folder: &Path, seen: &Seen) -> Result<(), Refusal> {
    let j: serde_json::Map<String, J> = seen
        .iter()
        .map(|(p, (h, len, at))| (p.clone(), json!([h, len, at])))
        .collect();
    crate::store::write(&folder.join(SEEN), J::Object(j).to_string().as_bytes())
}

fn stamp(meta: &fs::Metadata) -> (u64, u64) {
    let at = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    (meta.len(), at.map_or(0, |d| d.as_millis() as u64))
}

/// Each file under the notes folder that syncs, by its path there, with its metadata.
fn each(notes: &Path, mut f: impl FnMut(&Path, String, &fs::Metadata)) {
    let mut dirs = vec![notes.to_path_buf()];
    while let Some(d) = dirs.pop() {
        for e in fs::read_dir(&d).into_iter().flatten().flatten() {
            let (path, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
            let Ok(meta) = e.metadata() else { continue };
            if name.starts_with('.') || name.ends_with(".new") {
                continue;
            }
            if meta.is_dir() {
                dirs.push(path);
                continue;
            }
            let Ok(rel) = path.strip_prefix(notes) else {
                continue;
            };
            let rel = rel.to_string_lossy().replace('\\', "/");
            f(&path, rel, &meta);
        }
    }
}

/// Each file under the notes folder, by its path there, with its hash and stamp; a file read before and unchanged is not read again.
fn scan(notes: &Path, seen: &Seen) -> Seen {
    let mut found = Seen::new();
    each(notes, |path, rel, meta| {
        let (len, at) = stamp(meta);
        let hash = match seen.get(&rel) {
            Some((h, l, a)) if (*l, *a) == (len, at) => h.clone(),
            _ => match fs::read(path) {
                Ok(b) => sum(&b),
                Err(_) => return,
            },
        };
        found.insert(rel, (hash, len, at));
    });
    found
}

/// The size and time of each file under the notes folder that syncs, read without opening one.
pub fn stamps(notes: &Path) -> BTreeMap<String, (u64, u64)> {
    let mut found = BTreeMap::new();
    each(notes, |_, rel, meta| {
        found.insert(rel, stamp(meta));
    });
    found
}

/// What the notes looked like at the last look, and whether they moved since the last sync.
#[derive(Default)]
pub struct Look<T> {
    last: Option<T>,
    moved: bool,
}

impl<T: PartialEq> Look<T> {
    /// Takes a new look; true once the notes moved and then stayed as they were for one look.
    pub fn settled(&mut self, now: T) -> bool {
        let still = self.last.as_ref() == Some(&now);
        let first = self.last.is_none();
        self.last = Some(now);
        match (first, still) {
            (true, _) => false,
            (_, false) => {
                self.moved = true;
                false
            }
            (_, true) => std::mem::take(&mut self.moved),
        }
    }
}

fn hashes(s: &Seen) -> Hashes {
    s.iter()
        .map(|(p, (h, _, _))| (p.clone(), h.clone()))
        .collect()
}

/// Puts the notes edited here in the board and deletes the ones another device took out; answers the notes to get from another device, by path and hash.
pub fn follow(s: &Shared) -> Result<Vec<(String, String)>, Refusal> {
    let _one = ONE.lock().map_err(|e| failed(&s.folder, e))?;
    let was = seen(&s.folder);
    let mut now = scan(&s.notes, &was);
    let held: Hashes = s
        .board
        .note_texts()
        .into_iter()
        .filter_map(|p| Some((sum(s.board.note_text(&p)?.as_bytes()), p)))
        .map(|(h, p)| (p, h))
        .collect();
    let listed = s.board.notes();
    let mut b = bases(&s.folder);
    for act in texts(&hashes(&now), &hashes(&was), &held, &listed) {
        match act {
            Text::Merge(p) => {
                let Ok(words) = fs::read_to_string(s.notes.join(&p)) else {
                    continue;
                };
                let at = s
                    .board
                    .write_note_text(&p, b.get(&p).map(Vec::as_slice), &words)?;
                written(s, &p, at, &mut now, &mut b)?;
            }
            Text::Write(p) => written(s, &p, s.board.stand().encode(), &mut now, &mut b)?,
            Text::Drop(p) => {
                s.board.drop_note_text(&p)?;
                s.board.drop_note(&p)?;
                b.remove(&p);
            }
            Text::Remove(p) => {
                let _ = fs::remove_file(s.notes.join(&p));
                now.remove(&p);
                b.remove(&p);
            }
        }
    }
    keep_bases(&s.folder, &b)?;
    let merged = |p: &String| is_text(p) && (held.contains_key(p) || now.contains_key(p));
    let apart = |h: &Hashes| -> Hashes {
        h.iter()
            .filter(|(p, _)| !merged(p))
            .map(|(p, x)| (p.clone(), x.clone()))
            .collect()
    };
    let mut wants = vec![];
    for act in notes(
        &apart(&hashes(&now)),
        &apart(&hashes(&was)),
        &apart(&listed),
    ) {
        match act {
            Note::Hold(p, h) => s.board.hold_note(&p, &h)?,
            Note::Drop(p) => s.board.drop_note(&p)?,
            Note::Remove(p) => {
                let _ = fs::remove_file(s.notes.join(&p));
                now.remove(&p);
            }
            Note::Fetch(p, h) => wants.push((p, h)),
        }
    }
    keep(&s.folder, &now)?;
    Ok(wants)
}

/// Writes a note got from another device, when it holds what the board says and the file was not edited here since.
pub fn write(s: &Shared, path: &str, hash: &str, bytes: &[u8]) -> Result<(), Refusal> {
    let to = s.notes.join(path);
    if sum(bytes) != hash || path.split('/').any(|p| p == ".." || p.is_empty()) {
        return Ok(());
    }
    let _one = ONE.lock().map_err(|e| failed(&s.folder, e))?;
    let mut now = seen(&s.folder);
    let there = fs::read(&to).ok().map(|b| sum(&b));
    if there.is_some() && there.as_ref() != now.get(path).map(|k| &k.0) {
        return Ok(());
    }
    if let Some(d) = to.parent() {
        fs::create_dir_all(d).map_err(|e| failed(d, e))?;
    }
    crate::store::write(&to, bytes)?;
    if let Ok(meta) = fs::metadata(&to) {
        let (len, at) = stamp(&meta);
        now.insert(path.to_string(), (hash.to_string(), len, at));
    }
    keep(&s.folder, &now)
}

/// What a note of one of these boards holds, found by its hash.
pub fn find(boards: &[Shared], hash: &str) -> Option<Vec<u8>> {
    boards.iter().find_map(|s| {
        let kept = seen(&s.folder);
        let path = kept.iter().find(|(_, (h, _, _))| h == hash)?.0;
        fs::read(s.notes.join(path)).ok().filter(|b| sum(b) == hash)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stamps_of_the_notes_change_with_a_note_and_not_with_a_hidden_file() {
        let kept = tempfile::tempdir().unwrap();
        let notes = kept.path();
        fs::create_dir_all(notes.join("tasks/1")).unwrap();
        fs::write(notes.join("tasks/1/a.md"), "one").unwrap();
        let first = stamps(notes);
        fs::write(notes.join(".obsidian"), "moved").unwrap();
        assert_eq!(stamps(notes), first);
        fs::write(notes.join("tasks/1/a.md"), "one more").unwrap();
        assert_ne!(stamps(notes), first);
    }

    #[test]
    fn a_change_of_the_notes_asks_for_a_sync_once_the_writes_stop() {
        let mut look = Look::default();
        let seen: Vec<bool> = [1, 1, 2, 3, 3, 3, 4, 4]
            .into_iter()
            .map(|n| look.settled(n))
            .collect();
        assert_eq!(seen, [false, false, false, false, true, false, false, true]);
    }
}
