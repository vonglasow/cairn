//! The Agents page: the Claude sessions the node sees, drawn as cards, and what the person answers them.

use crate::ui::{AgentData, AgentGroup, AgentOption, AgentQuestion, Agents, App, Cards, KeyCap};
use crate::{Held, Node};
use cairn_core::engine::Request;
use cairn_core::refusal::Refusal;
use cairn_text::{Style, refusal};
use serde_json::Value as J;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// What the page last read, and what the person is answering.
#[derive(Default)]
pub struct Look {
    list: Vec<J>,
    chosen: Option<String>,
    asking: Option<(String, J, Vec<Vec<bool>>)>,
    tying: Option<String>,
    waited: Vec<String>,
    looked: bool,
    /// Whether a session newly waiting is told by a notification.
    pub notify: bool,
    /// Whether the tab counts the sessions waiting.
    pub count: bool,
    /// Whether the window answers what the sessions ask leave for.
    pub permissions: bool,
}

impl Look {
    /// How many sessions wait for the person.
    pub fn waiting(&self) -> usize {
        self.list.iter().filter(|a| a["state"] == "waiting").count()
    }

    /// What the Agents tab says.
    pub fn tab(&self) -> String {
        cairn_view::agents::tab(&self.list)
    }
}

fn say(id: &str, args: &[(&str, &str)]) -> String {
    cairn_text::message(id, args).unwrap_or_default()
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn ms(stamp: &J) -> u64 {
    stamp
        .as_str()
        .and_then(|s| s.parse::<jiff::Timestamp>().ok())
        .map_or(0, |t| t.as_millisecond().max(0) as u64)
}

fn told(no: &Refusal) -> String {
    refusal(no, &Style::default()).trim_end().to_string()
}

/// The notification of a session that waits: a click goes to it, and its buttons answer what it asks.
pub(crate) fn noted(bin: &std::path::Path, a: &J) -> cairn_ipc::Note {
    let id = a["id"].as_str().unwrap_or_default();
    let named = [&a["name"], &a["project"]]
        .into_iter()
        .filter_map(J::as_str)
        .find(|s| !s.is_empty())
        .unwrap_or_default();
    let said = match a["task"]["number"].as_u64() {
        Some(n) => format!("#{n} {}", a["task"]["title"].as_str().unwrap_or_default()),
        None => a["waiting"].as_str().unwrap_or_default().to_string(),
    };
    let run = |more: &[&str]| -> Vec<String> {
        std::iter::once(bin.to_string_lossy().into_owned())
            .chain(more.iter().map(|s| s.to_string()))
            .collect()
    };
    let asks = &a["asks"];
    let questions = asks["questions"].as_array().map_or(&[][..], Vec::as_slice);
    let buttons = match (asks.is_object(), questions) {
        (true, []) => ["allow", "deny"]
            .map(|w| {
                (
                    say(&format!("desktop-agent-button-{w}"), &[]),
                    run(&["agent", "answer", id, w]),
                )
            })
            .into_iter()
            .chain([(
                say("desktop-agent-button-go", &[]),
                run(&["agent", "go", id]),
            )])
            .collect(),
        (true, [q]) => q["options"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|o| o["label"].as_str())
            .map(|l| (l.to_string(), run(&["agent", "answer", id, "--choice", l])))
            .collect(),
        _ => vec![],
    };
    cairn_ipc::Note {
        id: format!("agent {id}"),
        title: say("desktop-agent-waits", &[("name", named)]),
        said,
        open: run(&["agent", "go", id]),
        buttons,
        later: None,
    }
}

/// Reads the sessions, tells those newly waiting, draws the page; the ring of each task a session holds.
pub fn look(ui: &App, node: &mut Node, h: &mut Held) -> BTreeMap<u64, String> {
    let mut r = Request::new("agent.list");
    if h.agents.permissions {
        r = r.yes("listening");
    }
    let Ok(read) = node.ask(&r) else {
        return BTreeMap::new();
    };
    h.agents.list = read["agents"].as_array().cloned().unwrap_or_default();
    let waiting: Vec<String> = h
        .agents
        .list
        .iter()
        .filter(|a| a["state"] == "waiting")
        .filter_map(|a| a["id"].as_str().map(String::from))
        .collect();
    let bin = std::env::current_exe(); // nosemgrep: rust.lang.security.current-exe.current-exe
    if let (true, true, Ok(bin)) = (h.agents.notify, h.agents.looked, &bin) {
        for a in h.agents.list.iter().filter(|a| {
            a["state"] == "waiting" && !h.agents.waited.iter().any(|w| a["id"] == w.as_str())
        }) {
            cairn_ipc::notify(&noted(bin, a));
        }
        for gone in h.agents.waited.iter().filter(|w| !waiting.contains(w)) {
            cairn_ipc::unnotify(&format!("agent {gone}"));
        }
    }
    h.agents.waited = waiting;
    h.agents.looked = true;
    draw(ui, h);
    h.agents
        .list
        .iter()
        .filter_map(|a| {
            Some((
                a["task"]["number"].as_u64()?,
                a["state"].as_str()?.to_string(),
            ))
        })
        .collect()
}

/// Puts the text on the clipboard of the system.
pub(crate) fn copy(text: &str) -> bool {
    use std::io::Write;
    let (program, args): (&str, &[&str]) = match std::env::consts::OS {
        "macos" => ("pbcopy", &[]),
        "windows" => ("clip", &[]),
        _ => ("xclip", &["-selection", "clipboard"]),
    };
    let Ok(mut child) = std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::piped())
        .spawn()
    else {
        return false;
    };
    let wrote = child
        .stdin
        .take()
        .is_some_and(|mut i| i.write_all(text.as_bytes()).is_ok());
    child.wait().is_ok_and(|s| s.success()) && wrote
}

