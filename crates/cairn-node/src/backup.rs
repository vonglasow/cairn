//! The backups of a board, each a folder beside it: its documents, its notes, and when it was made.

use crate::files;
use crate::place::Place;
use crate::workspace::Workspace;
use cairn_core::doc::{Board, format};
use cairn_core::model::backup;
use cairn_core::refusal::{Reason, Refusal};
use serde_json::{Value as J, json};
use std::fs;
use std::path::{Path, PathBuf};

const DOCUMENTS: [&str; 2] = ["board.loro", "trace.loro"];

/// The backups of one board.
pub struct Backups {
    board: PathBuf,
    notes: PathBuf,
    kept: PathBuf,
    place: Place,
    group: cairn_crypto::Key,
    to: String,
}

fn files(dir: &Path, under: &str) -> Vec<(String, PathBuf)> {
    let mut out = vec![];
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = format!("{under}{}", e.file_name().to_string_lossy());
        match e.path().is_dir() {
            true => out.extend(files(&e.path(), &format!("{name}/"))),
            false => out.push((name, e.path())),
        }
    }
    out
}

fn failed(at: &Path) -> impl Fn(std::io::Error) -> Refusal + '_ {
    move |e| Refusal::new(Reason::NotWritten, format!("{}: {e}", at.display()))
}

fn copy(from: &Path, to: &Path) -> Result<(), Refusal> {
    let new = to.with_extension("new");
    fs::copy(from, &new)
        .and_then(|_| fs::OpenOptions::new().write(true).open(&new)?.sync_all())
        .map_err(failed(&new))?;
    fs::rename(&new, to).map_err(failed(to))?;
    crate::store::synced(to)
}

impl Backups {
    /// The backups of a workspace's board, kept in its folder.
    pub fn of(ws: &Workspace) -> Backups {
        Backups {
            board: ws.folder.clone(),
            notes: ws.notes.clone(),
            kept: ws.folder.join("backups"),
            place: Place::Here,
            group: [0; 32],
            to: String::new(),
        }
    }

    /// The same backups, each sent to a place, sealed with the key of the person's devices.
    pub(crate) fn at(self, place: Place, group: cairn_crypto::Key, to: &str) -> Backups {
        Backups {
            place: place.within(&self.kept),
            group,
            to: to.to_string(),
            ..self
        }
    }

    fn name(n: u64) -> String {
        format!("{n}.cairn")
    }

    /// The numbers known at the place, as last read there.
    fn there(&self) -> Vec<u64> {
        let said = fs::read_to_string(self.kept.join("there")).unwrap_or_default();
        let mut lines = said.lines();
        match lines.next() == Some(self.to.as_str()) && self.place != Place::Here {
            true => lines.filter_map(|l| l.parse().ok()).collect(),
            false => vec![],
        }
    }

    fn remote(&self) -> Result<Vec<u64>, Refusal> {
        let names = self.place.list()?;
        let numbers: Vec<u64> = names
            .iter()
            .filter_map(|n| n.strip_suffix(".cairn")?.parse().ok())
            .collect();
        let said: Vec<String> = numbers.iter().map(u64::to_string).collect();
        fs::create_dir_all(&self.kept).map_err(failed(&self.kept))?;
        crate::store::write(
            &self.kept.join("there"),
            format!("{}\n{}\n", self.to, said.join("\n")).as_bytes(),
        )?;
        Ok(numbers)
    }

