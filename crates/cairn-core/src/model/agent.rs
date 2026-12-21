//! A Claude session running on the machine, as Claude Code keeps it, and what is shown of it.

use crate::refusal::{Reason, Refusal};
use serde_json::{Value as J, json};

/// How many tokens a session's context holds, and the larger once it holds more.
const WINDOW: u64 = 200_000;
const LARGE_WINDOW: u64 = 1_000_000;

/// A session as Claude Code keeps it in its sessions folder, one file a process.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Session {
    /// Its process.
    pub pid: u32,
    /// Its id.
    pub session_id: String,
    /// The folder it works in.
    pub cwd: String,
    /// The name Claude gave it.
    pub name: String,
    /// busy, idle or shell.
    pub status: String,
    /// What it waits for, while it waits.
    pub waiting_for: String,
    /// When it entered its status, in milliseconds.
    pub status_updated_at: i64,
    /// Where it was started from: the command line, an editor, Claude Desktop.
    pub entrypoint: String,
}

/// What a session's transcript last said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    /// Its branch.
    pub branch: String,
    /// Its model.
    pub model: String,
    /// The tokens its context holds.
    pub tokens: u64,
    /// The last tool it used.
    pub tool: String,
    /// What the tool acted on.
    pub on: String,
    /// The description Claude gave the command.
    pub description: String,
}

/// The tokens a session's transcript spent, read piece by piece.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Spent {
    /// The tokens read in, from the cache or not.
    pub tokens_in: u64,
    /// The tokens written out.
    pub tokens_out: u64,
    /// The id of the last answer counted.
    pub last: String,
}

impl Spent {
    /// Counts the answers of a piece of transcript.
    pub fn add(&mut self, piece: &str) {
        for line in piece.lines().filter(|l| l.contains("\"usage\"")) {
            let Ok(l) = serde_json::from_str::<J>(line) else {
                continue;
            };
            let m = &l["message"];
            let id = text(&m["id"]);
            if l["type"] != "assistant" || (!id.is_empty() && id == self.last) {
                continue;
            }
            let u = &m["usage"];
            let n = |k: &str| u[k].as_u64().unwrap_or_default();
            self.tokens_in +=
                n("input_tokens") + n("cache_read_input_tokens") + n("cache_creation_input_tokens");
            self.tokens_out += n("output_tokens");
            self.last = id;
        }
    }
}

/// A session read from the file Claude Code writes; none when it holds no id.
pub fn session_of(text: &str) -> Option<Session> {
    let j: J = serde_json::from_str(text).ok()?;
    let s = Session {
        pid: j["pid"].as_u64().unwrap_or_default() as u32,
        session_id: self::text(&j["sessionId"]),
        cwd: self::text(&j["cwd"]),
        name: self::text(&j["name"]),
        status: self::text(&j["status"]),
        waiting_for: self::text(&j["waitingFor"]),
        status_updated_at: j["statusUpdatedAt"].as_i64().unwrap_or_default(),
        entrypoint: self::text(&j["entrypoint"]),
    };
    (!s.session_id.is_empty()).then_some(s)
}

/// What the end of a transcript last said: its last answer is there.
pub fn said_of(tail: &str) -> Said {
    let mut said = Said::default();
    for line in tail.lines() {
        let Ok(l) = serde_json::from_str::<J>(line) else {
            continue;
        };
        if l["type"] != "assistant" {
            continue;
        }
        let m = &l["message"];
        let u = &m["usage"];
        said.branch = text(&l["gitBranch"]);
        said.model = text(&m["model"]);
        said.tokens = [
            "input_tokens",
            "cache_read_input_tokens",
            "cache_creation_input_tokens",
        ]
        .iter()
        .filter_map(|k| u[k].as_u64())
        .sum();
        for c in m["content"].as_array().into_iter().flatten() {
            if c["type"] == "tool_use" {
                let i = &c["input"];
                said.tool = text(&c["name"]);
                said.on = ["file_path", "notebook_path", "command", "pattern"]
                    .iter()
                    .map(|k| first_line(&text(&i[k])))
                    .find(|s| !s.is_empty())
                    .unwrap_or_default();
                said.description = text(&i["description"]);
            }
        }
    }
    said
}

fn text(j: &J) -> String {
    j.as_str().unwrap_or_default().to_string()
}

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or_default().to_string()
}

/// What a session is doing: working, waiting or idle.
pub fn state_of(status: &str, waiting_for: &str) -> &'static str {
    match (status, waiting_for.is_empty()) {
        (_, false) => "waiting",
        ("idle", true) => "idle",
        _ => "working",
    }
}

