//! The node running: one per person, it holds the boards and answers the surfaces on a local socket.

use crate::places::Env;
use crate::serve::Node;
use cairn_ipc::{Line, serve as listen, socket};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

fn serve(node: &Arc<Mutex<Node>>, built: &str, mut line: Line) {
    while let Ok(Some(msg)) = line.receive() {
        if let Some(theirs) = msg["built"].as_str() {
            let stale = theirs.parse::<u128>().ok() > built.parse::<u128>().ok();
            let sent = line.send(&serde_json::json!({ "stale": stale }));
            if stale {
                std::process::exit(0);
            }
            if sent.is_err() {
                return;
            }
            continue;
        }
        if msg["watch"] == true {
            let (to, from) = channel();
            if let Ok(mut n) = node.lock() {
                n.watch(to);
            }
            for change in from {
                if line.send(&change).is_err() {
                    return;
                }
            }
            return;
        }
        let mut msg = msg;
        let (mut answer, mut stop) = match node.lock() {
            Ok(mut n) => n.answer(&msg),
            Err(_) => return,
        };
        while answer["answer"]["body"]["waits"] == true {
            std::thread::sleep(std::time::Duration::from_millis(250));
            msg["again"] = serde_json::json!(true);
            (answer, stop) = match node.lock() {
                Ok(mut n) => n.answer(&msg),
                Err(_) => return,
            };
        }
        let sent = line.send(&answer);
        if stop {
            std::process::exit(0);
        }
        if sent.is_err() {
            return;
        }
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn remind(node: &Arc<Mutex<Node>>) {
    let mut last = now_ms();
    loop {
        std::thread::sleep(std::time::Duration::from_secs(30));
        let now = now_ms();
        let due = node.lock().map(|n| n.remind(last, now)).unwrap_or_default();
        last = now;
        let bin = std::env::current_exe(); // nosemgrep: rust.lang.security.current-exe.current-exe
        for (folder, d) in due {
            if let Ok(bin) = &bin {
                cairn_ipc::notify(&reminded(bin, &folder, &d));
            }
        }
    }
}

/// The notification of a reminder: a click opens its task, Done sets it done, Later shows it again in an hour.
fn reminded(bin: &Path, folder: &Path, d: &cairn_core::engine::reminders::Due) -> cairn_ipc::Note {
    let n = d.number.to_string();
    let say = |id: &str, args: &[(&str, &str)]| cairn_text::message(id, args).unwrap_or_default();
    let run = |more: &[&str]| -> Vec<String> {
        [bin.as_os_str(), "--workspace".as_ref(), folder.as_os_str()]
            .iter()
            .map(|s| s.to_string_lossy().into_owned())
            .chain(more.iter().map(|s| s.to_string()))
            .collect()
    };
    cairn_ipc::Note {
        id: format!("reminder {} {n}", folder.display()),
        title: say("node-reminder", &[]),
        said: say(
            "node-reminder-says",
            &[("number", &n), ("title", &d.title), ("before", &d.before)],
        ),
        open: run(&["gui", "--task", &n]),
        buttons: vec![(
            say("node-reminder-done", &[]),
            run(&["task", "edit", &n, "--column", "done"]),
        )],
        later: Some((say("node-reminder-later", &[]), 3600)),
    }
}

fn lock_at(data: &Path, name: &str) -> PathBuf {
    let name = Path::new(name)
        .file_name()
        .map_or(name.into(), |n| n.to_string_lossy());
    data.join("cairn").join(format!("{name}.lock"))
}

/// Keeps the item in the menu bar shown while the node runs: started again when it ends, given up when it cannot show.
fn tray(lock: PathBuf) {
    let bin = std::env::current_exe(); // nosemgrep: rust.lang.security.current-exe.current-exe
    let Ok(bin) = bin else {
        return;
    };
    loop {
        let shown = std::process::Command::new(&bin)
            .arg("tray")
            .env("CAIRN_TRAY_LOCK", &lock)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        if !shown.is_ok_and(|s| s.success()) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs(10));
    }
}

/// Runs the node on the socket named, or the person's, until it is stopped; returns at once when one runs there.
pub fn run(socket_named: Option<String>) -> ExitCode {
    let name = socket_named.unwrap_or_else(socket);
    let env = Env::of_system();
    let lock = lock_at(&env.data, &name);
    let held = lock
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| File::create(&lock));
    let Ok(held) = held else {
        return ExitCode::FAILURE;
    };
    if held.try_lock().is_err() {
        return ExitCode::SUCCESS;
    }
    let mut node = Node::new(env, &name);
    let _ = node.listen();
    let node = Arc::new(Mutex::new(node));
    let reminding = Arc::clone(&node);
    std::thread::spawn(move || remind(&reminding));
    let looking = Arc::clone(&node);
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            if let Ok(mut n) = looking.lock() {
                n.sessions_moved();
            }
        }
    });
    if name == cairn_ipc::own() {
        let lock = lock.with_extension("tray");
        std::thread::spawn(move || tray(lock));
    }
    let built: Arc<str> = std::env::current_exe() // nosemgrep: rust.lang.security.current-exe.current-exe
        .map(|b| cairn_ipc::built(&b))
        .unwrap_or_default()
        .into();
    let served = listen(&name, |line| {
        let (node, built) = (Arc::clone(&node), Arc::clone(&built));
        std::thread::spawn(move || serve(&node, &built, line));
    });
    match served {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lock_is_in_the_persons_own_data_folder() {
        let data = std::path::Path::new("/home/me/data");
        assert_eq!(
            lock_at(data, "cairn-me.sock"),
            data.join("cairn").join("cairn-me.sock.lock")
        );
    }

    #[test]
    fn a_reminder_opens_its_task_sets_it_done_or_comes_back_later() {
        let due = cairn_core::engine::reminders::Due {
            number: 3,
            title: "Call".into(),
            before: "1h".into(),
        };
        let note = reminded(Path::new("/bin/cairn"), Path::new("/w"), &due);
        let at = ["/bin/cairn", "--workspace", "/w"];
        let run = |more: &[&str]| -> Vec<String> {
            at.iter().chain(more).map(|s| s.to_string()).collect()
        };
        assert_eq!(note.id, "reminder /w 3");
        assert_eq!(note.title, "Reminder");
        assert_eq!(note.said, "#3 Call: due in 1h");
        assert_eq!(note.open, run(&["gui", "--task", "3"]));
        assert_eq!(
            note.buttons,
            [(
                "Done".to_string(),
                run(&["task", "edit", "3", "--column", "done"])
            )]
        );
        assert_eq!(note.later, Some(("Later".to_string(), 3600)));
    }
}
