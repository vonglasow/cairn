//! The Claude sessions running on this machine: read from Claude Code's folder, reached, started, tied, and asked.

use cairn_core::model::agent as a;
use cairn_core::refusal::{Reason, Refusal};
use serde_json::{Value as J, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;

/// How long a window is said to listen after it last said so, and how long its mark is kept.
const LISTEN_MS: u64 = 10_000;
const LISTEN_KEPT_MS: u64 = 3_600_000;

/// How much of a transcript's end is read: its last answer is there.
const TAIL: u64 = 1 << 20;

/// What the node asks the machine about a session's process and terminals.
pub trait Machine: Send + Sync {
    /// Whether the process still runs.
    fn alive(&self, pid: u32) -> bool;
    /// The commands of the process's ancestors, the parent first.
    fn ancestors(&self, pid: u32) -> Vec<String>;
    /// The terminal device the process writes to.
    fn tty(&self, pid: u32) -> String;
    /// Brings a terminal to the front, at the session's tty or process.
    fn reach(&self, program: &str, tty: &str, pid: u32) -> Result<(), String>;
    /// Starts a command in a new tab or window of a terminal, in a folder.
    fn start(&self, program: &str, folder: &str, command: &str) -> Result<(), String>;
    /// The terminals installed that a session can be started in.
    fn terminals(&self) -> Vec<String>;
    /// The time, in milliseconds.
    fn now_ms(&self) -> u64;
}

/// The places Claude Code and cairn keep sessions and the asks in.
pub struct Places {
    /// Claude Code's folder.
    pub claude: PathBuf,
    /// The folder of the asks waiting on the window; none with no home.
    pub asks: Option<PathBuf>,
}

impl Places {
    /// The places the variables name: CLAUDE_CONFIG_DIR, CAIRN_ASKS, XDG_RUNTIME_DIR, HOME.
    pub fn of(vars: &HashMap<String, String>) -> Places {
        let var = |k: &str| vars.get(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        let home = var("HOME");
        let claude = var("CLAUDE_CONFIG_DIR")
            .or_else(|| home.as_ref().map(|h| h.join(".claude")))
            .unwrap_or_default();
        let asks = var("CAIRN_ASKS")
            .or_else(|| {
                var("XDG_RUNTIME_DIR")
                    .filter(|r| r.is_absolute())
                    .map(|r| r.join("cairn-asks"))
            })
            .or_else(|| home.map(|h| h.join(".cache").join("cairn").join("asks")));
        Places { claude, asks }
    }

    /// Every session Claude Code keeps whose process still runs.
    pub fn running(&self, m: &dyn Machine) -> Vec<a::Session> {
        let mut found: Vec<a::Session> = fs::read_dir(self.claude.join("sessions"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| a::session_of(&fs::read_to_string(e.path()).ok()?))
            .filter(|s| m.alive(s.pid))
            .collect();
        found.sort_by(|x, y| x.session_id.cmp(&y.session_id));
        found
    }

    /// The running session an id, or its first 6 characters, names.
    pub fn named(&self, m: &dyn Machine, id: &str) -> Result<a::Session, Refusal> {
        self.running(m)
            .into_iter()
            .find(|s| s.session_id == id || a::short_of(&s.session_id) == id)
            .ok_or_else(|| Refusal::new(Reason::NoSuchSession, id))
    }

    fn transcript(&self, id: &str) -> Option<PathBuf> {
        let file = format!("{id}.jsonl");
        fs::read_dir(self.claude.join("projects"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|d| d.path().join(&file))
            .find(|p| p.is_file())
    }

    /// The tokens a session spent, reading only what its transcript gained since it was last read.
    pub fn spent(&self, read: &mut Spending, id: &str) -> a::Spent {
        let Some(path) = self.transcript(id) else {
            return a::Spent::default();
        };
        let (at, spent) = read.0.entry(path.clone()).or_default();
        let Ok(mut f) = fs::File::open(&path) else {
            return spent.clone();
        };
        let len = f.metadata().map_or(0, |m| m.len());
        if len < *at {
            *at = 0;
            *spent = a::Spent::default();
        }
        let mut gained = Vec::new();
        if f.seek(SeekFrom::Start(*at)).is_ok() && f.read_to_end(&mut gained).is_ok() {
            let whole = gained
                .iter()
                .rposition(|b| *b == b'\n')
                .map_or(0, |i| i + 1);
            spent.add(&String::from_utf8_lossy(&gained[..whole]));
            *at += whole as u64;
        }
        spent.clone()
    }

    /// What a session's transcript last said, and when it was last written.
    pub fn said(&self, id: &str) -> (a::Said, u64) {
        let Some(path) = self.transcript(id) else {
            return (a::Said::default(), 0);
        };
        let read = || -> std::io::Result<(String, u64)> {
            let mut f = fs::File::open(&path)?;
            let meta = f.metadata()?;
            f.seek(SeekFrom::Start(meta.len().saturating_sub(TAIL)))?;
            let mut end = Vec::new();
            f.read_to_end(&mut end)?;
            let at = meta
                .modified()?
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default();
            Ok((
                String::from_utf8_lossy(&end).into_owned(),
                at.as_millis() as u64,
            ))
        };
        read().map_or((a::Said::default(), 0), |(t, at)| (a::said_of(&t), at))
    }

    fn ask_at(&self, id: &str, ext: &str) -> Option<PathBuf> {
        let plain = !id.is_empty() && id != "." && id != ".." && !id.contains(['/', '\\']);
        plain.then(|| self.asks.as_ref().map(|d| d.join(format!("{id}.{ext}"))))?
    }

    /// The request a session waits on the window with.
    pub fn pending(&self, id: &str) -> Option<J> {
        let at = self.ask_at(id, "json")?;
        serde_json::from_str(&fs::read_to_string(at).ok()?).ok()
    }

    fn listening_at(&self, board: &Path) -> Option<PathBuf> {
        let sum = Sha256::digest(board.display().to_string().as_bytes());
        let hex: String = sum[..8].iter().map(|b| format!("{b:02x}")).collect();
        Some(self.asks.as_ref()?.join(format!("listening-{hex}")))
    }

    /// Says a window listens for the asks of a board, for the next seconds.
    pub fn listen(&self, board: &Path) -> Result<(), Refusal> {
        let Some(at) = self.listening_at(board) else {
            return Ok(());
        };
        let failed =
            |e: std::io::Error| Refusal::new(Reason::NotWritten, format!("{}: {e}", at.display()));
        at.parent()
            .map(fs::create_dir_all)
            .transpose()
            .map_err(failed)?;
        fs::write(&at, "").map_err(failed)
    }

    fn age_ms(m: &dyn Machine, at: &Path) -> Option<u64> {
        let t = fs::metadata(at).ok()?.modified().ok()?;
        let ms = t.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64;
        Some(m.now_ms().saturating_sub(ms))
    }

    /// Whether a window listens for the asks of a board.
    pub fn listening(&self, m: &dyn Machine, board: &Path) -> bool {
        self.listening_at(board)
            .and_then(|at| Self::age_ms(m, &at))
            .is_some_and(|age| age < LISTEN_MS)
    }

    /// Takes away the asks of sessions neither running nor reported, and the marks of windows long gone.
    pub fn sweep(&self, m: &dyn Machine, alive: &[&str]) {
        let Some(dir) = &self.asks else { return };
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let id = name.trim_end_matches(".json").trim_end_matches(".answer");
            let stale = match name.starts_with("listening-") {
                true => Self::age_ms(m, &e.path()).is_some_and(|age| age > LISTEN_KEPT_MS),
                false => id != name && !alive.contains(&id),
            };
            if stale {
                let _ = fs::remove_file(e.path());
            }
        }
    }

    /// Waits a request on the window: written once, then the answer read, or nothing once none listens.
    pub fn ask(
        &self,
        m: &dyn Machine,
        board: &Path,
        request: &J,
        again: bool,
    ) -> Result<J, Refusal> {
        let id = request["session_id"].as_str().unwrap_or_default();
        let (Some(asked), Some(answered)) = (self.ask_at(id, "json"), self.ask_at(id, "answer"))
        else {
            return Ok(json!({}));
        };
        let gone = || {
            let _ = (fs::remove_file(&asked), fs::remove_file(&answered));
        };
        if !self.listening(m, board) {
            gone();
            return Ok(json!({}));
        }
        if !again {
            let _ = fs::remove_file(&answered);
            let failed = |e: std::io::Error| {
                Refusal::new(Reason::NotWritten, format!("{}: {e}", asked.display()))
            };
            asked
                .parent()
                .map(fs::create_dir_all)
                .transpose()
                .map_err(failed)?;
            fs::write(&asked, a::pending_of(request).to_string()).map_err(failed)?;
        }
        let Ok(said) = fs::read_to_string(&answered) else {
            return Ok(json!({"waits": true}));
        };
        gone();
        let answer = said.trim();
        let hook = a::hook_saying(answer, request)?;
        Ok(json!({"session": id, "answer": answer, "hook": hook}))
    }

    /// Answers what a session asks the window.
    pub fn answer(&self, id: &str, answer: &str, choices: &[String]) -> Result<J, Refusal> {
        let pending = self
            .pending(id)
            .ok_or_else(|| Refusal::new(Reason::AsksNothing, id))?;
        let said = match pending["questions"]
            .as_array()
            .is_some_and(|q| !q.is_empty())
        {
            true => a::answered(&pending["questions"], choices)?,
            false if a::ANSWERS.contains(&answer) => answer.to_string(),
            false => {
                let why = format!("{answer:?} is not an answer: {}", a::ANSWERS.join(", "));
                return Err(Refusal::new(Reason::NotUnderstood, why));
            }
        };
        let at = self
            .ask_at(id, "answer")
            .ok_or_else(|| Refusal::new(Reason::AsksNothing, id))?;
        fs::write(&at, &said)
            .map_err(|e| Refusal::new(Reason::NotWritten, format!("{}: {e}", at.display())))?;
        Ok(json!({"session": id, "answer": said}))
    }
}

/// The terminal a session runs in: its program, tty and process, and whether cairn reaches it.
pub fn terminal(m: &dyn Machine, s: &a::Session) -> J {
    let program = a::program_of(&s.entrypoint);
    let (program, reachable, tty) = match program.is_empty() {
        false => (program, false, String::new()),
        true => {
            let (p, r) = a::terminal_among(&m.ancestors(s.pid), cfg!(target_os = "macos"));
            (p, r, m.tty(s.pid))
        }
    };
    json!({"program": program, "tty": tty, "pid": s.pid, "reachable": reachable})
}

/// A time in ms as an RFC 3339 instant.
pub fn stamp(ms: i64) -> String {
    jiff::Timestamp::from_millisecond(ms).map_or_else(|_| String::new(), |t| t.to_string())
}

/// A session as its card shows it, before the board says what it holds.
pub fn shown(p: &Places, m: &dyn Machine, s: &a::Session, silent_ms: u64) -> J {
    let state = a::state_of(&s.status, &s.waiting_for);
    let (said, written) = p.said(&s.session_id);
    let (is, on) = a::doing_of(&said.tool, &said.on, &said.description);
    let silent =
        state == "working" && written > 0 && m.now_ms().saturating_sub(written) >= silent_ms;
    let mut j = json!({
        "id": s.session_id, "short": a::short_of(&s.session_id), "name": s.name,
        "state": state, "since": stamp(s.status_updated_at), "waiting": s.waiting_for,
        "doing": {"is": is, "on": on}, "folder": s.cwd, "project": a::project_of(&s.cwd),
        "terminal": terminal(m, s), "branch": said.branch, "model": said.model,
        "tokens": said.tokens, "context": a::context_of(said.tokens),
        "resume": a::resume_of(cfg!(windows), &s.cwd, &s.session_id),
    });
    if let (true, Some(o)) = (silent, j.as_object_mut()) {
        o.insert("silent".into(), json!(stamp(written as i64)));
    }
    if let (Some(p), Some(o)) = (p.pending(&s.session_id), j.as_object_mut()) {
        o.insert("asks".into(), a::ask_of(&p));
    }
    j
}

/// What an agent last said of its session, kept in the node\'s memory.
pub struct Report {
    /// The agent that runs it.
    pub agent: String,
    /// What it does: working, waiting, idle or done.
    pub state: String,
    /// The seq of the report kept, when it gave one.
    pub seq: Option<u64>,
    /// What it does, in a few words.
    pub message: String,
    /// When it was said, in ms.
    pub at: u64,
    /// The folder it was said from.
    pub folder: String,
}

/// A session an agent reported, as its card shows it.
pub fn reported(p: &Places, id: &str, r: &Report, state: &str, tied: bool) -> J {
    let mut j = json!({
        "id": id, "short": a::short_of(id), "name": r.agent, "agent": r.agent,
        "state": state, "since": stamp(r.at as i64), "doing": {"is": r.message, "on": ""},
        "folder": r.folder, "project": a::project_of(&r.folder), "tied": tied,
        "terminal": {"reachable": false},
    });
    if let (Some(p), Some(o)) = (p.pending(id), j.as_object_mut()) {
        o.insert("asks".into(), a::ask_of(&p));
    }
    j
}

/// What the transcripts read so far spent, and where each reading stopped, kept while the node runs.
#[derive(Debug, Default)]
pub struct Spending(HashMap<PathBuf, (u64, a::Spent)>);

/// The sessions ever tied to a task, by the entries in its notes.
pub fn sessions(notes: &Path, task: u64) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(notes.join(task.to_string()))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| {
            let name = f.file_name().to_string_lossy().into_owned();
            let (_, id) = name.split_once("-session-")?;
            id.strip_suffix(".md").map(String::from)
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

fn entries(notes: &Path, pattern: impl Fn(&str) -> bool) -> Vec<(u64, PathBuf)> {
    let mut found = vec![];
    for d in fs::read_dir(notes).into_iter().flatten().flatten() {
        let Some(n) = d.file_name().to_str().and_then(|n| n.parse::<u64>().ok()) else {
            continue;
        };
        for f in fs::read_dir(d.path()).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            if pattern(&name) && open_entry(&f.path()) {
                found.push((n, f.path()));
            }
        }
    }
    found
}

fn open_entry(at: &Path) -> bool {
    fs::read_to_string(at).is_ok_and(|b| !b.starts_with("released ") && !b.contains("\nreleased "))
}

/// The task a session's open entry in the notes names.
pub fn held(notes: &Path, id: &str) -> Option<u64> {
    holders(notes, &[id]).get(id).copied()
}

/// The task each session named holds, by its open entry in the notes, read in one pass.
pub fn holders(notes: &Path, ids: &[&str]) -> HashMap<String, u64> {
    let id_of = |name: &str| {
        name.split_once("-session-")
            .and_then(|(_, t)| t.strip_suffix(".md"))
            .filter(|id| ids.contains(id))
            .map(String::from)
    };
    entries(notes, |n| id_of(n).is_some())
        .into_iter()
        .filter_map(|(n, p)| Some((id_of(p.file_name()?.to_str()?)?, n)))
        .collect()
}

/// Whether a session other than the one named holds a task, by an open entry in its notes.
pub fn other_holds(notes: &Path, task: u64, id: &str) -> bool {
    let tail = format!("-session-{id}.md");
    entries(notes, |n| {
        n.contains("-session-") && n.ends_with(".md") && !n.ends_with(&tail)
    })
    .iter()
    .any(|(n, _)| *n == task)
}

/// Ties a session to a task as the hook does: its open entry released, a new one written on the day.
pub fn tie(
    notes: &Path,
    id: &str,
    folder: &str,
    task: u64,
    day: &str,
    at: &str,
) -> Result<(), Refusal> {
    let failed = |p: &Path, e: std::io::Error| {
        Refusal::new(Reason::NotWritten, format!("{}: {e}", p.display()))
    };
    let tail = format!("-session-{id}.md");
    for (_, open) in entries(notes, |n| n.ends_with(&tail)) {
        let mut body = fs::read_to_string(&open).map_err(|e| failed(&open, e))?;
        body += &format!("released {at}\n");
        fs::write(&open, body).map_err(|e| failed(&open, e))?;
    }
    let dir = notes.join(task.to_string());
    fs::create_dir_all(&dir).map_err(|e| failed(&dir, e))?;
    let entry = dir.join(format!("{day}-session-{id}.md"));
    let said = format!("cd {folder}\nclaude --resume {id}\n");
    fs::write(&entry, said).map_err(|e| failed(&entry, e))
}

/// The machine this node runs on; what it found of a process's ancestors and tty kept, as they do not change.
#[derive(Default)]
pub struct System(std::sync::Mutex<HashMap<u32, (Vec<String>, String)>>);

impl System {
    fn found(&self, pid: u32) -> (Vec<String>, String) {
        if let Some(f) = self.0.lock().ok().and_then(|k| k.get(&pid).cloned()) {
            return f;
        }
        let f = (ancestry(pid), tty_of(pid));
        if let Ok(mut k) = self.0.lock() {
            k.insert(pid, f.clone());
        }
        f
    }
}

const REACH_ITERM: &str = r#"on run argv
	tell application "iTerm2"
		repeat with w in windows
			repeat with t in tabs of w
				repeat with s in sessions of t
					if tty of s is item 1 of argv then
						select w
						tell t to select
						tell s to select
						activate
						return
					end if
				end repeat
			end repeat
		end repeat
	end tell
	error "no session of iTerm2 runs on " & item 1 of argv
end run"#;

const REACH_TERMINAL: &str = r#"on run argv
	tell application "Terminal"
		repeat with w in windows
			repeat with t in tabs of w
				if tty of t is item 1 of argv then
					set selected of t to true
					set index of w to 1
					set frontmost of w to true
					activate
					return
				end if
			end repeat
		end repeat
	end tell
	error "no tab of Terminal runs on " & item 1 of argv
end run"#;

const REACH_GHOSTTY: &str = r#"on run argv
	tell application "Ghostty"
		set found to every terminal whose tty is item 1 of argv
		if (count of found) is 0 then error "no terminal of Ghostty runs on " & item 1 of argv
		focus (item 1 of found)
		activate
	end tell
end run"#;

const START_GHOSTTY: &str = r#"on run argv
	tell application "Ghostty"
		activate
		set made to new surface configuration
		set initial working directory of made to item 1 of argv
		set initial input of made to (item 2 of argv) & linefeed
		if (count of windows) is 0 then
			new window with configuration made
		else
			new tab in front window with configuration made
		end if
	end tell
end run"#;

const START_ITERM: &str = r#"on run argv
	tell application "iTerm2"
		activate
		if (count of windows) is 0 then
			create window with default profile
		else
			tell current window to create tab with default profile
		end if
		tell current session of current window to write text (item 1 of argv)
	end tell
end run"#;

const START_TERMINAL: &str = r#"on run argv
	tell application "Terminal"
		activate
		do script (item 1 of argv)
	end tell
end run"#;

/// Git, kept off any repository the process environment names.
fn git_in(folder: &Path, args: &[&str]) -> Option<String> {
    Command::new("git")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .arg("-C")
        .arg(folder)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// The state of the worktree a task's `worktree.md` names: branch, commits ahead, changes, whether it is there.
pub fn state(tie: &Path) -> Option<J> {
    let said = fs::read_to_string(tie).ok()?;
    let line = |k: &str| {
        said.lines()
            .find_map(|l| l.strip_prefix(k))
            .map(|v| v.trim().to_string())
            .unwrap_or_default()
    };
    let (path, branch) = (PathBuf::from(line("path:")), line("branch:"));
    let there = path.is_dir();
    let base = git_in(&path, &["worktree", "list", "--porcelain"]).and_then(|l| {
        l.lines()
            .find_map(|l| l.strip_prefix("branch ").map(str::to_string))
    });
    let ahead = match (there, base) {
        (true, Some(b)) => git_in(&path, &["rev-list", "--count", "HEAD", "--not", &b])
            .and_then(|n| n.trim().parse::<u64>().ok())
            .unwrap_or(0),
        _ => 0,
    };
    let changes = match there {
        true => git_in(&path, &["status", "--porcelain"]).map_or(0, |s| s.lines().count()),
        false => 0,
    };
    Some(
        json!({"branch": branch, "ahead": ahead, "changes": changes, "there": there, "path": path.display().to_string()}),
    )
}

/// The worktree of a branch inside the repository holding the folder, made when missing, the branch with it.
pub fn worktree(folder: &Path, branch: &str) -> Result<PathBuf, Refusal> {
    let git = |args: &[&str]| {
        Command::new("git")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .arg("-C")
            .arg(folder)
            .args(args)
            .output()
    };
    let top = git(&["rev-parse", "--show-toplevel"])
        .ok()
        .filter(|o| o.status.success())
        .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
        .ok_or_else(|| Refusal::new(Reason::NotARepository, folder.display().to_string()))?;
    let tree = top.join(".worktrees").join(branch);
    if tree.is_dir() {
        return Ok(tree);
    }
    let known = git(&[
        "rev-parse",
        "--verify",
        "--quiet",
        &format!("refs/heads/{branch}"),
    ])
    .is_ok_and(|o| o.status.success());
    let place = tree.display().to_string();
    let made = match known {
        true => git(&["worktree", "add", &place, branch]),
        false => git(&["worktree", "add", "-b", branch, &place]),
    };
    match made {
        Ok(o) if o.status.success() => Ok(tree),
        Ok(o) => Err(Refusal::new(
            Reason::NotWritten,
            String::from_utf8_lossy(&o.stderr).trim().to_string(),
        )),
        Err(e) => Err(Refusal::new(Reason::NotWritten, e.to_string())),
    }
}

fn ran(c: &mut Command) -> Result<(), String> {
    match c.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(s.to_string()),
        Err(e) => Err(e.to_string()),
    }
}

fn out(c: &mut Command) -> String {
    c.output().map_or_else(
        |_| String::new(),
        |o| String::from_utf8_lossy(&o.stdout).trim().to_string(),
    )
}

fn osascript(script: &str, args: &[&str]) -> Result<(), String> {
    ran(Command::new("osascript").arg("-e").arg(script).args(args))
}

fn ancestry(pid: u32) -> Vec<String> {
    if cfg!(windows) {
        let walk = format!(
            "$p={pid}; while($p){{$x=Get-CimInstance Win32_Process -Filter \"ProcessId=$p\"; if(!$x){{break}}; if($p -ne {pid}){{$x.ExecutablePath}}; $p=$x.ParentProcessId}}"
        );
        return out(Command::new("powershell").args(["-NoProfile", "-Command", &walk]))
            .lines()
            .map(String::from)
            .collect();
    }
    let mut found = vec![];
    let mut at = pid;
    while at > 1 {
        let said = out(Command::new("ps").args(["-o", "ppid=,comm=", "-p", &at.to_string()]));
        let Some((ppid, comm)) = said.split_once(' ') else {
            break;
        };
        if at != pid {
            found.push(comm.trim().to_string());
        }
        match ppid.trim().parse() {
            Ok(p) if p != at => at = p,
            _ => break,
        }
    }
    found
}

fn tty_of(pid: u32) -> String {
    match cfg!(windows) {
        true => String::new(),
        false => out(Command::new("ps").args(["-o", "tty=", "-p", &pid.to_string()])),
    }
}

impl Machine for System {
    #[cfg(unix)]
    fn alive(&self, pid: u32) -> bool {
        let pid = i32::try_from(pid)
            .ok()
            .and_then(rustix::process::Pid::from_raw);
        pid.is_some_and(|p| {
            !matches!(
                rustix::process::test_kill_process(p),
                Err(rustix::io::Errno::SRCH)
            )
        })
    }

    #[cfg(windows)]
    fn alive(&self, pid: u32) -> bool {
        out(Command::new("tasklist").args(["/FI", &format!("PID eq {pid}"), "/NH"]))
            .contains(&pid.to_string())
    }

    fn ancestors(&self, pid: u32) -> Vec<String> {
        self.found(pid).0
    }

    fn tty(&self, pid: u32) -> String {
        self.found(pid).1
    }

    fn reach(&self, program: &str, tty: &str, pid: u32) -> Result<(), String> {
        let dev = format!("/dev/{tty}");
        match program {
            "iTerm2" => osascript(REACH_ITERM, &[&dev]),
            "Terminal" => osascript(REACH_TERMINAL, &[&dev]),
            "Ghostty" => osascript(REACH_GHOSTTY, &[&dev]),
            "kitty" => ran(Command::new("kitty").args([
                "@",
                "focus-window",
                "--match",
                &format!("pid:{pid}"),
            ])),
            p => Err(format!("cairn cannot bring {p} to the front")),
        }
    }

    fn start(&self, program: &str, folder: &str, command: &str) -> Result<(), String> {
        let line = format!("cd {} && {command}", a::quoted(folder));
        let spawned = |c: &mut Command| c.spawn().map(drop).map_err(|e| e.to_string());
        match program {
            "iTerm2" => osascript(START_ITERM, &[&line]),
            "Terminal" => osascript(START_TERMINAL, &[&line]),
            "Ghostty" if cfg!(target_os = "macos") => osascript(START_GHOSTTY, &[folder, command]),
            "Ghostty" => spawned(
                Command::new("ghostty")
                    .arg(format!("--working-directory={folder}"))
                    .args(["-e", "sh", "-c", command]),
            ),
            "kitty" => spawned(Command::new("kitty").args([
                "--detach",
                "--directory",
                folder,
                "sh",
                "-c",
                command,
            ])),
            "gnome-terminal" => spawned(
                Command::new("gnome-terminal")
                    .arg(format!("--working-directory={folder}"))
                    .args(["--", "sh", "-c", command]),
            ),
            p => Err(format!("cairn cannot start a session in {p}")),
        }
    }

    fn terminals(&self) -> Vec<String> {
        let mac = [
            ("iTerm2", "/Applications/iTerm.app"),
            ("Terminal", "/System/Applications/Utilities/Terminal.app"),
            ("Ghostty", "/Applications/Ghostty.app"),
        ];
        let linux = ["Ghostty", "kitty", "gnome-terminal"];
        match (cfg!(target_os = "macos"), cfg!(target_os = "linux")) {
            (true, _) => mac
                .iter()
                .filter(|(_, at)| Path::new(at).exists())
                .map(|(n, _)| n.to_string())
                .collect(),
            (_, true) => linux
                .iter()
                .filter(|n| ran(Command::new("which").arg(n.to_lowercase())).is_ok())
                .map(|n| n.to_string())
                .collect(),
            _ => vec![],
        }
    }

    fn now_ms(&self) -> u64 {
        crate::store::now_ms()
    }
}
