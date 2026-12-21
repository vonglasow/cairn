//! The Claude Code and OpenCode plugins the node carries, and how they are written as a marketplace.

use cairn_core::refusal::{Reason, Refusal};
use serde_json::{Value as J, json};
use std::fs;
use std::path::Path;

/// What the plugin and its marketplace are called.
pub const NAME: &str = "cairn";

const MANIFEST: &str = ".claude-plugin/plugin.json";

const FILES: &[(&str, &str)] = &[
    (
        MANIFEST,
        include_str!("../plugin/.claude-plugin/plugin.json"),
    ),
    (".mcp.json", include_str!("../plugin/.mcp.json")),
    (
        "hooks/hooks.json",
        include_str!("../plugin/hooks/hooks.json"),
    ),
    (
        "hooks/cairn-session.sh",
        include_str!("../plugin/hooks/cairn-session.sh"),
    ),
    (
        "hooks/cairn-permission.sh",
        include_str!("../plugin/hooks/cairn-permission.sh"),
    ),
    (
        "opencode/package.json",
        include_str!("../plugin/opencode/package.json"),
    ),
    (
        "opencode/index.js",
        include_str!("../plugin/opencode/index.js"),
    ),
    (
        "skills/cairn/SKILL.md",
        include_str!("../plugin/skills/cairn/SKILL.md"),
    ),
    (
        "skills/today/SKILL.md",
        include_str!("../plugin/skills/today/SKILL.md"),
    ),
    (
        "skills/daily/SKILL.md",
        include_str!("../plugin/skills/daily/SKILL.md"),
    ),
    (
        "skills/weekly/SKILL.md",
        include_str!("../plugin/skills/weekly/SKILL.md"),
    ),
    (
        "skills/split/SKILL.md",
        include_str!("../plugin/skills/split/SKILL.md"),
    ),
    (
        "skills/status/SKILL.md",
        include_str!("../plugin/skills/status/SKILL.md"),
    ),
];

fn failed(at: &Path) -> impl Fn(std::io::Error) -> Refusal + '_ {
    move |e| Refusal::new(Reason::NotWritten, format!("{}: {e}", at.display()))
}

fn put(at: &Path, text: &str) -> Result<(), Refusal> {
    if let Some(folder) = at.parent() {
        fs::create_dir_all(folder).map_err(failed(at))?;
    }
    fs::write(at, text).map_err(failed(at))?;
    #[cfg(unix)]
    if at.extension().is_some_and(|e| e == "sh") {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(at, fs::Permissions::from_mode(0o755)).map_err(failed(at))?;
    }
    Ok(())
}

fn ours(dir: &Path) -> bool {
    let empty = fs::read_dir(dir).map_or(true, |mut d| d.next().is_none());
    let market =
        fs::read_to_string(dir.join(".claude-plugin/marketplace.json")).unwrap_or_default();
    empty || serde_json::from_str::<J>(&market).is_ok_and(|m| m["name"] == NAME)
}

