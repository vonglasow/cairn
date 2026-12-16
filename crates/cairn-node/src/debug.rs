//! Debug mode: a line for each request, every typed text masked, and the report that packs them.

use cairn_core::catalog;
use cairn_core::engine::{Request, Value};
use cairn_core::refusal::{Reason, Refusal};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// How many logs are kept, the newest.
pub const KEPT: usize = 20;

fn kept(arg: &str, action: &str, v: &str) -> bool {
    let words = catalog::find(action)
        .and_then(|a| a.args.iter().find(|x| x.name == arg))
        .map_or(&[][..], |x| x.one_of);
    v.bytes().all(|b| b.is_ascii_digit()) || words.contains(&v)
}

/// The line written for a request: its action and arguments, a typed text
/// said only by its length, what was answered and in how many milliseconds.
pub fn line(at: &str, r: &Request, surface: &str, ms: u128, got: Result<&str, &Refusal>) -> String {
    let mut out = format!("{at} {surface} {}", r.action);
    for (k, v) in &r.args {
        let said = match v {
            Value::Text(t) if kept(k, &r.action, t) => t.clone(),
            Value::Text(t) => format!("‹{}›", t.chars().count()),
            Value::List(l) => format!("‹{}›", l.len()),
            Value::Bool(b) => b.to_string(),
        };
        out += &format!(" {k}={said}");
    }
    match got {
        Ok(shape) => out + &format!(" → {shape} {ms}ms\n"),
        Err(r) => out + &format!(" → refused {} {ms}ms\n", r.reason.as_str()),
    }
}

/// The line written for what a surface measured, on one line.
pub fn shown(at: &str, surface: &str, said: &str) -> String {
    format!("{at} {surface} {}\n", said.replace('\n', " "))
}

fn failed(at: &Path) -> impl Fn(std::io::Error) -> Refusal + '_ {
    move |e| Refusal::new(Reason::NotWritten, format!("{}: {e}", at.display()))
}

fn logs(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "log"))
        .collect();
    out.sort();
    out
}

/// Adds lines to the log of this run, the oldest logs past the kept ones removed.
pub fn write(dir: &Path, run: &str, text: &str) -> Result<(), Refusal> {
    fs::create_dir_all(dir).map_err(failed(dir))?;
    let at = dir.join(format!("{run}.log"));
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&at)
        .map_err(failed(&at))?;
    f.write_all(text.as_bytes()).map_err(failed(&at))?;
    let all = logs(dir);
    for old in all.iter().take(all.len().saturating_sub(KEPT)) {
        let _ = fs::remove_file(old);
    }
    Ok(())
}

/// Packs every log kept and a header into one archive in a folder.
pub fn report(dir: &Path, to: &Path, at: &str, header: &str) -> Result<PathBuf, Refusal> {
    if !dir.is_dir() {
        return Err(Refusal::new(Reason::NoDebug, dir.display().to_string()));
    }
    let made = to.join(format!("cairn-debug-{at}.tar.gz"));
    let file = fs::File::create(&made).map_err(failed(&made))?;
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        file,
        flate2::Compression::default(),
    ));
    let header = format!(
        "{header}\nplatform {}/{}\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let mut h = tar::Header::new_gnu();
    h.set_size(header.len() as u64);
    h.set_mode(0o644);
    h.set_cksum();
    tar.append_data(&mut h, "header.txt", header.as_bytes())
        .map_err(failed(&made))?;
    for log in logs(dir) {
        let name = log.file_name().unwrap_or_default().to_owned();
        tar.append_path_with_name(&log, name)
            .map_err(failed(&log))?;
    }
    tar.into_inner()
        .and_then(|gz| gz.finish())
        .map_err(failed(&made))?;
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_debug_line_says_what_was_asked_and_never_what_was_typed() {
        let r = Request::new("task.new")
            .text("title", "Secret plan")
            .text("priority", "high")
            .list("label", &["private-label"])
            .text("number", "12");
        let line = line("20261118-101500.250", &r, "command-line", 12, Ok("Task"));
        assert_eq!(
            line,
            "20261118-101500.250 command-line task.new label=‹1› number=12 priority=high title=‹11› → Task 12ms\n"
        );
        let refused = Refusal::new(Reason::NoSuchTask, "Secret plan");
        let line = super::line(
            "20261118-101501",
            &Request::new("task.show"),
            "agent",
            0,
            Err(&refused),
        );
        assert_eq!(
            line,
            "20261118-101501 agent task.show → refused no-such-task 0ms\n"
        );
        assert_eq!(
            shown("20261118-101502.004", "desktop", "turn time\nloaded 40ms"),
            "20261118-101502.004 desktop turn time loaded 40ms\n"
        );
    }

    #[test]
    fn the_report_packs_the_logs_kept_and_a_header() {
        let dir_kept = tempfile::tempdir().unwrap();
        let dir = dir_kept
            .path()
            .join(format!("cairn-debug-{}", std::process::id()));
        let logs = dir.join("debug");
        for i in 0..(KEPT + 2) {
            write(
                &logs,
                &format!("20261118-1015{i:02}"),
                &format!("line {i}\n"),
            )
            .unwrap();
        }
        assert_eq!(fs::read_dir(&logs).unwrap().count(), KEPT);
        let made = report(&logs, &dir, "20261118-102000", "cairn 0.0.0").unwrap();
        let archive = fs::read(&made).unwrap();
        let mut names = vec![];
        let mut files = tar::Archive::new(flate2::read::GzDecoder::new(&archive[..]));
        for f in files.entries().unwrap() {
            names.push(f.unwrap().path().unwrap().display().to_string());
        }
        assert_eq!(names.len(), KEPT + 1);
        assert!(names.contains(&"header.txt".to_string()));
        assert_eq!(
            report(&dir.join("none"), &dir, "x", "").unwrap_err().reason,
            Reason::NoDebug
        );
    }
}