/// How long a session done stays on the page, in ms.
pub const DONE_MS: u64 = 5 * 60 * 1000;

/// The states an agent reports.
pub const STATES: [&str; 4] = ["working", "waiting", "idle", "done"];

/// The state a card shows: done once ended, unknown while working in silence; none once done long enough.
pub fn state_shown(state: &str, silent: bool, ended_ms_ago: Option<u64>) -> Option<&str> {
    match (ended_ms_ago, state) {
        (Some(ago), _) if ago >= DONE_MS => None,
        (Some(_), _) | (None, "done") => Some("done"),
        (None, "working") if silent => Some("unknown"),
        (None, s) => Some(s),
    }
}

/// The session a report names: its id, or the session_id of the JSON a hook of Codex, Gemini CLI or Claude Code reads.
pub fn session_named(given: &str) -> String {
    serde_json::from_str::<J>(given)
        .ok()
        .and_then(|j| j["session_id"].as_str().map(String::from))
        .unwrap_or_else(|| given.to_string())
}

/// Whether a report with this seq replaces the one kept: only a later one does.
pub fn newer(kept: Option<u64>, seq: u64) -> bool {
    kept.is_none_or(|k| seq > k)
}

/// A session's id cut to its last 6 characters: the head of some ids is a time.
pub fn short_of(id: &str) -> &str {
    id.get(id.len().saturating_sub(6)..).unwrap_or(id)
}

/// The share of the window a number of tokens fills, in percent: of the larger once past the smaller.
pub fn context_of(tokens: u64) -> u64 {
    match tokens > WINDOW {
        true => tokens * 100 / LARGE_WINDOW,
        false => tokens * 100 / WINDOW,
    }
}

/// How full a context is: roomy, high from 70%, full from 85%.
pub fn level_of(percent: u64) -> &'static str {
    match percent {
        85.. => "full",
        70.. => "high",
        _ => "roomy",
    }
}

