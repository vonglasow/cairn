//! How the sync of this device stands, from what its network saw.

use std::collections::{BTreeMap, BTreeSet};

/// Hashes by path.
pub type Hashes = BTreeMap<String, String>;

/// The state of the sync of this device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// The person has no other device.
    Alone,
    /// The other devices hold every change made here.
    UpToDate,
    /// Changes made here wait for the next round.
    Sending,
    /// No other device answered the last round.
    Offline,
}

impl State {
    /// The word an answer carries.
    pub fn as_str(self) -> &'static str {
        match self {
            State::Alone => "alone",
            State::UpToDate => "up-to-date",
            State::Sending => "sending",
            State::Offline => "offline",
        }
    }
}

/// The state, from how many other devices the person has, whether one answered the last round, and how many changes wait.
pub fn state(others: usize, answered: bool, waiting: usize) -> State {
    match (others, answered, waiting) {
        (0, _, _) => State::Alone,
        (_, false, _) => State::Offline,
        (_, true, 0) => State::UpToDate,
        _ => State::Sending,
    }
}

/// What a device does to one note of a board, to follow the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// Put the note in the board, with the hash of what it holds here.
    Hold(String, String),
    /// Take the note out of the board: it was deleted here.
    Drop(String),
    /// Get from another device what the board says, and write it at this path.
    Fetch(String, String),
    /// Delete the note here: another device took it out.
    Remove(String),
}

/// What to do to each note, from what the disk holds, what this device saw last and what the board holds: each a hash by path.
/// An edit here wins over the board; the board's version, when it changed too, is kept beside it.
pub fn notes(disk: &Hashes, seen: &Hashes, held: &Hashes) -> Vec<Note> {
    let paths: BTreeSet<&String> = disk.keys().chain(seen.keys()).chain(held.keys()).collect();
    let mut acts = vec![];
    for p in paths {
        let (d, s, h) = (disk.get(p), seen.get(p), held.get(p));
        match (d, s, h) {
            (Some(d), _, Some(h)) if d == h => {}
            (Some(d), s, h) if Some(d) != s => {
                acts.push(Note::Hold(p.clone(), d.clone()));
                if let Some(h) = h.filter(|h| Some(*h) != s) {
                    acts.push(Note::Fetch(beside(p, h), h.clone()));
                }
            }
            (None, Some(s), Some(h)) if s == h => acts.push(Note::Drop(p.clone())),
            (Some(_), _, None) => acts.push(Note::Remove(p.clone())),
            (_, _, Some(h)) => acts.push(Note::Fetch(p.clone(), h.clone())),
            _ => {}
        }
    }
    acts
}

/// What a device does to one text note, whose words the board holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Text {
    /// Put the words edited here in the board, merged with those edited elsewhere, and write the result here.
    Merge(String),
    /// Write here the words the board holds.
    Write(String),
    /// Take the note out of the board: it was deleted here.
    Drop(String),
    /// Delete the note here: another device took it out.
    Remove(String),
}

/// A note whose words the board holds and merges.
pub fn is_text(path: &str) -> bool {
    [".md", ".markdown", ".txt"]
        .iter()
        .any(|e| path.ends_with(e))
}

/// What to do to each text note, from what the disk holds, what this device saw last and the board's words, each a hash by path; `listed` is every note the board names.
pub fn texts(disk: &Hashes, seen: &Hashes, held: &Hashes, listed: &Hashes) -> Vec<Text> {
    let paths: BTreeSet<&String> = disk.keys().chain(seen.keys()).chain(held.keys()).collect();
    let mut acts = vec![];
    for p in paths.into_iter().filter(|p| is_text(p)) {
        let (d, s, h) = (disk.get(p), seen.get(p), held.get(p));
        let act = match (d, s, h) {
            (Some(d), _, Some(h)) if d == h => None,
            (Some(d), s, _) if Some(d) != s => Some(Text::Merge(p.clone())),
            (Some(_), _, Some(_)) => Some(Text::Write(p.clone())),
            (Some(_), _, None) if listed.contains_key(p) => Some(Text::Merge(p.clone())),
            (Some(_), _, None) => Some(Text::Remove(p.clone())),
            (None, Some(s), Some(h)) if s == h => Some(Text::Drop(p.clone())),
            (None, _, Some(_)) => Some(Text::Write(p.clone())),
            _ => None,
        };
        acts.extend(act);
    }
    acts
}

