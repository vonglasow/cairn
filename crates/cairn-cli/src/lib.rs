//! The command line of cairn, run by the `cairn` binary.

use cairn_core::catalog::{ACTIONS, Access, Action, ArgKind};
use cairn_core::engine::{Request, Value};
use cairn_core::refusal::{Reason, Refusal};
use cairn_ipc::{Line, answer_of, ask_line, reach, socket};
use cairn_text::{Lang, Style, message, refusal, render, speak};
use clap::{Arg, ArgAction, ArgMatches, Command, builder::PossibleValuesParser};
use serde_json::{Value as J, json};
use std::io::{IsTerminal, Read, Write};
use std::process::ExitCode;

const FIXTURES: &str = include_str!("../../../assets/fixtures.json");
const STDIN: &str = "-";

fn given() -> Vec<std::ffi::OsString> {
    std::env::args_os().collect() // nosemgrep: rust.lang.security.args-os.args-os
}

fn named_workspace() -> Option<String> {
    let args: Vec<String> = given()
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    args.iter()
        .enumerate()
        .find_map(|(i, a)| match a.strip_prefix("--workspace") {
            Some("") => args.get(i + 1).cloned(),
            Some(v) => v.strip_prefix('=').map(String::from),
            None => None,
        })
}

/// The language set for the person on a running node, else the locale's; set once for the whole run.
fn lang() -> Lang {
    static CHOSEN: std::sync::OnceLock<Lang> = std::sync::OnceLock::new();
    *CHOSEN.get_or_init(|| {
        let setting = Line::connect(&socket())
            .ok()
            .and_then(|mut line| {
                let shown = Request::new("config.show");
                ask(&mut line, &shown, named_workspace().as_deref(), None).ok()
            })
            .and_then(|j| {
                j["settings"]
                    .as_array()?
                    .iter()
                    .find(|s| s["key"] == "language")?["value"]
                    .as_str()
                    .map(String::from)
            })
            .unwrap_or_default();
        let lang = Lang::chosen(&setting, &Lang::locale());
        speak(lang);
        lang
    })
}

fn words(id: &str) -> String {
    lang();
    message(id, &[]).unwrap_or_default()
}

fn dashed(a: &Action) -> String {
    a.name.replace('.', "-")
}

fn confirms(a: &Action) -> bool {
    a.access == Access::Full || a.sweeps || a.finishes
}

fn with_examples(c: Command, id: &str) -> Command {
    let examples = words(&format!("{id}-example"));
    match examples.is_empty() {
        true => c,
        false => c.after_help(format!(
            "{}\n  {}",
            words("cairn-examples"),
            examples.replace('\n', "\n  ")
        )),
    }
}

fn leaf(a: &Action, verb: &'static str) -> Command {
    let id = dashed(a);
    let mut c = with_examples(
        Command::new(verb)
            .about(words(&format!("{id}-short")))
            .long_about(words(&format!("{id}-does"))),
        &id,
    );
    for arg in a.offered().filter(|a| a.kind != ArgKind::Secret) {
        let mut help = words(&format!("{id}--{}", arg.name));
        let mut x = Arg::new(arg.name).required(arg.required);
        let many = arg.repeats || arg.kind == ArgKind::List;
        x = match (arg.kind, arg.positional) {
            (ArgKind::Bool, _) => x.long(arg.name).action(ArgAction::SetTrue),
            (_, true) if many => x.num_args(1..).action(ArgAction::Append),
            (_, true) => x,
            _ if many => x
                .long(arg.name)
                .allow_hyphen_values(true)
                .action(ArgAction::Append),
            _ => x.long(arg.name).allow_hyphen_values(true),
        };
        if !arg.one_of.is_empty() {
            x = x.value_parser(PossibleValuesParser::new(arg.one_of.iter().copied()));
        } else if arg.kind == ArgKind::Text {
            help = format!("{help}; {}", words("cairn--stdin"));
        }
        c = c.arg(x.help(help));
    }
    if confirms(a) {
        c = c.arg(
            Arg::new("yes")
                .long("yes")
                .action(ArgAction::SetTrue)
                .help(words("cairn--yes")),
        );
    }
    c
}

