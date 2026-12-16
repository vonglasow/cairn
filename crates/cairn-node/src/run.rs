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
        for d in due {
            let n = d.number.to_string();
            let said = cairn_text::message(
                "node-reminder-says",
                &[("number", &n), ("title", &d.title), ("before", &d.before)],
            )
            .unwrap_or_default();
            let title = cairn_text::message("node-reminder", &[]).unwrap_or_default();
            cairn_ipc::notify(&title, &said);
        }
    }
}

fn lock_at(data: &Path, name: &str) -> PathBuf {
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
}
