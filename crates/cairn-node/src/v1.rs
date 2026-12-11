//! Where a v1 store and its notes are, and its notes carried over.

use cairn_core::refusal::{Reason, Refusal};
use std::fs;
use std::path::{Path, PathBuf};

fn home(said: &str, home: &Path) -> PathBuf {
    match said.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(said),
    }
}

/// The v1 store a `v1:` word names: a path, or a v1 workspace by name; `main` is `~/.cairn`; `v1` alone is the one named `own`.
pub fn store(said: &str, home_dir: &Path, own: &str) -> Result<PathBuf, Refusal> {
    let name = match said {
        "v1" => own,
        _ => said.strip_prefix("v1:").unwrap_or(said),
    };
    let p = home(name, home_dir);
    if p.is_absolute() {
        return Ok(if p.extension().is_some_and(|e| e == "db") {
            p
        } else {
            p.join("cairn.db")
        });
    }
    if name == "main" {
        return Ok(home_dir.join(".cairn").join("cairn.db"));
    }
    let config = fs::read_to_string(home_dir.join(".config/cairn/config.toml")).unwrap_or_default();
    let doc: toml_edit::DocumentMut = config.parse().unwrap_or_default();
    let entry = doc.get("workspaces").and_then(|w| w.get(name));
    let folder = entry
        .and_then(|e| e.as_str().or_else(|| e.get("folder")?.as_str()))
        .ok_or_else(|| Refusal::new(Reason::NoSuchWorkspace, name))?;
    Ok(home(folder, home_dir).join("cairn.db"))
}

/// The notes folder of a v1 store.
pub fn notes(db: &Path) -> PathBuf {
    let beside = db.with_extension("db.notes.json");
    let said = fs::read_to_string(beside).unwrap_or_default();
    let named = said
        .split('"')
        .skip_while(|s| *s != "notes")
        .nth(2)
        .map(PathBuf::from);
    named.unwrap_or_else(|| db.with_file_name("notes"))
}

fn failed(p: &Path, e: std::io::Error) -> Refusal {
    Refusal::new(Reason::NotWritten, format!("{}: {e}", p.display()))
}

/// Keeps a copy of the v1 store and its settings in the board's folder, under `v1`.
pub fn keep_copy(db: &Path, folder: &Path) -> Result<(), Refusal> {
    let to = folder.join("v1");
    fs::create_dir_all(&to).map_err(|e| failed(&to, e))?;
    let name = db
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    for f in [name.clone(), format!("{name}-wal"), "settings.toml".into()] {
        let src = db.with_file_name(&f);
        if src.exists() {
            fs::copy(&src, to.join(&f)).map_err(|e| failed(&src, e))?;
        }
    }
    Ok(())
}

/// Puts the board and its trace aside, so the board made by a migration is gone; where they went.
pub fn roll_back(folder: &Path, now_ms: u64) -> Result<PathBuf, Refusal> {
    if !folder.join("v1").exists() || !folder.join("board.loro").exists() {
        return Err(Refusal::new(
            Reason::NothingToRollBack,
            folder.display().to_string(),
        ));
    }
    let aside = folder.join(format!("rolled-back-{now_ms}"));
    fs::create_dir_all(&aside).map_err(|e| failed(&aside, e))?;
    for f in ["board.loro", "trace.loro", "local.toml"] {
        let src = folder.join(f);
        if src.exists() {
            fs::rename(&src, aside.join(f)).map_err(|e| failed(&src, e))?;
        }
    }
    Ok(aside)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_v1_store_is_found_by_path_or_name() {
        let h_kept = tempfile::tempdir().unwrap();
        let h = h_kept
            .path()
            .join(format!("cairn-v1home-{}", std::process::id()));
        fs::create_dir_all(h.join(".config/cairn")).unwrap();
        fs::write(
            h.join(".config/cairn/config.toml"),
            "[workspaces]\nwork = \"~/w\"\n[workspaces.home]\nfolder = \"/h\"\n",
        )
        .unwrap();
        assert_eq!(
            store("v1:main", &h, "main").unwrap(),
            h.join(".cairn/cairn.db")
        );
        assert_eq!(store("v1:work", &h, "main").unwrap(), h.join("w/cairn.db"));
        assert_eq!(
            store("v1:home", &h, "main").unwrap(),
            PathBuf::from("/h/cairn.db")
        );
        assert_eq!(
            store("v1:/x/y.db", &h, "main").unwrap(),
            PathBuf::from("/x/y.db")
        );
        assert_eq!(
            store("v1:/x", &h, "main").unwrap(),
            PathBuf::from("/x/cairn.db")
        );
        assert_eq!(store("v1", &h, "main").unwrap(), h.join(".cairn/cairn.db"));
        assert_eq!(store("v1", &h, "work").unwrap(), h.join("w/cairn.db"));
        assert_eq!(
            store("v1:none", &h, "main").err().map(|r| r.reason),
            Some(Reason::NoSuchWorkspace)
        );

        let db = h.join("s/cairn.db");
        assert_eq!(notes(&db), h.join("s/notes"));
        fs::create_dir_all(h.join("s/notes/4")).unwrap();
        fs::write(h.join("s/notes/4/summary.md"), "v1").unwrap();
        fs::write(
            h.join("s/cairn.db.notes.json"),
            format!("{{\"notes\":\"{}\"}}", h.join("s/notes").display()),
        )
        .unwrap();
        assert_eq!(notes(&db), h.join("s/notes"));
        let to = h.join("notes");
        fs::create_dir_all(to.join("4")).unwrap();
        assert_eq!(crate::files::copy_new(&notes(&db), &to).unwrap(), 1);
        assert_eq!(crate::files::copy_new(&notes(&db), &to).unwrap(), 0);
        assert_eq!(fs::read_to_string(to.join("4/summary.md")).unwrap(), "v1");

        fs::write(&db, "store").unwrap();
        fs::write(h.join("s/settings.toml"), "[series]").unwrap();
        let board = h.join("board");
        keep_copy(&db, &board).unwrap();
        assert_eq!(
            fs::read_to_string(board.join("v1/cairn.db")).unwrap(),
            "store"
        );
        assert!(board.join("v1/settings.toml").exists());
        fs::create_dir_all(&board).unwrap();
        fs::write(board.join("board.loro"), "b").unwrap();
        fs::write(board.join("trace.loro"), "t").unwrap();
        let aside = roll_back(&board, 7).unwrap();
        assert_eq!(aside, board.join("rolled-back-7"));
        assert!(!board.join("board.loro").exists());
        assert_eq!(fs::read_to_string(aside.join("trace.loro")).unwrap(), "t");
        let none = h.join("none");
        assert_eq!(
            roll_back(&none, 8).err().map(|r| r.reason),
            Some(Reason::NothingToRollBack)
        );
    }
}