fn command() -> Command {
    let mut root = Command::new("cairn")
        .about(words("cairn-about"))
        .version(cairn_core::VERSION)
        .long_version(format!(
            "{}\nplatform  {}/{}",
            cairn_core::VERSION,
            std::env::consts::OS,
            std::env::consts::ARCH
        ))
        .subcommand_required(true)
        .arg(
            Arg::new("json")
                .long("json")
                .global(true)
                .action(ArgAction::SetTrue)
                .help(words("cairn--json")),
        )
        .arg(
            Arg::new("workspace")
                .long("workspace")
                .global(true)
                .help(words("cairn--workspace")),
        )
        .arg(
            Arg::new("debug")
                .long("debug")
                .global(true)
                .action(ArgAction::SetTrue)
                .help(words("cairn--debug")),
        );
    let mut groups: Vec<&str> = ACTIONS
        .iter()
        .filter_map(|a| a.name.split_once('.'))
        .map(|(g, _)| g)
        .collect();
    groups.sort_unstable();
    groups.dedup();
    for g in groups {
        let mut group = Command::new(g)
            .about(words(&format!("group-{g}")))
            .subcommand_required(g != "node");
        if g == "node" {
            group = group.arg(
                Arg::new("socket")
                    .long("socket")
                    .help(words("node--socket")),
            );
        }
        for a in ACTIONS
            .iter()
            .filter(|a| a.name.split_once('.').is_some_and(|(x, _)| x == g))
        {
            group = group.subcommand(leaf(a, &a.name[g.len() + 1..]));
        }
        root = root.subcommand(group);
    }
    for a in ACTIONS.iter().filter(|a| !a.name.contains('.')) {
        root = root.subcommand(leaf(a, a.name));
    }
    root.subcommand(
        Command::new("gui").about(words("group-gui")).arg(
            Arg::new("task")
                .long("task")
                .value_parser(clap::value_parser!(u64))
                .help(words("gui--task")),
        ),
    )
    .subcommand(Command::new("tray").about(words("group-tray")))
    .subcommand(
        Command::new("anchor")
            .about(words("group-anchor"))
            .subcommand(
                Command::new("forget")
                    .about(words("anchor-forget-short"))
                    .arg(
                        Arg::new("device")
                            .required(true)
                            .help(words("anchor-forget--device")),
                    ),
            ),
    )
    .subcommand(
        Command::new("mcp")
            .about(words("group-mcp"))
            .subcommand_required(true)
            .subcommand(
                with_examples(Command::new("serve"), "mcp-serve")
                    .about(words("mcp-serve-short"))
                    .arg(
                        Arg::new("access")
                            .long("access")
                            .default_value("read")
                            .value_parser(PossibleValuesParser::new(["read", "write", "full"]))
                            .help(words("mcp-serve--access")),
                    ),
            ),
    )
    .subcommand(
        with_examples(Command::new("fixtures"), "fixtures")
            .about(words("fixtures-short"))
            .arg(Arg::new("from").long("from").help(words("fixtures--from")))
            .arg(
                Arg::new("notify")
                    .long("notify")
                    .action(ArgAction::SetTrue)
                    .help(words("fixtures--notify")),
            ),
    )
    .subcommand(
        with_examples(Command::new("completion"), "completion")
            .about(words("completion-short"))
            .arg(
                Arg::new("shell")
                    .required(true)
                    .value_parser(clap::value_parser!(clap_complete::Shell))
                    .help(words("completion--shell")),
            ),
    )
}

/// A secret, asked at the terminal with nothing shown, or read as a line from standard input.
fn secret(a: &Action, arg: &cairn_core::catalog::Arg) -> Result<String, Refusal> {
    let asked = words(&format!("{}--{}", a.name.replace('.', "-"), arg.name));
    let read = match std::io::stdin().is_terminal() {
        true => rpassword::prompt_password(format!("{asked}: ")),
        false => {
            let mut line = String::new();
            std::io::stdin().read_line(&mut line).map(|_| line)
        }
    };
    read.map(|s| s.trim_end_matches(['\n', '\r']).to_string())
        .map_err(|e| Refusal::new(Reason::NotUnderstood, e.to_string()))
}