    fn pack(&self, n: u64) -> Result<Vec<u8>, Refusal> {
        let at = self.kept.join(n.to_string());
        let gz = flate2::write::GzEncoder::new(vec![], flate2::Compression::default());
        let mut tar = tar::Builder::new(gz);
        for (rel, path) in files(&at, "") {
            let bytes = match DOCUMENTS.contains(&rel.as_str()) {
                true => crate::vault::read(&self.board, &path)?.unwrap_or_default(),
                false => fs::read(&path).map_err(failed(&path))?,
            };
            let mut h = tar::Header::new_gnu();
            h.set_size(bytes.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            tar.append_data(&mut h, &rel, &bytes[..])
                .map_err(failed(&path))?;
        }
        let gz = tar
            .into_inner()
            .and_then(flate2::write::GzEncoder::finish)
            .map_err(failed(&at))?;
        cairn_crypto::seal(&self.group, &gz)
            .map_err(|e| Refusal::new(Reason::DamagedBackup, e.to_string()))
    }

    fn unpack(&self, n: u64, sealed: &[u8]) -> Result<(), Refusal> {
        use std::io::Read;
        let damaged = |e: String| Refusal::new(Reason::DamagedBackup, format!("backup {n}: {e}"));
        let gz = cairn_crypto::open(&self.group, sealed).map_err(|e| damaged(e.to_string()))?;
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(&gz[..]));
        let at = self.kept.join(n.to_string());
        for e in tar.entries().map_err(|e| damaged(e.to_string()))? {
            let mut e = e.map_err(|e| damaged(e.to_string()))?;
            let rel = e
                .path()
                .map_err(|e| damaged(e.to_string()))?
                .display()
                .to_string();
            if rel.split('/').any(|p| p == "..") {
                return Err(damaged(rel));
            }
            let mut bytes = vec![];
            e.read_to_end(&mut bytes)
                .map_err(|e| damaged(e.to_string()))?;
            let to = at.join(&rel);
            if let Some(up) = to.parent() {
                fs::create_dir_all(up).map_err(failed(up))?;
            }
            match DOCUMENTS.contains(&rel.as_str()) {
                true => crate::vault::write(&self.board, &to, &bytes)?,
                false => crate::store::write(&to, &bytes)?,
            }
        }
        Ok(())
    }

    fn waiting(&self) -> Vec<u64> {
        let there = self.there();
        self.numbers()
            .into_iter()
            .filter(|n| !there.contains(n))
            .filter(|n| Backups::read(&self.kept.join(n.to_string()), "stay") != self.to)
            .collect()
    }

    /// Sends to the place every backup that waits; says when the place was last reached, or since when it is not.
    pub(crate) fn send(&self) -> Result<(), Refusal> {
        if self.place == Place::Here {
            return Ok(());
        }
        let sent = self.remote().and_then(|_| {
            for n in self.waiting() {
                self.place.put(&Backups::name(n), &self.pack(n)?)?;
            }
            self.remote().map(drop)
        });
        let now = crate::store::now_ms();
        let was = Backups::read(&self.kept, "reached");
        let said = match &sent {
            Ok(()) => format!("ok {now}"),
            Err(_) if was.starts_with("since") => was,
            Err(_) => format!("since {now}"),
        };
        fs::create_dir_all(&self.kept).map_err(failed(&self.kept))?;
        crate::store::write(&self.kept.join("reached"), said.as_bytes())?;
        sent
    }

    /// Keeps the backups made so far on this computer only, out of what is sent.
    pub(crate) fn keep_here(&self) -> Result<(), Refusal> {
        for n in self.numbers() {
            let at = self.kept.join(n.to_string()).join("stay");
            crate::store::write(&at, self.to.as_bytes())?;
        }
        Ok(())
    }

