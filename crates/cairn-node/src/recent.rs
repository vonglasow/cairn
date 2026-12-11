//! The folders opened by path, newest first.

use serde_json::{Value as J, json};
use std::fs;
use std::path::{Path, PathBuf};

const KEPT: usize = 10;
const AGAIN_MS: u64 = 60_000;

fn file(data: &Path) -> PathBuf {
    data.join("cairn").join("recent.json")
}

fn read(data: &Path) -> Vec<(String, u64)> {
    fs::read_to_string(file(data))
        .ok()
        .and_then(|s| serde_json::from_str::<J>(&s).ok())
        .and_then(|j| j["recent"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|r| Some((r["folder"].as_str()?.to_string(), r["opened"].as_u64()?)))
        .collect()
}

/// The folders opened by path: each folder, when it was last opened, and whether it is gone.
pub fn listed(data: &Path) -> Vec<J> {
    read(data)
        .into_iter()
        .map(|(f, at)| json!({"folder": f, "opened": at, "gone": !Path::new(&f).is_dir()}))
        .collect()
}

/// Puts a folder at the head of the recent ones, opened at `at`.
pub fn opened(data: &Path, folder: &Path, at: u64) -> std::io::Result<()> {
    let f = folder.display().to_string();
    let mut kept = read(data);
    if kept
        .first()
        .is_some_and(|(k, when)| *k == f && at.saturating_sub(*when) < AGAIN_MS)
    {
        return Ok(());
    }
    kept.retain(|(k, _)| *k != f);
    kept.insert(0, (f, at));
    kept.truncate(KEPT);
    let body: Vec<J> = kept
        .iter()
        .map(|(f, at)| json!({"folder": f, "opened": at}))
        .collect();
    let path = file(data);
    if let Some(p) = path.parent() {
        fs::create_dir_all(p)?;
    }
    fs::write(path, json!({"recent": body}).to_string())
}
