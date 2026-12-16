//! The Agents page: a card for each Claude session running, grouped by state, task or project.

use cairn_core::model::agent::{level_of, model_said};
use cairn_text::{Lang, message_in};
use serde_json::Value as J;

/// What a session's card says, ready to draw.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Agent {
    /// Its id.
    pub id: String,
    /// The task it holds.
    pub number: Option<u64>,
    /// Its state: working, waiting or idle.
    pub state: String,
    /// The pill of its state, with what it waits for.
    pub pill: String,
    /// How long it has been so, or silent.
    pub since: String,
    /// Whether it works without writing for long.
    pub silent: bool,
    /// The title of its task, or its name.
    pub title: String,
    /// The task it may be on, while it holds none.
    pub suggested: Option<(u64, String)>,
    /// The tool and what it asks leave for, or how many questions it asks.
    pub asks: String,
    /// What it does, in a few words.
    pub doing: String,
    /// The steps of its task left open.
    pub open: Vec<String>,
    /// How many other sessions hold its task.
    pub shared: String,
    /// Its branch.
    pub branch: String,
    /// The share of its context used, and the level it is at.
    pub context: (u64, &'static str),
    /// Its context as said.
    pub context_said: String,
    /// Its model and the tokens its context holds.
    pub model: String,
    /// Its id, project and where it runs.
    pub meta: String,
    /// The answers it offers to what it asks.
    pub answers: Vec<&'static str>,
    /// Its buttons.
    pub buttons: Vec<&'static str>,
    /// The command that resumes it.
    pub resume: String,
    /// The project it works in.
    pub project: String,
    /// Whether it works out of this workspace: in no folder linked to it, holding none of its tasks.
    pub apart: bool,
    /// The tokens it spent, and its task's when other sessions spent some too.
    pub spent: String,
}

/// A count of tokens in three figures at most: 950, 86k, 1.24M, 1.73B.
pub fn tokens(n: u64) -> String {
    if n < 1_000_000 {
        return match n {
            0..1000 => n.to_string(),
            _ => format!("{}k", n / 1000),
        };
    }
    let (m, unit) = match n {
        ..1_000_000_000 => (n as f64 / 1e6, "M"),
        _ => (n as f64 / 1e9, "B"),
    };
    let figures = match m {
        ..10.0 => format!("{m:.2}"),
        ..100.0 => format!("{m:.1}"),
        _ => format!("{m:.0}"),
    };
    let figures = match figures.contains('.') {
        true => figures.trim_end_matches('0').trim_end_matches('.'),
        false => &figures,
    };
    format!("{figures}{unit}")
}

/// How long something lasted, as a card says it: 16m, 1h5m, <1m.
pub fn lasted(ms: u64) -> String {
    let m = ms / 60_000;
    match (m / 60, m % 60) {
        (0, 0) => "<1m".into(),
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h{m}m"),
    }
}

