//! A board kept in its folder: the board, its trace, and what this device keeps for itself.

use crate::workspace::Workspace;
use cairn_core::doc::{Board, Person, Trace, format};
use cairn_core::engine::{Engine, IdSource};
use cairn_core::numbers;
use cairn_core::refusal::{Reason, Refusal};
use std::collections::BTreeMap;
use std::collections::hash_map::RandomState;
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use toml_edit::{DocumentMut, Item, Table, value};

/// The file of a board in its folder.
pub(crate) const BOARD: &str = "board.loro";
/// The file of its trace.
pub(crate) const TRACE: &str = "trace.loro";
const LOCAL: &str = "local.toml";

/// The wall clock, in ms since 1970.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

pub(crate) fn random() -> u64 {
    RandomState::new().build_hasher().finish()
}

/// Ids no other device gives: ULIDs, the time first.
pub struct Ulids;

impl IdSource for Ulids {
    fn next_id(&mut self) -> String {
        const DIGITS: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
        let rand = (u128::from(random()) << 16 | u128::from(random() & 0xffff)) & ((1 << 80) - 1);
        let n = u128::from(now_ms()) << 80 | rand;
        (0..26)
            .map(|i| DIGITS[(n >> (125 - 5 * i) & 31) as usize] as char)
            .collect()
    }
}

fn unusable(at: &Path, e: impl std::fmt::Display) -> Refusal {
    Refusal::new(Reason::StoreUnusable, format!("{}: {e}", at.display()))
}

