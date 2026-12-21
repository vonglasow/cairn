//! The local socket between the surfaces of cairn and its node: one JSON line each way.

use cairn_core::engine::{Request, Value};
use cairn_core::refusal::{Reason, Refusal};
use interprocess::local_socket::prelude::*;
use interprocess::local_socket::{
    GenericFilePath, GenericNamespaced, Listener, ListenerOptions, Name, Stream,
};
use serde_json::{Value as J, json};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The name of this person's socket: `CAIRN_SOCKET`, or one per user.
pub fn socket() -> String {
    std::env::var("CAIRN_SOCKET")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(own)
}

/// The socket of this user's own node, whatever `CAIRN_SOCKET` says.
pub fn own() -> String {
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let user = var("USER").or_else(|| var("USERNAME")).unwrap_or_default();
    format!("cairn-{user}.sock")
}

/// Where the socket is a file, on Linux: its abstract names have no rights, so any user could reach them.
fn place(os: &str, socket: &str, uid: Option<u32>) -> Option<PathBuf> {
    match (os, uid) {
        ("linux", Some(uid)) => Some(Path::new("/tmp").join(format!("cairn-{uid}")).join(socket)),
        _ => None,
    }
}

/// Makes a folder only this user reads and writes, and refuses one another user owns.
#[cfg(unix)]
fn private(folder: &Path, uid: u32) -> io::Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    std::fs::create_dir_all(folder)?;
    let held = std::fs::metadata(folder)?;
    if held.uid() != uid {
        return Err(io::Error::from(io::ErrorKind::PermissionDenied));
    }
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))
}

/// The user this process runs as, on a system that says it in `/proc`.
fn own_uid() -> Option<u32> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata("/proc/self").ok().map(|m| m.uid())
    }
    #[cfg(not(unix))]
    None
}

#[cfg(not(unix))]
fn private(_: &Path, _: u32) -> io::Result<()> {
    Ok(())
}

fn name(socket: &str) -> io::Result<Name<'static>> {
    if Path::new(socket).is_absolute() {
        return socket.to_string().to_fs_name::<GenericFilePath>();
    }
    let uid = own_uid();
    if let (Some(at), Some(uid)) = (place(std::env::consts::OS, socket, uid), uid) {
        if let Some(folder) = at.parent() {
            private(folder, uid)?;
        }
        return at.to_fs_name::<GenericFilePath>();
    }
    socket.to_string().to_ns_name::<GenericNamespaced>()
}

/// One connection: a line out, a line back.
pub struct Line {
    reader: BufReader<Stream>,
}

impl Line {
    /// Connects to the socket, when something answers on it.
    pub fn connect(socket: &str) -> io::Result<Line> {
        Ok(Line::of(Stream::connect(name(socket)?)?))
    }

    /// A connection the node accepted.
    pub fn of(stream: Stream) -> Line {
        Line {
            reader: BufReader::new(stream),
        }
    }

    /// Sends one message.
    pub fn send(&mut self, message: &J) -> io::Result<()> {
        let w = self.reader.get_mut();
        w.write_all(format!("{message}\n").as_bytes())?;
        w.flush()
    }

    /// The next message; none once the other end has gone.
    pub fn receive(&mut self) -> io::Result<Option<J>> {
        let mut line = String::new();
        if self.reader.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        serde_json::from_str(&line)
            .map(Some)
            .map_err(io::Error::other)
    }

    /// Sends one message and reads the answer.
    pub fn ask(&mut self, message: &J) -> io::Result<J> {
        self.send(message)?;
        self.receive()?
            .ok_or_else(|| io::Error::from(io::ErrorKind::UnexpectedEof))
    }
}

/// What a node writes on its output once it listens.
const READY: &str = "ready";

/// Listens on the socket, a name left by a node gone taken over, says so on the output, and hands each connection over.
pub fn serve(socket: &str, mut each: impl FnMut(Line)) -> io::Result<()> {
    let listener: Listener = ListenerOptions::new()
        .name(name(socket)?)
        .try_overwrite(true)
        .create_sync()?;
    let _ = writeln!(io::stdout(), "{READY}");
    for stream in listener.incoming().flatten() {
        each(Line::of(stream));
    }
    Ok(())
}