fn request(a: &Action, m: &ArgMatches) -> Result<Request, Refusal> {
    let mut r = Request::new(a.name);
    let mut read = false;
    for arg in a.offered() {
        let value = match arg.kind {
            ArgKind::Bool => m.get_flag(arg.name).then_some(Value::Bool(true)),
            ArgKind::Secret => Some(Value::Text(secret(a, arg)?)),
            _ => match m.get_many::<String>(arg.name) {
                None => None,
                Some(v) if arg.repeats || arg.kind == ArgKind::List => {
                    Some(Value::List(v.cloned().collect()))
                }
                Some(mut v) => v.next().cloned().map(Value::Text),
            },
        };
        let value = match value {
            Some(Value::Text(t))
                if t == STDIN && arg.kind == ArgKind::Text && arg.one_of.is_empty() =>
            {
                if read {
                    return Err(Refusal::new(
                        Reason::NotUnderstood,
                        "only one text can be read from standard input",
                    ));
                }
                read = true;
                let mut text = String::new();
                std::io::stdin()
                    .read_to_string(&mut text)
                    .map_err(|e| Refusal::new(Reason::NotUnderstood, e.to_string()))?;
                Some(Value::Text(text.trim_end_matches('\n').to_string()))
            }
            v => v,
        };
        if let Some(v) = value {
            r.args.insert(arg.name.to_string(), v);
        }
    }
    r.confirmed = confirms(a) && m.get_flag("yes");
    Ok(r)
}

fn ask(
    line: &mut Line,
    r: &Request,
    workspace: Option<&str>,
    given: Option<&str>,
) -> Result<J, Refusal> {
    let mut sent = ask_line(r, workspace, "command-line");
    if let (Some(text), Some(o)) = (given, sent.as_object_mut()) {
        o.insert("given".into(), json!(text));
    }
    let lost = |e: std::io::Error| Refusal::new(Reason::NodeUnreachable, e.to_string());
    answer_of(&line.ask(&sent).map_err(lost)?).map(|(_, body)| body)
}

fn said(answered: Result<J, Refusal>, as_json: bool) -> ExitCode {
    if as_json {
        let code = answered
            .as_ref()
            .map_or_else(|r| r.reason.kind().exit_code(), |_| 0);
        let body = answered.unwrap_or_else(|r| {
            json!({"error": r.to_string(), "kind": r.reason.kind().as_str(), "reason": r.reason.as_str()})
        });
        out(format!("{body}\n"));
        return ExitCode::from(code);
    }
    let style = Style {
        lang: lang(),
        tones: std::env::var_os("NO_COLOR").is_none(),
    };
    match answered {
        Ok(body) => {
            let tones = style.tones && std::io::stdout().is_terminal();
            out(render(&body, &Style { tones, ..style }));
            ExitCode::SUCCESS
        }
        Err(r) => {
            let tones = style.tones && std::io::stderr().is_terminal();
            let _ = std::io::stderr().write_all(refusal(&r, &Style { tones, ..style }).as_bytes());
            ExitCode::from(r.reason.kind().exit_code())
        }
    }
}

/// Writes to the output; a closed output is not an error.
fn out(text: impl AsRef<[u8]>) {
    let mut stdout = std::io::stdout().lock();
    let _ = stdout
        .write_all(text.as_ref())
        .and_then(|()| stdout.flush());
}

fn reach_line() -> Result<Line, Refusal> {
    reach(&socket())
}

fn fixtures(workspace: Option<&str>, from: Option<&str>) -> Result<J, Refusal> {
    let mut line = reach(&socket())?;
    let held = ask(
        &mut line,
        &Request::new("task.list").yes("with-archived"),
        workspace,
        None,
    )?;
    if held["tasks"].as_array().is_some_and(|t| !t.is_empty()) {
        return Ok(json!({"made": false}));
    }
    let on = Request::new("config.set")
        .text("key", "series.on")
        .text("value", "true");
    ask(&mut line, &on, workspace, None)?;
    let import = Request::new("task.import").text("from", from.unwrap_or("fixtures.json"));
    let added = ask(
        &mut line,
        &import,
        workspace,
        from.map_or(Some(FIXTURES), |_| None),
    )?;
    agents(&mut line, workspace)?;
    let mut made = json!({"made": true});
    if let (Some(m), Some(a)) = (made.as_object_mut(), added["added"].as_object()) {
        m.extend(a.clone());
    }
    Ok(made)
}