/// The SHA-256 of bytes, in hex.
pub(crate) fn sum(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Writes a file whole and on the disk: after a power cut, the old one or the new one, never a part.
pub(crate) fn write(at: &Path, bytes: &[u8]) -> Result<(), Refusal> {
    use std::io::Write;
    let tmp = at.with_extension(format!("{:x}.new", random()));
    fs::File::create(&tmp)
        .and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
        .map_err(|e| unusable(&tmp, e))?;
    fs::rename(&tmp, at).map_err(|e| unusable(at, e))?;
    synced(at)
}

/// Puts on the disk the folder of a file just renamed into it.
pub(crate) fn synced(at: &Path) -> Result<(), Refusal> {
    #[cfg(unix)]
    if let Some(folder) = at.parent() {
        fs::File::open(folder)
            .and_then(|d| d.sync_all())
            .map_err(|e| unusable(folder, e))?;
    }
    #[cfg(not(unix))]
    let _ = at;
    Ok(())
}

/// Whether the board or the trace file of a folder reads; one not there reads.
pub(crate) fn reads(folder: &Path, name: &str) -> Result<bool, Refusal> {
    let bytes = match crate::vault::read(folder, &folder.join(name)) {
        Ok(None) => return Ok(true),
        Ok(Some(b)) => b,
        Err(r) if r.reason == Reason::StoreUnreadable => return Ok(false),
        Err(r) => return Err(r),
    };
    Ok(match name {
        TRACE => Trace::load(&bytes, 1).is_ok(),
        _ => Board::load(&bytes, 1).is_ok(),
    })
}

/// Copies the board or trace file of a folder that does not read beside it, once for the same bytes; says the copy.
pub(crate) fn aside(folder: &Path, name: &str, stamp: &str) -> Result<Option<PathBuf>, Refusal> {
    if reads(folder, name)? {
        return Ok(None);
    }
    let at = folder.join(name);
    let bytes = fs::read(&at).map_err(|e| unusable(&at, e))?;
    let stem = name.trim_end_matches(".loro");
    let prefix = format!("{stem}.damaged-");
    let kept = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .find(|e| {
            e.file_name().to_string_lossy().starts_with(&prefix)
                && fs::read(e.path()).is_ok_and(|b| b == bytes)
        });
    if let Some(k) = kept {
        return Ok(Some(k.path()));
    }
    let copy = folder.join(format!("{prefix}{stamp}.loro"));
    write(&copy, &bytes)?;
    Ok(Some(copy))
}

fn sweep(folder: &Path) {
    let cut = fs::read_dir(folder).into_iter().flatten().flatten();
    for e in cut.filter(|e| e.file_name().to_string_lossy().ends_with(".new")) {
        let _ = fs::remove_file(e.path());
    }
}

/// What this device keeps of a board: its peer, and the settings of its own level.
pub struct Local {
    doc: DocumentMut,
}

impl Local {
    /// What this device keeps of the board in this folder.
    pub fn read(folder: &Path) -> Result<Local, Refusal> {
        let at = folder.join(LOCAL);
        let text = fs::read_to_string(&at).unwrap_or_default();
        let mut doc: DocumentMut = text.parse().map_err(|e| unusable(&at, e))?;
        if doc.get("peer").and_then(Item::as_str).is_none() {
            doc["peer"] = value(format!("{:x}", random()));
        }
        Ok(Local { doc })
    }

    fn peer(&self) -> u64 {
        let p = self.doc.get("peer").and_then(Item::as_str).unwrap_or("1");
        u64::from_str_radix(p, 16).unwrap_or(1)
    }

    /// The settings of this device's level.
    pub fn settings(&self) -> BTreeMap<String, String> {
        self.doc
            .get("settings")
            .and_then(Item::as_table)
            .into_iter()
            .flat_map(|t| t.iter())
            .filter_map(|(k, v)| Some((k.to_string(), v.as_str()?.to_string())))
            .collect()
    }

    /// Where the board's notes were last kept on this device.
    pub fn notes(&self) -> Option<std::path::PathBuf> {
        self.doc.get("notes").and_then(Item::as_str).map(Into::into)
    }

    /// Says where the board's notes are now kept on this device.
    pub fn set_notes(&mut self, at: &Path) {
        self.doc["notes"] = value(at.display().to_string());
    }

    /// Sets a setting of this device's level, or takes it out.
    pub fn set(&mut self, key: &str, to: Option<&str>) {
        let t = self.doc["settings"].or_insert(Item::Table(Table::new()));
        match to {
            Some(v) => t[key] = value(v),
            None => {
                if let Some(t) = t.as_table_mut() {
                    t.remove(key);
                }
            }
        }
    }
}

const PERSON: &str = "person.loro";

/// The person document of this device, from the data folder, or a new one.
pub fn person(data: &Path) -> Result<Person, Refusal> {
    let at = data.join("cairn").join(PERSON);
    match fs::read(&at) {
        Ok(bytes) => Person::load(&bytes, random()),
        Err(_) => Person::new(random()),
    }
}

/// Writes the person document whole into the data folder.
pub fn save_person(data: &Path, person: &Person) -> Result<(), Refusal> {
    let dir = data.join("cairn");
    fs::create_dir_all(&dir).map_err(|e| unusable(&dir, e))?;
    write(&dir.join(PERSON), &person.snapshot()?)
}

/// Writes a board and its trace in their folder, each whole and sealed.
pub fn save_board(folder: &Path, board: &Board, trace: &Trace) -> Result<(), Refusal> {
    crate::vault::write(folder, &folder.join(BOARD), &board.snapshot()?)?;
    crate::vault::write(folder, &folder.join(TRACE), &trace.snapshot()?)
}

/// A board open in its folder.
pub struct Store {
    /// The engine over the board.
    pub engine: Engine,
    /// What this device keeps of it.
    pub local: Local,
    /// The notes folder it was opened with.
    pub notes: std::path::PathBuf,
    folder: std::path::PathBuf,
}

/// The name of this device, from the environment given.
pub fn device_named(vars: &std::collections::HashMap<String, String>) -> String {
    ["HOSTNAME", "COMPUTERNAME"]
        .iter()
        .find_map(|k| vars.get(*k).filter(|v| !v.is_empty()).cloned())
        .or_else(|| {
            let out = std::process::Command::new("hostname").output().ok()?;
            let name = String::from_utf8(out.stdout).ok()?;
            let name = name.trim().split('.').next().unwrap_or_default();
            (!name.is_empty()).then(|| name.to_string())
        })
        .unwrap_or_else(|| "device".into())
}

impl Store {
    /// Opens the board of a workspace, makes it when there is none yet, and gives it the person document.
    pub fn open(
        ws: &Workspace,
        person: &Person,
        device: &str,
        keep: &dyn cairn_crypto::Keep,
    ) -> Result<Store, Refusal> {
        let folder = ws.folder.clone();
        fs::create_dir_all(&folder).map_err(|e| unusable(&folder, e))?;
        sweep(&folder);
        crate::vault::open(&folder, keep)?;
        crate::files::sort_notes(&ws.notes)?;
        let mut local = Local::read(&folder)?;
        if local.notes().is_none() {
            local.set_notes(&ws.notes);
        }
        let peer = local.peer();
        let board = match crate::vault::read(&folder, &folder.join(BOARD))? {
            Some(bytes) => Board::load(&bytes, peer)?,
            None => {
                let b = Board::new(peer)?;
                format::stamp(&b)?;
                for range in ["", "/objective", "/series"] {
                    numbers::start(&b, &format!("{device}{range}"))?;
                }
                b
            }
        };
        let trace = match crate::vault::read(&folder, &folder.join(TRACE))? {
            Some(bytes) => Trace::load(&bytes, peer)?,
            None => Trace::new(peer)?,
        };
        let notes = Some(ws.notes.display().to_string());
        board.id(|| Ulids.next_id())?;
        let mut engine = Engine::new(board, trace, peer, device, notes);
        engine.take_person(person.clone())?;
        engine.number_what_waits()?;
        let store = Store {
            engine,
            local,
            notes: ws.notes.clone(),
            folder,
        };
        store.save()?;
        Ok(store)
    }

    /// The id of its board.
    pub fn id(&self) -> Result<String, Refusal> {
        self.engine.board.id(|| Ulids.next_id())
    }

    /// Writes the board, its trace and what this device keeps, each whole.
    pub fn save(&self) -> Result<(), Refusal> {
        save_board(&self.folder, &self.engine.board, &self.engine.trace)?;
        write(
            &self.folder.join(LOCAL),
            self.local.doc.to_string().as_bytes(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::Why;
    use cairn_core::engine::{Context, Request};
    use cairn_core::model::words::Surface;

    fn ask(s: &mut Store, r: Request) -> serde_json::Value {
        let mut ids = Ulids;
        let mut cx = Context {
            person: "ana".into(),
            surface: Surface::CommandLine,
            now_ms: now_ms(),
            zone: jiff::tz::TimeZone::system(),
            ids: &mut ids,
            device: s.local.settings(),
            given: None,
        };
        s.engine.ask(&r, &mut cx).unwrap().body
    }

    #[test]
    fn a_board_reopened_from_its_folder_is_as_it_was_left() {
        let folder_kept = tempfile::tempdir().unwrap();
        let folder = folder_kept
            .path()
            .join(format!("cairn-store-{}", std::process::id()));
        let ws = Workspace {
            name: None,
            notes: folder.join("notes"),
            folder: folder.clone(),
            why: Why::Flag,
            file: None,
            here: false,
        };
        let person = Person::default();
        let mut s = Store::open(
            &ws,
            &person,
            "laptop",
            &cairn_crypto::Folder(ws.folder.join("keys")),
        )
        .unwrap();
        ask(&mut s, Request::new("task.new").text("title", "One"));
        s.local.set("window.theme", Some("dark"));
        s.save().unwrap();
        let mut again = Store::open(
            &ws,
            &person,
            "laptop",
            &cairn_crypto::Folder(ws.folder.join("keys")),
        )
        .unwrap();
        assert_eq!(again.local.peer(), s.local.peer());
        assert_eq!(again.local.settings()["window.theme"], "dark");
        assert_eq!(
            ask(&mut again, Request::new("task.list"))["tasks"][0]["title"],
            "One"
        );
        again.local.set("window.theme", None);
        assert!(again.local.settings().is_empty());
        let id = Ulids.next_id();
        assert_eq!(id.len(), 26);
        assert_ne!(id, Ulids.next_id());
        let cut = folder.join("board.1f2e.new");
        fs::write(&cut, "half a bo").unwrap();
        s.save().unwrap();
        drop(s);
        let after = Store::open(
            &ws,
            &person,
            "laptop",
            &cairn_crypto::Folder(ws.folder.join("keys")),
        )
        .unwrap();
        assert_eq!(
            ask(&mut { after }, Request::new("task.list"))["tasks"][0]["title"],
            "One"
        );
        assert!(!cut.exists(), "a write cut short is left behind");
        fs::write(folder.join(BOARD), "not a board").unwrap();
        assert!(
            Store::open(
                &ws,
                &person,
                "laptop",
                &cairn_crypto::Folder(ws.folder.join("keys"))
            )
            .is_err()
        );
    }
}