fn node_binary() -> PathBuf {
    match std::env::var_os("CAIRN_NODE_BIN") {
        Some(p) => PathBuf::from(p),
        None => std::env::current_exe().unwrap_or_default(), // nosemgrep: rust.lang.security.current-exe.current-exe
    }
}

/// Reaches the node, and starts it first when no socket answers.
pub fn reach(socket: &str) -> Result<Line, Refusal> {
    reach_with(socket, &node_binary())
}

/// When a binary was built, as a node says it: empty when it cannot be read.
pub fn built(bin: &Path) -> String {
    std::fs::metadata(bin)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos().to_string())
        .unwrap_or_default()
}

/// Reaches the node, and starts `bin node` first when no socket answers or the node runs an older build.
pub fn reach_with(socket: &str, bin: &Path) -> Result<Line, Refusal> {
    if let Ok(mut line) = Line::connect(socket) {
        let stale = line
            .ask(&json!({"built": built(bin)}))
            .is_ok_and(|j| j["stale"] == true);
        if !stale {
            return Ok(line);
        }
        while let Ok(Some(_)) = line.receive() {}
    }
    let lost =
        |e: io::Error| Refusal::new(Reason::NodeUnreachable, format!("{}: {e}", bin.display()));
    loop {
        let mut node = Command::new(bin)
            .args(["node", "--socket", socket])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(lost)?;
        let mut said = String::new();
        if let Some(out) = node.stdout.take() {
            let _ = BufReader::new(out).read_line(&mut said);
        }
        if said.trim() == READY {
            return Line::connect(socket).map_err(lost);
        }
        let gave_way = node.wait().map_err(lost)?.success();
        match Line::connect(socket) {
            Ok(mut line) => {
                let stale = line.ask(&json!({"built": built(bin)}));
                match stale {
                    Ok(j) if j["stale"] != true => return Ok(line),
                    _ => while let Ok(Some(_)) = line.receive() {},
                }
            }
            Err(e) if !gave_way => return Err(lost(e)),
            Err(_) => {}
        }
    }
}

/// A request as a line carries it.
pub fn request_line(r: &Request) -> J {
    let args: serde_json::Map<String, J> = r
        .args
        .iter()
        .map(|(k, v)| {
            let v = match v {
                Value::Text(s) => json!(s),
                Value::List(l) => json!(l),
                Value::Bool(b) => json!(b),
            };
            (k.clone(), v)
        })
        .collect();
    json!({"action": r.action, "args": args, "confirmed": r.confirmed})
}

static DEBUG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Puts this run in debug mode, as CAIRN_DEBUG=1 would, or takes it out.
pub fn debug(on: bool) {
    DEBUG.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// What a surface sends: the request, the workspace it names, and where it asks from.
pub fn ask_line(r: &Request, workspace: Option<&str>, surface: &str) -> J {
    let cwd = std::env::current_dir().unwrap_or_default();
    let mut vars: serde_json::Map<String, J> = ["CAIRN_WORKSPACE", "CAIRN_NOTES", "CAIRN_DEBUG"]
        .iter()
        .filter_map(|k| Some((k.to_string(), json!(std::env::var(k).ok()?))))
        .collect();
    if DEBUG.load(std::sync::atomic::Ordering::Relaxed) {
        vars.insert("CAIRN_DEBUG".into(), json!("1"));
    }
    json!({
        "ask": request_line(r), "workspace": workspace, "surface": surface,
        "cwd": cwd.display().to_string(), "vars": vars,
    })
}

/// The request a line carries.
pub fn request_of(j: &J) -> Request {
    let mut r = Request::new(j["action"].as_str().unwrap_or(""));
    for (k, v) in j["args"].as_object().into_iter().flatten() {
        let v = match v {
            J::Bool(b) => Value::Bool(*b),
            J::Array(a) => Value::List(
                a.iter()
                    .map(|x| x.as_str().unwrap_or("").to_string())
                    .collect(),
            ),
            other => Value::Text(other.as_str().unwrap_or("").to_string()),
        };
        r.args.insert(k.clone(), v);
    }
    r.confirmed = j["confirmed"] == true;
    r
}

/// A refusal as a line carries it.
pub fn refusal_line(r: &Refusal) -> J {
    json!({"refused": {"reason": r.reason.as_str(), "detail": r.detail}})
}

/// The answer a line carries, or the refusal.
pub fn answer_of(j: &J) -> Result<(String, J), Refusal> {
    if let Some(r) = j.get("refused") {
        let reason = Reason::from_word(r["reason"].as_str().unwrap_or(""))
            .unwrap_or(Reason::NodeUnreachable);
        return Err(Refusal::new(reason, r["detail"].as_str().unwrap_or("")));
    }
    let a = &j["answer"];
    Ok((
        a["shape"].as_str().unwrap_or("").to_string(),
        a["body"].clone(),
    ))
}

/// A notification: what it says, and the commands a click and its buttons run.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Note {
    /// Its name: a notification of the same id takes its place.
    pub id: String,
    /// Its title.
    pub title: String,
    /// Its text.
    pub said: String,
    /// The command a click on it runs.
    pub open: Vec<String>,
    /// Each button: its words, and the command it runs.
    pub buttons: Vec<(String, Vec<String>)>,
    /// A button that shows it again later: its words, and after how many seconds.
    pub later: Option<(String, u64)>,
}

