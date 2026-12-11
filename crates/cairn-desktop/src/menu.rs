//! On Linux, the window run from an archive or an AppImage puts itself in the applications menu, as a package would.

use std::path::{Path, PathBuf};
use std::{fs, io};

const MARK: &str = "X-Cairn-Written=true";

const LOGOS: [(u32, &[u8]); 7] = [
    (16, include_bytes!("../../../assets/logo/cairn-16.png")),
    (32, include_bytes!("../../../assets/logo/cairn-32.png")),
    (48, include_bytes!("../../../assets/logo/cairn-48.png")),
    (64, include_bytes!("../../../assets/logo/cairn-64.png")),
    (128, include_bytes!("../../../assets/logo/cairn-128.png")),
    (256, include_bytes!("../../../assets/logo/cairn-256.png")),
    (512, include_bytes!("../../../assets/logo/cairn-512.png")),
];

/// The desktop entry that starts the window and names its logo.
fn entry(starts: &str, comment: &str) -> String {
    let starts = match starts.contains([' ', '\t', '"']) {
        true => format!("{starts:?}"),
        false => starts.to_string(),
    };
    format!(
        "[Desktop Entry]\nType=Application\nName=cairn\nComment={comment}\nExec={starts}\nIcon=cairn\nStartupWMClass=cairn\nTerminal=false\nCategories=Office;ProjectManagement;\n{MARK}\n"
    )
}

fn write(path: &Path, held: &[u8]) -> io::Result<()> {
    if fs::read(path).is_ok_and(|was| was == held) {
        return Ok(());
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, held)
}

/// Writes under `data` the logo and the entry starting `starts`; an entry somebody else wrote is left as it is.
fn settle(data: &Path, starts: &str) -> io::Result<bool> {
    let path = entry_in(data);
    if fs::read_to_string(&path).is_ok_and(|was| !was.contains(MARK)) {
        return Ok(false);
    }
    for (side, png) in LOGOS {
        let folder = format!("{side}x{side}");
        write(
            &data
                .join("icons/hicolor")
                .join(folder)
                .join("apps/cairn.png"),
            png,
        )?;
    }
    let comment = cairn_text::message("desktop-entry-comment", &[]).unwrap_or_default();
    write(&path, entry(starts, &comment).as_bytes())?;
    Ok(true)
}

fn entry_in(data: &Path) -> PathBuf {
    data.join("applications").join("cairn.desktop")
}

fn kept_in(data: &Path) -> PathBuf {
    data.join("cairn").join("entry-kept")
}

/// An entry somebody else wrote that shows another icon than cairn's logo, and is not the one last kept.
pub struct Hiding {
    data: PathBuf,
    /// The icon it shows, empty for none.
    pub icon: String,
    was: String,
}

/// The entry under `data` that hides cairn's logo, unless it is the one the person kept.
pub fn hiding(data: &Path) -> Option<Hiding> {
    let was = fs::read_to_string(entry_in(data)).ok()?;
    if was.contains(MARK) {
        return None;
    }
    let icon = was
        .lines()
        .find_map(|l| l.trim().strip_prefix("Icon="))
        .unwrap_or_default()
        .to_string();
    let kept = fs::read_to_string(kept_in(data)).is_ok_and(|k| k == was);
    (icon != "cairn" && !kept).then(|| Hiding {
        data: data.to_path_buf(),
        icon,
        was,
    })
}

impl Hiding {
    /// Leaves the entry as it is until it changes.
    pub fn kept(&self) -> io::Result<()> {
        write(&kept_in(&self.data), self.was.as_bytes())
    }

    /// Writes cairn's own entry in its place, starting `starts`.
    pub fn replaced(&self, starts: &str) -> io::Result<()> {
        let comment = cairn_text::message("desktop-entry-comment", &[]).unwrap_or_default();
        write(&entry_in(&self.data), entry(starts, &comment).as_bytes())
    }
}

/// Where a Linux desktop looks for a person's own entries: `XDG_DATA_HOME`, or the home's `.local/share`.
fn home(xdg: Option<&str>, home: &str) -> PathBuf {
    match xdg.filter(|x| !x.is_empty()) {
        Some(x) => PathBuf::from(x),
        None => Path::new(home).join(".local/share"),
    }
}

/// Puts the window in the person's applications menu, unless a package put it in the system's: the folder it is put under, and what starts it.
pub fn settled() -> Option<(PathBuf, String)> {
    let running = std::env::var("APPIMAGE")
        .ok()
        .or_else(|| Some(std::env::current_exe().ok()?.display().to_string()))?; // nosemgrep: rust.lang.security.current-exe.current-exe
    let h = std::env::var("HOME").ok()?;
    if running.starts_with("/usr/") {
        return None;
    }
    let data = home(std::env::var("XDG_DATA_HOME").ok().as_deref(), &h);
    Some((data, running))
}

/// Writes the logo and the entry under `data`, and says whether an entry of somebody else's hides the logo.
pub fn settle_in(data: &Path, starts: &str) -> Option<Hiding> {
    let _ = settle(data, starts);
    hiding(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_settles_its_entry_and_logo_and_leaves_an_entry_of_others() {
        let said = entry("/opt/my apps/cairn.AppImage", "Objectives and tasks");
        assert!(said.contains("Exec=\"/opt/my apps/cairn.AppImage\"\n"));
        assert!(said.contains("Icon=cairn\n") && said.ends_with("X-Cairn-Written=true\n"));
        let data_kept = tempfile::tempdir().unwrap();
        let data = data_kept
            .path()
            .join(format!("cairn-menu-{}", std::process::id()));
        assert!(settle(&data, "/opt/cairn").unwrap());
        let written = data.join("applications/cairn.desktop");
        assert!(
            std::fs::read_to_string(&written)
                .unwrap()
                .contains("Exec=/opt/cairn\n")
        );
        assert!(data.join("icons/hicolor/128x128/apps/cairn.png").exists());
        std::fs::write(&written, "[Desktop Entry]\nIcon=other\n").unwrap();
        assert!(!settle(&data, "/opt/cairn").unwrap());
        assert_eq!(
            std::fs::read_to_string(&written).unwrap(),
            "[Desktop Entry]\nIcon=other\n"
        );
        let asked = hiding(&data).unwrap();
        assert_eq!(asked.icon, "other");
        asked.kept().unwrap();
        assert!(hiding(&data).is_none());
        std::fs::write(&written, "[Desktop Entry]\nIcon=other\nComment=Mine\n").unwrap();
        hiding(&data).unwrap().replaced("/opt/cairn").unwrap();
        let now = std::fs::read_to_string(&written).unwrap();
        assert!(now.contains("Icon=cairn\n") && now.contains("StartupWMClass=cairn\n"));
        assert!(hiding(&data).is_none());
        assert_eq!(home(Some("/x"), "/home/a"), Path::new("/x"));
        assert_eq!(home(None, "/home/a"), Path::new("/home/a/.local/share"));
        std::fs::remove_dir_all(&data).unwrap();
    }
}
