//! The contract of the MCP server: tools by access, answers, and refusals in `_meta`.

#[cfg(test)]
mod node {
    use cairn_core::catalog::Access;
    use cairn_mcp::{Server, access, serve, within};
    use serde_json::{Value as J, json};

    fn server(
        reach: Access,
        socket: String,
        node: std::path::PathBuf,
        ws: &std::path::Path,
    ) -> Server {
        Server {
            access: reach,
            workspace: Some(ws.display().to_string()),
            reach: Box::new(move || cairn_ipc::reach_with(&socket, &node)),
        }
    }

    fn said(s: &Server, asked: &[J]) -> Vec<J> {
        let input: String = asked.iter().map(|m| format!("{m}\n")).collect();
        let mut out = vec![];
        serve(s, input.as_bytes(), &mut out).unwrap();
        String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    struct Stops(String, std::process::Child);

    impl Drop for Stops {
        fn drop(&mut self) {
            if let Ok(mut line) = cairn_ipc::Line::connect(&self.0) {
                let stop = cairn_core::engine::Request::new("node.stop");
                let _ = line.ask(&cairn_ipc::ask_line(&stop, None, "test"));
            }
            let _ = self.1.wait();
        }
    }

    fn call(id: u64, name: &str, args: J) -> J {
        json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": args}})
    }

    #[test]
    fn an_agent_sees_the_tools_its_access_allows_and_reads_refusals() {
        let exe = std::env::current_exe().unwrap(); // nosemgrep: rust.lang.security.current-exe.current-exe
        let bins = exe.ancestors().find(|d| d.join("cairn").is_file()).unwrap();
        let node = bins.join("cairn");
        let folder_kept = tempfile::tempdir().unwrap();
        let folder = folder_kept
            .path()
            .join(format!("cairn-mcp-{}", std::process::id()));
        let socket = folder_kept.path().join("n.sock").display().to_string();
        let home = folder_kept.path().join("home");
        let started = std::process::Command::new(&node)
            .args(["node", "--socket", &socket])
            .env("HOME", &home)
            .env("XDG_DATA_HOME", home.join("data"))
            .env("APPDATA", home.join("data"))
            .env("CAIRN_KEYCHAIN", home.join("keys"))
            .env("CAIRN_RELAYS", "off")
            .spawn()
            .unwrap();
        let _stops = Stops(socket.clone(), started);
        while cairn_ipc::Line::connect(&socket).is_err() {
            std::thread::yield_now();
        }
        assert_eq!(within(Access::Full, Some("write")), Access::Write);
        assert_eq!(within(Access::Read, Some("full")), Access::Read);
        assert_eq!(within(Access::Full, Some("")), Access::Full);
        assert_eq!(within(Access::Full, None), Access::Full);
        let read = server(
            access("read").unwrap(),
            socket.clone(),
            node.clone(),
            &folder,
        );
        let full = server(Access::Full, socket.clone(), node, &folder);
        let got = said(
            &read,
            &[
                json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}),
                json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
                json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
                call(3, "task_new", json!({"title": "Write"})),
                json!({"jsonrpc": "2.0", "id": 4, "method": "nothing"}),
            ],
        );
        assert_eq!(got.len(), 4);
        assert_eq!(got[0]["result"]["serverInfo"]["name"], "cairn");
        let names: Vec<&str> = got[1]["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        assert!(names.contains(&"task_list") && !names.contains(&"task_new"));
        assert_eq!(
            got[2]["result"]["_meta"]["cairn/refusal"]["reason"],
            "not-understood"
        );
        assert_eq!(got[3]["error"]["code"], -32601);
        let got = said(
            &full,
            &[
                call(
                    1,
                    "task_new",
                    json!({"title": "Write", "label": ["docs"], "estimate": "1h"}),
                ),
                call(2, "task_show", json!({"number": 9})),
                call(3, "task_delete", json!({"number": 1})),
            ],
        );
        assert_eq!(got[0]["result"]["structuredContent"]["number"], 1);
        assert!(
            got[0]["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Write")
        );
        assert_eq!(got[1]["result"]["isError"], true);
        assert_eq!(
            got[1]["result"]["_meta"]["cairn/refusal"],
            json!({"reason": "no-such-task", "kind": "refused", "detail": "9"})
        );
        assert!(got[2]["result"].get("isError").is_none());
        let task_new = cairn_core::catalog::find("task.new").unwrap();
        insta::assert_json_snapshot!(cairn_mcp::tool(task_new));
    }
}