/// A session's card, from what `agent list` answers of it, at a time.
pub fn agent(j: &J, now_ms: u64, since_ms: u64, silent_ms: u64, lang: Lang) -> Agent {
    let say = |id: &str, args: &[(&str, &str)]| {
        message_in(lang, &format!("desktop-agent-{id}"), args).unwrap_or_default()
    };
    let s = |k: &str| j[k].as_str().unwrap_or("").to_string();
    let state = s("state");
    let held = j["task"]["number"].as_u64();
    let mut pill = say(&state, &[]);
    if !s("waiting").is_empty() {
        pill = format!("{pill} · {}", s("waiting"));
    }
    let silent = silent_ms > 0;
    let quiet = lasted(now_ms.saturating_sub(silent_ms));
    let leaves = j["leaves_in"].as_u64();
    let since = match (leaves, silent, since_ms) {
        (Some(ms), _, _) => say("leaves", &[("in", &lasted(ms))]),
        (_, true, _) => say("silent", &[("for", &quiet)]),
        (_, _, 0) => String::new(),
        _ => say("for", &[("for", &lasted(now_ms.saturating_sub(since_ms)))]),
    };
    let title = match held {
        Some(_) => j["task"]["title"].as_str().unwrap_or("").to_string(),
        None if !s("name").is_empty() => s("name"),
        None => s("project"),
    };
    let asked = &j["asks"];
    let questions = asked["questions"].as_array().map_or(0, Vec::len);
    let (asks, answers) = match (asked.is_object(), questions) {
        (false, _) => (String::new(), vec![]),
        (true, 0) => {
            let mut a = vec!["allow"];
            if asked["always"] == true {
                a.push("always");
            }
            a.push("deny");
            (
                format!(
                    "{}: {}",
                    asked["tool"].as_str().unwrap_or(""),
                    asked["on"].as_str().unwrap_or("")
                ),
                a,
            )
        }
        (true, n) => (say("questions", &[("n", &n.to_string())]), vec!["answer"]),
    };
    let doing = match (state.as_str(), j["doing"]["is"].as_str().unwrap_or("")) {
        ("done", _) => say("ended", &[]),
        ("unknown", _) => say("doing-silent", &[("for", &quiet)]),
        (_, is) => match is {
            "" => String::new(),
            "said" | "tool" => j["doing"]["on"].as_str().unwrap_or("").to_string(),
            is => say(
                &format!("doing-{is}"),
                &[("on", j["doing"]["on"].as_str().unwrap_or(""))],
            ),
        },
    };
    let shared = match j["shared"].as_u64().unwrap_or(0) {
        0 => String::new(),
        n => say("shared", &[("n", &n.to_string())]),
    };
    let percent = j["context"].as_u64().unwrap_or(0);
    let level = level_of(percent);
    let mut context_said = say("context", &[("p", &percent.to_string())]);
    if level == "full" {
        context_said = format!("{context_said} · {}", say("compact", &[]));
    }
    let tokens = j["tokens"].as_u64().unwrap_or(0);
    let model = [
        model_said(&s("model")),
        say("tokens", &[("k", &(tokens / 1000).to_string())]),
    ]
    .into_iter()
    .filter(|x| !x.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    let t = &j["terminal"];
    let meta = [
        s("short"),
        s("folder"),
        t["program"].as_str().unwrap_or("").to_string(),
    ]
    .into_iter()
    .filter(|x| !x.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    let mut buttons = vec![match t["reachable"] == true {
        true => "go",
        false => "copy",
    }];
    let apart = j["tied"] == false;
    match (apart, held) {
        _ if state == "done" => buttons = held.map(|_| "open").into_iter().collect(),
        (true, _) => buttons.push("link"),
        (_, Some(_)) => buttons.push("open"),
        (_, None) => buttons.extend(["new", "tie"]),
    }
    let open = j["task"]["open"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(String::from))
        .collect();
    let suggested = j["suggested"]["number"].as_u64().map(|n| {
        (
            n,
            j["suggested"]["title"].as_str().unwrap_or("").to_string(),
        )
    });
    Agent {
        id: s("id"),
        number: held,
        state,
        pill,
        since,
        silent,
        title,
        suggested,
        asks,
        doing,
        open,
        shared,
        branch: s("branch"),
        context: (percent, level),
        context_said,
        model,
        meta,
        answers,
        buttons,
        resume: s("resume"),
        project: s("project"),
        apart,
        spent: spent(j, lang),
    }
}

fn spent(j: &J, lang: Lang) -> String {
    let say = |id: &str, args: &[(&str, &str)]| {
        message_in(lang, &format!("desktop-agent-{id}"), args).unwrap_or_default()
    };
    let n = |x: &J| x.as_u64().unwrap_or_default();
    let (own, task) = (&j["spent"], &j["task"]);
    if !own.is_object() {
        return String::new();
    }
    let (i, o) = (tokens(n(&own["in"])), tokens(n(&own["out"])));
    let said = say("spent", &[("in", &i), ("out", &o)]);
    match task["tokens_in"].as_u64() {
        Some(t) if t != n(&own["in"]) => say(
            "spent-task",
            &[
                ("spent", &said),
                ("in", &tokens(t)),
                ("out", &tokens(n(&task["tokens_out"]))),
            ],
        ),
        _ => said,
    }
}

/// What the Agents tab says: the sessions idle out of all, nothing with none.
pub fn tab(agents: &[J]) -> String {
    match agents.len() {
        0 => String::new(),
        n => format!(
            "{}/{n}",
            agents.iter().filter(|a| a["state"] == "idle").count()
        ),
    }
}

/// The cards in groups, by state, task or project, each under its head.
pub fn grouped(agents: Vec<Agent>, by: &str, lang: Lang) -> Vec<(String, Vec<Agent>)> {
    let say = |id: &str| message_in(lang, &format!("desktop-agent-{id}"), &[]).unwrap_or_default();
    let key = |a: &Agent| -> (bool, u64, String) {
        if a.apart {
            return (true, 0, say("head-apart"));
        }
        let (n, head) = match by {
            "task" => match a.number {
                Some(n) => (n, format!("#{n} {}", a.title)),
                None => (u64::MAX, say("no-task")),
            },
            "project" => (0, a.project.clone()),
            _ => {
                let at = ["waiting", "working", "idle", "unknown", "done"]
                    .iter()
                    .position(|s| *s == a.state)
                    .unwrap_or(5);
                (at as u64, say(&format!("head-{}", a.state)))
            }
        };
        (false, n, head)
    };
    let mut groups: Vec<((bool, u64, String), Vec<Agent>)> = vec![];
    for a in agents {
        let k = key(&a);
        match groups.iter_mut().find(|(g, _)| *g == k) {
            Some((_, list)) => list.push(a),
            None => groups.push((k, vec![a])),
        }
    }
    groups.sort_by(|(a, _), (b, _)| a.cmp(b));
    groups
        .into_iter()
        .map(|((_, _, head), list)| (head, list))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn waiting() -> J {
        json!({"id": "a3f9c1d2-w", "short": "a3f9c1", "name": "packaging", "state": "waiting", "waiting": "permission",
            "task": {"number": 1, "title": "Write the packaging spec", "open": ["Read ADR 0014"], "tokens_in": 1240000, "tokens_out": 86000},
            "spent": {"in": 410000, "out": 28000},
            "asks": {"tool": "Bash", "on": "make test", "always": true}, "doing": {"is": "runs", "on": "make"},
            "branch": "feature/85621", "model": "claude-opus-5-5", "tokens": 144000, "context": 72, "shared": 0,
            "folder": "~/code/cairn", "project": "cairn", "terminal": {"program": "iTerm2", "reachable": true}, "resume": "cd x"})
    }

    #[test]
    fn a_card_says_what_its_session_does_and_asks() {
        let a = agent(&waiting(), 180_000, 60_000, 0, Lang::En);
        let got = (
            a.pill.as_str(),
            a.since.as_str(),
            a.title.as_str(),
            a.asks.as_str(),
            a.doing.as_str(),
        );
        assert_eq!(
            got,
            (
                "Waiting · permission",
                "for 2m",
                "Write the packaging spec",
                "Bash: make test",
                "Runs make"
            )
        );
        assert_eq!(
            (a.answers, a.buttons),
            (vec!["allow", "always", "deny"], vec!["go", "open"])
        );
        assert_eq!(
            (a.context, a.context_said.as_str(), a.model.as_str()),
            ((72, "high"), "Context 72%", "Opus 5.5 · 144k tok")
        );
        assert_eq!(a.meta, "a3f9c1 · ~/code/cairn · iTerm2");
        assert_eq!(a.spent, "Spent 410k in · 28k out · task 1.24M in · 86k out");
        let mut j = json!({"id": "c04d77cc", "short": "c04d77", "name": "bootloader", "state": "working", "context": 88,
            "suggested": {"number": 60, "title": "Flash the bootloader"}, "shared": 1, "doing": {"is": "said", "on": "Run the tests"},
            "terminal": {"program": "Claude Desktop", "reachable": false}, "asks": {"tool": "AskUserQuestion", "questions": [{}, {}]}});
        let b = agent(&j, 1_000_000, 0, 40_000, Lang::En);
        let got = (
            b.pill.as_str(),
            b.since.as_str(),
            b.silent,
            b.title.as_str(),
            b.suggested.clone(),
            b.doing.as_str(),
        );
        assert_eq!(
            got,
            (
                "Working",
                "silent 16m",
                true,
                "bootloader",
                Some((60, "Flash the bootloader".into())),
                "Run the tests"
            )
        );
        assert_eq!(
            (b.asks.as_str(), b.answers.clone(), b.buttons.clone()),
            (
                "Asks 2 questions",
                vec!["answer"],
                vec!["copy", "new", "tie"]
            )
        );
        assert_eq!(
            (b.context_said.as_str(), b.shared.as_str()),
            (
                "Context 88% · compact soon",
                "1 other session holds this task"
            )
        );
        assert_eq!(b.spent, "");
        j["spent"] = json!({"in": 22000, "out": 2000});
        assert_eq!(agent(&j, 0, 0, 0, Lang::En).spent, "Spent 22k in · 2k out");
        j["name"] = json!("");
        j["project"] = json!("firmware");
        assert_eq!(agent(&j, 0, 0, 0, Lang::En).title, "firmware");
    }

    #[test]
    fn a_count_of_tokens_keeps_three_figures() {
        let cases = [
            (0, "0"),
            (950, "950"),
            (86_000, "86k"),
            (410_499, "410k"),
            (1_240_000, "1.24M"),
            (2_100_000, "2.1M"),
            (12_345_678, "12.3M"),
            (123_456_789, "123M"),
            (1_731_656_031, "1.73B"),
        ];
        for (n, want) in cases {
            assert_eq!(tokens(n), want, "{n}");
        }
    }

    #[test]
    fn a_length_is_said_in_hours_and_minutes() {
        for (ms, said) in [
            (5_000, "<1m"),
            (16 * 60_000, "16m"),
            (60 * 60_000, "1h"),
            (65 * 60_000, "1h5m"),
        ] {
            assert_eq!(lasted(ms), said);
        }
    }

    #[test]
    fn a_session_out_of_the_workspace_stands_apart_and_offers_to_link_its_folder() {
        let out = json!({"id": "e5", "state": "working", "tied": false, "project": "garden",
            "terminal": {"reachable": true}});
        let a = agent(&out, 0, 0, 0, Lang::En);
        assert_eq!((a.apart, a.buttons.clone()), (true, vec!["go", "link"]));
        assert!(!agent(&waiting(), 0, 0, 0, Lang::En).apart);
        for by in ["state", "task", "project"] {
            let all = vec![a.clone(), agent(&waiting(), 0, 0, 0, Lang::En)];
            let groups = grouped(all, by, Lang::En);
            let last = groups.last().unwrap();
            assert_eq!(
                (last.0.as_str(), last.1.len(), groups.len()),
                ("Not in this workspace", 1, 2),
                "{by}"
            );
        }
    }

    #[test]
    fn a_session_silent_or_ended_says_so_and_groups_after_the_others() {
        let silent = json!({"id": "b2", "state": "unknown", "terminal": {"reachable": true},
            "task": {"number": 447, "title": "Notes folder watcher"}});
        let u = agent(&silent, 720_001, 0, 1, Lang::En);
        assert_eq!(
            (u.pill.as_str(), u.doing.as_str()),
            ("Unknown", "Said nothing for 12m")
        );
        let ended = json!({"id": "f6", "state": "done", "leaves_in": 240_000, "terminal": {"reachable": true},
            "task": {"number": 616, "title": "Keep the notes"}});
        let d = agent(&ended, 0, 0, 0, Lang::En);
        assert_eq!(
            (
                d.pill.as_str(),
                d.since.as_str(),
                d.doing.as_str(),
                d.buttons.clone()
            ),
            ("Done", "leaves in 4m", "Session ended", vec!["open"])
        );
        let heads: Vec<String> = grouped(
            vec![d, u, agent(&waiting(), 0, 0, 0, Lang::En)],
            "state",
            Lang::En,
        )
        .into_iter()
        .map(|(h, _)| h)
        .collect();
        assert_eq!(heads, ["Waiting for you", "Unknown", "Done"]);
    }

    #[test]
    fn the_tab_says_the_sessions_idle_out_of_all() {
        let of =
            |states: &[&str]| -> Vec<J> { states.iter().map(|s| json!({"state": s})).collect() };
        assert_eq!(tab(&of(&[])), "");
        assert_eq!(tab(&of(&["working", "waiting"])), "0/2");
        assert_eq!(
            tab(&of(&["idle", "working", "idle", "unknown", "done", "idle"])),
            "3/6"
        );
    }

    #[test]
    fn cards_group_by_state_task_or_project() {
        let card = |id: &str, state: &str, n: Option<u64>, project: &str| Agent {
            id: id.into(),
            state: state.into(),
            number: n,
            title: format!("T{}", n.unwrap_or(0)),
            project: project.into(),
            ..Agent::default()
        };
        let all = || {
            vec![
                card("i", "idle", None, "ops"),
                card("w", "working", Some(2), "cairn"),
                card("a", "waiting", Some(1), "cairn"),
            ]
        };
        let heads = |by: &str| {
            grouped(all(), by, Lang::En)
                .into_iter()
                .map(|(h, l)| (h, l.len()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            heads("state"),
            [
                ("Waiting for you".into(), 1),
                ("Working".into(), 1),
                ("Idle".into(), 1)
            ]
        );
        assert_eq!(
            heads("task"),
            [
                ("#1 T1".into(), 1),
                ("#2 T2".into(), 1),
                ("No task".into(), 1)
            ]
        );
        assert_eq!(
            heads("project"),
            [("cairn".to_string(), 2), ("ops".into(), 1)]
        );
    }
}