const ASKED: &str = r#"{"tool_name": "Bash", "on": "make test", "permission_suggestions": [{"type": "addRules",
    "rules": [{"toolName": "Bash", "ruleContent": "make test"}], "behavior": "allow", "destination": "localSettings"}]}"#;

const QUESTIONS: &str = r#"{"tool_name": "AskUserQuestion", "on": "", "questions": [
    {"question": "Which store should the migration plan target first?", "header": "Store", "multiSelect": false,
     "options": [{"label": "Postgres", "description": "The server the team already runs"},
                 {"label": "SQLite", "description": "One file beside the binary"}]},
    {"question": "What should the plan cover?", "header": "Plan", "multiSelect": true,
     "options": [{"label": "Rollback", "description": "Going back when a step fails"},
                 {"label": "Backups", "description": "A copy before each step"},
                 {"label": "Timings", "description": "How long each step takes"}]}]}"#;

const QUESTION: &str = r#"{"tool_name": "AskUserQuestion", "on": "", "questions": [
    {"question": "Ship the fix today?", "header": "Ship", "multiSelect": false,
     "options": [{"label": "Today", "description": "Before the stand-up"}, {"label": "Tomorrow", "description": "After review"}]}]}"#;

/// The node's pid and the folder beside the board where the fixtures keep `claude` and `asks`.
fn beside(line: &mut Line, workspace: Option<&str>) -> Result<(J, std::path::PathBuf), Refusal> {
    let status = ask(line, &Request::new("node.status"), workspace, None)?;
    let shown = ask(line, &Request::new("workspace.show"), workspace, None)?;
    let folder = std::path::PathBuf::from(shown["folder"].as_str().unwrap_or_default());
    Ok((status, folder))
}

/// Writes a file, its folders first, and opens it again to date it.
fn written(at: std::path::PathBuf, body: &str) -> Result<std::fs::File, Refusal> {
    let failed = |e: std::io::Error| Refusal::new(Reason::NotWritten, e.to_string());
    if let Some(up) = at.parent() {
        std::fs::create_dir_all(up).map_err(failed)?;
    }
    std::fs::write(&at, body).map_err(failed)?;
    std::fs::File::options()
        .write(true)
        .open(&at)
        .map_err(failed)
}

/// Three fixture sessions that start to wait now — a permission, one question, nothing asked — in place of the last three.
fn waits(line: &mut Line, workspace: Option<&str>) -> Result<J, Refusal> {
    let (status, folder) = beside(line, workspace)?;
    let (claude, asks) = (folder.join("claude").join("sessions"), folder.join("asks"));
    for d in [&claude, &asks] {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().starts_with("notify-") {
                std::fs::remove_file(e.path())
                    .map_err(|e| Refusal::new(Reason::NotWritten, e.to_string()))?;
            }
        }
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let mut made = vec![];
    for (kind, waiting, asked) in [
        ("permission", "permission", Some(ASKED)),
        ("question", "question", Some(QUESTION)),
        ("waiting", "input", None),
    ] {
        let id = format!("notify-{now}-{kind}");
        if let Some(a) = asked {
            written(asks.join(format!("{id}.json")), a)?;
        }
        let session = json!({"pid": status["pid"], "sessionId": id, "cwd": folder, "name": kind,
            "status": "busy", "waitingFor": waiting, "entrypoint": "", "statusUpdatedAt": now});
        written(claude.join(format!("{id}.json")), &session.to_string())?;
        made.push(id);
    }
    Ok(json!({ "waiting": made }))
}

