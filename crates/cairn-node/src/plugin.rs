//! The Claude Code plugin the node carries, and how it is written as a marketplace.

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