/// Draws the cards of the sessions, in their groups, the one chosen marked.
pub fn draw(ui: &App, h: &Held) {
    let a = ui.global::<Agents>();
    let now = crate::now_ms();
    let lang = cairn_text::spoken();
    let cards = h
        .agents
        .list
        .iter()
        .map(|j| cairn_view::agents::agent(j, now, ms(&j["since"]), ms(&j["silent"]), lang))
        .collect();
    let chosen = h.agents.chosen.as_deref().unwrap_or_default();
    let (apart, groups): (Vec<_>, Vec<_>) = cairn_view::agents::grouped(cards, &a.get_by(), lang)
        .into_iter()
        .partition(|(_, list)| list.first().is_some_and(|c| c.apart));
    let shown = |groups: Vec<(String, Vec<cairn_view::agents::Agent>)>| -> Vec<AgentGroup> {
        groups
            .into_iter()
            .map(|(head, list)| AgentGroup {
                head: head.into(),
                agents: model(
                    list.into_iter()
                        .map(|c| {
                            let (maybe_number, maybe) = c
                                .suggested
                                .clone()
                                .map_or_else(Default::default, |(n, t)| (n.to_string(), t));
                            AgentData {
                                chosen: c.id == chosen,
                                id: c.id.into(),
                                number: c.number.map_or_else(String::new, |n| n.to_string()).into(),
                                state: c.state.into(),
                                pill: c.pill.into(),
                                since: c.since.into(),
                                silent: c.silent,
                                title: c.title.into(),
                                maybe: maybe.into(),
                                maybe_number: maybe_number.into(),
                                asks: c.asks.into(),
                                doing: c.doing.into(),
                                open: model(c.open.into_iter().map(SharedString::from).collect()),
                                shared: c.shared.into(),
                                branch: c.branch.into(),
                                context: c.context.0 as i32,
                                level: c.context.1.into(),
                                context_said: c.context_said.into(),
                                model: c.model.into(),
                                spent: c.spent.into(),
                                meta: c.meta.into(),
                                answers: model(
                                    c.answers.into_iter().map(SharedString::from).collect(),
                                ),
                                buttons: model(
                                    c.buttons.into_iter().map(SharedString::from).collect(),
                                ),
                                apart: c.apart,
                            }
                        })
                        .collect(),
                ),
            })
            .collect()
    };
    a.set_groups(crate::refill(&a.get_groups(), shown(groups)));
    a.set_apart(shown(apart).pop().unwrap_or_default());
    a.set_waiting(match h.agents.count {
        true => h.agents.waiting() as i32,
        false => 0,
    });
}