/// Where the board's version of a note edited on both sides is kept: beside it, its name marked with the hash.
fn beside(path: &str, hash: &str) -> String {
    let mark = &hash[..hash.len().min(8)];
    let named =
        |(stem, ext): &(&str, &str)| !stem.is_empty() && !stem.ends_with('/') && !ext.contains('/');
    match path.rsplit_once('.').filter(named) {
        Some((stem, ext)) => format!("{stem} ({mark}).{ext}"),
        None => format!("{path} ({mark})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_follows_the_devices_the_answers_and_the_changes_waiting() {
        for (others, answered, waiting, is) in [
            (0, false, 0, State::Alone),
            (0, true, 4, State::Alone),
            (1, false, 0, State::Offline),
            (2, false, 3, State::Offline),
            (1, true, 0, State::UpToDate),
            (1, true, 2, State::Sending),
        ] {
            assert_eq!(
                state(others, answered, waiting),
                is,
                "{others} {answered} {waiting}"
            );
        }
        assert_eq!(State::UpToDate.as_str(), "up-to-date");
    }
    #[test]
    fn each_text_note_merges_with_the_board() {
        let h = |pairs: &[(&str, &str)]| -> Hashes {
            pairs
                .iter()
                .map(|(p, x)| (p.to_string(), x.to_string()))
                .collect()
        };
        let p = || "a.md".to_string();
        let a = |x: &str| h(&[("a.md", x)]);
        for (disk, seen, held, listed, acts) in [
            (a("1"), a("1"), a("1"), a("1"), vec![]),
            (a("2"), a("1"), a("1"), a("1"), vec![Text::Merge(p())]),
            (a("2"), a("1"), a("3"), a("3"), vec![Text::Merge(p())]),
            (a("1"), h(&[]), h(&[]), h(&[]), vec![Text::Merge(p())]),
            (a("1"), a("1"), a("2"), a("2"), vec![Text::Write(p())]),
            (a("1"), a("1"), h(&[]), a("1"), vec![Text::Merge(p())]),
            (a("1"), a("1"), h(&[]), h(&[]), vec![Text::Remove(p())]),
            (h(&[]), a("1"), a("1"), a("1"), vec![Text::Drop(p())]),
            (h(&[]), a("1"), a("2"), a("2"), vec![Text::Write(p())]),
            (h(&[]), h(&[]), a("2"), a("2"), vec![Text::Write(p())]),
            (h(&[("b.pdf", "1")]), h(&[]), h(&[]), h(&[]), vec![]),
        ] {
            assert_eq!(
                texts(&disk, &seen, &held, &listed),
                acts,
                "{disk:?} {seen:?} {held:?}"
            );
        }
    }

    #[test]
    fn each_note_follows_the_board_and_an_edit_here_wins() {
        let h = |pairs: &[(&str, &str)]| -> Hashes {
            pairs
                .iter()
                .map(|(p, x)| (p.to_string(), x.to_string()))
                .collect()
        };
        let (s, n) = (|x: &str| x.to_string(), |p: &str| p.to_string());
        for (disk, seen, held, acts) in [
            (
                h(&[("a.md", "1")]),
                h(&[("a.md", "1")]),
                h(&[("a.md", "1")]),
                vec![],
            ),
            (
                h(&[("a.md", "1")]),
                h(&[]),
                h(&[]),
                vec![Note::Hold(n("a.md"), s("1"))],
            ),
            (
                h(&[("a.md", "2")]),
                h(&[("a.md", "1")]),
                h(&[("a.md", "1")]),
                vec![Note::Hold(n("a.md"), s("2"))],
            ),
            (
                h(&[]),
                h(&[("a.md", "1")]),
                h(&[("a.md", "1")]),
                vec![Note::Drop(n("a.md"))],
            ),
            (
                h(&[]),
                h(&[]),
                h(&[("a.md", "1")]),
                vec![Note::Fetch(n("a.md"), s("1"))],
            ),
            (
                h(&[("a.md", "1")]),
                h(&[("a.md", "1")]),
                h(&[("a.md", "2")]),
                vec![Note::Fetch(n("a.md"), s("2"))],
            ),
            (
                h(&[("a.md", "1")]),
                h(&[("a.md", "1")]),
                h(&[]),
                vec![Note::Remove(n("a.md"))],
            ),
            (
                h(&[]),
                h(&[("a.md", "1")]),
                h(&[("a.md", "2")]),
                vec![Note::Fetch(n("a.md"), s("2"))],
            ),
            (h(&[]), h(&[("a.md", "1")]), h(&[]), vec![]),
            (
                h(&[("t/a.md", "2")]),
                h(&[("t/a.md", "1")]),
                h(&[("t/a.md", "3abcdef99")]),
                vec![
                    Note::Hold(n("t/a.md"), s("2")),
                    Note::Fetch(n("t/a (3abcdef9).md"), s("3abcdef99")),
                ],
            ),
            (
                h(&[("v.2/x", "2")]),
                h(&[]),
                h(&[("v.2/x", "3")]),
                vec![
                    Note::Hold(n("v.2/x"), s("2")),
                    Note::Fetch(n("v.2/x (3)"), s("3")),
                ],
            ),
        ] {
            assert_eq!(
                notes(&disk, &seen, &held),
                acts,
                "{disk:?} {seen:?} {held:?}"
            );
        }
    }
}