/// Writes the six Claude sessions of the fixtures, under the node's pid, in `claude` and `asks` beside the board.
fn agents(line: &mut Line, workspace: Option<&str>) -> Result<(), Refusal> {
    let (status, folder) = beside(line, workspace)?;
    let failed = |e: std::io::Error| Refusal::new(Reason::NotWritten, e.to_string());
    let write = written;
    let (claude, asks) = (folder.join("claude"), folder.join("asks"));
    write(asks.join("a3f9c1d2-waiting.json"), ASKED)?;
    write(asks.join("e1b2c3d4-questions.json"), QUESTIONS)?;
    let now = std::time::SystemTime::now();
    let ms = |ago: u64| {
        now.duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64)
            .saturating_sub(ago * 60_000)
    };
    let sessions = [
        (
            "a3f9c1d2-waiting",
            "packaging",
            "busy",
            "permission",
            "feature/85621-registry-pvc-size-and-retention",
            "claude-opus-5-5",
            "Bash",
            "make test",
            "",
            1,
            144000,
            2,
        ),
        (
            "7be210aa-working",
            "overrun",
            "busy",
            "",
            "fix/overrun",
            "claude-sonnet-5-5",
            "Edit",
            "internal/gui/card.go",
            "",
            2,
            176000,
            16,
        ),
        (
            "5d0e44bb-working",
            "overrun-review",
            "busy",
            "",
            "fix/overrun",
            "claude-opus-5-5",
            "Read",
            "internal/board/card.go",
            "claude-vscode",
            2,
            18000,
            1,
        ),
        (
            "c04d77cc-no-task",
            "bootloader",
            "busy",
            "",
            "fix/60-bootloader",
            "claude-haiku-4-5-20251001",
            "Grep",
            "restartPolicy",
            "",
            0,
            16000,
            1,
        ),
        (
            "e1b2c3d4-questions",
            "migration-plan",
            "busy",
            "question",
            "docs/migration-plan",
            "claude-opus-5-5",
            "AskUserQuestion",
            "",
            "",
            24,
            51000,
            3,
        ),
        (
            "91e0aadd-idle",
            "helm-chart",
            "idle",
            "",
            "main",
            "claude-opus-5-5",
            "",
            "",
            "",
            0,
            108000,
            14,
        ),
    ];
    for (i, (id, name, state, waiting, branch, model, tool, on, entry, task, tokens, ago)) in
        sessions.into_iter().enumerate()
    {
        let session = json!({"pid": status["pid"], "sessionId": id, "cwd": folder, "name": name, "status": state,
            "waitingFor": waiting, "entrypoint": entry, "statusUpdatedAt": ms(ago)});
        write(
            claude.join("sessions").join(format!("{i}.json")),
            &session.to_string(),
        )?;
        let said = json!({"type": "assistant", "gitBranch": branch, "message": {"model": model,
            "usage": {"input_tokens": tokens}, "content": [{"type": "tool_use", "name": tool, "input": {"file_path": on}}]}});
        let transcript = claude
            .join("projects")
            .join("fixtures")
            .join(format!("{id}.jsonl"));
        let then = now - std::time::Duration::from_secs(ago * 60);
        write(transcript, &said.to_string())?
            .set_modified(then)
            .map_err(failed)?;
        if task != 0 {
            let shown = ask(
                line,
                &Request::new("task.show").text("number", &task.to_string()),
                workspace,
                None,
            )?;
            let notes = std::path::PathBuf::from(shown["notes"].as_str().unwrap_or_default());
            let said = format!("cd {}\nclaude --resume {id}\n", folder.display());
            write(notes.join(format!("fixtures-session-{id}.md")), &said)?;
        }
    }
    Ok(())
}

fn action(a: &Action, m: &ArgMatches, workspace: Option<&str>) -> Result<J, Refusal> {
    let r = request(a, m)?;
    let line = match a.name {
        "node.stop" => match Line::connect(&socket()) {
            Ok(line) => line,
            Err(_) => return Ok(json!({"stopped": false})),
        },
        _ => reach(&socket())?,
    };
    ask(&mut { line }, &r, workspace, None)
}

/// What the binary runs besides the command line: the window and the node, each given the workspace or the socket named.
/// Runs an anchor and tells its link, or frees the room of the device named.
pub type Anchor = fn(Option<String>, &dyn Fn(&str)) -> Result<(), Refusal>;

