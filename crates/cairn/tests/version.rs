//! The contract of the cairn binary: the command line, and the node it runs as `cairn node`.

use std::process::Command;

#[test]
fn version_names_the_binary() {
    let out = Command::new(env!("CARGO_BIN_EXE_cairn"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(out.status.success());
    let said = String::from_utf8(out.stdout).unwrap();
    assert!(said.starts_with("cairn 0.0.0\nplatform  "), "{said}");
}

#[test]
fn an_unknown_word_is_a_usage_error() {
    let out = Command::new(env!("CARGO_BIN_EXE_cairn"))
        .arg("nothing")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let out = Command::new(env!("CARGO_BIN_EXE_cairn"))
        .args(["completion", "zsh"])
        .output()
        .unwrap();
    assert!(
        String::from_utf8(out.stdout)
            .unwrap()
            .contains("#compdef cairn")
    );
}

#[test]
fn a_closed_output_ends_quietly() {
    for args in [
        &["--json", "task", "nothing"][..],
        &["completion", "zsh"],
        &["--version"],
    ] {
        let (read, write) = std::io::pipe().unwrap();
        drop(read);
        let out = Command::new(env!("CARGO_BIN_EXE_cairn"))
            .args(args)
            .env("CAIRN_SOCKET", "cairn-closed-none.sock")
            .stdout(write)
            .output()
            .unwrap();
        assert_eq!(String::from_utf8(out.stderr).unwrap(), "", "{args:?}");
    }
}

#[cfg(test)]
mod node {
    use std::process::Command;

    fn apart(home: &std::path::Path) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_cairn"));
        c.env("HOME", home)
            .env("XDG_DATA_HOME", home.join("data"))
            .env("APPDATA", home.join("data"))
            .env("CAIRN_KEYCHAIN", home.join("keys"))
            .env("CAIRN_RELAYS", "off");
        c
    }

    fn cairn(
        args: &[&str],
        socket: &str,
        node: &std::path::Path,
        home: &std::path::Path,
    ) -> std::process::Output {
        apart(home)
            .args(args)
            .env("CAIRN_SOCKET", socket)
            .env("CAIRN_NODE_BIN", node)
            .output()
            .unwrap()
    }

    fn holds(dir: &std::path::Path, name: &str) -> bool {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| e.file_name() == name || (e.path().is_dir() && holds(&e.path(), name)))
    }

    #[test]
    fn node_status_starts_the_node_and_node_stop_stops_it() {
        let home = tempfile::tempdir().unwrap();
        let socket = home.path().join("n.sock").display().to_string();
        let cairn_bin = std::path::Path::new(env!("CARGO_BIN_EXE_cairn"));
        let node = cairn_bin.to_path_buf();
        assert!(
            node.exists(),
            "build the workspace: {} is missing",
            node.display()
        );
        let out = cairn(&["node", "status", "--json"], &socket, &node, home.path());
        assert!(out.status.success());
        let status: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(status["socket"], socket);
        assert!(holds(home.path(), "n.sock.lock"));
        let to = home.path().display().to_string();
        let report = |node: &std::path::Path| {
            let out = cairn(
                &["--json", "debug", "report", "--to", &to],
                &socket,
                node,
                home.path(),
            );
            serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()
        };
        assert_eq!(report(&node)["reason"], "no-debug");
        let out = cairn(&["--debug", "task", "list"], &socket, &node, home.path());
        assert!(out.status.success());
        assert!(
            report(&node)["report"]
                .as_str()
                .unwrap()
                .ends_with(".tar.gz")
        );
        let out = cairn(&["node", "stop"], &socket, &node, home.path());
        assert_eq!(String::from_utf8(out.stdout).unwrap(), "stopped  yes\n");
    }

    #[test]
    fn no_node_is_said_as_such() {
        let none = std::path::Path::new("/nowhere/cairn-node");
        let home = tempfile::tempdir().unwrap();
        let socket = home.path().join("n.sock").display().to_string();
        let out = cairn(&["node", "stop"], &socket, none, home.path());
        assert!(out.status.success());
        let out = cairn(&["--json", "node", "status"], &socket, none, home.path());
        assert_eq!(out.status.code(), Some(3));
        let said: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(
            (said["kind"].as_str(), said["reason"].as_str()),
            (Some("unreachable"), Some("node-unreachable"))
        );
        let out = cairn(&["--json", "task", "nothing"], &socket, none, home.path());
        assert_eq!(out.status.code(), Some(2));
        let said: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(
            (said["kind"].as_str(), said["reason"].as_str()),
            (Some("usage"), Some("not-understood"))
        );
        let out = cairn(
            &["task", "edit", "1", "--label", "-wip"],
            &socket,
            none,
            home.path(),
        );
        assert_eq!(out.status.code(), Some(3));
        let out = cairn(&["node", "status"], &socket, none, home.path());
        assert_eq!(out.status.code(), Some(3));
        assert!(
            String::from_utf8(out.stderr)
                .unwrap()
                .starts_with("refused  node-unreachable")
        );
    }

    #[test]
    fn fixtures_fill_an_empty_board_once() {
        let folder_kept = tempfile::tempdir().unwrap();
        let socket = folder_kept.path().join("n.sock").display().to_string();
        let folder = folder_kept
            .path()
            .join(format!("cairn-fix-{}", std::process::id()));
        let cairn_bin = std::path::Path::new(env!("CARGO_BIN_EXE_cairn"));
        let node = cairn_bin.to_path_buf();
        let run = |args: &[&str]| {
            let mut out = apart(&folder.join("home"))
                .args(args)
                .env("CAIRN_SOCKET", &socket)
                .env("CAIRN_NODE_BIN", &node)
                .env("CAIRN_WORKSPACE", &folder)
                .env("CLAUDE_CONFIG_DIR", folder.join("claude"))
                .env("CAIRN_ASKS", folder.join("asks"))
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            if let Some(mut i) = out.stdin.take() {
                std::io::Write::write_all(&mut i, b"read from standard input\n").unwrap();
            }
            let out = out.wait_with_output().unwrap();
            String::from_utf8([out.stdout, out.stderr].concat()).unwrap()
        };
        let made = run(&["fixtures"]);
        assert!(made.contains("72"), "{made}");
        assert_eq!(run(&["fixtures"]), "");
        let listed: serde_json::Value =
            serde_json::from_str(&run(&["--json", "agent", "list"])).unwrap();
        assert_eq!(
            (
                listed["agents"].as_array().map(Vec::len),
                listed["waiting"].as_u64()
            ),
            (Some(6), Some(2))
        );
        let waiting = || {
            let l: serde_json::Value =
                serde_json::from_str(&run(&["--json", "agent", "list"])).unwrap();
            let mut asks: Vec<String> = l["agents"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|a| {
                    a["state"] == "waiting"
                        && a["id"].as_str().is_some_and(|i| i.starts_with("notify-"))
                })
                .map(|a| {
                    a["asks"]["questions"]
                        .as_array()
                        .map_or(a["asks"]["tool"].to_string(), |q| q.len().to_string())
                })
                .collect();
            asks.sort();
            (l["waiting"].as_u64(), asks)
        };
        let three = (
            Some(5),
            vec!["\"Bash\"".to_string(), "1".into(), "null".into()],
        );
        run(&["fixtures", "--notify"]);
        assert_eq!(waiting(), three);
        run(&["fixtures", "--notify"]);
        assert_eq!(waiting(), three, "made again in place of the last three");
        assert!(run(&["task", "new", "Try cairn", "--desc", "-"]).contains("Try cairn"));
        assert!(run(&["task", "show", "73"]).contains("read from standard input"));
        assert!(run(&["task", "list", "--filter", "column:current"]).starts_with("#   title"));
        assert!(run(&["task", "new", "Stand-up", "--every", "every day"]).contains("Stand-up"));
        assert!(
            run(&["task", "delete", "74"]).starts_with("deleted  74\n\nday         series  task\n")
        );
        assert_eq!(
            run(&["trash", "purge", "74"]),
            "refused  not-confirmed: trash.purge\n  This removes data. Do it again with --yes.\n"
        );
        run(&["node", "stop"]);
    }

    #[test]
    fn a_migration_is_refused_until_agreed_and_found() {
        let folder_kept = tempfile::tempdir().unwrap();
        let socket = folder_kept.path().join("n.sock").display().to_string();
        let folder = folder_kept
            .path()
            .join(format!("cairn-mig-{}", std::process::id()));
        let cairn_bin = std::path::Path::new(env!("CARGO_BIN_EXE_cairn"));
        let node = cairn_bin.to_path_buf();
        let run = |args: &[&str]| {
            let out = apart(&folder.join("home"))
                .args(args)
                .env("CAIRN_SOCKET", &socket)
                .env("CAIRN_NODE_BIN", &node)
                .env("CAIRN_WORKSPACE", &folder)
                .output()
                .unwrap();
            String::from_utf8(out.stderr).unwrap()
        };
        let nowhere = "v1:/nowhere/cairn.db";
        assert!(
            run(&["migration", "show", "--from", nowhere]).starts_with("refused  store-unreadable")
        );
        assert!(
            run(&["migration", "apply", "--from", nowhere])
                .starts_with("refused  store-unreadable")
        );
        assert!(
            run(&["migration", "apply", "--from", nowhere, "--yes"])
                .starts_with("refused  store-unreadable")
        );
        assert!(run(&["migration", "rollback"]).starts_with("refused  not-confirmed"));
        assert!(
            run(&["migration", "rollback", "--yes"]).starts_with("refused  nothing-to-roll-back")
        );
        run(&["node", "stop"]);
    }
}