/// The command that shows a notification on this system: cairn's own notifier when it is there.
fn notifier(os: &str, app: Option<&Path>, note: &Note) -> Command {
    let mut c = match (os, app) {
        ("macos", Some(app)) => {
            let button = |(label, run): &(String, Vec<String>)| json!({"label": label, "run": run});
            let mut said = json!({"id": note.id, "title": note.title, "said": note.said,
                "open": note.open, "buttons": note.buttons.iter().map(button).collect::<Vec<_>>()});
            if let (Some((label, after)), Some(o)) = (&note.later, said.as_object_mut()) {
                o.insert("later".into(), json!({"label": label, "after": after}));
            }
            let mut c = Command::new(app);
            c.args(["post".to_string(), said.to_string()]);
            return c;
        }
        ("macos", None) => {
            let mut c = Command::new("osascript");
            c.args([
                "-e",
                "on run argv",
                "-e",
                "display notification (item 2 of argv) with title (item 1 of argv)",
                "-e",
                "end run",
            ]);
            c
        }
        _ => Command::new("notify-send"),
    };
    c.args([&note.title, &note.said]);
    c
}

/// cairn's own notifier, beside the running binary in the macOS application.
fn notifier_app() -> Option<PathBuf> {
    let bin = std::env::current_exe().ok()?; // nosemgrep: rust.lang.security.current-exe.current-exe
    let app = bin
        .parent()?
        .join("cairn Notifier.app/Contents/MacOS/cairn-notifier");
    app.is_file().then_some(app)
}

/// Shows a notification of the system; nothing when it has none.
pub fn notify(note: &Note) {
    let app = notifier_app();
    if let Ok(mut child) = notifier(std::env::consts::OS, app.as_deref(), note).spawn() {
        std::thread::spawn(move || child.wait());
    }
}