/// The parts of cairn the command line starts.
pub struct Parts {
    /// Opens the window.
    pub gui: fn(Option<String>, Option<u64>) -> ExitCode,
    /// Runs the node.
    pub node: fn(Option<String>) -> ExitCode,
    /// Shows the item in the menu bar while the node runs.
    pub tray: fn() -> ExitCode,
    /// Runs the anchor of a server and tells its link, or frees the room of a device on it.
    pub anchor: Anchor,
}

/// Runs the command line on the arguments of the process; with none and no terminal, as a launcher starts it, opens the window.
pub fn run(parts: &Parts) -> ExitCode {
    let args = given();
    if args.len() == 1 && !std::io::stdin().is_terminal() {
        return (parts.gui)(None, None);
    }
    let mut cli = command();
    let m = match cli.try_get_matches_from_mut(&args) {
        Ok(m) => m,
        Err(e) if e.use_stderr() && args.iter().any(|a| a == "--json") => {
            let said = e.to_string();
            let first = said
                .lines()
                .next()
                .unwrap_or_default()
                .trim_start_matches("error: ");
            return self::said(Err(Refusal::new(Reason::NotUnderstood, first)), true);
        }
        Err(e) => e.exit(),
    };
    let as_json = m.get_flag("json");
    cairn_ipc::debug(m.get_flag("debug"));
    let workspace = m.get_one::<String>("workspace").map(String::as_str);
    let Some((group, gm)) = m.subcommand() else {
        return ExitCode::from(2);
    };
    match (group, gm.subcommand()) {
        ("gui", _) => (parts.gui)(
            workspace.map(str::to_string),
            gm.get_one::<u64>("task").copied(),
        ),
        ("tray", _) => (parts.tray)(),
        ("anchor", None) => said(
            (parts.anchor)(None, &|link| out(format!("{link}\n"))).map(|()| json!({})),
            as_json,
        ),
        ("anchor", Some((_, fm))) => {
            let device = fm.get_one::<String>("device").cloned();
            let done = (parts.anchor)(device.clone(), &|_| {});
            said(done.map(|()| json!({ "forgotten": device })), as_json)
        }
        ("node", None) => (parts.node)(gm.get_one::<String>("socket").cloned()),
        ("fixtures", _) if gm.get_flag("notify") => said(
            reach(&socket()).and_then(|mut l| waits(&mut l, workspace)),
            as_json,
        ),
        ("fixtures", _) => said(
            fixtures(workspace, gm.get_one::<String>("from").map(String::as_str)),
            as_json,
        ),
        ("mcp", Some((_, vm))) => {
            let reach = vm
                .get_one::<String>("access")
                .and_then(|a| cairn_mcp::access(a));
            let server = cairn_mcp::Server {
                access: cairn_mcp::within(
                    reach.unwrap_or(cairn_core::catalog::Access::Read),
                    std::env::var("CAIRN_ACCESS").ok().as_deref(),
                ),
                workspace: workspace.map(str::to_string),
                reach: Box::new(reach_line),
            };
            match cairn_mcp::serve(&server, std::io::stdin().lock(), std::io::stdout().lock()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::from(1),
            }
        }
        ("completion", _) => {
            if let Some(shell) = gm.get_one::<clap_complete::Shell>("shell") {
                let mut script = Vec::new();
                clap_complete::generate(*shell, &mut cli, "cairn", &mut script);
                out(script);
            }
            ExitCode::SUCCESS
        }
        (g, None) => match cairn_core::catalog::find(g) {
            Some(a) => said(action(a, gm, workspace), as_json),
            None => ExitCode::from(2),
        },
        (g, Some((verb, vm))) => match cairn_core::catalog::find(&format!("{g}.{verb}")) {
            Some(a) => said(action(a, vm, workspace), as_json),
            None => ExitCode::from(2),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_opens_on_a_task() {
        let m = command()
            .try_get_matches_from(["cairn", "gui", "--task", "7"])
            .unwrap();
        let gui = m.subcommand_matches("gui").unwrap();
        assert_eq!(gui.get_one::<u64>("task"), Some(&7));
    }
}