fn questions(ui: &App, h: &Held) {
    let a = ui.global::<Agents>();
    let Some((_, qs, ticks)) = &h.agents.asking else {
        return;
    };
    let shown: Vec<AgentQuestion> = qs
        .as_array()
        .into_iter()
        .flatten()
        .zip(ticks)
        .map(|(q, t)| AgentQuestion {
            header: q["header"].as_str().unwrap_or_default().into(),
            question: q["question"].as_str().unwrap_or_default().into(),
            multi: q["multiSelect"] == true,
            options: model(
                q["options"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .zip(t)
                    .map(|(o, on)| AgentOption {
                        label: o["label"].as_str().unwrap_or_default().into(),
                        says: o["description"].as_str().unwrap_or_default().into(),
                        chosen: *on,
                    })
                    .collect(),
            ),
        })
        .collect();
    a.set_questions(model(shown));
    a.set_sendable(ticks.iter().all(|t| t.contains(&true)));
}

fn tasks(ui: &App, h: &Held, typed: &str) {
    let typed = typed.trim().trim_start_matches('#').to_lowercase();
    let Some(b) = &h.board else { return };
    let rows: Vec<KeyCap> = b
        .cards
        .iter()
        .filter(|c| {
            typed.is_empty()
                || c.number.to_string().starts_with(&typed)
                || c.title.to_lowercase().contains(&typed)
        })
        .take(8)
        .map(|c| KeyCap {
            caps: c.number.to_string().into(),
            does: SharedString::new(),
            said: c.title.clone().into(),
        })
        .collect();
    ui.global::<Agents>().set_tasks(model(rows));
}

/// Opens the sheet that starts a Claude session on a task, in a terminal installed.
fn start(ui: &App, node: &mut Node, h: &Held, number: u64) {
    let a = ui.global::<Agents>();
    let n = number.to_string();
    a.set_title(say("desktop-agent-start-title", &[("number", &n)]).into());
    a.set_says(say("desktop-agent-start-says", &[("number", &n)]).into());
    let installed: Vec<SharedString> = node
        .ask(&Request::new("agent.terminals"))
        .ok()
        .and_then(|t| t["terminals"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|t| t.as_str().map(SharedString::from))
        .collect();
    if !installed.iter().any(|t| *t == a.get_terminal()) {
        a.set_terminal(installed.first().cloned().unwrap_or_default());
    }
    a.set_terminals(model(installed));
    if a.get_folder().is_empty() {
        let folder = h
            .agents
            .list
            .iter()
            .find_map(|j| j["folder"].as_str())
            .unwrap_or("~");
        a.set_folder(folder.into());
    }
    let on = node.ask(&Request::new("config.show")).is_ok_and(|s| {
        s["settings"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|k| k["key"] == "git.on" && k["value"] == "true")
    });
    let title = node
        .ask(&Request::new("task.show").text("number", &n))
        .map(|t| t["title"].as_str().unwrap_or_default().to_string());
    a.set_branch(match (on, title) {
        (true, Ok(t)) => cairn_core::model::agent::branch(&t).into(),
        _ => SharedString::new(),
    });
    ui.set_overlay("agent-start".into());
}

/// Goes to the session chosen, or tells why it cannot.
fn go(ui: &App, node: &mut Node, id: &str) {
    let said = match node.ask(&Request::new("agent.go").text("session", id)) {
        Ok(_) => String::new(),
        Err(no) => told(&no),
    };
    ui.global::<Agents>().set_said(said.into());
}

/// Walks the cards of the page, one step in a way.
fn walk(ui: &App, h: &mut Held, by: i32) {
    let a = ui.global::<Agents>();
    let ids: Vec<String> = a
        .get_groups()
        .iter()
        .chain([a.get_apart()])
        .flat_map(|g| {
            g.agents
                .iter()
                .map(|a| a.id.to_string())
                .collect::<Vec<_>>()
        })
        .collect();
    let at = h
        .agents
        .chosen
        .as_ref()
        .and_then(|c| ids.iter().position(|i| i == c));
    let next = match at {
        Some(i) => (i as i32 + by).clamp(0, ids.len() as i32 - 1) as usize,
        None => 0,
    };
    h.agents.chosen = ids.get(next).cloned();
    draw(ui, h);
}

/// What is left to do once a button is pressed and the window let go of what it holds.
enum Then {
    Stay,
    Look,
    Open(u64),
}

fn then(ui: &App, t: Then, refresh: &impl Fn()) {
    match t {
        Then::Stay => {}
        Then::Look => refresh(),
        Then::Open(n) => ui.global::<Cards>().invoke_open(format!("#{n}").into()),
    }
}

/// Does what a card's button says for its session.
fn press(ui: &App, node: &mut Node, h: &mut Held, id: &str, b: &str) -> Then {
    let a = ui.global::<Agents>();
    let Some(j) = h.agents.list.iter().find(|j| j["id"] == id).cloned() else {
        return Then::Stay;
    };
    let tie = |node: &mut Node, r: Request| node.ask(&r.text("session", id)).map(|_| ());
    let asked = match b {
        "go" => {
            go(ui, node, id);
            return Then::Stay;
        }
        "copy" => {
            let command = j["resume"].as_str().unwrap_or_default();
            if copy(command) {
                a.set_said(say("desktop-agent-copied", &[("command", command)]).into());
            }
            return Then::Stay;
        }
        "open" => {
            return j["task"]["number"].as_u64().map_or(Then::Stay, Then::Open);
        }
        "link" => {
            let here = node.ask(&Request::new("workspace.show")).ok();
            let name = here
                .as_ref()
                .and_then(|w| w["workspace"].as_str())
                .unwrap_or_default()
                .to_string();
            let folder = j["folder"].as_str().unwrap_or_default();
            node.ask(
                &Request::new("workspace.link")
                    .text("name", &name)
                    .text("folder", folder),
            )
            .map(|_| ())
        }
        "new" => {
            let title = [&j["name"], &j["project"]]
                .into_iter()
                .filter_map(J::as_str)
                .find(|s| !s.is_empty())
                .unwrap_or("Claude session");
            tie(node, Request::new("agent.tie").text("title", title))
        }
        "tie-one" => tie(
            node,
            Request::new("agent.tie").text(
                "task",
                &j["suggested"]["number"]
                    .as_u64()
                    .unwrap_or_default()
                    .to_string(),
            ),
        ),
        "tie" => {
            h.agents.tying = Some(id.into());
            a.set_typed(SharedString::new());
            tasks(ui, h, "");
            ui.set_overlay("agent-tie".into());
            return Then::Stay;
        }
        "always" => {
            let s = |k: &str| j["asks"][k].as_str().unwrap_or_default().to_string();
            h.agents.asking = Some((id.into(), J::Null, vec![]));
            a.set_title(
                say(
                    "desktop-agent-always-title",
                    &[("tool", &s("tool")), ("on", &s("on"))],
                )
                .into(),
            );
            a.set_says(say("desktop-agent-always-says", &[]).into());
            ui.set_overlay("agent-always".into());
            return Then::Stay;
        }
        "answer" => {
            let qs = j["asks"]["questions"].clone();
            let ticks = qs
                .as_array()
                .into_iter()
                .flatten()
                .map(|q| vec![false; q["options"].as_array().map_or(0, Vec::len)])
                .collect();
            let name = [&j["name"], &j["short"]]
                .into_iter()
                .filter_map(J::as_str)
                .find(|s| !s.is_empty())
                .unwrap_or_default();
            a.set_title(say("desktop-agent-answer-title", &[("name", name)]).into());
            h.agents.asking = Some((id.into(), qs, ticks));
            questions(ui, h);
            ui.set_overlay("agent-answer".into());
            return Then::Stay;
        }
        answer => node
            .ask(
                &Request::new("agent.answer")
                    .text("session", id)
                    .text("answer", answer),
            )
            .map(|_| ()),
    };
    a.set_said(asked.err().map(|no| told(&no)).unwrap_or_default().into());
    Then::Look
}

/// Wires the page's callbacks; what changes the board reads it again.
pub fn wire(
    ui: &App,
    node: Rc<RefCell<Node>>,
    held: Rc<RefCell<Held>>,
    refresh: impl Fn() + Clone + 'static,
) {
    let a = ui.global::<Agents>();
    let done = {
        let (ui, refresh) = (ui.as_weak(), refresh.clone());
        move |asked: Result<J, Refusal>| {
            let Some(ui) = ui.upgrade() else { return };
            let said = asked.err().map(|no| told(&no)).unwrap_or_default();
            ui.global::<Agents>().set_said(said.into());
            ui.set_overlay(SharedString::new());
            refresh();
        }
    };
    a.on_grouped({
        let (ui, held) = (ui.as_weak(), held.clone());
        move |by| {
            let Some(ui) = ui.upgrade() else { return };
            ui.global::<Agents>().set_by(by);
            draw(&ui, &held.borrow());
        }
    });
    a.on_chose({
        let (ui, held) = (ui.as_weak(), held.clone());
        move |id| {
            let Some(ui) = ui.upgrade() else { return };
            held.borrow_mut().agents.chosen = Some(id.into());
            draw(&ui, &held.borrow());
        }
    });
    a.on_pressed({
        let (ui, node, held, refresh) = (ui.as_weak(), node.clone(), held.clone(), refresh.clone());
        move |id: SharedString, b: SharedString| {
            let Some(ui) = ui.upgrade() else { return };
            let t = press(&ui, &mut node.borrow_mut(), &mut held.borrow_mut(), &id, &b);
            then(&ui, t, &refresh);
        }
    });
    a.on_ticked({
        let (ui, held) = (ui.as_weak(), held.clone());
        move |qi, oi| {
            let Some(ui) = ui.upgrade() else { return };
            let h = &mut *held.borrow_mut();
            let Some((_, qs, ticks)) = &mut h.agents.asking else {
                return;
            };
            let (qi, oi) = (qi.max(0) as usize, oi.max(0) as usize);
            let multi = qs[qi]["multiSelect"] == true;
            if let Some(t) = ticks.get_mut(qi) {
                for (i, on) in t.iter_mut().enumerate() {
                    *on = match (i == oi, multi) {
                        (true, true) => !*on,
                        (true, false) => true,
                        (false, multi) => multi && *on,
                    };
                }
            }
            questions(&ui, h);
        }
    });
    a.on_sent({
        let (node, held, done) = (node.clone(), held.clone(), done.clone());
        move || {
            let Some((id, qs, ticks)) = held.borrow_mut().agents.asking.take() else {
                return;
            };
            let choices: Vec<String> = qs
                .as_array()
                .into_iter()
                .flatten()
                .zip(&ticks)
                .map(|(q, t)| {
                    q["options"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .zip(t)
                        .filter(|(_, on)| **on)
                        .filter_map(|(o, _)| o["label"].as_str())
                        .collect::<Vec<_>>()
                        .join(",")
                })
                .collect();
            let choices: Vec<&str> = choices.iter().map(String::as_str).collect();
            done(
                node.borrow_mut().ask(
                    &Request::new("agent.answer")
                        .text("session", &id)
                        .list("choice", &choices),
                ),
            );
        }
    });
    a.on_always({
        let (ui, node, held, done) = (ui.as_weak(), node.clone(), held.clone(), done.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let Some((id, _, _)) = held.borrow_mut().agents.asking.take() else {
                return;
            };
            let to = format!("always-{}", ui.global::<Agents>().get_where());
            done(
                node.borrow_mut().ask(
                    &Request::new("agent.answer")
                        .text("session", &id)
                        .text("answer", &to),
                ),
            );
        }
    });
    a.on_narrowed({
        let (ui, held) = (ui.as_weak(), held.clone());
        move |t| {
            let Some(ui) = ui.upgrade() else { return };
            tasks(&ui, &held.borrow(), &t);
        }
    });
    a.on_tied({
        let (node, held, done) = (node.clone(), held.clone(), done.clone());
        move |n| {
            let Some(id) = held.borrow_mut().agents.tying.take() else {
                return;
            };
            done(
                node.borrow_mut().ask(
                    &Request::new("agent.tie")
                        .text("session", &id)
                        .text("task", &n),
                ),
            );
        }
    });
    a.on_begin({
        let (ui, node, held) = (ui.as_weak(), node.clone(), held.clone());
        move |n| {
            let Some(ui) = ui.upgrade() else { return };
            start(&ui, &mut node.borrow_mut(), &held.borrow(), n.max(0) as u64);
        }
    });
    a.on_key({
        let (ui, node, held, refresh) = (ui.as_weak(), node.clone(), held.clone(), refresh.clone());
        move |c| {
            let Some(ui) = ui.upgrade() else { return false };
            let t = {
                let h = &mut *held.borrow_mut();
                let by = match c.as_str() {
                    "left" | "up" | "h" | "k" => -1,
                    "right" | "down" | "l" | "j" => 1,
                    _ => 0,
                };
                if by != 0 {
                    walk(&ui, h, by);
                    return true;
                }
                if c == "escape" && h.agents.chosen.is_some() {
                    h.agents.chosen = None;
                    draw(&ui, h);
                    return true;
                }
                let Some(id) = h.agents.chosen.clone() else {
                    return false;
                };
                let Some(j) = h.agents.list.iter().find(|j| j["id"] == id.as_str()) else {
                    return false;
                };
                let asks_questions = j["asks"]["questions"].is_array();
                let asks = j["asks"].is_object();
                let b = match c.as_str() {
                    "return" if j["terminal"]["reachable"] == true => "go",
                    "return" | "c" => "copy",
                    "o" if j["task"].is_object() => "open",
                    "a" if asks_questions => "answer",
                    "a" if asks => "allow",
                    "d" if asks && !asks_questions => "deny",
                    _ => return false,
                };
                press(&ui, &mut node.borrow_mut(), h, &id, b)
            };
            then(&ui, t, &refresh);
            true
        }
    });
    a.on_started({
        let (ui, node, held, done) = (ui.as_weak(), node.clone(), held.clone(), done.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let Some(n) = held.borrow().screen.chosen else {
                return;
            };
            let a = ui.global::<Agents>();
            let r = Request::new("agent.start")
                .text("folder", &a.get_folder())
                .text("terminal", &a.get_terminal())
                .text("task", &n.to_string());
            let r = match !a.get_branch().is_empty() && a.get_worktree() {
                true => r.yes("worktree"),
                false => r,
            };
            done(node.borrow_mut().ask(&r));
        }
    });
}