/// A text as a shell reads it, one word whatever it holds.
pub fn quoted(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

fn power_quoted(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn word(s: &str, q: fn(&str) -> String) -> String {
    let plain = !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    match plain {
        true => s.to_string(),
        false => q(s),
    }
}

/// The command that resumes a session in its folder: a PowerShell one on Windows.
pub fn resume_of(windows: bool, folder: &str, id: &str) -> String {
    match windows {
        true => format!(
            "cd {}; claude --resume {}",
            power_quoted(folder),
            word(id, power_quoted)
        ),
        false => format!(
            "cd {} && claude --resume {}",
            quoted(folder),
            word(id, quoted)
        ),
    }
}

/// The branch of a task's worktree: its title in lower case, words joined by `-`, 50 characters at most.
pub fn branch(title: &str) -> String {
    let words: Vec<String> = title
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect();
    let mut named = String::new();
    for w in words {
        let next = if named.is_empty() {
            w
        } else {
            format!("{named}-{w}")
        };
        if next.chars().count() > 50 {
            if named.is_empty() {
                named = next.chars().take(50).collect();
            }
            break;
        }
        named = next;
    }
    if named.is_empty() {
        "task".into()
    } else {
        named
    }
}

/// The command that starts an agent, asked to work on a task when one is named, given a node's socket and a reach for its cairn MCP.
pub fn command_for(
    agent: &str,
    task: Option<u64>,
    socket: Option<&str>,
    access: Option<&str>,
) -> String {
    let mut line = match task {
        Some(n) => format!("{agent} {}", quoted(&format!("let's work on cairn#{n}"))),
        None => agent.to_string(),
    };
    if let Some(s) = socket {
        line = format!("CAIRN_SOCKET={} {line}", quoted(s));
    }
    if let Some(a) = access {
        line = format!("CAIRN_ACCESS={} {line}", quoted(a));
    }
    line
}

/// A task of the board, as the agent that takes todo sees it.
pub struct Held<'a> {
    /// Its number.
    pub number: u64,
    /// The column it is in.
    pub column: &'a str,
    /// Its labels.
    pub labels: &'a [String],
}

/// What the agent that takes todo remembers between two looks at the board.
#[derive(Debug, Default)]
pub struct Taking {
    looked: bool,
    seen: Vec<u64>,
    waiting: Vec<u64>,
    started: Vec<u64>,
}

impl Taking {
    /// The tasks to start now: each that entered todo since the last look, with the label when one is named, while fewer than `at_once` started are open.
    pub fn look(&mut self, board: &[Held], label: &str, at_once: usize) -> Vec<u64> {
        let todo: Vec<&Held> = board.iter().filter(|t| t.column == "todo").collect();
        let open = |n: &u64| {
            board
                .iter()
                .any(|t| t.number == *n && matches!(t.column, "todo" | "current"))
        };
        if self.looked {
            for t in &todo {
                let named = label.is_empty() || t.labels.iter().any(|l| l == label);
                if named && !self.seen.contains(&t.number) && !self.waiting.contains(&t.number) {
                    self.waiting.push(t.number);
                }
            }
        }
        self.looked = true;
        self.seen = todo.iter().map(|t| t.number).collect();
        self.waiting.retain(|n| self.seen.contains(n));
        self.waiting
            .sort_by_key(|n| todo.iter().position(|t| t.number == *n));
        self.started.retain(open);
        let free = at_once.saturating_sub(self.started.len());
        let now: Vec<u64> = self.waiting.drain(..free.min(self.waiting.len())).collect();
        self.started.extend(&now);
        now
    }
}

/// The program a session started from somewhere other than a terminal runs in; nothing for a terminal.
pub fn program_of(entrypoint: &str) -> String {
    let named = [
        ("vscode", "VS Code"),
        ("jetbrains", "JetBrains"),
        ("desktop", "Claude Desktop"),
    ];
    match entrypoint {
        "" | "cli" => String::new(),
        e => named
            .iter()
            .find(|(k, _)| e.contains(k))
            .map_or(e, |(_, n)| n)
            .to_string(),
    }
}

/// The terminal a process runs under, by the commands of its ancestors, and whether cairn reaches it.
pub fn terminal_among(ancestors: &[String], mac: bool) -> (String, bool) {
    let known = [
        ("iTerm", "iTerm2"),
        ("Terminal.app", "Terminal"),
        ("ghostty", "Ghostty"),
        ("WezTerm", "WezTerm"),
        ("kitty", "kitty"),
        ("Alacritty", "Alacritty"),
        ("Code Helper", "VS Code"),
        ("gnome-terminal", "GNOME Terminal"),
        ("konsole", "Konsole"),
        ("WindowsTerminal.exe", "Windows Terminal"),
        ("Code.exe", "VS Code"),
        ("wezterm-gui.exe", "WezTerm"),
        (r"\WindowsApps\Claude_", "Claude Desktop"),
        (r"\AnthropicClaude\", "Claude Desktop"),
        ("Claude.app", "Claude Desktop"),
    ];
    for c in ancestors {
        if let Some((_, name)) = known.iter().find(|(k, _)| c.contains(k)) {
            let reached =
                matches!(*name, "iTerm2" | "Terminal" | "kitty") || *name == "Ghostty" && mac;
            return (name.to_string(), reached);
        }
    }
    (String::new(), false)
}

/// A model's id as a person reads it, claude-opus-5-5 as Opus 5.5; one it does not know as it is.
pub fn model_said(id: &str) -> String {
    let parts: Vec<&str> = id.split('-').collect();
    let known = matches!(parts.get(1), Some(&("opus" | "sonnet" | "haiku")));
    let digits = |p: &&str| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit());
    let dated = parts.len() == 5 && parts[4].len() == 8 && digits(&parts[4]);
    match (parts.first(), known, parts.len() == 4 || dated) {
        (Some(&"claude"), true, true) if digits(&parts[2]) && digits(&parts[3]) => {
            let f = parts[1];
            format!(
                "{}{} {}.{}",
                f[..1].to_uppercase(),
                &f[1..],
                parts[2],
                parts[3]
            )
        }
        _ => id.to_string(),
    }
}

/// What a session last did, as a word and what it acted on: never a whole path or command.
pub fn doing_of(tool: &str, on: &str, description: &str) -> (String, String) {
    let base = |p: &str| p.rsplit(['/', '\\']).next().unwrap_or(p).to_string();
    let is = |w: &str, on: String| (w.to_string(), on);
    match tool {
        "Bash" if !description.is_empty() => is("said", description.to_string()),
        "Bash" => on
            .split("&&")
            .filter_map(|p| p.split_whitespace().next())
            .find(|w| *w != "cd")
            .map_or(is("tool", tool.into()), |w| is("runs", base(w))),
        "Read" => is("reads", base(on)),
        "Edit" | "NotebookEdit" => is("edits", base(on)),
        "Write" => is("writes", base(on)),
        "Grep" | "Glob" => is("searches", on.into()),
        "WebFetch" | "WebSearch" => is("web", String::new()),
        "Task" | "Agent" => is("subagent", String::new()),
        "" => is("", String::new()),
        t => match t.strip_prefix("mcp__").and_then(|r| r.split_once("__")) {
            Some((server, name)) => is("uses", format!("{server} {name}")),
            None => is("tool", t.into()),
        },
    }
}

/// The project a session works in: its folder's name, or a worktree Claude made's own repository's.
pub fn project_of(folder: &str) -> String {
    let repo = folder
        .split_once("/.claude/worktrees/")
        .map_or(folder, |(r, _)| r);
    repo.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(repo)
        .to_string()
}

/// The task, among those free, a session holding none may be on: the one its branch names, or the only one.
pub fn suggested(free: &[u64], branch: &str) -> Option<u64> {
    let named: Vec<&str> = branch
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .collect();
    match free {
        [one] => Some(*one),
        _ => free
            .iter()
            .find(|n| named.contains(&n.to_string().as_str()))
            .copied(),
    }
}

/// Sets how many other sessions hold each session's task, and counts those waiting.
pub fn counted(mut agents: Vec<J>) -> J {
    let task = |a: &J| a["task"]["number"].as_u64();
    let numbers: Vec<Option<u64>> = agents.iter().map(task).collect();
    let waiting = agents.iter().filter(|a| a["state"] == "waiting").count();
    for a in agents.iter_mut() {
        if let (Some(n), Some(o)) = (task(a), a.as_object_mut()) {
            let others = numbers.iter().filter(|m| **m == Some(n)).count() - 1;
            o.insert("shared".into(), json!(others));
        }
    }
    json!({"agents": agents, "waiting": waiting})
}

/// The tool Claude asks the person questions with.
pub const ASK_USER_QUESTION: &str = "AskUserQuestion";

/// The answers a permission takes from the window.
pub const ANSWERS: [&str; 4] = ["allow", "deny", "always-project", "always-user"];

/// A request as cairn keeps it while it waits: the tool, what it acts on, the suggestions, the questions.
pub fn pending_of(request: &J) -> J {
    let tool = text(&request["tool_name"]);
    let input = &request["tool_input"];
    if tool == ASK_USER_QUESTION {
        return json!({"tool_name": tool, "on": "", "questions": input["questions"].clone()});
    }
    let named = ["command", "file_path"]
        .iter()
        .map(|k| text(&input[k]))
        .collect::<String>();
    let on = match named.is_empty() {
        false => named,
        true => input
            .as_object()
            .into_iter()
            .flatten()
            .find_map(|(_, v)| v.as_str().map(String::from))
            .unwrap_or_default(),
    };
    let mut p = json!({"tool_name": tool, "on": first_line(&on)});
    if let (Some(s), Some(o)) = (request.get("permission_suggestions"), p.as_object_mut()) {
        o.insert("permission_suggestions".into(), s.clone());
    }
    p
}

/// A pending request as a card shows it.
pub fn ask_of(pending: &J) -> J {
    let always = pending["permission_suggestions"]
        .as_array()
        .is_some_and(|s| !s.is_empty());
    let mut a = json!({"tool": pending["tool_name"], "on": pending["on"], "always": always});
    if let (Some(q), Some(o)) = (pending.get("questions"), a.as_object_mut()) {
        o.insert("questions".into(), q.clone());
    }
    a
}

/// What the hook prints for Claude Code to read an answer from.
pub fn hook_saying(answer: &str, request: &J) -> Result<J, Refusal> {
    let wrong = |e: String| Refusal::new(Reason::NotUnderstood, e);
    if request["tool_name"] == ASK_USER_QUESTION {
        let answers: J = serde_json::from_str(answer)
            .map_err(|e| wrong(format!("{answer:?} answers no question: {e}")))?;
        let mut input = request["tool_input"].clone();
        if let Some(o) = input.as_object_mut() {
            o.insert("answers".into(), answers);
        }
        return Ok(json!({"hookSpecificOutput": {"hookEventName": "PreToolUse",
            "permissionDecision": "allow", "updatedInput": input}}));
    }
    let decision = match answer {
        "allow" => json!({"behavior": "allow"}),
        "deny" => json!({"behavior": "deny", "message": "Denied from the cairn window"}),
        "always-project" | "always-user" => {
            let to = match answer {
                "always-project" => "projectSettings",
                _ => "userSettings",
            };
            let mut rules = request["permission_suggestions"].clone();
            for r in rules.as_array_mut().into_iter().flatten() {
                r["destination"] = json!(to);
            }
            match rules.as_array().is_some_and(|r| !r.is_empty()) {
                true => json!({"behavior": "allow", "updatedPermissions": rules}),
                false => json!({"behavior": "allow"}),
            }
        }
        a => {
            return Err(wrong(format!(
                "{a:?} is not an answer: {}",
                ANSWERS.join(", ")
            )));
        }
    };
    Ok(json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": decision}}))
}

/// Questions answered by the choices given, one to each in its order, as the hook hands them on.
pub fn answered(questions: &J, chosen: &[String]) -> Result<String, Refusal> {
    let wrong = |e: String| Refusal::new(Reason::NotUnderstood, e);
    let qs = questions.as_array().map(Vec::as_slice).unwrap_or(&[]);
    if qs.len() != chosen.len() {
        return Err(wrong(format!(
            "one choice for each of the {} questions, {} given",
            qs.len(),
            chosen.len()
        )));
    }
    let mut answers = serde_json::Map::new();
    for (q, c) in qs.iter().zip(chosen) {
        let labels: Vec<&str> = match q["multiSelect"] == true {
            true => c.split(',').map(str::trim).collect(),
            false => vec![c.trim()],
        };
        let offered = |l: &str| {
            q["options"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|o| o["label"] == l)
        };
        if let Some(l) = labels.iter().find(|l| !offered(l)) {
            return Err(wrong(format!(
                "{l:?} is not an option of {}",
                q["question"]
            )));
        }
        answers.insert(text(&q["question"]), json!(labels.join(", ")));
    }
    Ok(J::Object(answers).to_string())
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_worktree_branch_is_named_from_the_title() {
        assert_eq!(branch("Write the sync protocol"), "write-the-sync-protocol");
        assert_eq!(
            branch("  Fix: the card's date (v2)! "),
            "fix-the-card-s-date-v2"
        );
        assert_eq!(branch("Écrire l'été"), "écrire-l-été");
        assert_eq!(branch(&"a".repeat(80)).len(), 50);
        assert_eq!(branch("!!"), "task");
    }
    use super::*;

    #[test]
    fn commands_quote_what_they_carry() {
        let cases = [
            (
                resume_of(false, "/w/it's; rm -rf ~", "a3f9c1d2-1"),
                r"cd '/w/it'\''s; rm -rf ~' && claude --resume a3f9c1d2-1",
            ),
            (
                resume_of(false, "/w", "a b"),
                "cd '/w' && claude --resume 'a b'",
            ),
            (
                resume_of(true, r"C:\w\it's; rm ~", "a3f9c1d2-1"),
                r"cd 'C:\w\it''s; rm ~'; claude --resume a3f9c1d2-1",
            ),
            (
                resume_of(true, r"C:\w", "it's"),
                r"cd 'C:\w'; claude --resume 'it''s'",
            ),
            (
                command_for("claude", Some(12), None, None),
                r"claude 'let'\''s work on cairn#12'",
            ),
            (command_for("claude", None, None, None), "claude"),
            (
                command_for("claude", None, Some("ex.sock"), None),
                "CAIRN_SOCKET='ex.sock' claude",
            ),
            (
                command_for("opencode --prompt", Some(7), None, Some("write")),
                r"CAIRN_ACCESS='write' opencode --prompt 'let'\''s work on cairn#7'",
            ),
        ];
        for (got, want) in cases {
            assert_eq!(got, want);
        }
    }

    #[test]
    fn a_session_says_its_state_program_and_model() {
        for (s, w, want) in [
            ("busy", "", "working"),
            ("shell", "", "working"),
            ("idle", "", "idle"),
            ("idle", "permission", "waiting"),
        ] {
            assert_eq!(state_of(s, w), want, "{s}/{w}");
        }
        for (e, want) in [
            ("", ""),
            ("cli", ""),
            ("claude-vscode", "VS Code"),
            ("claude-desktop", "Claude Desktop"),
            ("sdk-ts", "sdk-ts"),
        ] {
            assert_eq!(program_of(e), want, "{e}");
        }
        for (id, want) in [
            ("claude-opus-5-5", "Opus 5.5"),
            ("claude-sonnet-5-5", "Sonnet 5.5"),
            ("claude-haiku-4-5-20251001", "Haiku 4.5"),
            ("claude-3-5-sonnet", "claude-3-5-sonnet"),
            ("gpt-5", "gpt-5"),
            ("", ""),
        ] {
            assert_eq!(model_said(id), want, "{id}");
        }
        for (id, want) in [
            ("a3f9", "a3f9"),
            ("a3f9c1d2", "f9c1d2"),
            ("ses_d916b3f50ffdeJS4K4zjtj8ZoB", "tj8ZoB"),
            ("ses_d916b3f50ffeiThax4n5VXOdCH", "VXOdCH"),
        ] {
            assert_eq!(short_of(id), want, "{id}");
        }
    }

    #[test]
    fn what_a_session_does_is_said_in_a_few_words() {
        let cases = [
            (
                "Bash",
                "cd /w && go test ./...",
                "Run the engine tests",
                "said",
                "Run the engine tests",
            ),
            ("Bash", "cd /w && go test ./...", "", "runs", "go"),
            ("Bash", "/usr/bin/make test", "", "runs", "make"),
            ("Bash", "", "", "tool", "Bash"),
            ("Read", "/w/internal/gui/card.go", "", "reads", "card.go"),
            ("Edit", "/w/card.go", "", "edits", "card.go"),
            ("NotebookEdit", "/w/look.ipynb", "", "edits", "look.ipynb"),
            ("Write", "/w/card.go", "", "writes", "card.go"),
            ("Grep", "restartPolicy", "", "searches", "restartPolicy"),
            ("WebSearch", "gio", "", "web", ""),
            ("Agent", "", "", "subagent", ""),
            (
                "mcp__azure-devops__pipelines_build",
                "",
                "",
                "uses",
                "azure-devops pipelines_build",
            ),
            ("SendMessage", "", "", "tool", "SendMessage"),
            ("", "", "", "", ""),
        ];
        for (tool, on, d, is, what) in cases {
            assert_eq!(
                doing_of(tool, on, d),
                (is.to_string(), what.to_string()),
                "{tool} {on}"
            );
        }
    }

    #[test]
    fn a_context_counts_against_the_larger_window_past_the_smaller() {
        for (tokens, want, level) in [
            (100_000, 50, "roomy"),
            (144_000, 72, "high"),
            (176_000, 88, "full"),
            (231_000, 23, "roomy"),
        ] {
            assert_eq!(
                (context_of(tokens), level_of(context_of(tokens))),
                (want, level),
                "{tokens}"
            );
        }
    }

    #[test]
    fn a_project_is_the_folder_or_the_repository_of_a_worktree() {
        assert_eq!(project_of("/w/code/cairn"), "cairn");
        assert_eq!(project_of("/w/code/cairn/.claude/worktrees/fix-1"), "cairn");
    }

    #[test]
    fn a_terminal_is_found_among_the_ancestors() {
        let a = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let cases = [
            (
                a(&["-zsh", "/Applications/iTerm.app/Contents/MacOS/iTerm2"]),
                true,
                ("iTerm2", true),
            ),
            (
                a(&["/Applications/Ghostty.app/Contents/MacOS/ghostty"]),
                false,
                ("Ghostty", false),
            ),
            (
                a(&["/Applications/Ghostty.app/Contents/MacOS/ghostty"]),
                true,
                ("Ghostty", true),
            ),
            (
                a(&["/Applications/Claude.app/Contents/MacOS/Claude"]),
                true,
                ("Claude Desktop", false),
            ),
            (a(&["launchd"]), true, ("", false)),
        ];
        for (anc, mac, (name, reached)) in cases {
            assert_eq!(
                terminal_among(&anc, mac),
                (name.to_string(), reached),
                "{anc:?}"
            );
        }
    }

    #[test]
    fn the_tokens_spent_count_each_answer_once_across_pieces() {
        let answer = |id: &str, out: u64| {
            format!(
                r#"{{"type":"assistant","message":{{"id":"{id}","usage":{{"input_tokens":2,"cache_read_input_tokens":100,"cache_creation_input_tokens":8,"output_tokens":{out}}}}}}}"#
            )
        };
        let cases: [(&[&str], (u64, u64)); 4] = [
            (&[], (0, 0)),
            (&[r#"{"type":"user"}"#, "broken"], (0, 0)),
            (
                &[&answer("a", 5), &answer("a", 5), &answer("b", 7)],
                (220, 12),
            ),
            (
                &[&answer("a", 5), &answer("b", 7), &answer("a", 5)],
                (330, 17),
            ),
        ];
        for (lines, want) in cases {
            let mut spent = Spent::default();
            spent.add(&lines.join("\n"));
            assert_eq!((spent.tokens_in, spent.tokens_out), want, "{lines:?}");
        }
        let mut spent = Spent::default();
        spent.add(&answer("a", 5));
        spent.add(&answer("a", 5));
        spent.add(&answer("c", 1));
        assert_eq!((spent.tokens_in, spent.tokens_out), (220, 6));
    }

    #[test]
    fn a_session_and_its_transcript_are_read() {
        let s = session_of(
            r#"{"pid":7,"sessionId":"a3f9c1d2","cwd":"/w","status":"busy","waitingFor":"permission","statusUpdatedAt":5,"entrypoint":"claude-desktop","kind":"interactive"}"#,
        );
        assert_eq!(
            s.map(|s| (s.pid, s.entrypoint)),
            Some((7, "claude-desktop".into()))
        );
        assert_eq!(session_of(r#"{"pid":7}"#), None);
        assert_eq!(session_of("not json"), None);
        let tail = concat!(
            r#"{"type":"user","gitBranch":"no"}"#,
            "\n",
            r#"{"type":"assistant","gitBranch":"fix/60-boot","message":{"model":"claude-opus-5-5","usage":{"input_tokens":10,"cache_read_input_tokens":100,"cache_creation_input_tokens":1},"content":[{"type":"text"},{"type":"tool_use","name":"Bash","input":{"command":"make test\nmake lint","description":"Run tests"}}]}}"#,
            "\n",
            "broken\n"
        );
        let said = said_of(tail);
        assert_eq!(
            (
                said.branch.as_str(),
                said.model.as_str(),
                said.tokens,
                said.tool.as_str(),
                said.on.as_str(),
                said.description.as_str()
            ),
            (
                "fix/60-boot",
                "claude-opus-5-5",
                111,
                "Bash",
                "make test",
                "Run tests"
            )
        );
    }

    #[test]
    fn a_session_holding_nothing_is_offered_the_task_its_branch_names() {
        let cases: [(&[u64], &str, Option<u64>); 4] = [
            (&[60], "main", Some(60)),
            (&[12, 60], "fix/60-bootloader", Some(60)),
            (&[12, 60], "main", None),
            (&[], "fix/60", None),
        ];
        for (free, branch, want) in cases {
            assert_eq!(suggested(free, branch), want, "{free:?} {branch}");
        }
    }

    #[test]
    fn a_report_keeps_the_last_word_and_a_session_ends_in_done() {
        let cases = [
            ("working", false, None, "working"),
            ("working", true, None, "unknown"),
            ("idle", true, None, "idle"),
            ("waiting", true, None, "waiting"),
            ("working", false, Some(0), "done"),
            ("idle", true, Some(DONE_MS - 1), "done"),
        ];
        for (state, silent, ended, shown) in cases {
            assert_eq!(
                state_shown(state, silent, ended),
                Some(shown),
                "{state} {silent} {ended:?}"
            );
        }
        assert_eq!(state_shown("working", false, Some(DONE_MS)), None);
        assert_eq!(
            [
                newer(None, 1),
                newer(Some(4), 5),
                newer(Some(4), 4),
                newer(Some(4), 3)
            ],
            [true, true, false, false]
        );
    }

    #[test]
    fn a_hook_s_input_names_its_session() {
        let hook = r#"{"session_id": "019a-codex", "cwd": "/w", "hook_event_name": "Stop"}"#;
        assert_eq!(session_named(hook), "019a-codex");
        assert_eq!(session_named("a3f9c1"), "a3f9c1");
        assert_eq!(session_named("{not json"), "{not json");
    }

    #[test]
    fn sessions_count_who_shares_a_task_and_who_waits() {
        let agents = vec![
            json!({"id": "a", "state": "waiting", "task": {"number": 1}}),
            json!({"id": "b", "state": "working", "task": {"number": 2}}),
            json!({"id": "c", "state": "working", "task": {"number": 2}}),
            json!({"id": "d", "state": "idle"}),
        ];
        let c = counted(agents);
        let shared: Vec<J> = c["agents"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["shared"].clone())
            .collect();
        assert_eq!(shared, [json!(0), json!(1), json!(1), J::Null]);
        assert_eq!(c["waiting"], 1);
    }

    #[test]
    fn a_pending_request_says_what_its_tool_acts_on() {
        let on =
            |input: J| pending_of(&json!({"tool_name": "Bash", "tool_input": input}))["on"].clone();
        assert_eq!(on(json!({"command": "make test\nmake lint"})), "make test");
        assert_eq!(on(json!({"file_path": "/w/main.go"})), "/w/main.go");
        assert_eq!(
            on(json!({"limit": 3, "pattern": "restartPolicy"})),
            "restartPolicy"
        );
        assert_eq!(on(json!({"limit": 3})), "");
        assert_eq!(on(json!([1])), "");
        let asked = json!({"tool_name": ASK_USER_QUESTION, "tool_input": {"questions": [{"question": "Which store?"}]}});
        let a = ask_of(&pending_of(&asked));
        assert_eq!(
            (
                a["tool"].clone(),
                a["always"].clone(),
                a["questions"][0]["question"].clone()
            ),
            (
                json!(ASK_USER_QUESTION),
                json!(false),
                json!("Which store?")
            )
        );
        let rule = json!({"tool_name": "Bash", "tool_input": {"command": "x"}, "permission_suggestions": [{"type": "addRules"}]});
        assert_eq!(ask_of(&pending_of(&rule))["always"], true);
    }

    #[test]
    fn the_hook_says_each_answer_as_claude_code_reads_it() {
        let r = json!({"tool_name": "Bash", "tool_input": {"command": "make test"},
            "permission_suggestions": [{"type": "addRules", "destination": "localSettings"}]});
        let d = |a: &str| hook_saying(a, &r).map(|h| h["hookSpecificOutput"]["decision"].clone());
        assert_eq!(d("allow").unwrap(), json!({"behavior": "allow"}));
        assert_eq!(d("deny").unwrap()["behavior"], "deny");
        assert_eq!(
            d("always-project").unwrap()["updatedPermissions"][0]["destination"],
            "projectSettings"
        );
        assert_eq!(
            d("always-user").unwrap()["updatedPermissions"][0]["destination"],
            "userSettings"
        );
        assert_eq!(d("maybe").unwrap_err().reason, Reason::NotUnderstood);
        let bare = json!({"tool_name": "Bash", "tool_input": {}});
        assert_eq!(
            hook_saying("always-user", &bare).unwrap()["hookSpecificOutput"]["decision"],
            json!({"behavior": "allow"})
        );
        let q = json!({"tool_name": ASK_USER_QUESTION, "tool_input": {"questions": []}});
        let h = hook_saying(r#"{"Which?":"A"}"#, &q).unwrap();
        assert_eq!(
            h["hookSpecificOutput"]["updatedInput"]["answers"]["Which?"],
            "A"
        );
        assert!(hook_saying("nope", &q).is_err());
    }

    #[test]
    fn choices_answer_each_question_in_its_order() {
        let qs = json!([
            {"question": "Which store?", "multiSelect": false, "options": [{"label": "Postgres"}, {"label": "SQLite"}]},
            {"question": "What?", "multiSelect": true, "options": [{"label": "Tests"}, {"label": "Docs"}]}
        ]);
        let c = |v: &[&str]| answered(&qs, &v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(
            c(&["Postgres", "Tests, Docs"]).unwrap(),
            r#"{"What?":"Tests, Docs","Which store?":"Postgres"}"#
        );
        assert!(c(&["Postgres"]).is_err());
        assert!(c(&["Mongo", "Tests"]).is_err());
        assert!(c(&["Postgres, SQLite", "Tests"]).is_err());
    }

    #[test]
    fn the_agent_takes_each_task_that_enters_todo_and_no_more_at_once_than_set() {
        let none: [String; 0] = [];
        let ag = ["agent".to_string()];
        let t = |number, column| Held {
            number,
            column,
            labels: &none,
        };
        let mut k = Taking::default();
        assert_eq!(
            k.look(&[t(1, "todo")], "", 1),
            Vec::<u64>::new(),
            "todo when it starts is left"
        );
        let board = [t(1, "todo"), t(2, "todo"), t(3, "todo")];
        assert_eq!(
            k.look(&board, "", 1),
            [2],
            "one at a time, in the board's order"
        );
        assert_eq!(k.look(&board, "", 1), Vec::<u64>::new(), "2 still runs");
        let board = [t(1, "todo"), t(2, "current"), t(3, "todo")];
        assert_eq!(
            k.look(&board, "", 1),
            Vec::<u64>::new(),
            "2 still runs in current"
        );
        let board = [t(1, "todo"), t(2, "done"), t(3, "todo")];
        assert_eq!(k.look(&board, "", 1), [3], "2 done, 3 comes");
        let board = [t(1, "todo"), t(3, "blocked"), t(4, "todo"), t(5, "todo")];
        assert_eq!(k.look(&board, "", 2), [4, 5], "two at once");
        let board = [t(1, "todo"), t(4, "current"), t(5, "backlog")];
        assert_eq!(
            k.look(&board, "", 2),
            Vec::<u64>::new(),
            "5 left todo before its turn"
        );
        let board = [
            t(4, "current"),
            Held {
                number: 6,
                column: "todo",
                labels: &ag,
            },
            t(7, "todo"),
        ];
        assert_eq!(k.look(&board, "agent", 2), [6], "only the label named");
        assert_eq!(
            k.look(&board, "agent", 0),
            Vec::<u64>::new(),
            "none at once is none"
        );
    }
}