/// Writes the plugin into a folder as a marketplace, both saying this version;
/// a folder holding anything else is refused.
pub fn write(dir: &Path, version: &str) -> Result<(), Refusal> {
    if !ours(dir) {
        return Err(Refusal::new(Reason::FileThere, dir.display().to_string()));
    }
    let mut manifest: J = serde_json::from_str(FILES[0].1)
        .map_err(|e| Refusal::new(Reason::NotWritten, e.to_string()))?;
    manifest["version"] = json!(version);
    let market = json!({
        "name": NAME,
        "description": manifest["description"],
        "owner": manifest["author"],
        "plugins": [{"name": NAME, "source": format!("./{NAME}"), "description": manifest["description"], "version": version}],
    });
    let plugin = dir.join(NAME);
    if plugin.exists() {
        fs::remove_dir_all(&plugin).map_err(failed(&plugin))?;
    }
    put(
        &dir.join(".claude-plugin/marketplace.json"),
        &format!("{market:#}\n"),
    )?;
    for (path, text) in FILES {
        let text = match *path {
            MANIFEST => format!("{manifest:#}\n"),
            _ => text.to_string(),
        };
        put(&plugin.join(path), &text)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plugin_is_written_as_a_marketplace_and_never_over_another_folder() {
        let dir_kept = tempfile::tempdir().unwrap();
        let dir = dir_kept
            .path()
            .join(format!("cairn-plugin-{}", std::process::id()));
        write(&dir, "1.2.3").unwrap();
        write(&dir, "1.2.4").unwrap();
        let market = fs::read_to_string(dir.join(".claude-plugin/marketplace.json")).unwrap();
        let market: serde_json::Value = serde_json::from_str(&market).unwrap();
        assert_eq!(
            (
                &market["name"],
                &market["plugins"][0]["source"],
                &market["plugins"][0]["version"]
            ),
            (&"cairn".into(), &"./cairn".into(), &"1.2.4".into())
        );
        let manifest = fs::read_to_string(dir.join("cairn/.claude-plugin/plugin.json")).unwrap();
        assert!(manifest.contains("\"version\": \"1.2.4\""), "{manifest}");
        for skill in ["cairn", "status", "today", "daily", "weekly", "split"] {
            assert!(
                dir.join(format!("cairn/skills/{skill}/SKILL.md")).is_file(),
                "{skill}"
            );
        }
        assert!(!dir.join("cairn/skills/recap").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(dir.join("cairn/hooks/cairn-session.sh"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o111, 0o111);
        }
        let other = dir.join("other");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("mine.txt"), "").unwrap();
        assert_eq!(write(&other, "1").unwrap_err().reason, Reason::FileThere);
    }

    #[cfg(unix)]
    #[test]
    fn a_commit_made_in_focus_reminds_once_of_the_open_steps() {
        let kept = tempfile::tempdir().unwrap();
        let dir = kept.path();
        write(&dir.join("plugin"), "1").unwrap();
        let (bin, notes, repo) = (dir.join("bin"), dir.join("notes"), dir.join("repo"));
        let stub = format!(
            "#!/bin/sh\ncase \"$1 $2\" in\n\"task show\") echo '{{\"column\":\"current\",\"notes\":\"{n}/tasks/7\",\"steps\":[{{\"title\":\"Read\",\"done\":true}},{{\"title\":\"Write\",\"done\":false}}]}}';;\n\"workspace show\") echo '{{\"notes\":\"{n}\"}}';;\nesac\n",
            n = notes.display()
        );
        put(&bin.join("cairn.sh"), &stub).unwrap();
        fs::rename(bin.join("cairn.sh"), bin.join("cairn")).unwrap();
        let git = |args: &[&str]| {
            let done = std::process::Command::new("git")
                .args(["-c", "user.name=a", "-c", "user.email=a@b", "-C"])
                .arg(&repo)
                .args(args)
                .env_remove("GIT_DIR")
                .env_remove("GIT_INDEX_FILE")
                .env_remove("GIT_WORK_TREE")
                .output()
                .unwrap();
            assert!(done.status.success(), "{done:?}");
        };
        fs::create_dir_all(&repo).unwrap();
        git(&["init", "-q"]);
        git(&["commit", "-q", "--allow-empty", "-m", "one"]);
        let hook = dir.join("plugin/cairn/hooks/cairn-session.sh");
        let run = |input: J| {
            let mut run = std::process::Command::new("bash")
                .arg(&hook)
                .env(
                    "PATH",
                    format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()),
                )
                .env("TMPDIR", dir)
                .env("CAIRN_IDLE_SECONDS", "0")
                .env_remove("GIT_DIR")
                .env_remove("GIT_INDEX_FILE")
                .env_remove("GIT_WORK_TREE")
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            std::io::Write::write_all(run.stdin.as_mut().unwrap(), input.to_string().as_bytes())
                .unwrap();
            String::from_utf8(run.wait_with_output().unwrap().stdout).unwrap()
        };
        let stop = |active: bool| {
            run(
                json!({"hook_event_name": "Stop", "session_id": "s", "cwd": repo, "stop_hook_active": active}),
            )
        };
        run(
            json!({"hook_event_name": "PostToolUse", "session_id": "s", "cwd": repo,
            "tool_name": "mcp__cairn__task_focus", "tool_input": {"number": 7}}),
        );
        assert_eq!(stop(false), "");
        git(&["commit", "-q", "--allow-empty", "-m", "two"]);
        let told: J = serde_json::from_str(&stop(false)).unwrap();
        let reason = told["reason"].as_str().unwrap_or_default();
        assert!(
            told["decision"] == "block" && reason.contains("Write") && !reason.contains("Read"),
            "{told}"
        );
        assert_eq!(stop(false), "");
    }

    /// Runs the OpenCode plugin under node with a fake OpenCode: a stub `cairn` and
    /// session hook write what they hear in `said`; prints what OpenCode was given.
    #[cfg(unix)]
    fn opencode(dir: &Path, events: &str) -> J {
        write(&dir.join("plugin"), "1").unwrap();
        let (bin, said) = (dir.join("bin"), dir.join("said"));
        let stub = format!(
            "#!/bin/sh\necho \"$*\" >> '{s}'\n[ \"$*\" = \"agent ask --request -\" ] || exit 0\nread -r r\necho \"ask $r\" >> '{s}'\ncase $r in\n*make*) echo '{{\"hookSpecificOutput\":{{\"decision\":{{\"behavior\":\"allow\"}}}}}}';;\n*rm\\ -rf*) echo '{{\"hookSpecificOutput\":{{\"decision\":{{\"behavior\":\"deny\"}}}}}}';;\nesac\n",
            s = said.display()
        );
        put(&bin.join("cairn.sh"), &stub).unwrap();
        fs::rename(bin.join("cairn.sh"), bin.join("cairn")).unwrap();
        put(
            &dir.join("plugin/cairn/hooks/cairn-session.sh"),
            &format!(
                "#!/bin/sh\ninput=$(cat)\necho \"$CAIRN_AGENT $input\" >> '{}'\ncase $input in\n*PostToolUse*) echo '{{\"hookSpecificOutput\":{{\"additionalContext\":\"told\"}}}}';;\n*Stop*) echo '{{\"decision\":\"block\",\"reason\":\"tick\"}}';;\nesac\n",
                said.display()
            ),
        )
        .unwrap();
        let plugin = dir.join("plugin/cairn/opencode/index.js");
        let script = format!(
            r#"const plugin = (await import("file://{}")).default;
const given = {{skills: [], mcp: {{}}, synthetic: [], effects: []}};
let ended, after, evaluate, stop, up;
const end = new Promise((r) => (ended = r));
const ready = new Promise((r) => (up = r));
const api = {{
  location: {{directory: "/w"}},
  event: {{subscribe: (o) => (async function* () {{
    try {{
      for (const e of {events}) {{
        if (e.stop) {{ await ready; await stop(); }}
        else if (e.call) await after(e.call);
        else if (e.evaluate) {{ await evaluate(e.evaluate); given.effects.push(e.evaluate.effect); }}
        else if (!o?.types || o.types.includes(e.type)) yield e;
      }}
    }} finally {{ ended(); }}
  }})()}},
  skill: {{transform: async (f) => f({{add: (s) => given.skills.push(s)}})}},
  mcp: {{transform: async (f) => f({{set: (k, v) => (given.mcp[k] = v)}})}},
  tool: {{hook: async (name, f) => {{ if (name === "execute.after") after = f; }}}},
  session: {{synthetic: async (m) => given.synthetic.push(m)}},
  permission: {{hook: async (name, f) => {{ if (name === "evaluate") evaluate = f; }}}},
}};
stop = await plugin.setup(api);
up();
await end;
await stop();
console.log(JSON.stringify(given));"#,
            plugin.display()
        );
        let run = std::process::Command::new("node")
            .args(["--input-type=module", "-e", &script])
            .env(
                "PATH",
                format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()),
            )
            .output()
            .unwrap();
        assert!(run.status.success(), "{run:?}");
        serde_json::from_slice(&run.stdout).unwrap()
    }

    #[cfg(unix)]
    #[test]
    fn the_opencode_plugin_reports_each_session_state_in_order() {
        let kept = tempfile::tempdir().unwrap();
        let dir = kept.path();
        opencode(
            dir,
            r#"[
  {type: "session.execution.started", data: {sessionID: "A"}},
  {type: "permission.asked", data: {sessionID: "A"}},
  {type: "permission.replied", data: {sessionID: "A"}},
  {type: "session.step.started", data: {sessionID: "A"}},
  {type: "session.execution.succeeded", data: {sessionID: "A"}},
  {type: "form.created", data: {form: {sessionID: "B"}}},
  {type: "session.deleted", data: {sessionID: "B"}},
]"#,
        );
        let states: Vec<String> = fs::read_to_string(dir.join("said"))
            .unwrap()
            .lines()
            .filter(|l| l.starts_with("agent report"))
            .map(|l| l.replace(" --agent opencode", ""))
            .collect();
        assert_eq!(
            states,
            [
                "agent report A working",
                "agent report A waiting",
                "agent report A working",
                "agent report A idle",
                "agent report B waiting",
                "agent report B done",
                "agent report A done",
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_session_done_reports_nothing_after() {
        let kept = tempfile::tempdir().unwrap();
        let dir = kept.path();
        opencode(
            dir,
            r#"[
  {type: "session.execution.started", data: {sessionID: "A"}},
  {type: "session.execution.succeeded", data: {sessionID: "A"}},
  {stop: true},
  {type: "session.execution.started", data: {sessionID: "A"}},
]"#,
        );
        let said = fs::read_to_string(dir.join("said")).unwrap();
        let states: Vec<&str> = said
            .lines()
            .filter_map(|l| l.strip_suffix(" --agent opencode"))
            .collect();
        assert_eq!(
            states,
            [
                "agent report A working",
                "agent report A idle",
                "agent report A done"
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_opencode_plugin_gives_the_skills_and_the_mcp_server() {
        let kept = tempfile::tempdir().unwrap();
        let given = opencode(kept.path(), "[]");
        let mut skills: Vec<&str> = given["skills"]
            .as_array()
            .unwrap()
            .iter()
            .inspect(|s| {
                let (path, content) = (s["path"].as_str().unwrap(), s["content"].as_str().unwrap());
                assert!(
                    s["name"] == s["id"]
                        && !s["description"].as_str().unwrap().is_empty()
                        && Path::new(path).is_file()
                        && content.starts_with('\n')
                        && fs::read_to_string(path).unwrap().ends_with(content),
                    "{s}"
                );
            })
            .map(|s| s["id"].as_str().unwrap())
            .collect();
        skills.sort_unstable();
        assert_eq!(
            skills,
            ["cairn", "daily", "split", "status", "today", "weekly"]
        );
        assert_eq!(
            given["mcp"],
            json!({"cairn": {"type": "local", "command": ["cairn", "mcp", "serve", "--access", "write"]}})
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_opencode_plugin_runs_the_session_hook_and_gives_back_its_answers() {
        let kept = tempfile::tempdir().unwrap();
        let dir = kept.path();
        let given = opencode(
            dir,
            r#"[
  {call: {tool: "read", sessionID: "A", input: {}}},
  {call: {tool: "cairn_task_focus", sessionID: "A", input: {number: 7}}},
  {type: "session.inbox.enqueued", data: {sessionID: "A", item: {type: "user"}}},
  {type: "session.inbox.enqueued", data: {sessionID: "A", item: {type: "synthetic"}}},
  {type: "session.execution.succeeded", data: {sessionID: "A"}},
]"#,
        );
        let heard: Vec<J> = fs::read_to_string(dir.join("said"))
            .unwrap()
            .lines()
            .filter_map(|l| l.strip_prefix("opencode "))
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        let session =
            |event: &str| json!({"hook_event_name": event, "session_id": "A", "cwd": "/w"});
        let mut focus = session("PostToolUse");
        focus["tool_name"] = json!("cairn_task_focus");
        focus["tool_input"] = json!({"number": 7});
        assert_eq!(
            heard,
            [
                focus,
                session("UserPromptSubmit"),
                session("Stop"),
                session("SessionEnd")
            ]
        );
        assert_eq!(
            given["synthetic"],
            json!([{"sessionID": "A", "text": "told"}, {"sessionID": "A", "text": "tick"}])
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_opencode_plugin_asks_the_window_what_opencode_would_ask() {
        let kept = tempfile::tempdir().unwrap();
        let dir = kept.path();
        let given = opencode(
            dir,
            r#"[
  {evaluate: {sessionID: "A", action: "shell", resources: ["make test"], effect: "ask"}},
  {evaluate: {sessionID: "A", action: "shell", resources: ["rm -rf x"], effect: "ask"}},
  {evaluate: {sessionID: "A", action: "edit", resources: ["a.rs", "b.rs"], effect: "ask"}},
  {evaluate: {sessionID: "A", action: "shell", resources: ["make"], effect: "allow"}},
]"#,
        );
        assert_eq!(given["effects"], json!(["allow", "deny", "ask", "allow"]));
        let said = fs::read_to_string(dir.join("said")).unwrap();
        let asked: Vec<J> = said
            .lines()
            .filter_map(|l| l.strip_prefix("ask "))
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        let ask = |tool: &str, on: &str| {
            json!({"session_id": "A", "cwd": "/w", "hook_event_name": "PermissionRequest",
                "tool_name": tool, "tool_input": {"resources": on}})
        };
        assert_eq!(
            asked,
            [
                ask("shell", "make test"),
                ask("shell", "rm -rf x"),
                ask("edit", "a.rs b.rs")
            ]
        );
        let states: Vec<&str> = said
            .lines()
            .filter_map(|l| l.strip_prefix("agent report A "))
            .map(|l| l.trim_end_matches(" --agent opencode"))
            .collect();
        assert_eq!(
            states,
            [
                "waiting", "working", "waiting", "working", "waiting", "done"
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_session_of_opencode_is_written_as_opencode() {
        let kept = tempfile::tempdir().unwrap();
        let dir = kept.path();
        write(&dir.join("plugin"), "1").unwrap();
        let (bin, notes) = (dir.join("bin"), dir.join("notes"));
        let stub = format!(
            "#!/bin/sh\necho \"$CAIRN_AUTHOR\" > '{d}/author'\ncase \"$1 $2\" in\n\"task show\") echo '{{\"column\":\"current\",\"notes\":\"{n}/tasks/7\"}}';;\n\"workspace show\") echo '{{\"notes\":\"{n}\"}}';;\nesac\n",
            d = dir.display(),
            n = notes.display()
        );
        put(&bin.join("cairn.sh"), &stub).unwrap();
        fs::rename(bin.join("cairn.sh"), bin.join("cairn")).unwrap();
        let mut run = std::process::Command::new("bash")
            .arg(dir.join("plugin/cairn/hooks/cairn-session.sh"))
            .env(
                "PATH",
                format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()),
            )
            .env("CAIRN_AGENT", "opencode")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let input = json!({"hook_event_name": "PostToolUse", "session_id": "s", "cwd": dir,
            "tool_name": "cairn_task_focus", "tool_input": {"number": 7}});
        std::io::Write::write_all(run.stdin.as_mut().unwrap(), input.to_string().as_bytes())
            .unwrap();
        assert!(run.wait().unwrap().success());
        let entry = fs::read_dir(notes.join("tasks/7"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        assert_eq!(
            fs::read_to_string(entry).unwrap(),
            format!("cd {}\nopencode -s s\n", dir.display())
        );
        assert_eq!(
            fs::read_to_string(dir.join("author")).unwrap(),
            "opencode session s\n"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_task_focused_out_of_current_is_said_to_the_session() {
        let kept = tempfile::tempdir().unwrap();
        let dir = kept.path();
        write(&dir.join("plugin"), "1").unwrap();
        let bin = dir.join("bin");
        let notes = dir.join("notes");
        let stub = format!(
            "#!/bin/sh\ncase \"$1 $2\" in\n\"task show\") echo \"{{\\\"column\\\":\\\"$COLUMN\\\",\\\"notes\\\":\\\"{n}/tasks/$3\\\"}}\";;\n\"workspace show\") echo \"{{\\\"notes\\\":\\\"{n}\\\"}}\";;\nesac\n",
            n = notes.display()
        );
        put(&bin.join("cairn.sh"), &stub).unwrap();
        fs::rename(bin.join("cairn.sh"), bin.join("cairn")).unwrap();
        let hook = dir.join("plugin/cairn/hooks/cairn-session.sh");
        let said = |column: &str| {
            let mut run = std::process::Command::new("bash")
                .arg(&hook)
                .env(
                    "PATH",
                    format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()),
                )
                .env("COLUMN", column)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            let input = json!({"hook_event_name": "PostToolUse", "session_id": column,
                "cwd": dir, "tool_name": "mcp__cairn__task_focus", "tool_input": {"number": 7}});
            std::io::Write::write_all(run.stdin.as_mut().unwrap(), input.to_string().as_bytes())
                .unwrap();
            String::from_utf8(run.wait_with_output().unwrap().stdout).unwrap()
        };
        assert_eq!(said("current"), "");
        let blocked: J = serde_json::from_str(&said("blocked")).unwrap();
        let told = blocked["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap();
        assert!(
            told.contains("cairn#7") && told.contains("blocked"),
            "{told}"
        );
    }
}