/// Takes away the notification of this id, where the system lets cairn.
pub fn unnotify(id: &str) {
    if let Some(app) = notifier_app()
        && let Ok(mut child) = Command::new(app).args(["clear", id]).spawn()
    {
        std::thread::spawn(move || child.wait());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_and_a_refusal_cross_the_line_whole() {
        let r = Request::new("task.new")
            .text("title", "Write")
            .list("label", &["docs", "core"])
            .yes("first")
            .confirmed();
        assert_eq!(request_of(&request_line(&r)), r);
        let no = Refusal::new(Reason::NoSuchTask, "#9");
        assert_eq!(answer_of(&refusal_line(&no)), Err(no));
        let yes = json!({"answer": {"shape": "Task", "body": {"number": 1}}});
        assert_eq!(answer_of(&yes), Ok(("Task".into(), json!({"number": 1}))));
        let odd = json!({"refused": {"reason": "galaxy"}});
        assert_eq!(
            answer_of(&odd).map_err(|r| r.reason),
            Err(Reason::NodeUnreachable)
        );
    }

    #[test]
    fn a_run_in_debug_mode_says_so_to_the_node() {
        let r = Request::new("task.list");
        let off = ask_line(&r, None, "command-line")["vars"]["CAIRN_DEBUG"].clone();
        debug(true);
        assert_eq!(
            ask_line(&r, None, "command-line")["vars"]["CAIRN_DEBUG"],
            "1"
        );
        debug(false);
        assert_eq!(
            ask_line(&r, None, "command-line")["vars"]["CAIRN_DEBUG"],
            off
        );
    }

    #[test]
    fn a_node_that_cannot_start_is_unreachable() {
        assert!(socket().starts_with("cairn-"));
        let got = reach_with("cairn-never.sock", Path::new("/nowhere/cairn-node"));
        assert_eq!(got.err().map(|r| r.reason), Some(Reason::NodeUnreachable));
        assert_eq!(Some(node_binary()), std::env::current_exe().ok());
    }

    #[test]
    fn a_notification_is_the_system_s_own_command() {
        let note = Note {
            id: "reminder-3".into(),
            title: "Reminder".into(),
            said: "#3 Call".into(),
            open: vec!["cairn".into(), "gui".into()],
            buttons: vec![("Done".into(), vec!["cairn".into(), "done".into()])],
            later: Some(("Later".into(), 3600)),
        };
        let app = Path::new("/A/cairn Notifier.app/Contents/MacOS/cairn-notifier");
        let c = notifier("macos", Some(app), &note);
        let args: Vec<String> = c.get_args().map(|a| a.to_string_lossy().into()).collect();
        assert_eq!(c.get_program(), app.as_os_str());
        assert_eq!(args[0], "post");
        assert_eq!(
            serde_json::from_str::<J>(&args[1]).unwrap(),
            json!({"id": "reminder-3", "title": "Reminder", "said": "#3 Call",
                "open": ["cairn", "gui"], "buttons": [{"label": "Done", "run": ["cairn", "done"]}],
                "later": {"label": "Later", "after": 3600}})
        );
        let said = |os: &str| {
            let c = notifier(os, None, &note);
            let args: Vec<String> = c.get_args().map(|a| a.to_string_lossy().into()).collect();
            (
                c.get_program().to_string_lossy().to_string(),
                args[args.len() - 2..].to_vec(),
            )
        };
        let last = vec!["Reminder".to_string(), "#3 Call".to_string()];
        assert_eq!(said("macos"), ("osascript".into(), last.clone()));
        assert_eq!(said("linux"), ("notify-send".into(), last));
    }

    #[test]
    fn a_socket_named_by_a_path_is_made_at_that_path() {
        let kept = tempfile::tempdir().unwrap();
        let at = kept.path().join("n.sock");
        let socket = at.display().to_string();
        std::thread::spawn({
            let socket = socket.clone();
            move || {
                serve(&socket, |mut l| {
                    while let Ok(Some(m)) = l.receive() {
                        let _ = l.send(&m);
                    }
                })
            }
        });
        let mut line = loop {
            if let Ok(l) = Line::connect(&socket) {
                break l;
            }
            std::thread::yield_now();
        };
        assert_eq!(
            line.ask(&json!({"said": "hi"})).unwrap(),
            json!({"said": "hi"})
        );
        assert!(at.exists());
    }

    #[test]
    fn on_linux_the_socket_is_a_file_in_a_folder_only_its_user_reads() {
        assert_eq!(
            place("linux", "cairn-ana.sock", Some(1000)),
            Some(PathBuf::from("/tmp/cairn-1000/cairn-ana.sock"))
        );
        assert_eq!(place("linux", "cairn-ana.sock", None), None);
        assert_eq!(place("macos", "cairn-ana.sock", Some(501)), None);
        #[cfg(unix)]
        {
            use std::os::unix::fs::{MetadataExt, PermissionsExt};
            let kept = tempfile::tempdir().unwrap();
            let uid = std::fs::metadata(kept.path()).unwrap().uid();
            let folder = kept.path().join("cairn");
            private(&folder, uid).unwrap();
            let mode = std::fs::metadata(&folder).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700);
            let theirs = private(&folder, uid + 1).unwrap_err();
            assert_eq!(theirs.kind(), io::ErrorKind::PermissionDenied);
        }
    }
}