    fn numbers(&self) -> Vec<u64> {
        let mut out: Vec<u64> = fs::read_dir(&self.kept)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.parse().ok())
            .collect();
        out.sort_unstable();
        out
    }

    fn found(&self, n: u64) -> Result<PathBuf, Refusal> {
        let at = self.kept.join(n.to_string());
        match at.is_dir() {
            true => Ok(at),
            false => Err(Refusal::new(Reason::NoSuchBackup, format!("backup {n}"))),
        }
    }

    fn read(at: &Path, what: &str) -> String {
        fs::read_to_string(at.join(what))
            .unwrap_or_default()
            .trim()
            .to_string()
    }

    fn made(at: &Path) -> String {
        Backups::read(at, "made")
    }

    fn shown(&self, n: u64) -> J {
        let at = self.kept.join(n.to_string());
        let mut j = json!({"number": n, "made": Backups::made(&at)});
        match Backups::read(&at, "why") {
            why if why.is_empty() => {}
            why => j["why"] = json!(why),
        }
        if Backups::holds(&self.board, &at, n)
            .is_err_and(|r| matches!(r.reason, Reason::DamagedBackup | Reason::StoreUnreadable))
        {
            j["damaged"] = json!(true);
        }
        j
    }

    fn holds(board: &Path, at: &Path, n: u64) -> Result<J, Refusal> {
        let damaged = |e: String| Refusal::new(Reason::DamagedBackup, format!("backup {n}: {e}"));
        let bytes = crate::vault::read(board, &at.join(DOCUMENTS[0]))?
            .ok_or_else(|| damaged(DOCUMENTS[0].into()))?;
        let board = Board::load(&bytes, 1).map_err(|e| damaged(e.to_string()))?;
        format::open(&board).map_err(|e| damaged(e.to_string()))?;
        Ok(json!({"tasks": board.task_ids().len(), "objectives": board.objectives().nodes().len()}))
    }

    /// Makes a new backup of the board as its files stand.
    pub fn make(&self, made: &str) -> Result<J, Refusal> {
        self.make_as(made, crate::store::now_ms(), "")
    }

    /// Makes a backup by itself: before an import or a migration, or when `every` has passed since the last one; then removes the automatic ones past `kept` and `age`.
    pub fn automatic(
        &self,
        now: u64,
        made: &str,
        before: Option<&str>,
        every: &str,
        kept: &str,
        age: &str,
    ) -> Result<(), Refusal> {
        let at = |n: &u64| {
            Backups::read(&self.kept.join(n.to_string()), "at")
                .parse()
                .ok()
        };
        let last = self.numbers().last().and_then(at);
        let why = match before {
            Some(w) => w,
            None if backup::due(every, last, now) => "automatic",
            None => return Ok(()),
        };
        self.make_as(made, now, why)?;
        let auto: Vec<(u64, u64)> = self
            .numbers()
            .into_iter()
            .filter(|n| !Backups::read(&self.kept.join(n.to_string()), "why").is_empty())
            .filter_map(|n| Some((n, at(&n)?)))
            .collect();
        for n in backup::removed(&auto, now, kept, age) {
            self.delete(n)?;
        }
        Ok(())
    }

    fn make_as(&self, made: &str, now: u64, why: &str) -> Result<J, Refusal> {
        if self.place != Place::Here {
            let _ = self.remote();
        }
        let last = self.numbers().into_iter().chain(self.there()).max();
        let n = last.map_or(1, |l| l + 1);
        let at = self.kept.join(n.to_string());
        fs::create_dir_all(&at).map_err(failed(&at))?;
        for d in DOCUMENTS {
            if self.board.join(d).exists() {
                copy(&self.board.join(d), &at.join(d))?;
            }
        }
        files::copy_new(&self.notes, &at.join("notes"))?;
        fs::write(at.join("made"), made).map_err(failed(&at))?;
        fs::write(at.join("at"), now.to_string()).map_err(failed(&at))?;
        if !why.is_empty() {
            fs::write(at.join("why"), why).map_err(failed(&at))?;
        }
        let holds = Backups::holds(&self.board, &at, n).unwrap_or(J::Null);
        let _ = self.send();
        Ok(json!({"number": n, "made": made, "holds": holds}))
    }

    /// Every backup, the oldest first.
    pub fn list(&self) -> Result<J, Refusal> {
        let here = self.numbers();
        let _ = self.remote();
        let mut all: Vec<(u64, J)> = here.iter().map(|n| (*n, self.shown(*n))).collect();
        for n in self.there().into_iter().filter(|n| !here.contains(n)) {
            all.push((n, json!({"number": n, "made": "", "there": true})));
        }
        all.sort_by_key(|(n, _)| *n);
        let all: Vec<J> = all.into_iter().map(|(_, j)| j).collect();
        if self.place == Place::Here {
            return Ok(json!({"backups": all}));
        }
        let reached = Backups::read(&self.kept, "reached");
        let ms = |w: &str| {
            let ms = reached.strip_prefix(w)?.trim().parse::<i64>().ok()?;
            let t = jiff::Timestamp::from_millisecond(ms).ok()?;
            let shown = t
                .to_zoned_datetime(jiff::tz::TimeZone::system())
                .strftime("%Y-%m-%d %H:%M");
            Some(shown.to_string())
        };
        let place = json!({"to": self.to, "reached": ms("ok"), "since": ms("since"), "waiting": self.waiting().len()});
        Ok(json!({"backups": all, "place": place}))
    }

    /// When a backup was made and what it holds.
    pub fn show(&self, n: u64) -> Result<J, Refusal> {
        let at = self.found(n)?;
        Ok(
            json!({"number": n, "made": Backups::made(&at), "holds": Backups::holds(&self.board, &at, n)?}),
        )
    }

    /// Deletes a backup.
    pub fn delete(&self, n: u64) -> Result<J, Refusal> {
        if self.place != Place::Here {
            let _ = self.remote();
        }
        let far = self.there().contains(&n);
        match self.found(n) {
            Ok(at) => fs::remove_dir_all(&at).map_err(failed(&at))?,
            Err(no) if !far => return Err(no),
            Err(_) => {}
        }
        if far {
            self.place.delete(&Backups::name(n))?;
            let _ = self.remote();
        }
        Ok(json!({"deleted": n}))
    }

    /// Puts a backup in place of the board and its notes, the newest unless
    /// one is named, after a backup of what stands.
    pub fn restore(&self, n: Option<u64>, made: &str) -> Result<J, Refusal> {
        let n = match n {
            Some(n) => n,
            None => *self
                .numbers()
                .last()
                .ok_or_else(|| Refusal::new(Reason::NoBackup, self.board.display().to_string()))?,
        };
        if !self.kept.join(n.to_string()).is_dir() && self.place != Place::Here {
            self.unpack(n, &self.place.get(&Backups::name(n))?)?;
        }
        let at = self.found(n)?;
        Backups::holds(&self.board, &at, n)?;
        self.make(made)?;
        for d in DOCUMENTS {
            if at.join(d).exists() {
                copy(&at.join(d), &self.board.join(d))?;
            }
        }
        if self.notes.exists() {
            fs::remove_dir_all(&self.notes).map_err(failed(&self.notes))?;
        }
        files::copy_new(&at.join("notes"), &self.notes)?;
        Ok(json!({"restored": n}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use crate::workspace::Why;

    #[test]
    fn a_backup_is_made_listed_shown_restored_after_a_safety_backup_and_deleted() {
        let folder_kept = tempfile::tempdir().unwrap();
        let folder = folder_kept
            .path()
            .join(format!("cairn-backup-{}", std::process::id()));
        let ws = Workspace {
            name: None,
            notes: folder.join("notes"),
            folder: folder.clone(),
            why: Why::Flag,
            file: None,
            here: false,
        };
        Store::open(
            &ws,
            &Default::default(),
            "laptop",
            &cairn_crypto::Folder(ws.folder.join("keys")),
        )
        .unwrap();
        fs::create_dir_all(folder.join("notes/1")).unwrap();
        fs::write(folder.join("notes/1/entry.md"), "first").unwrap();
        let b = Backups::of(&ws);
        let made = b.make("2026-11-18 10:00").unwrap();
        assert_eq!(
            made,
            json!({"number": 1, "made": "2026-11-18 10:00", "holds": {"tasks": 0, "objectives": 0}})
        );
        fs::write(folder.join("notes/1/entry.md"), "second").unwrap();
        fs::write(folder.join("board.loro"), "damaged").unwrap();
        assert_eq!(b.make("2026-11-18 11:00").unwrap()["number"], 2);
        assert_eq!(
            b.list().unwrap()["backups"][1],
            json!({"number": 2, "made": "2026-11-18 11:00", "damaged": true})
        );
        assert_eq!(b.show(2).unwrap_err().reason, Reason::DamagedBackup);
        assert_eq!(
            b.restore(Some(2), "2026-11-18 12:00").unwrap_err().reason,
            Reason::DamagedBackup
        );
        assert_eq!(
            b.restore(Some(1), "2026-11-18 12:00").unwrap(),
            json!({"restored": 1})
        );
        assert_eq!(
            fs::read_to_string(folder.join("notes/1/entry.md")).unwrap(),
            "first"
        );
        assert!(
            Store::open(
                &ws,
                &Default::default(),
                "laptop",
                &cairn_crypto::Folder(ws.folder.join("keys"))
            )
            .is_ok()
        );
        assert_eq!(
            b.list().unwrap()["backups"].as_array().map(Vec::len),
            Some(3)
        );
        b.make("2026-11-18 12:30").unwrap();
        assert_eq!(
            b.restore(None, "2026-11-18 13:00").unwrap(),
            json!({"restored": 4})
        );
        assert_eq!(b.delete(2).unwrap(), json!({"deleted": 2}));
        assert_eq!(b.show(2).unwrap_err().reason, Reason::NoSuchBackup);
        assert_eq!(b.delete(2).unwrap_err().reason, Reason::NoSuchBackup);
        let none = Backups::of(&Workspace {
            folder: folder.join("none"),
            ..ws.clone()
        });
        assert_eq!(
            none.restore(None, "x").unwrap_err().reason,
            Reason::NoBackup
        );
        assert_eq!(none.list().unwrap(), json!({"backups": []}));
    }

    #[test]
    fn a_backup_is_made_by_itself_when_due_and_the_old_automatic_ones_go() {
        let folder_kept = tempfile::tempdir().unwrap();
        let folder = folder_kept.path().join("auto");
        let ws = Workspace {
            name: None,
            notes: folder.join("notes"),
            folder: folder.clone(),
            why: Why::Flag,
            file: None,
            here: false,
        };
        let b = Backups::of(&ws);
        let day = 86_400_000;
        let auto = |now: u64, why: Option<&str>, every: &str| {
            b.automatic(now, "made", why, every, "1", "1d").unwrap();
        };
        auto(day, None, "1d");
        auto(day + 1, None, "1d");
        auto(3 * day, None, "1d");
        auto(3 * day, Some("import"), "off");
        auto(9 * day, None, "off");
        let listed = b.list().unwrap();
        let got: Vec<(u64, &str)> = listed["backups"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| {
                (
                    k["number"].as_u64().unwrap(),
                    k["why"].as_str().unwrap_or(""),
                )
            })
            .collect();
        assert_eq!(got, vec![(2, "automatic"), (3, "import")]);
    }

    #[test]
    fn a_backup_goes_to_its_place_waits_when_out_of_reach_and_comes_back_on_a_new_device() {
        let kept = tempfile::tempdir().unwrap();
        let space = |name: &str| {
            let folder = kept.path().join(name);
            let ws = Workspace {
                name: None,
                notes: folder.join("notes"),
                folder: folder.clone(),
                why: Why::Flag,
                file: None,
                here: false,
            };
            Store::open(
                &ws,
                &Default::default(),
                name,
                &cairn_crypto::Folder(folder.join("keys")),
            )
            .unwrap();
            ws
        };
        let group = [7u8; 32];
        let remote = kept.path().join("remote");
        let there = Place::Folder(remote.clone());
        let to = remote.display().to_string();
        let ws = space("laptop");
        fs::create_dir_all(ws.notes.join("1")).unwrap();
        fs::write(ws.notes.join("1/entry.md"), "kept far").unwrap();
        let b = Backups::of(&ws).at(there.clone(), group, &to);
        b.make("2026-12-10 10:00").unwrap();
        assert_eq!(there.list().unwrap(), ["1.cairn"]);
        let sealed = fs::read(remote.join("1.cairn")).unwrap();
        assert!(!sealed.windows(8).any(|w| w == b"kept far"));
        let blocked = kept.path().join("blocked");
        fs::write(&blocked, "a file, not a folder").unwrap();
        let out = Backups::of(&ws).at(
            Place::Folder(blocked.clone()),
            group,
            &blocked.display().to_string(),
        );
        out.make("2026-12-10 11:00").unwrap();
        let place = &out.list().unwrap()["place"];
        assert_eq!(
            (place["waiting"].as_u64(), place["since"].is_string()),
            (Some(2), true),
            "{place}"
        );
        let phone = space("phone");
        let p = Backups::of(&phone).at(there.clone(), group, &to);
        assert_eq!(
            p.list().unwrap()["backups"],
            json!([{"number": 1, "made": "", "there": true}])
        );
        assert_eq!(
            p.restore(Some(1), "2026-12-10 12:00").unwrap(),
            json!({"restored": 1})
        );
        assert_eq!(
            fs::read_to_string(phone.notes.join("1/entry.md")).unwrap(),
            "kept far"
        );
        assert_eq!(there.list().unwrap(), ["1.cairn", "2.cairn"]);
        b.delete(1).unwrap();
        assert_eq!(there.list().unwrap(), ["2.cairn"]);
    }
}
