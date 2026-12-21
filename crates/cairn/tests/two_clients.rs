//! The node, as two surfaces see it over its socket.

#[cfg(test)]
mod node {
    use cairn_core::engine::Request;
    use cairn_ipc::{Line, answer_of, ask_line, reach_with};
    use serde_json::{Value as J, json};
    use std::path::Path;
    use std::process::Command;

    const BIN: &str = env!("CARGO_BIN_EXE_cairn");

    fn apart(bin: &Path, home: &Path) -> Command {
        let mut c = Command::new(bin);
        c.env("HOME", home)
            .env("XDG_DATA_HOME", home.join("data"))
            .env("APPDATA", home.join("data"))
            .env("CAIRN_KEYCHAIN", home.join("keys"))
            .env("CAIRN_RELAYS", "off");
        c
    }

    fn started(socket: &str, home: &Path) -> std::process::Child {
        let node = apart(Path::new(BIN), home)
            .args(["node", "--socket", socket])
            .spawn()
            .unwrap();
        while Line::connect(socket).is_err() {
            std::thread::yield_now();
        }
        node
    }

    fn ask(line: &mut Line, folder: &Path, r: Request) -> J {
        let sent = ask_line(&r, Some(&folder.display().to_string()), "command-line");
        answer_of(&line.ask(&sent).unwrap()).unwrap().1
    }

    #[test]
    fn two_clients_share_one_node_and_its_board() {
        let folder_kept = tempfile::tempdir().unwrap();
        let socket = folder_kept.path().join("n.sock").display().to_string();
        let folder = folder_kept
            .path()
            .join(format!("cairn-node-{}", std::process::id()));
        let bin = Path::new(BIN);
        let home = folder_kept.path().join("home");
        let mut first = started(&socket, &home);
        let mut a = reach_with(&socket, bin).unwrap();
        let mut b = reach_with(&socket, bin).unwrap();
        let mut watching = reach_with(&socket, bin).unwrap();
        watching.send(&json!({"watch": true})).unwrap();
        assert!(
            apart(bin, &home)
                .args(["node", "--socket", &socket])
                .status()
                .unwrap()
                .success()
        );

        let made = ask(
            &mut a,
            &folder,
            Request::new("task.new").text("title", "One"),
        );
        assert_eq!(made["number"], 1);
        let seen = watching.receive().unwrap().unwrap();
        assert_eq!(seen, json!({"changed": folder.display().to_string()}));
        let listed = ask(&mut b, &folder, Request::new("task.list"));
        assert_eq!(listed["tasks"][0]["title"], "One");

        let status = ask(&mut b, &folder, Request::new("node.status"));
        assert_eq!(status["boards"], json!([folder.display().to_string()]));
        let refused = b
            .ask(&ask_line(
                &Request::new("task.show").text("number", "9"),
                Some(&folder.display().to_string()),
                "command-line",
            ))
            .unwrap();
        assert_eq!(refused["refused"]["reason"], "no-such-task");
        assert_eq!(
            ask(&mut a, &folder, Request::new("node.stop")),
            json!({"stopped": true})
        );
        first.wait().unwrap();
        let mut second = started(&socket, &home);
        let mut again = reach_with(&socket, bin).unwrap();
        let listed = ask(&mut again, &folder, Request::new("task.list"));
        assert_eq!(listed["tasks"][0]["title"], "One");
        ask(&mut again, &folder, Request::new("node.stop"));
        second.wait().unwrap();
    }

    struct Stops(String);

    impl Drop for Stops {
        fn drop(&mut self) {
            if let Ok(mut line) = Line::connect(&self.0) {
                let _ = line.ask(&ask_line(&Request::new("node.stop"), None, "test"));
            }
        }
    }

    /// Sets when a binary a node runs from was last changed: Linux refuses to open it for writing.
    fn modified(bin: &Path, at: std::time::SystemTime) {
        let mut open = std::fs::File::options();
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::access_mode(&mut open, 0x100);
        #[cfg(not(windows))]
        open.read(true);
        open.open(bin).unwrap().set_modified(at).unwrap();
    }

    #[test]
    fn a_node_whose_binary_is_built_anew_gives_way_to_the_new_one() {
        let id = std::process::id();
        let dir_kept = tempfile::tempdir().unwrap();
        let socket = dir_kept.path().join("n.sock").display().to_string();
        let _stops = Stops(socket.clone());
        let dir = dir_kept.path().join(format!("cairn-anew-{id}"));
        std::fs::create_dir_all(&dir).unwrap();
        let bin = dir.join(Path::new(BIN).file_name().unwrap());
        std::fs::copy(BIN, &bin).unwrap();
        let home = dir_kept.path().join("home");
        let pid = || {
            let out = apart(Path::new(BIN), &home)
                .args(["--json", "node", "status"])
                .env("CAIRN_SOCKET", &socket)
                .env("CAIRN_NODE_BIN", &bin)
                .output()
                .unwrap();
            serde_json::from_slice::<J>(&out.stdout).unwrap()["pid"].clone()
        };
        let was = pid();
        assert_eq!(pid(), was);
        modified(
            &bin,
            std::time::SystemTime::now() + std::time::Duration::from_secs(60),
        );
        let now = pid();
        assert_ne!(now, was);
        modified(
            &bin,
            std::time::SystemTime::now() - std::time::Duration::from_secs(3600),
        );
        assert_eq!(pid(), now);
    }
}
