//! Files the node writes for a person: never over one already there.

use cairn_core::refusal::{Reason, Refusal};
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::Path;

/// Writes a new file, its folder made; a file already there is refused.
pub fn write_new(to: &Path, text: &str) -> Result<(), Refusal> {
    let failed = |e: std::io::Error| match e.kind() {
        ErrorKind::AlreadyExists => Refusal::new(Reason::FileThere, to.display().to_string()),
        _ => Refusal::new(Reason::NotWritten, format!("{}: {e}", to.display())),
    };
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder).map_err(failed)?;
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(to)
        .map_err(failed)?;
    file.write_all(format!("{text}\n").as_bytes())
        .map_err(failed)
}

/// Whether a folder holds anything.
pub fn holds(folder: &Path) -> bool {
    fs::read_dir(folder).is_ok_and(|mut d| d.next().is_some())
}

/// Copies every file not there yet, folders made; how many were copied.
pub fn copy_new(from: &Path, to: &Path) -> Result<u64, Refusal> {
    let mut copied = 0;
    let Ok(entries) = fs::read_dir(from) else {
        return Ok(0);
    };
    let failed = |p: &Path, e: std::io::Error| {
        Refusal::new(Reason::NotWritten, format!("{}: {e}", p.display()))
    };
    for entry in entries.flatten() {
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        if src.is_dir() {
            copied += copy_new(&src, &dst)?;
        } else if !dst.exists() {
            fs::create_dir_all(to).map_err(|e| failed(to, e))?;
            fs::copy(&src, &dst).map_err(|e| failed(&dst, e))?;
            copied += 1;
        }
    }
    Ok(copied)
}

/// Moves the notes of each task, a folder named by its number, under `tasks`; one already there is left.
pub fn sort_notes(notes: &Path) -> Result<(), Refusal> {
    let tasks = notes.join("tasks");
    for entry in fs::read_dir(notes).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let numbered = name.to_str().is_some_and(|n| n.parse::<u64>().is_ok());
        let to = tasks.join(&name);
        if !numbered || !entry.path().is_dir() || to.exists() {
            continue;
        }
        let failed =
            |e: std::io::Error| Refusal::new(Reason::NotWritten, format!("{}: {e}", to.display()));
        fs::create_dir_all(&tasks).map_err(failed)?;
        fs::rename(entry.path(), &to).map_err(failed)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_already_there_is_never_written_over() {
        let to_kept = tempfile::tempdir().unwrap();
        let to = to_kept
            .path()
            .join(format!("cairn-files-{}", std::process::id()))
            .join("board.json");
        write_new(&to, "{}").unwrap();
        let e = write_new(&to, "[]").unwrap_err();
        assert_eq!(e.reason, Reason::FileThere);
        assert_eq!(fs::read_to_string(&to).unwrap(), "{}\n");
    }

    #[test]
    fn the_notes_of_a_task_move_under_tasks_once() {
        let kept = tempfile::tempdir().unwrap();
        let notes = kept.path().join("notes");
        for (f, said) in [
            ("4/summary.md", "four"),
            ("tasks/5/summary.md", "five"),
            ("5/summary.md", "old five"),
            ("vault/x.md", "x"),
        ] {
            fs::create_dir_all(notes.join(f).parent().unwrap()).unwrap();
            fs::write(notes.join(f), said).unwrap();
        }
        sort_notes(&notes).unwrap();
        sort_notes(&notes).unwrap();
        let read = |f: &str| fs::read_to_string(notes.join(f)).unwrap_or_default();
        assert_eq!(read("tasks/4/summary.md"), "four");
        assert_eq!(read("tasks/5/summary.md"), "five");
        assert_eq!(read("5/summary.md"), "old five");
        assert_eq!(read("vault/x.md"), "x");
        assert!(!notes.join("4").exists());
    }
}
