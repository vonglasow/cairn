//! The scenarios of features/gui.feature and window.feature, run against the window with no screen.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cairn_core::engine::Request;
use cairn_core::input::day::Day;
use cucumber::event::ScenarioFinished;
use cucumber::{World, given, then, when};
use serde_json::Value as J;
use slint::{ComponentHandle, Model};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

thread_local! {
    static RED: RefCell<BTreeSet<String>> = const { RefCell::new(BTreeSet::new()) };
}

#[derive(World, Default)]
struct Gui {
    base: Option<tempfile::TempDir>,
    folder: PathBuf,
    socket: String,
    relayed: String,
    relay: std::sync::Arc<Relay>,
    size: (f32, f32),
    ui: Option<cairn_desktop::App>,
    was: Option<(slint::LogicalPosition, slint::LogicalSize)>,
    opened: Vec<(String, f32)>,
    heights: Vec<(String, f32)>,
    today: String,
    held: Option<Rc<dyn std::any::Any>>,
    node: Option<std::process::Child>,
    named: Option<String>,
}

impl std::fmt::Debug for Gui {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Gui({})", self.folder.display())
    }
}

impl Drop for Gui {
    fn drop(&mut self) {
        if let Some(ui) = self.ui.take() {
            let _ = ui.hide();
        }
        self.held = None;
        let stopped = cairn_ipc::Line::connect(&self.socket).is_ok_and(|mut line| {
            line.ask(&cairn_ipc::ask_line(
                &Request::new("node.stop"),
                None,
                "bdd",
            ))
            .is_ok()
        });
        if let Some(mut node) = self.node.take() {
            if !stopped {
                let _ = node.kill();
            }
            let _ = node.wait();
        }
    }
}

fn binary(name: &str) -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default(); // nosemgrep: rust.lang.security.current-exe.current-exe
    exe.ancestors()
        .map(|d| d.join(name))
        .find(|b| b.is_file())
        .unwrap_or_else(|| panic!("no {name} above {exe:?}: build it with cargo build -p {name}"))
}

impl Gui {
    fn ask(&self, r: Request) -> J {
        let mut line = cairn_ipc::reach_with(&self.socket, &binary("cairn")).unwrap();
        let folder = self.folder.display().to_string();
        let said = line
            .ask(&cairn_ipc::ask_line(&r, Some(&folder), "bdd"))
            .unwrap();
        cairn_ipc::answer_of(&said).unwrap().1
    }

    fn ui(&self) -> &cairn_desktop::App {
        self.ui.as_ref().unwrap()
    }
}

#[given(regex = r#"^a Claude session "([^"]+)" holds task (\d+) and waits for me$"#)]
fn a_session(w: &mut Gui, name: String, task: u64) {
    let id = "a3f9c1d2-0000-4000-8000-000000000001";
    let sessions = home_of(w).join(".claude/sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let pid = std::process::id();
    let session = serde_json::json!({"pid": pid, "sessionId": id, "cwd": w.folder, "name": name,
        "status": "waiting", "waitingFor": "permission", "statusUpdatedAt": now, "entrypoint": "cli"});
    std::fs::write(sessions.join(format!("{pid}.json")), session.to_string()).unwrap();
    let notes = w.folder.join("notes").join("tasks").join(task.to_string());
    std::fs::create_dir_all(&notes).unwrap();
    let entry = format!("cd {}\nclaude --resume {id}\n", w.folder.display());
    std::fs::write(notes.join(format!("2026-11-29-session-{id}.md")), entry).unwrap();
}

#[given("a store of my own, somewhere that is not the default place")]
#[when("a store of my own, somewhere that is not the default place")]
#[then("a store of my own, somewhere that is not the default place")]
fn a_store(w: &mut Gui) {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let id = format!("cairn-bdd-{}-{n}", std::process::id());
    let base = tempfile::Builder::new()
        .prefix("cairn-bdd-")
        .tempdir()
        .unwrap();
    w.folder = base.path().join("board");
    w.base = Some(base);
    w.socket = format!("{id}.sock");
    spawn_node(w);
    w.relayed = format!("{id}-window.sock");
    relay(&w.relayed, &w.socket, &w.relay);
}

fn spawn_node(w: &mut Gui) {
    let home = home_of(w);
    w.node = std::process::Command::new(binary("cairn"))
        .args(["node", "--socket", &w.socket])
        .env("HOME", &home)
        .env("XDG_DATA_HOME", home.join("data"))
        .env("APPDATA", home.join("data"))
        .env("CAIRN_KEYCHAIN", home.join("keys"))
        .env("CAIRN_RELAYS", "off")
        .env_remove("CAIRN_WORKSPACE")
        .env_remove("CLAUDE_CONFIG_DIR")
        .env_remove("CAIRN_ASKS")
        .env_remove("XDG_RUNTIME_DIR")
        .spawn()
        .ok();
    while cairn_ipc::Line::connect(&w.socket).is_err() {
        let ended = w.node.as_mut().map(|n| n.try_wait());
        assert!(
            matches!(ended, Some(Ok(None))),
            "the node did not start, or stopped: {ended:?}"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// What stands between the window and the node: the edits it refuses, and how many it was asked.
#[derive(Default)]
struct Relay {
    refusing: std::sync::atomic::AtomicBool,
    edits: std::sync::atomic::AtomicUsize,
    edited: std::sync::Mutex<Vec<String>>,
}

fn relay(from: &str, to: &str, r: &std::sync::Arc<Relay>) {
    use std::sync::atomic::Ordering::SeqCst;
    let (from_, to, r) = (from.to_string(), to.to_string(), r.clone());
    std::thread::spawn(move || {
        let _ = cairn_ipc::serve(&from_, |mut line| {
            let (to, r) = (to.clone(), r.clone());
            std::thread::spawn(move || {
                let Ok(mut node) = cairn_ipc::Line::connect(&to) else {
                    return;
                };
                while let Ok(Some(msg)) = line.receive() {
                    let edit = msg["ask"]["action"] == "task.edit";
                    if edit {
                        r.edits.fetch_add(1, SeqCst);
                    }
                    let changes = edit || msg["ask"]["action"] == "task.move";
                    if changes && let Ok(mut e) = r.edited.lock() {
                        e.push(
                            msg["ask"]["args"]["number"]
                                .as_str()
                                .unwrap_or_default()
                                .to_string(),
                        );
                    }
                    let said = match changes && r.refusing.load(SeqCst) {
                        true => cairn_ipc::refusal_line(&cairn_core::refusal::Refusal::new(
                            cairn_core::refusal::Reason::StoreUnusable,
                            "that cannot be done",
                        )),
                        false => match node.ask(&msg) {
                            Ok(said) => said,
                            Err(_) => return,
                        },
                    };
                    if line.send(&said).is_err() {
                        return;
                    }
                }
            });
        });
    });
    while cairn_ipc::Line::connect(from).is_err() {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[given("the store refuses what it is asked to change")]
#[when("the store refuses what it is asked to change")]
#[then("the store refuses what it is asked to change")]
fn store_refuses(w: &mut Gui) {
    w.relay
        .refusing
        .store(true, std::sync::atomic::Ordering::SeqCst);
}

#[given(regex = r#"^the engine was asked "task edit" once$"#)]
#[when(regex = r#"^the engine was asked "task edit" once$"#)]
#[then(regex = r#"^the engine was asked "task edit" once$"#)]
fn edits_once(w: &mut Gui) {
    assert_eq!(w.relay.edits.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[given(regex = r#"^the engine was asked "task edit" for task (\d+)$"#)]
#[when(regex = r#"^the engine was asked "task edit" for task (\d+)$"#)]
#[then(regex = r#"^the engine was asked "task edit" for task (\d+)$"#)]
fn edits_task(w: &mut Gui, n: String) {
    let edited = w.relay.edited.lock().map(|e| e.clone()).unwrap_or_default();
    assert!(edited.contains(&n), "edited: {edited:?}");
}

#[given("no card is chosen")]
#[when("no card is chosen")]
#[then("no card is chosen")]
fn none_chosen(w: &mut Gui) {
    let chosen: Vec<_> = all(w, AccessibleRole::ListItem)
        .into_iter()
        .filter(|c| c.accessible_item_selected() == Some(true))
        .filter_map(|c| c.accessible_label())
        .collect();
    assert!(chosen.is_empty(), "chosen: {chosen:?}");
}

#[given(regex = r#"^the command bar reads "([^"]+)"$"#)]
#[when(regex = r#"^the command bar reads "([^"]+)"$"#)]
#[then(regex = r#"^the command bar reads "([^"]+)"$"#)]
fn command_bar_reads(w: &mut Gui, said: String) {
    assert_eq!(w.ui().get_bar_lead(), said);
}

#[given(regex = r"^the command bar is (open|shut)$")]
#[when(regex = r"^the command bar is (open|shut)$")]
#[then(regex = r"^the command bar is (open|shut)$")]
fn command_bar_is(w: &mut Gui, how: String) {
    assert_eq!(
        w.ui().get_overlay() == "palette",
        how == "open",
        "{}",
        w.ui().get_overlay()
    );
}

fn palette_rows(w: &Gui) -> Vec<(String, String)> {
    w.ui()
        .get_palette_rows()
        .iter()
        .map(|r| (r.said.to_string(), r.does.to_string()))
        .collect()
}

#[given(regex = r#"^the command bar offers the task "([^"]+)"$"#)]
#[when(regex = r#"^the command bar offers the task "([^"]+)"$"#)]
#[then(regex = r#"^the command bar offers the task "([^"]+)"$"#)]
fn command_bar_offers_task(w: &mut Gui, title: String) {
    let rows = palette_rows(w);
    assert!(
        rows.iter()
            .any(|(s, d)| d.starts_with("open:") && s.contains(&title)),
        "{rows:?}"
    );
}

#[given(regex = r#"^the command bar offers "([^"]+)" first$"#)]
#[when(regex = r#"^the command bar offers "([^"]+)" first$"#)]
#[then(regex = r#"^the command bar offers "([^"]+)" first$"#)]
fn command_bar_offers_first(w: &mut Gui, said: String) {
    let rows = palette_rows(w);
    assert!(
        rows.first().is_some_and(|(s, _)| same(s, &said)),
        "{rows:?}"
    );
}

#[given(regex = r#"^the menu offers (".*)$"#)]
#[when(regex = r#"^the menu offers (".*)$"#)]
#[then(regex = r#"^the menu offers (".*)$"#)]
fn palette_offers(w: &mut Gui, said: String) {
    let rows: Vec<String> = match w.ui().get_overlay() == "palette" {
        true => palette_rows(w).into_iter().map(|(s, _)| s).collect(),
        false => popup(w).into_iter().map(|(s, _)| s).collect(),
    };
    assert_eq!(rows, quoted(&said));
}

fn popup(w: &Gui) -> Vec<(String, ElementHandle)> {
    ElementHandle::query_descendants(&w.ui().root_element())
        .find_all()
        .into_iter()
        .filter(|e| e.type_name().is_some_and(|t| t == "MenuItem"))
        .filter_map(|e| {
            let said = ElementHandle::query_descendants(&e)
                .find_all()
                .into_iter()
                .find_map(|t| t.accessible_label().filter(|l| !l.is_empty()))?;
            Some((said.to_string(), e))
        })
        .collect()
}

#[given(regex = r#"^I click "([^"]+)" in the menu$"#)]
#[when(regex = r#"^I click "([^"]+)" in the menu$"#)]
#[then(regex = r#"^I click "([^"]+)" in the menu$"#)]
fn click_in_menu(w: &mut Gui, said: String) {
    let lines = popup(w);
    let Some((_, line)) = lines.iter().find(|(s, _)| same(s, &said)) else {
        unreachable!(
            "the menu offers {:?}",
            lines.iter().map(|l| &l.0).collect::<Vec<_>>()
        )
    };
    line.mock_single_click(PointerEventButton::Left);
}

#[given(regex = r#"^I right-click the column "([^"]+)"$"#)]
#[when(regex = r#"^I right-click the column "([^"]+)"$"#)]
#[then(regex = r#"^I right-click the column "([^"]+)"$"#)]
fn right_click_column(w: &mut Gui, name: String) {
    let lane = one(w, AccessibleRole::List, &name);
    let (at, size) = (lane.absolute_position(), lane.size());
    let position = slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height - 20.0);
    let button = PointerEventButton::Right;
    let window = w.ui().window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

#[given(regex = r#"^I added a task titled "([^"]+)" due "([^"]+)" hidden until "([^"]+)"$"#)]
fn added_hidden(w: &mut Gui, title: String, deadline: String, until: String) {
    w.ask(
        Request::new("task.new")
            .text("title", &title)
            .text("deadline", &deadline)
            .text("until", &until),
    );
}

#[when(regex = r#"^I click what waits in the column "([^"]+)"$"#)]
fn click_waits(w: &mut Gui, name: String) {
    let lane = one(w, AccessibleRole::List, &name);
    let waits = ElementHandle::query_descendants(&lane)
        .match_accessible_role(AccessibleRole::Button)
        .find_all()
        .into_iter()
        .find(|b| b.accessible_label().is_some_and(|l| l.contains("back")))
        .unwrap_or_else(|| unreachable!("nothing waits in {name:?}"));
    let (at, size) = (waits.absolute_position(), waits.size());
    clicks_at(
        w,
        slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0),
        1,
    );
}

#[then(regex = r#"^the column "([^"]+)" says "([^"]+)" waits?$"#)]
fn column_says_waits(w: &mut Gui, name: String, count: String) {
    let lane = one(w, AccessibleRole::List, &name);
    let said: Vec<String> = ElementHandle::query_descendants(&lane)
        .match_accessible_role(AccessibleRole::Button)
        .find_all()
        .iter()
        .filter_map(|b| b.accessible_label().map(|l| l.to_string()))
        .collect();
    assert!(
        said.iter()
            .any(|l| l.starts_with(&format!("{count} wait")) && l.contains("back")),
        "{said:?}"
    );
}

#[given(regex = r#"^I click the column "([^"]+)"$"#)]
#[when(regex = r#"^I click the column "([^"]+)"$"#)]
#[then(regex = r#"^I click the column "([^"]+)"$"#)]
fn click_column(w: &mut Gui, name: String) {
    let lane = one(w, AccessibleRole::List, &name);
    let (at, size) = (lane.absolute_position(), lane.size());
    clicks_at(
        w,
        slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height - 20.0),
        1,
    );
}

fn bar_keys(w: &Gui) -> Vec<ElementHandle> {
    let said: Vec<String> = w
        .ui()
        .get_bar()
        .iter()
        .map(|k| k.said.to_string())
        .collect();
    let lead = w.ui().get_bar_lead().to_string();
    all(w, AccessibleRole::Button)
        .into_iter()
        .filter(|b| {
            b.accessible_label()
                .is_some_and(|l| l == lead.as_str() || said.contains(&l.to_string()))
        })
        .filter(|b| b.absolute_position().y > w.size.1 - 40.0)
        .collect()
}

#[given("the bar's line has room to be read")]
#[when("the bar's line has room to be read")]
#[then("the bar's line has room to be read")]
fn bar_has_room(w: &mut Gui) {
    let mut spans: Vec<(f32, f32)> = bar_keys(w)
        .iter()
        .map(|k| {
            (
                k.absolute_position().x,
                k.absolute_position().x + k.size().width,
            )
        })
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!(spans.windows(2).all(|p| p[0].1 <= p[1].0), "{spans:?}");
    assert!(spans.iter().all(|s| s.1 <= w.size.0), "{spans:?}");
}

#[given("every hint of the bar is its key alone, inside the window")]
#[when("every hint of the bar is its key alone, inside the window")]
#[then("every hint of the bar is its key alone, inside the window")]
fn bar_bare(w: &mut Gui) {
    let lead = w.ui().get_bar_lead().to_string();
    for k in bar_keys(w)
        .iter()
        .filter(|k| k.accessible_label().is_some_and(|l| l != lead.as_str()))
    {
        let (x, width) = (k.absolute_position().x, k.size().width);
        assert!(
            width < 60.0 && x + width <= w.size.0,
            "{:?}: {x} {width}",
            k.accessible_label()
        );
    }
}

#[given(regex = r#"^the labels are picked under the card "([^"]+)"$"#)]
#[when(regex = r#"^the labels are picked under the card "([^"]+)"$"#)]
#[then(regex = r#"^the labels are picked under the card "([^"]+)"$"#)]
fn labels_picked(w: &mut Gui, _title: String) {
    assert_eq!(
        w.ui().global::<cairn_desktop::Form>().get_picking(),
        "label"
    );
}

#[given("it says what went wrong")]
#[when("it says what went wrong")]
#[then("it says what went wrong")]
fn says_wrong(w: &mut Gui) {
    assert!(
        w.ui().global::<cairn_desktop::Form>().get_wrong() || !w.ui().get_refused().is_empty(),
        "it says nothing went wrong"
    );
}

#[given("it says nothing went wrong")]
#[when("it says nothing went wrong")]
#[then("it says nothing went wrong")]
fn says_nothing_wrong(w: &mut Gui) {
    assert!(
        !w.ui().global::<cairn_desktop::Form>().get_wrong(),
        "it says something went wrong"
    );
}

#[given("nothing in it yet")]
#[when("nothing in it yet")]
#[then("nothing in it yet")]
fn nothing(_: &mut Gui) {}

#[given(expr = "a window of {int} by {int}")]
#[when(expr = "a window of {int} by {int}")]
#[then(expr = "a window of {int} by {int}")]
fn a_window(w: &mut Gui, width: u32, height: u32) {
    w.size = (width as f32, height as f32);
}

#[given(
    regex = r#"^I added a task titled "([^"]*)"(?: with the state "([^"]*)")?(?: with the description "([^"]*)")?$"#
)]
#[when(
    regex = r#"^I added a task titled "([^"]*)"(?: with the state "([^"]*)")?(?: with the description "([^"]*)")?$"#
)]
fn added(w: &mut Gui, title: String, state: String, description: String) {
    let mut r = Request::new("task.new").text("title", &title);
    if !state.is_empty() {
        r = r.text("column", &state);
    }
    if !description.is_empty() {
        r = r.text("desc", &description);
    }
    w.ask(r);
}

#[given("I open the window")]
#[when("I open the window")]
#[then("I open the window")]
fn open(w: &mut Gui) {
    let on = w
        .named
        .clone()
        .unwrap_or_else(|| w.folder.display().to_string());
    open_with(w, Some(on));
}

#[when("I open the window on the own board of this device")]
fn open_home(w: &mut Gui) {
    open_with(w, None);
}

fn open_with(w: &mut Gui, on: Option<String>) {
    let (ui, held) = cairn_desktop::open(on, w.relayed.clone(), Some(binary("cairn"))).unwrap();
    ui.window()
        .set_size(slint::LogicalSize::new(w.size.0, w.size.1));
    ui.set_today(w.today.clone().into());
    w.ui = Some(ui);
    w.held = Some(held);
}

#[given("the window is closed and opened again")]
#[when("the window is closed and opened again")]
#[then("the window is closed and opened again")]
fn reopen(w: &mut Gui) {
    if let Some(ui) = w.ui.take() {
        let _ = ui.hide();
    }
    w.held = None;
    open(w);
}

#[given("there are no tasks")]
#[when("there are no tasks")]
#[then("there are no tasks")]
fn no_tasks(w: &mut Gui) {
    let listed = w.ask(Request::new("task.list").yes("with-archived"));
    assert_eq!(listed["tasks"], serde_json::json!([]), "{listed}");
}

#[given(regex = r#"^I double-click the column "([^"]+)"$"#)]
#[when(regex = r#"^I double-click the column "([^"]+)"$"#)]
#[then(regex = r#"^I double-click the column "([^"]+)"$"#)]
fn double_click_column(w: &mut Gui, name: String) {
    let c = one(w, AccessibleRole::List, &name);
    let (at, size) = (c.absolute_position(), c.size());
    let foot = slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height - 20.0);
    clicks_at(w, foot, 2);
}

#[given(regex = r#"^I double-click between the cards "([^"]+)" and "([^"]+)"$"#)]
#[when(regex = r#"^I double-click between the cards "([^"]+)" and "([^"]+)"$"#)]
#[then(regex = r#"^I double-click between the cards "([^"]+)" and "([^"]+)"$"#)]
fn double_click_between(w: &mut Gui, above: String, below: String) {
    let (a, b) = (
        one(w, AccessibleRole::ListItem, &above),
        one(w, AccessibleRole::ListItem, &below),
    );
    let bottom = a.absolute_position().y + a.size().height;
    let between = slint::LogicalPosition::new(
        a.absolute_position().x + a.size().width / 2.0,
        (bottom + b.absolute_position().y) / 2.0,
    );
    clicks_at(w, between, 2);
}

#[given(regex = r#"^the bar offers "([^"]+)" under "([^"]+)"$"#)]
#[when(regex = r#"^the bar offers "([^"]+)" under "([^"]+)"$"#)]
#[then(regex = r#"^the bar offers "([^"]+)" under "([^"]+)"$"#)]
fn bar_offers(w: &mut Gui, said: String, caps: String) {
    let bar: Vec<(String, String)> = w
        .ui()
        .get_bar()
        .iter()
        .map(|k| (k.caps.to_string(), k.said.to_string()))
        .collect();
    assert!(
        bar.iter().any(|(c, s)| *c == caps && same(s, &said)),
        "{bar:?}"
    );
}

#[given(regex = r#"^the question says "([^"]+)"$"#)]
#[when(regex = r#"^the question says "([^"]+)"$"#)]
#[then(regex = r#"^the question says "([^"]+)"$"#)]
fn question_says(w: &mut Gui, said: String) {
    let says = w.ui().get_ask_says();
    assert!(says.contains(said.as_str()), "{says}");
}

#[given(regex = r#"^the board says nothing of "([^"]+)"$"#)]
#[when(regex = r#"^the board says nothing of "([^"]+)"$"#)]
#[then(regex = r#"^the board says nothing of "([^"]+)"$"#)]
fn board_silent(w: &mut Gui, title: String) {
    looks_again(w);
    assert!(labelled(w, &title).is_none(), "the board says {title}");
}

#[given("the question says nothing of how to answer it")]
#[when("the question says nothing of how to answer it")]
#[then("the question says nothing of how to answer it")]
fn question_says_no_keys(w: &mut Gui) {
    let says = w.ui().get_ask_says().to_lowercase();
    for k in ["⏎", "esc", "enter", "press"] {
        assert!(!says.contains(k), "{says}");
    }
}

#[given("the window asks to pick up the task left unsaved")]
#[when("the window asks to pick up the task left unsaved")]
#[then("the window asks to pick up the task left unsaved")]
fn asks_draft(w: &mut Gui) {
    assert_eq!(w.ui().get_overlay(), "ask");
    assert!(
        labelled(w, "Pick it up").is_some(),
        "nothing reads Pick it up"
    );
}

fn quoted(said: &str) -> Vec<String> {
    said.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

fn columns(w: &Gui) -> Vec<(f32, f32, String)> {
    let mut found: Vec<_> = i_slint_backend_testing::ElementHandle::query_descendants(
        &i_slint_backend_testing::ElementRoot::root_element(w.ui()),
    )
    .match_accessible_role(i_slint_backend_testing::AccessibleRole::List)
    .find_all()
    .into_iter()
    .filter_map(|e| {
        let at = e.absolute_position();
        Some((at.y, at.x, e.accessible_label()?.to_string()))
    })
    .collect();
    found.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    found
}

#[given(regex = r"^the columns read (.*)$")]
#[when(regex = r"^the columns read (.*)$")]
#[then(regex = r"^the columns read (.*)$")]
fn the_columns_read(w: &mut Gui, said: String) {
    let want = quoted(&said);
    let top: Vec<String> = columns(w)
        .into_iter()
        .map(|c| c.2)
        .take(want.len())
        .collect();
    assert_eq!(top, want);
}

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementRoot};
use slint::platform::{Key, PointerEventButton, WindowEvent};

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

fn all(w: &Gui, role: AccessibleRole) -> Vec<ElementHandle> {
    ElementHandle::query_descendants(&w.ui().root_element())
        .match_accessible_role(role)
        .find_all()
}

fn one(w: &Gui, role: AccessibleRole, label: &str) -> ElementHandle {
    all(w, role)
        .into_iter()
        .find(|e| e.accessible_label().is_some_and(|l| same(&l, label)))
        .unwrap_or_else(|| unreachable!("no {role:?} reads {label:?}"))
}

fn press_at(w: &Gui, e: &ElementHandle, clicks: usize) {
    clicks_at(w, centre(e), clicks);
}

fn clicks_at(w: &Gui, position: slint::LogicalPosition, clicks: usize) {
    let window = w.ui().window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    for _ in 0..clicks {
        let button = PointerEventButton::Left;
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
    }
}

fn key_of(name: &str) -> slint::SharedString {
    match name {
        "enter" => Key::Return.into(),
        "esc" => Key::Escape.into(),
        "backspace" => Key::Backspace.into(),
        "delete-forward" => Key::Delete.into(),
        "tab" => Key::Tab.into(),
        "space" => " ".into(),
        "up" => Key::UpArrow.into(),
        "down" => Key::DownArrow.into(),
        "left" => Key::LeftArrow.into(),
        "right" => Key::RightArrow.into(),
        "home" => Key::Home.into(),
        "end" => Key::End.into(),
        "cmd" => Key::Control.into(),
        "ctrl" => Key::Meta.into(),
        "shift" => Key::Shift.into(),
        "alt" => Key::Alt.into(),
        other => other.into(),
    }
}

fn stroke(w: &Gui, text: slint::SharedString) {
    let window = w.ui().window();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
}

#[given(regex = r#"^I press "([^"]+)"$"#)]
#[when(regex = r#"^I press "([^"]+)"$"#)]
#[then(regex = r#"^I press "([^"]+)"$"#)]
fn press(w: &mut Gui, chord: String) {
    let parts: Vec<&str> = if chord == "+" {
        vec!["+"]
    } else {
        chord.split('+').collect()
    };
    let (last, held) = parts.split_last().unwrap_or((&"", &[]));
    let window = w.ui().window();
    for m in held {
        window.dispatch_event(WindowEvent::KeyPressed { text: key_of(m) });
    }
    let shifted = held.contains(&"shift") && last.chars().count() == 1;
    let k = if shifted {
        last.to_uppercase()
    } else {
        last.to_string()
    };
    stroke(w, key_of(&k));
    for m in held.iter().rev() {
        w.ui()
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text: key_of(m) });
    }
}

#[given(regex = r#"^I type "([^"]*)"$"#)]
#[when(regex = r#"^I type "([^"]*)"$"#)]
#[then(regex = r#"^I type "([^"]*)"$"#)]
fn type_text(w: &mut Gui, text: String) {
    for c in text.chars() {
        stroke(w, c.to_string().into());
    }
}

#[given(regex = r#"^I click the card "([^"]+)"(?: on the time page)?$"#)]
#[when(regex = r#"^I click the card "([^"]+)"(?: on the time page)?$"#)]
#[then(regex = r#"^I click the card "([^"]+)"(?: on the time page)?$"#)]
fn click_card(w: &mut Gui, title: String) {
    let card = one(w, AccessibleRole::ListItem, &title);
    press_at(w, &card, 1);
}

#[given(regex = r#"^I double-click the card "([^"]+)"$"#)]
#[when(regex = r#"^I double-click the card "([^"]+)"$"#)]
#[then(regex = r#"^I double-click the card "([^"]+)"$"#)]
fn double_click_card(w: &mut Gui, title: String) {
    let card = one(w, AccessibleRole::ListItem, &title);
    press_at(w, &card, 2);
}

#[given(regex = r#"^I rest the pointer on the card "([^"]+)"$"#)]
#[when(regex = r#"^I rest the pointer on the card "([^"]+)"$"#)]
#[then(regex = r#"^I rest the pointer on the card "([^"]+)"$"#)]
fn rest_on_card(w: &mut Gui, title: String) {
    let position = centre(&one(w, AccessibleRole::ListItem, &title));
    w.ui()
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    slint::platform::update_timers_and_animations();
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
    slint::platform::update_timers_and_animations();
}

#[given(regex = r#"^the tip of "([^"]+)" stands clear of its card$"#)]
#[when(regex = r#"^the tip of "([^"]+)" stands clear of its card$"#)]
#[then(regex = r#"^the tip of "([^"]+)" stands clear of its card$"#)]
fn tip_clear(w: &mut Gui, title: String) {
    let card = one(w, AccessibleRole::ListItem, &title);
    let tip = all(w, AccessibleRole::Text)
        .into_iter()
        .find(|t| {
            t.accessible_label()
                .is_some_and(|l| l.ends_with(&format!(" {title}")))
        })
        .unwrap_or_else(|| unreachable!("no tip for {title:?}"));
    let (c, cs, t, ts) = (
        card.absolute_position(),
        card.size(),
        tip.absolute_position(),
        tip.size(),
    );
    let apart = t.y >= c.y + cs.height
        || t.y + ts.height <= c.y
        || t.x >= c.x + cs.width
        || t.x + ts.width <= c.x;
    assert!(apart, "tip {t:?} {ts:?} over card {c:?} {cs:?}");
}

#[then(regex = r#"^the tip says "([^"]+)" under "([^"]+)"$"#)]
fn tip_says(w: &mut Gui, said: String, key: String) {
    let rows: Vec<(String, String)> = w
        .ui()
        .global::<cairn_desktop::Cards>()
        .get_tip()
        .iter()
        .map(|t| (t.key.to_string(), t.said.to_string()))
        .collect();
    assert!(rows.contains(&(key, said)), "{rows:?}");
}

#[then(regex = r#"^the window says "([^"]+)"$"#)]
fn window_says(w: &mut Gui, said: String) {
    let texts: Vec<String> = all(w, AccessibleRole::Text)
        .iter()
        .filter_map(|t| t.accessible_label().map(|l| l.to_string()))
        .collect();
    assert!(texts.iter().any(|t| t.contains(&said)), "{texts:?}");
}

#[given(regex = r"^task (\d+) is in focus$")]
fn in_focus(w: &mut Gui, n: u64) {
    w.ask(Request::new("task.focus").text("number", &n.to_string()));
}

#[then(regex = r"^task (\d+) is in focus$")]
fn is_in_focus(w: &mut Gui, n: u64) {
    let held = w.ask(Request::new("task.focus"))["in_focus"].clone();
    assert!(
        held.as_array().is_some_and(|a| a.iter().any(|x| x == n)),
        "in focus: {held}"
    );
}

#[given(regex = r#"^the engine was asked "task (focus|unfocus)" for task (\d+)$"#)]
#[when(regex = r#"^the engine was asked "task (focus|unfocus)" for task (\d+)$"#)]
#[then(regex = r#"^the engine was asked "task (focus|unfocus)" for task (\d+)$"#)]
fn asked_focus(w: &mut Gui, act: String, n: u64) {
    let held = w.ask(Request::new("task.focus"))["in_focus"].clone();
    let has = held.as_array().is_some_and(|a| a.iter().any(|x| x == n));
    assert_eq!(has, act == "focus", "in focus: {held}");
}

#[given(regex = r#"^the card "([^"]+)" is drawn whole$"#)]
#[when(regex = r#"^the card "([^"]+)" is drawn whole$"#)]
#[then(regex = r#"^the card "([^"]+)" is drawn whole$"#)]
fn drawn_whole(w: &mut Gui, title: String) {
    let size = one(w, AccessibleRole::ListItem, &title).size();
    assert!(
        size.width >= 120.0 && size.height >= 40.0,
        "{title}: {size:?}"
    );
}

fn tags(w: &Gui, name: &str) -> Vec<ElementHandle> {
    all(w, AccessibleRole::Text)
        .into_iter()
        .filter(|t| t.accessible_label().is_some_and(|l| l == name))
        .collect()
}

fn a_label(t: &ElementHandle) -> bool {
    let size = t.size();
    (size.height - 20.0).abs() < 1.0 && size.width < 120.0
}

#[given(regex = r#"^the (pill|switcher) shows "([^"]+)" as a label$"#)]
#[when(regex = r#"^the (pill|switcher) shows "([^"]+)" as a label$"#)]
#[then(regex = r#"^the (pill|switcher) shows "([^"]+)" as a label$"#)]
fn shows_label(w: &mut Gui, place: String, name: String) {
    let mut found = tags(w, &name);
    found.sort_by(|a, b| a.absolute_position().y.total_cmp(&b.absolute_position().y));
    let at: Vec<_> = found
        .iter()
        .map(|t| (t.absolute_position(), t.size()))
        .collect();
    let wanted: Vec<_> = match place.as_str() {
        "pill" => found.iter().take(1).collect(),
        _ => found.iter().skip(1).collect(),
    };
    assert!(!wanted.is_empty(), "no {name} in the {place}: {at:?}");
    assert!(
        wanted.iter().all(|t| a_label(t)),
        "{name} is no label in the {place}: {at:?}"
    );
}

#[given(regex = r#"^I click the pill of the workspace "([^"]+)"$"#)]
#[when(regex = r#"^I click the pill of the workspace "([^"]+)"$"#)]
#[then(regex = r#"^I click the pill of the workspace "([^"]+)"$"#)]
fn click_pill(w: &mut Gui, name: String) {
    let pill = tags(w, &name)
        .into_iter()
        .next()
        .unwrap_or_else(|| unreachable!("no pill {name}"));
    press_at(w, &pill, 1);
}

fn marked(within: &ElementHandle) -> bool {
    ElementHandle::query_descendants(within)
        .match_accessible_role(AccessibleRole::Image)
        .find_all()
        .iter()
        .any(|m| m.accessible_label().is_some_and(|l| l == "in focus"))
}

#[then(regex = r#"^the card "([^"]+)" wears (the|no) focus mark$"#)]
fn wears_mark(w: &mut Gui, title: String, which: String) {
    let card = one(w, AccessibleRole::ListItem, &title);
    assert_eq!(marked(&card), which == "the", "{title}");
}

#[then(regex = r#"^the head of the form says (?:"([^"]+)"|nothing of the focus)$"#)]
fn head_says(w: &mut Gui, said: String) {
    let f = panel(w).unwrap_or_else(|| unreachable!("no form"));
    let top = f.absolute_position().y + 60.0;
    let word = if said.is_empty() {
        "In focus"
    } else {
        said.as_str()
    };
    let found = ElementHandle::query_descendants(&f)
        .match_accessible_role(AccessibleRole::Text)
        .find_all()
        .iter()
        .any(|t| t.absolute_position().y < top && t.accessible_label().is_some_and(|l| l == word));
    assert_eq!(found, !said.is_empty(), "the head of the form");
}

#[then(regex = r#"^"([^"]+)" stands level with the title "([^"]+)", no wider than its words$"#)]
fn level_with(w: &mut Gui, said: String, title: String) {
    let f = panel(w).unwrap_or_else(|| unreachable!("no form"));
    let texts = ElementHandle::query_descendants(&f)
        .match_accessible_role(AccessibleRole::Text)
        .find_all();
    let find = |s: &str| {
        texts
            .iter()
            .find(|t| t.accessible_label().is_some_and(|l| l == s))
            .cloned()
            .unwrap_or_else(|| unreachable!("no {s:?} in the form"))
    };
    let (p, t) = (find(&said), find(&title));
    let mid = |e: &ElementHandle| e.absolute_position().y + e.size().height / 2.0;
    assert!(
        (mid(&p) - mid(&t)).abs() <= 2.0,
        "{said} at {}, the title at {}",
        mid(&p),
        mid(&t)
    );
    assert!(p.size().width < 100.0, "{said} is {} wide", p.size().width);
}

#[given(regex = r#"^I click the tab "([^"]+)"$"#)]
#[when(regex = r#"^I click the tab "([^"]+)"$"#)]
#[then(regex = r#"^I click the tab "([^"]+)"$"#)]
fn click_tab(w: &mut Gui, name: String) {
    let tab = one(w, AccessibleRole::Tab, &name);
    press_at(w, &tab, 1);
}

#[given(regex = r#"^the pages turned off are "([^"]+)"$"#)]
#[when(regex = r#"^the pages turned off are "([^"]+)"$"#)]
#[then(regex = r#"^the pages turned off are "([^"]+)"$"#)]
fn pages_off(w: &mut Gui, pages: String) {
    for page in pages.split(',').map(str::trim) {
        let value = if page == "time" { "off" } else { "false" };
        w.ask(
            Request::new("config.set")
                .text("key", &format!("pages.{page}"))
                .text("value", value),
        );
    }
}

#[given("the window says every page is turned off")]
#[when("the window says every page is turned off")]
#[then("the window says every page is turned off")]
fn says_no_page(w: &mut Gui) {
    let said = cairn_text::message("desktop-pages-none", &[]).unwrap_or_default();
    assert!(labelled(w, &said).is_some(), "nothing says {said:?}");
}

#[given("I click the offer to open the settings")]
#[when("I click the offer to open the settings")]
#[then("I click the offer to open the settings")]
fn offer_settings(w: &mut Gui) {
    let said = cairn_text::message("desktop-pages-none-settings", &[]).unwrap_or_default();
    let offer = labelled(w, &said).unwrap_or_else(|| unreachable!("no offer {said:?}"));
    press_at(w, &offer, 1);
}

#[given(regex = r#"^the window is on the page "([^"]+)"$"#)]
#[when(regex = r#"^the window is on the page "([^"]+)"$"#)]
#[then(regex = r#"^the window is on the page "([^"]+)"$"#)]
fn on_the_page(w: &mut Gui, name: String) {
    the_tab_is(w, name);
}

fn shown_labels(w: &Gui) -> Vec<String> {
    ElementHandle::query_descendants(&w.ui().root_element())
        .find_all()
        .into_iter()
        .filter(|e| e.size().width > 0.0)
        .filter_map(|e| e.accessible_label().map(|l| l.to_string()))
        .collect()
}

fn menu_bar(w: &mut Gui) -> Vec<String> {
    let before = shown_labels(w);
    let cairn = cairn_text::message("desktop-menu-bar", &[]).unwrap_or_default();
    if let Some(m) = labelled(w, &cairn) {
        press_at(w, &m, 1);
    }
    shown_labels(w)
        .into_iter()
        .filter(|l| !before.contains(l))
        .collect()
}

#[given(regex = r#"^the menu bar offers "([^"]+)"$"#)]
#[when(regex = r#"^the menu bar offers "([^"]+)"$"#)]
#[then(regex = r#"^the menu bar offers "([^"]+)"$"#)]
fn menu_offers(w: &mut Gui, item: String) {
    let items = menu_bar(w);
    press(w, "esc".into());
    assert!(
        items.iter().any(|i| same(i, &item)),
        "the menu bar offers {items:?}"
    );
}

#[given(regex = r#"^the menu bar offers no (".*")$"#)]
#[when(regex = r#"^the menu bar offers no (".*")$"#)]
#[then(regex = r#"^the menu bar offers no (".*")$"#)]
fn menu_offers_none(w: &mut Gui, list: String) {
    let items = menu_bar(w);
    press(w, "esc".into());
    for item in quoted(&list) {
        assert!(
            !items.iter().any(|i| same(i, &item)),
            "the menu bar offers {items:?}"
        );
    }
}

#[given(regex = r#"^I pick "([^"]+)" (?:in|from) the menu bar$"#)]
#[when(regex = r#"^I pick "([^"]+)" (?:in|from) the menu bar$"#)]
#[then(regex = r#"^I pick "([^"]+)" (?:in|from) the menu bar$"#)]
fn pick_from_menu(w: &mut Gui, item: String) {
    menu_bar(w);
    match popup(w).into_iter().find(|(s, _)| same(s, &item)) {
        Some((_, line)) => line.mock_single_click(PointerEventButton::Left),
        None => press(w, "esc".into()),
    }
}

#[given(regex = r#"^the card "([^"]+)" is whole in the window$"#)]
#[when(regex = r#"^the card "([^"]+)" is whole in the window$"#)]
#[then(regex = r#"^the card "([^"]+)" is whole in the window$"#)]
fn whole_in_window(w: &mut Gui, title: String) {
    let card = one(w, AccessibleRole::ListItem, &title);
    let (at, size) = (card.absolute_position(), card.size());
    let (wide, tall) = w.size;
    assert!(
        size.width >= 120.0
            && size.height >= 40.0
            && at.x >= 0.0
            && at.y >= 0.0
            && at.x + size.width <= wide
            && at.y + size.height <= tall,
        "{title}: {at:?} {size:?} in {wide} by {tall}"
    );
}

#[given(regex = r#"^(\d+) agents of other workspaces are working$"#)]
fn agents_elsewhere(w: &mut Gui, count: u32) {
    for i in 0..count {
        w.ask(
            Request::new("agent.report")
                .text("session", &format!("elsewhere-{i}"))
                .text("state", "working")
                .text("agent", "codex"),
        );
    }
}

#[then("every card is whole across the window")]
fn cards_across(w: &mut Gui) {
    let wide = w.size.0;
    let cards = ElementHandle::query_descendants(&w.ui().root_element())
        .match_accessible_role(AccessibleRole::ListItem)
        .find_all();
    assert!(!cards.is_empty());
    for c in cards {
        let (x, width) = (c.absolute_position().x, c.size().width);
        assert!(
            x >= 0.0 && x + width <= wide,
            "{:?}: {x} + {width} in {wide}",
            c.accessible_label()
        );
    }
}

#[then("on each page, nothing passes the side of the window")]
fn nothing_passes(w: &mut Gui) {
    let wide = w.size.0;
    let tabs = ["TASKS", "OBJECTIVES", "TIME", "AGENTS"].map(String::from);
    for tab in tabs {
        click_tab(w, tab.clone());
        let out: Vec<String> = ElementHandle::query_descendants(&w.ui().root_element())
            .find_all()
            .into_iter()
            .filter(|e| e.size().width > 0.0 && e.accessible_role().is_some())
            .filter(|e| {
                let x = e.absolute_position().x;
                x < -0.5 || x + e.size().width > wide + 0.5
            })
            .map(|e| {
                let (x, width) = (e.absolute_position().x, e.size().width);
                format!("{:?} {:?} {x}+{width}", e.type_name(), e.accessible_label())
            })
            .collect();
        assert!(out.is_empty(), "{tab} at {wide}: {out:?}");
    }
}

fn desktop_entry(w: &Gui, name: &str) -> PathBuf {
    w.folder
        .join("data")
        .join("applications")
        .join(format!("{name}.desktop"))
}

#[given(
    regex = r#"^a desktop entry "([^"]+)" written by somebody else, showing the icon "([^"]+)"$"#
)]
#[when(
    regex = r#"^a desktop entry "([^"]+)" written by somebody else, showing the icon "([^"]+)"$"#
)]
#[then(
    regex = r#"^a desktop entry "([^"]+)" written by somebody else, showing the icon "([^"]+)"$"#
)]
fn entry_of_others(w: &mut Gui, name: String, icon: String) {
    let path = desktop_entry(w, &name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(
        path,
        format!("[Desktop Entry]\nName=Cairn\nIcon={icon}\nExec=cairn gui\n"),
    )
    .unwrap();
}

#[given("the window opens on a Linux desktop")]
#[when("the window opens on a Linux desktop")]
#[then("the window opens on a Linux desktop")]
fn opens_on_linux(w: &mut Gui) {
    reopen(w);
    let data = w.folder.join("data").display().to_string();
    cairn_desktop::settling(w.ui(), &data, "/opt/cairn/cairn");
}

#[given(regex = r#"^somebody changes the desktop entry "([^"]+)"$"#)]
#[when(regex = r#"^somebody changes the desktop entry "([^"]+)"$"#)]
#[then(regex = r#"^somebody changes the desktop entry "([^"]+)"$"#)]
fn entry_changed(w: &mut Gui, name: String) {
    let path = desktop_entry(w, &name);
    let was = std::fs::read_to_string(&path).unwrap();
    std::fs::write(path, format!("{was}Comment=My tasks\n")).unwrap();
}

#[given(regex = r#"^the desktop entry "([^"]+)" (?:still shows|names) the icon "([^"]+)"$"#)]
#[when(regex = r#"^the desktop entry "([^"]+)" (?:still shows|names) the icon "([^"]+)"$"#)]
#[then(regex = r#"^the desktop entry "([^"]+)" (?:still shows|names) the icon "([^"]+)"$"#)]
fn entry_icon(w: &mut Gui, name: String, icon: String) {
    let said = std::fs::read_to_string(desktop_entry(w, &name)).unwrap();
    assert!(said.contains(&format!("Icon={icon}\n")), "{said}");
    if icon == "cairn" {
        assert!(said.contains("StartupWMClass=cairn\n"), "{said}");
    }
}

#[given(regex = r#"^the tab is "([^"]+)"$"#)]
#[when(regex = r#"^the tab is "([^"]+)"$"#)]
#[then(regex = r#"^the tab is "([^"]+)"$"#)]
fn the_tab_is(w: &mut Gui, name: String) {
    assert!(one(w, AccessibleRole::Tab, &name).accessible_item_selected() == Some(true));
}

fn inside(column: &ElementHandle, card: &ElementHandle) -> bool {
    let (c, s, p) = (
        column.absolute_position(),
        column.size(),
        card.absolute_position(),
    );
    p.x >= c.x && p.x < c.x + s.width && p.y >= c.y && p.y < c.y + s.height
}

fn carries(w: &Gui, column: &str, title: &str) -> bool {
    let column = one(w, AccessibleRole::List, column);
    all(w, AccessibleRole::ListItem)
        .iter()
        .any(|c| c.accessible_label().is_some_and(|l| same(&l, title)) && inside(&column, c))
}

#[given(regex = r#"^"([^"]+)" carries "([^"]+)"$"#)]
#[when(regex = r#"^"([^"]+)" carries "([^"]+)"$"#)]
#[then(regex = r#"^"([^"]+)" carries "([^"]+)"$"#)]
fn column_carries(w: &mut Gui, column: String, title: String) {
    assert!(
        carries(w, &column, &title),
        "{column} does not carry {title}"
    );
}

#[given(regex = r#"^"([^"]+)" does not carry "([^"]+)"$"#)]
#[when(regex = r#"^"([^"]+)" does not carry "([^"]+)"$"#)]
#[then(regex = r#"^"([^"]+)" does not carry "([^"]+)"$"#)]
fn column_does_not_carry(w: &mut Gui, column: String, title: String) {
    assert!(!carries(w, &column, &title), "{column} carries {title}");
}

#[given("the window is on the form")]
#[when("the window is on the form")]
#[then("the window is on the form")]
fn on_the_form(w: &mut Gui) {
    assert!(
        !all(w, AccessibleRole::Tab)
            .iter()
            .all(|t| t.accessible_label().is_none_or(|l| !same(&l, "Details")))
    );
}

#[given("the window is on the board")]
#[when("the window is on the board")]
#[then("the window is on the board")]
fn on_the_board(w: &mut Gui) {
    assert_eq!(w.ui().get_overlay(), "", "a panel is open");
    assert!(!seeking(w), "the search box is open");
    assert!(
        all(w, AccessibleRole::Tab)
            .iter()
            .all(|t| t.accessible_label().is_none_or(|l| !same(&l, "Details")))
    );
}

#[then(regex = r#"^"([^"]+)" is open to be edited$"#)]
fn open_to_edit(w: &mut Gui, title: String) {
    on_the_form(w);
    assert_eq!(w.ui().global::<cairn_desktop::Form>().get_title(), title);
}

#[when(regex = r#"^I double-click "([^"]+)" in the month's day "([^"]+)"$"#)]
fn double_click_in_day(w: &mut Gui, title: String, day: String) {
    let cell = one(w, AccessibleRole::Button, &day);
    let (at, size) = (cell.absolute_position(), cell.size());
    let line = ElementHandle::query_descendants(&cell)
        .match_predicate(move |e| e.accessible_label().is_some_and(|l| l.starts_with(&title)))
        .find_first()
        .unwrap_or_else(|| unreachable!("the day {day} at {at:?} {size:?} holds no such line"));
    press_at(w, &line, 2);
}

#[then(regex = r#"^the month's day "([^"]+)" shows "([^"]+)"$"#)]
fn day_shows(w: &mut Gui, day: String, title: String) {
    let cell = one(w, AccessibleRole::Button, &day);
    let found = ElementHandle::query_descendants(&cell)
        .match_predicate(move |e| e.accessible_label().is_some_and(|l| l == title))
        .find_first();
    assert!(found.is_some(), "the day {day} shows no such line");
}

#[then(regex = r#"^every card in "([^"]+)" is the same height$"#)]
fn cards_same_height(w: &mut Gui, column: String) {
    let lane = one(w, AccessibleRole::List, &column);
    let heights: Vec<f32> = ElementHandle::query_descendants(&lane)
        .match_accessible_role(AccessibleRole::ListItem)
        .find_all()
        .iter()
        .map(|c| c.size().height)
        .collect();
    assert!(
        heights.len() > 1 && heights.iter().all(|h| *h == heights[0]),
        "{heights:?}"
    );
}

fn head(w: &Gui, column: &str) -> (ElementHandle, ElementHandle, ElementHandle) {
    let lane = one(w, AccessibleRole::List, column);
    let texts = ElementHandle::query_descendants(&lane)
        .match_accessible_role(AccessibleRole::Text)
        .find_all();
    let mut texts = texts.into_iter();
    match (texts.next(), texts.next()) {
        (Some(name), Some(count)) => (lane, name, count),
        _ => unreachable!("the head of {column:?} reads nothing"),
    }
}

#[then(regex = r#"^the column heads read ("[^"]+"(?:, "[^"]+")*)$"#)]
fn column_heads(w: &mut Gui, said: String) {
    for h in quoted(&said) {
        let (name, count) = h.rsplit_once(' ').unwrap_or_default();
        let (_, n, c) = head(w, name);
        let read = format!(
            "{} {}",
            n.accessible_label().unwrap_or_default(),
            c.accessible_label().unwrap_or_default()
        );
        assert!(
            same(&read, &h),
            "the head reads {read:?}, not {name} {count}"
        );
    }
}

fn heads(w: &Gui) -> Vec<(ElementHandle, ElementHandle, ElementHandle)> {
    all(w, AccessibleRole::List)
        .into_iter()
        .filter_map(|l| l.accessible_label())
        .filter(|l| !l.is_empty())
        .map(|l| head(w, &l))
        .collect()
}

#[then("every column's name stands at the left of its head")]
fn names_left(w: &mut Gui) {
    for (lane, name, count) in heads(w) {
        let (l, n, c) = (
            lane.absolute_position().x,
            name.absolute_position().x,
            count.absolute_position().x,
        );
        assert!(
            n - l < 20.0 && n < c,
            "{:?}: lane {l}, name {n}, count {c}",
            lane.accessible_label()
        );
    }
}

#[then("every column's name stands clear of the edge above it")]
fn names_clear(w: &mut Gui) {
    for (lane, name, _) in heads(w) {
        let gap = name.absolute_position().y - lane.absolute_position().y;
        assert!(gap >= 4.0, "{:?}: {gap}", lane.accessible_label());
    }
}

#[given(regex = r"^the form is open on task (\d+)$")]
#[when(regex = r"^the form is open on task (\d+)$")]
#[then(regex = r"^the form is open on task (\d+)$")]
fn form_open_on(w: &mut Gui, n: u64) {
    on_the_form(w);
    let said = format!("#{n}");
    let found = ElementHandle::query_descendants(&w.ui().root_element())
        .match_accessible_label(said.clone())
        .find_first();
    assert!(found.is_some(), "no {said} on the form");
}

#[given(regex = r#"^I added an objective titled "([^"]+)"(?: under objective (\d+))?$"#)]
#[when(regex = r#"^I added an objective titled "([^"]+)"(?: under objective (\d+))?$"#)]
#[then(regex = r#"^I added an objective titled "([^"]+)"(?: under objective (\d+))?$"#)]
fn added_objective(w: &mut Gui, title: String, parent: String) {
    let mut r = Request::new("objective.new").text("title", &title);
    if !parent.is_empty() {
        r = r.text("parent", &parent);
    }
    w.ask(r);
}

#[given(regex = r#"^(?:I added|somebody else adds) the step "([^"]+)" to task (\d+)$"#)]
#[when(regex = r#"^(?:I added|somebody else adds) the step "([^"]+)" to task (\d+)$"#)]
#[then(regex = r#"^(?:I added|somebody else adds) the step "([^"]+)" to task (\d+)$"#)]
fn added_step(w: &mut Gui, title: String, n: String) {
    w.ask(
        Request::new("step.new")
            .text("number", &n)
            .text("title", &title),
    );
}

#[given("I click the panel's cross")]
#[when("I click the panel's cross")]
#[then("I click the panel's cross")]
fn click_cross(w: &mut Gui) {
    let cross = one(w, AccessibleRole::Button, "Close");
    press_at(w, &cross, 1);
}

#[given(regex = r#"^the keyboard says "([^"]+)" as both a key and as text$"#)]
#[when(regex = r#"^the keyboard says "([^"]+)" as both a key and as text$"#)]
#[then(regex = r#"^the keyboard says "([^"]+)" as both a key and as text$"#)]
fn key_and_text(w: &mut Gui, said: String) {
    stroke(w, said.into());
}

#[given("the window looks again")]
#[when("the window looks again")]
#[then("the window looks again")]
fn looks(w: &mut Gui) {
    looks_again(w);
}

#[given(regex = r"^it was worked on (\d+) times$")]
#[when(regex = r"^it was worked on (\d+) times$")]
#[then(regex = r"^it was worked on (\d+) times$")]
fn worked_on(w: &mut Gui, times: usize) {
    let listed = w.ask(Request::new("task.list"));
    let n = listed["tasks"]
        .as_array()
        .and_then(|t| t.iter().filter_map(|t| t["number"].as_u64()).max())
        .unwrap_or_else(|| unreachable!("nothing has been added to work on"));
    for i in 0..times {
        w.ask(
            Request::new("task.edit")
                .text("number", &n.to_string())
                .text("column", ["todo", "current", "backlog"][i % 3]),
        );
    }
}

#[given(regex = r"^the trace begins with the last thing done to task (\d+)$")]
#[when(regex = r"^the trace begins with the last thing done to task (\d+)$")]
#[then(regex = r"^the trace begins with the last thing done to task (\d+)$")]
fn trace_begins(w: &mut Gui, n: String) {
    let acts = w.ask(Request::new("trace.show").text("number", &n));
    let last = acts["acts"]
        .as_array()
        .and_then(|a| a.last())
        .cloned()
        .unwrap_or_default();
    let shown = w.ui().global::<cairn_desktop::Form>().get_trace();
    let first = shown.lines().next().unwrap_or_default();
    let what = last["became"]
        .as_str()
        .or(last["title"].as_str())
        .unwrap_or_default();
    assert!(
        first.contains(what),
        "the trace begins {first:?}, the last thing done was {last}"
    );
}

fn labelled(w: &Gui, label: &str) -> Option<ElementHandle> {
    ElementHandle::query_descendants(&w.ui().root_element())
        .match_predicate({
            let label = label.to_string();
            move |e| e.accessible_label().is_some_and(|l| same(&l, &label))
        })
        .find_all()
        .into_iter()
        .rev()
        .find(|e| e.size().width > 0.0)
}

#[given(regex = r#"^I (?:choose|click) "([^"]+)"$"#)]
#[when(regex = r#"^I (?:choose|click) "([^"]+)"$"#)]
#[then(regex = r#"^I (?:choose|click) "([^"]+)"$"#)]
fn choose(w: &mut Gui, label: String) {
    let e = labelled(w, &label).unwrap_or_else(|| unreachable!("nothing reads {label:?}"));
    press_at(w, &e, 1);
}

#[given(regex = r#"^I click the objective "([^"]+)"$"#)]
#[when(regex = r#"^I click the objective "([^"]+)"$"#)]
#[then(regex = r#"^I click the objective "([^"]+)"$"#)]
fn click_objective(w: &mut Gui, title: String) {
    let row = objective_row(w, &title);
    press_at(w, &row, 1);
}

#[given(regex = r#"^I added a task titled "([^"]+)" coming back "([^"]+)"$"#)]
#[when(regex = r#"^I added a task titled "([^"]+)" coming back "([^"]+)"$"#)]
#[then(regex = r#"^I added a task titled "([^"]+)" coming back "([^"]+)"$"#)]
fn added_coming_back(w: &mut Gui, title: String, every: String) {
    w.ask(
        Request::new("task.new")
            .text("title", &title)
            .text("every", &every),
    );
}

#[given(regex = r#"^I added a task titled "([^"]+)" coming back "([^"]+)" from "([^"]+)"$"#)]
#[when(regex = r#"^I added a task titled "([^"]+)" coming back "([^"]+)" from "([^"]+)"$"#)]
#[then(regex = r#"^I added a task titled "([^"]+)" coming back "([^"]+)" from "([^"]+)"$"#)]
fn added_coming_back_from(w: &mut Gui, title: String, every: String, from: String) {
    w.ask(
        Request::new("task.new")
            .text("title", &title)
            .text("every", &every)
            .text("from", &from),
    );
}

#[given(regex = r#"^the trace says "([^"]+)"$"#)]
#[when(regex = r#"^the trace says "([^"]+)"$"#)]
#[then(regex = r#"^the trace says "([^"]+)"$"#)]
fn trace_says(w: &mut Gui, said: String) {
    let trace = w.ui().global::<cairn_desktop::Form>().get_trace();
    assert!(trace.contains(&said), "the trace reads {trace:?}");
}

fn rule_picker(w: &Gui) -> Option<ElementHandle> {
    all(w, AccessibleRole::List).into_iter().find(|e| {
        e.accessible_label()
            .is_some_and(|l| l == "the rule's parts")
    })
}

fn rule_lines(w: &Gui) -> Vec<ElementHandle> {
    let Some(picker) = rule_picker(w) else {
        return vec![];
    };
    all(w, AccessibleRole::ListItem)
        .into_iter()
        .filter(|l| inside(&picker, l))
        .collect()
}

#[given(
    regex = r#"^the rule's picker offers "([^"]+)", "([^"]+)", "([^"]+)", "([^"]+)" and "([^"]+)"$"#
)]
#[when(
    regex = r#"^the rule's picker offers "([^"]+)", "([^"]+)", "([^"]+)", "([^"]+)" and "([^"]+)"$"#
)]
#[then(
    regex = r#"^the rule's picker offers "([^"]+)", "([^"]+)", "([^"]+)", "([^"]+)" and "([^"]+)"$"#
)]
fn rule_picker_offers(w: &mut Gui, a: String, b: String, c: String, d: String, e: String) {
    let said: Vec<String> = rule_lines(w)
        .iter()
        .filter_map(|l| l.accessible_label().map(|l| l.to_string()))
        .collect();
    for want in [a, b, c, d, e] {
        assert!(said.contains(&want), "the rule's picker offers {said:?}");
    }
}

#[given(regex = r#"^I click "([^"]+)" in the rule's picker$"#)]
#[when(regex = r#"^I click "([^"]+)" in the rule's picker$"#)]
#[then(regex = r#"^I click "([^"]+)" in the rule's picker$"#)]
fn click_in_rule_picker(w: &mut Gui, said: String) {
    let picker = rule_picker(w).unwrap_or_else(|| unreachable!("the rule's picker is closed"));
    let choice = all(w, AccessibleRole::Button)
        .into_iter()
        .find(|b| inside(&picker, b) && b.accessible_label().is_some_and(|l| same(&l, &said)))
        .unwrap_or_else(|| unreachable!("the rule's picker offers no {said:?}"));
    press_at(w, &choice, 1);
}

#[given(regex = r#"^I click the next of "([^"]+)" in the rule's picker$"#)]
#[when(regex = r#"^I click the next of "([^"]+)" in the rule's picker$"#)]
#[then(regex = r#"^I click the next of "([^"]+)" in the rule's picker$"#)]
fn click_next_in_rule_picker(w: &mut Gui, said: String) {
    let line = rule_lines(w)
        .into_iter()
        .find(|l| l.accessible_label().is_some_and(|l| same(&l, &said)))
        .unwrap_or_else(|| unreachable!("the rule's picker has no line {said:?}"));
    let next = all(w, AccessibleRole::Button)
        .into_iter()
        .find(|b| inside(&line, b) && b.accessible_label().is_some_and(|l| l == "next"))
        .unwrap_or_else(|| unreachable!("the rule's picker walks no {said:?} on"));
    press_at(w, &next, 1);
}

#[given(regex = r"^the rule's picker is closed$")]
#[when(regex = r"^the rule's picker is closed$")]
#[then(regex = r"^the rule's picker is closed$")]
fn rule_picker_closed(w: &mut Gui) {
    assert!(rule_picker(w).is_none(), "the rule's picker is still open");
}

#[given(regex = r#"^I click the series of the card "([^"]+)"$"#)]
#[when(regex = r#"^I click the series of the card "([^"]+)"$"#)]
#[then(regex = r#"^I click the series of the card "([^"]+)"$"#)]
fn click_series(w: &mut Gui, title: String) {
    let card = one(w, AccessibleRole::ListItem, &title);
    let mark = all(w, AccessibleRole::Button)
        .into_iter()
        .find(|b| b.accessible_label().is_some_and(|l| l.starts_with('↻')) && inside(&card, b))
        .unwrap_or_else(|| unreachable!("the card {title:?} shows no series"));
    press_at(w, &mark, 1);
}

#[given(regex = r#"^the series shown is series (\d+)$"#)]
#[when(regex = r#"^the series shown is series (\d+)$"#)]
#[then(regex = r#"^the series shown is series (\d+)$"#)]
fn series_shown(w: &mut Gui, n: String) {
    let row = one(w, AccessibleRole::ListItem, &format!("↻{n}"));
    assert_eq!(row.accessible_item_selected(), Some(true));
}

#[given(regex = r#"^I click "([^"]+)" on the time page$"#)]
#[when(regex = r#"^I click "([^"]+)" on the time page$"#)]
#[then(regex = r#"^I click "([^"]+)" on the time page$"#)]
fn click_on_time(w: &mut Gui, said: String) {
    let p = w.ui().global::<cairn_desktop::Pages>();
    let said = match said.as_str() {
        "the month" => p.get_month().to_string(),
        "the year" => p.get_year().to_string(),
        _ => said,
    };
    let b = all(w, AccessibleRole::Button)
        .into_iter()
        .find(|b| {
            b.accessible_label()
                .is_some_and(|l| same(l.split("  ").next().unwrap_or_default(), &said))
        })
        .unwrap_or_else(|| unreachable!("the time page offers no {said:?}"));
    press_at(w, &b, 1);
}

fn time_cells(w: &Gui) -> Vec<String> {
    w.ui()
        .global::<cairn_desktop::Pages>()
        .get_cells()
        .iter()
        .map(|c| c.said.to_string())
        .collect()
}

#[then("the time page offers the twelve months")]
fn time_twelve_months(w: &mut Gui) {
    assert_eq!(time_cells(w), SHORT);
}

#[then(r#""the month" and "the year" of the time page are drawn as buttons"#)]
fn month_year_buttons(w: &mut Gui) {
    let p = w.ui().global::<cairn_desktop::Pages>();
    for said in [p.get_month(), p.get_year()] {
        let b = one(w, AccessibleRole::Button, &said);
        assert_eq!(
            b.type_name().as_deref(),
            Some("Button"),
            "{said} is drawn as text"
        );
    }
}

#[then("every cell of the time page is drawn as a button")]
fn time_cells_buttons(w: &mut Gui) {
    for c in time_cells(w) {
        one(w, AccessibleRole::Button, &c);
    }
}

#[when(regex = r#"^I click the cell "([^"]+)" on the time page$"#)]
fn click_time_cell(w: &mut Gui, said: String) {
    let cell = one(w, AccessibleRole::Button, &said);
    press_at(w, &cell, 1);
}

#[then(regex = r#"^the month shown is "([^"]+)"$"#)]
fn month_shown(w: &mut Gui, said: String) {
    let p = w.ui().global::<cairn_desktop::Pages>();
    assert_eq!(format!("{} {}", p.get_month(), p.get_year()), said);
}

#[given(regex = r#"^I click the head of the day "([^"]+)"$"#)]
#[when(regex = r#"^I click the head of the day "([^"]+)"$"#)]
#[then(regex = r#"^I click the head of the day "([^"]+)"$"#)]
fn click_day_head(w: &mut Gui, day: String) {
    let head = one(w, AccessibleRole::Button, &day);
    press_at(w, &head, 1);
}

fn days_shown(w: &Gui) -> Vec<String> {
    all(w, AccessibleRole::Button)
        .into_iter()
        .filter_map(|b| b.accessible_label())
        .map(|l| l.to_string())
        .filter(|l| Day::parse(l).is_some())
        .collect()
}

#[given(regex = r#"^the day shown is "([^"]+)"$"#)]
#[when(regex = r#"^the day shown is "([^"]+)"$"#)]
#[then(regex = r#"^the day shown is "([^"]+)"$"#)]
fn the_day_shown(w: &mut Gui, day: String) {
    assert_eq!(days_shown(w), [day]);
}

#[given(regex = r#"^the week shown starts on "([^"]+)"$"#)]
#[when(regex = r#"^the week shown starts on "([^"]+)"$"#)]
#[then(regex = r#"^the week shown starts on "([^"]+)"$"#)]
fn the_week_shown(w: &mut Gui, day: String) {
    let days = days_shown(w);
    assert_eq!((days.len(), days.first()), (7, Some(&day)));
}

#[given(regex = r#"^the day shown (shows|does not show) "([^"]+)"$"#)]
#[when(regex = r#"^the day shown (shows|does not show) "([^"]+)"$"#)]
#[then(regex = r#"^the day shown (shows|does not show) "([^"]+)"$"#)]
fn the_day_shows(w: &mut Gui, shows: String, title: String) {
    let there = all(w, AccessibleRole::ListItem)
        .iter()
        .any(|c| c.accessible_label().is_some_and(|l| same(&l, &title)));
    assert_eq!(there, shows == "shows", "{title}");
}

fn day_column(w: &Gui, day: &str) -> ElementHandle {
    one(w, AccessibleRole::List, day)
}

#[given(regex = r#"^the day "([^"]+)" (shows|does not show) "([^"]+)"$"#)]
#[when(regex = r#"^the day "([^"]+)" (shows|does not show) "([^"]+)"$"#)]
#[then(regex = r#"^the day "([^"]+)" (shows|does not show) "([^"]+)"$"#)]
fn the_day_x_shows(w: &mut Gui, day: String, shows: String, title: String) {
    let there = ElementHandle::query_descendants(&day_column(w, &day))
        .match_accessible_role(AccessibleRole::ListItem)
        .find_all()
        .iter()
        .any(|c| c.accessible_label().is_some_and(|l| same(&l, &title)));
    assert_eq!(there, shows == "shows", "{day} {title}");
}

#[given(regex = r#"^the day "([^"]+)" shows a total of "([^"]*)"$"#)]
#[when(regex = r#"^the day "([^"]+)" shows a total of "([^"]*)"$"#)]
#[then(regex = r#"^the day "([^"]+)" shows a total of "([^"]*)"$"#)]
fn the_day_total(w: &mut Gui, day: String, total: String) {
    let said = day_column(w, &day).accessible_value().unwrap_or_default();
    assert_eq!(said.as_str(), total, "{day}");
}

#[given(regex = r#"^the pill "([^"]+)" is (not )?drawn faint$"#)]
#[when(regex = r#"^the pill "([^"]+)" is (not )?drawn faint$"#)]
#[then(regex = r#"^the pill "([^"]+)" is (not )?drawn faint$"#)]
fn pill_faint(w: &mut Gui, said: String, not: String) {
    let faint = one(w, AccessibleRole::Button, &said)
        .accessible_description()
        .is_some_and(|d| !d.is_empty());
    assert_eq!(faint, not.is_empty(), "{said}");
}

#[given("recurrence is on in the window")]
#[when("recurrence is on in the window")]
#[then("recurrence is on in the window")]
fn recurrence_on(w: &mut Gui) {
    w.ask(
        Request::new("config.set")
            .text("key", "series.on")
            .text("value", "true"),
    );
}

#[given(regex = r#"^the workspace "([^"]+)", the default$"#)]
#[when(regex = r#"^the workspace "([^"]+)", the default$"#)]
#[then(regex = r#"^the workspace "([^"]+)", the default$"#)]
fn the_workspace(w: &mut Gui, name: String) {
    if w.folder.as_os_str().is_empty() {
        a_store(w);
    }
    w.folder = w.folder.join(name);
}

fn place(w: &Gui) -> PathBuf {
    w.base
        .as_ref()
        .map(|b| b.path().to_path_buf())
        .unwrap_or_default()
}

fn home_of(w: &Gui) -> PathBuf {
    place(w).join("home")
}

#[given(regex = r#"^the workspace "([^"]+)" is kept$"#)]
fn kept(w: &mut Gui, name: String) {
    let folder = place(w).join(&name).display().to_string();
    w.ask(
        Request::new("workspace.add")
            .text("name", &name)
            .text("folder", &folder),
    );
}

#[then(regex = r#"^the workspace "([^"]+)" is in cairn's data folder$"#)]
fn in_the_data_folder(w: &mut Gui, name: String) {
    let listed = w.ask(Request::new("workspace.list"));
    let folder = listed["workspaces"]
        .as_array()
        .and_then(|l| l.iter().find(|x| x["name"] == name.as_str()))
        .map(|x| PathBuf::from(x["folder"].as_str().unwrap_or_default()))
        .unwrap();
    assert!(
        folder.starts_with(home_of(w))
            && folder.ends_with(Path::new("cairn/workspaces").join(&name)),
        "{}",
        folder.display()
    );
}

#[given(regex = r#"^the folder "([^"]+)"$"#)]
fn a_folder(w: &mut Gui, name: String) {
    std::fs::create_dir_all(place(w).join(name)).unwrap();
}

#[given(regex = r#"^the recent folder "([^"]+)", (opened yesterday|which is gone)$"#)]
fn recent_folder(w: &mut Gui, name: String, how: String) {
    let folder = place(w).join(&name);
    if how == "opened yesterday" {
        std::fs::create_dir_all(&folder).unwrap();
    }
    let data = match cfg!(target_os = "macos") {
        true => "Library/Application Support",
        false => "data",
    };
    let file = home_of(w).join(data).join("cairn/recent.json");
    let mut kept: J = std::fs::read_to_string(&file)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({"recent": []}));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let opened = now - 86_400_000;
    kept["recent"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"folder": folder.display().to_string(), "opened": opened}));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, kept.to_string()).unwrap();
}

#[when(regex = r#"^I type the folder "([^"]+)"$"#)]
fn type_folder(w: &mut Gui, name: String) {
    let folder = place(w).join(name).display().to_string();
    type_text(w, folder);
}

#[then(regex = r#"^the switcher says "([^"]+)", "([^"]+)"$"#)]
fn switcher_says(w: &mut Gui, name: String, said: String) {
    let rows: Vec<(String, String)> = all(w, AccessibleRole::ListItem)
        .iter()
        .map(|e| {
            (
                e.accessible_label().unwrap_or_default().to_string(),
                e.accessible_description().unwrap_or_default().to_string(),
            )
        })
        .collect();
    assert!(
        rows.iter().any(|(n, d)| same(n, &name) && same(d, &said)),
        "{rows:?}"
    );
}

#[then(regex = r#"^the switcher ends on "([^"]+)", "([^"]+)", "([^"]+)"$"#)]
fn switcher_ends(w: &mut Gui, a: String, b: String, c: String) {
    let ys: Vec<f32> = [a, b, c]
        .iter()
        .map(|l| {
            labelled(w, l)
                .unwrap_or_else(|| unreachable!("no {l}"))
                .absolute_position()
                .y
        })
        .collect();
    assert!(ys[0] < ys[1] && ys[1] < ys[2], "{ys:?}");
}

#[given(regex = r"^its transcript spent (\d+) tokens in and (\d+) out$")]
fn its_transcript(w: &mut Gui, tokens_in: u64, tokens_out: u64) {
    let at = home_of(w).join(".claude/projects/w");
    std::fs::create_dir_all(&at).unwrap();
    let said = serde_json::json!({"type": "assistant", "message": {"id": "m1",
        "usage": {"input_tokens": tokens_in, "output_tokens": tokens_out}}});
    std::fs::write(
        at.join("a3f9c1d2-0000-4000-8000-000000000001.jsonl"),
        format!("{said}\n"),
    )
    .unwrap();
}

#[given(regex = r#"^a v1 board in my home holds a task titled "([^"]+)"$"#)]
fn a_v1_board(w: &mut Gui, title: String) {
    let folder = home_of(w).join(".cairn");
    std::fs::create_dir_all(&folder).unwrap();
    let c = rusqlite::Connection::open(folder.join("cairn.db")).unwrap();
    c.execute_batch(include_str!("../../crates/cairn-v1/src/schema.sql"))
        .unwrap();
    c.execute(
        "INSERT INTO tasks (number, title, state, priority, position) VALUES (1, ?1, 'todo', 'normal', 0)",
        [&title],
    )
    .unwrap();
}

#[given(regex = r#"^the workspace "[^"]+" holds a task titled "([^"]+)"$"#)]
#[when(regex = r#"^the workspace "[^"]+" holds a task titled "([^"]+)"$"#)]
#[then(regex = r#"^the workspace "[^"]+" holds a task titled "([^"]+)"$"#)]
fn holds(w: &mut Gui, title: String) {
    w.ask(Request::new("task.new").text("title", &title));
}

#[given(regex = r#"^I open the window on the workspace "[^"]+"$"#)]
#[when(regex = r#"^I open the window on the workspace "[^"]+"$"#)]
#[then(regex = r#"^I open the window on the workspace "[^"]+"$"#)]
fn open_on(w: &mut Gui) {
    open(w);
}

#[given(
    regex = r#"^I added a task titled "([^"]+)" in "([^"]+)" at the priority "([^"]+)" carrying the label "([^"]+)"$"#
)]
fn added_full(w: &mut Gui, title: String, column: String, priority: String, label: String) {
    w.ask(
        Request::new("task.new")
            .text("title", &title)
            .text("column", &column.to_lowercase())
            .text("priority", &priority)
            .list("label", &[&label]),
    );
}

#[given(
    regex = r#"^I added a task titled "([^"]+)"(?: with the state "([^"]+)")? serving objective (\d+)$"#
)]
#[when(
    regex = r#"^I added a task titled "([^"]+)"(?: with the state "([^"]+)")? serving objective (\d+)$"#
)]
#[then(
    regex = r#"^I added a task titled "([^"]+)"(?: with the state "([^"]+)")? serving objective (\d+)$"#
)]
fn added_serving(w: &mut Gui, title: String, state: String, n: String) {
    let mut r = Request::new("task.new")
        .text("title", &title)
        .list("objective", &[&n]);
    if !state.is_empty() {
        r = r.text("column", &state);
    }
    w.ask(r);
}

#[given(regex = r#"^I edited task (\d+) with the labels (.+)$"#)]
#[when(regex = r#"^I edited task (\d+) with the labels (.+)$"#)]
#[then(regex = r#"^I edited task (\d+) with the labels (.+)$"#)]
fn edited_labels(w: &mut Gui, n: String, said: String) {
    let labels = quoted(&said);
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    w.ask(
        Request::new("task.edit")
            .text("number", &n)
            .list("label", &labels),
    );
}

#[given(regex = r#"^I edited task (\d+) with the deadline "([^"]+)"$"#)]
#[when(regex = r#"^I edited task (\d+) with the deadline "([^"]+)"$"#)]
#[then(regex = r#"^I edited task (\d+) with the deadline "([^"]+)"$"#)]
fn edited_deadline(w: &mut Gui, n: String, day: String) {
    w.ask(
        Request::new("task.edit")
            .text("number", &n)
            .text("deadline", &day),
    );
}

#[given(regex = r"^objective (\d+) waits on objective (\d+)$")]
#[when(regex = r"^objective (\d+) waits on objective (\d+)$")]
#[then(regex = r"^objective (\d+) waits on objective (\d+)$")]
fn waits_on(w: &mut Gui, n: String, m: String) {
    w.ask(
        Request::new("objective.edit")
            .text("number", &n)
            .list("waits-on", &[&m]),
    );
}

#[given(regex = r#"^I spent "([^"]+)" on task (\d+) on "([^"]+)"$"#)]
#[when(regex = r#"^I spent "([^"]+)" on task (\d+) on "([^"]+)"$"#)]
#[then(regex = r#"^I spent "([^"]+)" on task (\d+) on "([^"]+)"$"#)]
fn spent(w: &mut Gui, took: String, n: String, day: String) {
    w.ask(
        Request::new("timesheet.add")
            .text("number", &n)
            .text("time", &took)
            .text("on", &day),
    );
}

#[then("the chosen card is in sight")]
fn in_sight(w: &mut Gui) {
    let card = all(w, AccessibleRole::ListItem)
        .into_iter()
        .find(|c| c.accessible_item_selected() == Some(true))
        .unwrap_or_else(|| unreachable!("no card is chosen"));
    let title = card.accessible_label().unwrap_or_default();
    let lane = all(w, AccessibleRole::List)
        .into_iter()
        .find(|l| {
            let (p, z, c) = (l.absolute_position(), l.size(), card.absolute_position());
            c.x >= p.x && c.x < p.x + z.width && c.y + 1.0 >= p.y
        })
        .unwrap_or_else(|| unreachable!("{title} is in no lane"));
    let (top, bottom) = (
        lane.absolute_position().y,
        lane.absolute_position().y + lane.size().height,
    );
    let (y, h) = (card.absolute_position().y, card.size().height);
    assert!(
        y >= top && y + h <= bottom,
        "{title} at {y}..{} is out of {top}..{bottom}",
        y + h
    );
}

#[given(regex = r#"^I spent "([^"]+)" on each of (\d+) other tasks on "([^"]+)"$"#)]
fn spent_on_others(w: &mut Gui, took: String, n: usize, day: String) {
    for i in 0..n {
        let made = w.ask(Request::new("task.new").text("title", &format!("Other {i}")));
        spent(w, took.clone(), made["number"].to_string(), day.clone());
    }
}

#[given(regex = r#"^I right-click the card "([^"]+)"$"#)]
#[when(regex = r#"^I right-click the card "([^"]+)"$"#)]
#[then(regex = r#"^I right-click the card "([^"]+)"$"#)]
fn right_click_card(w: &mut Gui, title: String) {
    let card = one(w, AccessibleRole::ListItem, &title);
    let (at, size) = (card.absolute_position(), card.size());
    let position = slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let button = PointerEventButton::Right;
    let window = w.ui().window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

fn centre(e: &ElementHandle) -> slint::LogicalPosition {
    let (at, size) = (e.absolute_position(), e.size());
    slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
}

fn drag(w: &Gui, from: slint::LogicalPosition, to: slint::LogicalPosition) {
    let window = w.ui().window();
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position: from });
    window.dispatch_event(WindowEvent::PointerPressed {
        position: from,
        button,
    });
    for i in 1..=10 {
        let f = i as f32 / 10.0;
        let position =
            slint::LogicalPosition::new(from.x + (to.x - from.x) * f, from.y + (to.y - from.y) * f);
        window.dispatch_event(WindowEvent::PointerMoved { position });
    }
    window.dispatch_event(WindowEvent::PointerReleased {
        position: to,
        button,
    });
}

fn card_or_column(w: &Gui, name: &str) -> ElementHandle {
    all(w, AccessibleRole::ListItem)
        .into_iter()
        .chain(all(w, AccessibleRole::List))
        .find(|e| e.accessible_label().is_some_and(|l| same(&l, name)))
        .unwrap_or_else(|| unreachable!("no card or column reads {name:?}"))
}

#[given(regex = r#"^I drag the card "([^"]+)" onto "([^"]+)"$"#)]
#[when(regex = r#"^I drag the card "([^"]+)" onto "([^"]+)"$"#)]
#[then(regex = r#"^I drag the card "([^"]+)" onto "([^"]+)"$"#)]
fn drag_card(w: &mut Gui, title: String, onto: String) {
    let from = centre(&one(w, AccessibleRole::ListItem, &title));
    let target = card_or_column(w, &onto);
    let to = match target.accessible_role() {
        Some(AccessibleRole::List) => {
            let at = target.absolute_position();
            slint::LogicalPosition::new(at.x + 20.0, at.y + 16.0)
        }
        _ => centre(&target),
    };
    drag(w, from, to);
}

fn carried(w: &Gui, title: &str, over: &str) -> (slint::LogicalPosition, slint::LogicalPosition) {
    let from = centre(&one(w, AccessibleRole::ListItem, title));
    let to = row_point(&one(w, AccessibleRole::ListItem, over), 0.25, 40.0);
    (from, to)
}

#[given(regex = r#"^I carry the card "([^"]+)" over "([^"]+)"$"#)]
#[when(regex = r#"^I carry the card "([^"]+)" over "([^"]+)"$"#)]
#[then(regex = r#"^I carry the card "([^"]+)" over "([^"]+)"$"#)]
fn carry_card(w: &mut Gui, title: String, over: String) {
    let (from, to) = carried(w, &title, &over);
    let window = w.ui().window();
    window.dispatch_event(WindowEvent::PointerMoved { position: from });
    window.dispatch_event(WindowEvent::PointerPressed {
        position: from,
        button: PointerEventButton::Left,
    });
    carry_to(w, slint::LogicalPosition::new(from.x, from.y + 12.0));
    carry_to(w, to);
    w.was = Some((to, slint::LogicalSize::new(to.x - from.x, to.y - from.y)));
}

#[given(regex = r#"^a ghost of the card "([^"]+)" follows the pointer$"#)]
#[when(regex = r#"^a ghost of the card "([^"]+)" follows the pointer$"#)]
#[then(regex = r#"^a ghost of the card "([^"]+)" follows the pointer$"#)]
fn ghost_follows(w: &mut Gui, title: String) {
    let (_, by) = w.was.unwrap_or_else(|| unreachable!("not carried"));
    let seen: Vec<_> = all(w, AccessibleRole::ListItem)
        .into_iter()
        .filter(|e| e.accessible_label().is_some_and(|l| same(&l, &title)))
        .map(|e| e.absolute_position())
        .collect();
    assert_eq!(seen.len(), 2, "{title:?} is seen {} times", seen.len());
    let (origin, ghost) = (seen[0], seen[1]);
    assert!(
        (ghost.x - origin.x - by.width).abs() < 1.0 && (ghost.y - origin.y - by.height).abs() < 1.0,
        "the ghost is at {ghost:?}, the card at {origin:?}, the pointer moved {by:?}"
    );
}

#[given(regex = r"^I let the card go$")]
#[when(regex = r"^I let the card go$")]
#[then(regex = r"^I let the card go$")]
fn let_card_go(w: &mut Gui) {
    let (to, _) = w.was.unwrap_or_else(|| unreachable!("not carried"));
    let_go(w, to);
}

#[given(regex = r#"^I drag the card "([^"]+)" to the foot of "([^"]+)"$"#)]
#[when(regex = r#"^I drag the card "([^"]+)" to the foot of "([^"]+)"$"#)]
#[then(regex = r#"^I drag the card "([^"]+)" to the foot of "([^"]+)"$"#)]
fn drag_card_to_foot(w: &mut Gui, title: String, column: String) {
    let from = centre(&one(w, AccessibleRole::ListItem, &title));
    let c = one(w, AccessibleRole::List, &column);
    let (at, size) = (c.absolute_position(), c.size());
    drag(
        w,
        from,
        slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height - 10.0),
    );
}

#[given(regex = r#"^I scroll down over the lane "([^"]+)"$"#)]
#[when(regex = r#"^I scroll down over the lane "([^"]+)"$"#)]
#[then(regex = r#"^I scroll down over the lane "([^"]+)"$"#)]
fn scroll_down(w: &mut Gui, lane: String) {
    let position = centre(&one(w, AccessibleRole::List, &lane));
    let window = w.ui().window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerScrolled {
        position,
        delta_x: 0.0,
        delta_y: -120.0,
    });
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
}

#[given(regex = r#"^I added (\d+) tasks to "([^"]+)"$"#)]
#[when(regex = r#"^I added (\d+) tasks to "([^"]+)"$"#)]
#[then(regex = r#"^I added (\d+) tasks to "([^"]+)"$"#)]
fn added_many(w: &mut Gui, n: usize, column: String) {
    for i in 1..=n {
        w.ask(
            Request::new("task.new")
                .text("title", &format!("{column} {i}"))
                .text("column", &column),
        );
    }
}

#[given(regex = r#"^the card "([^"]+)" is chosen$"#)]
#[when(regex = r#"^the card "([^"]+)" is chosen$"#)]
#[then(regex = r#"^the card "([^"]+)" is chosen$"#)]
fn chosen(w: &mut Gui, title: String) {
    assert_eq!(
        one(w, AccessibleRole::ListItem, &title).accessible_item_selected(),
        Some(true)
    );
}

#[given(regex = r#"^I ⌘-click the (card|objective) "([^"]+)"$"#)]
#[when(regex = r#"^I ⌘-click the (card|objective) "([^"]+)"$"#)]
#[then(regex = r#"^I ⌘-click the (card|objective) "([^"]+)"$"#)]
fn command_click(w: &mut Gui, what: String, title: String) {
    let card = match what.as_str() {
        "card" => one(w, AccessibleRole::ListItem, &title),
        _ => objective_row(w, &title),
    };
    w.ui().window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    press_at(w, &card, 1);
    w.ui().window().dispatch_event(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
}

fn read_column(w: &Gui, column: &str) -> Vec<String> {
    let column = one(w, AccessibleRole::List, column);
    let mut cards: Vec<_> = all(w, AccessibleRole::ListItem)
        .into_iter()
        .filter(|c| inside(&column, c) && c.size().height > 0.0)
        .filter_map(|c| Some((c.absolute_position().y, c.accessible_label()?.to_string())))
        .collect();
    cards.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    cards.into_iter().map(|c| c.1).collect()
}

#[given(regex = r#"^"([^"]+)" reads (".*)$"#)]
#[when(regex = r#"^"([^"]+)" reads (".*)$"#)]
#[then(regex = r#"^"([^"]+)" reads (".*)$"#)]
fn column_reads(w: &mut Gui, column: String, said: String) {
    assert_eq!(read_column(w, &column), quoted(&said));
}

fn task(w: &Gui, n: &str) -> J {
    w.ask(Request::new("task.show").text("number", n))
}

fn found(w: &Gui, r: Request) -> bool {
    let mut line = cairn_ipc::reach_with(&w.socket, &binary("cairn")).unwrap();
    let folder = w.folder.display().to_string();
    let said = line
        .ask(&cairn_ipc::ask_line(&r, Some(&folder), "bdd"))
        .unwrap();
    cairn_ipc::answer_of(&said).is_ok()
}

#[given(regex = r"^I click the occurrence of task (\d+)$")]
#[when(regex = r"^I click the occurrence of task (\d+)$")]
#[then(regex = r"^I click the occurrence of task (\d+)$")]
fn click_occurrence(w: &mut Gui, n: String) {
    let row = one(w, AccessibleRole::ListItem, &format!("#{n}"));
    press_at(w, &row, 1);
}

#[given(regex = r"^task (\d+) was skipped$")]
#[when(regex = r"^task (\d+) was skipped$")]
#[then(regex = r"^task (\d+) was skipped$")]
fn skipped(w: &mut Gui, n: String) {
    w.ask(Request::new("task.skip").text("number", &n));
}

#[given(regex = r"^task (\d+) is archived$")]
#[when(regex = r"^task (\d+) is archived$")]
#[then(regex = r"^task (\d+) is archived$")]
fn archived(w: &mut Gui, n: String) {
    assert_eq!(task(w, &n)["archived"], true);
}

#[given(regex = r"^series (\d+) is (stopped|active)$")]
#[when(regex = r"^series (\d+) is (stopped|active)$")]
#[then(regex = r"^series (\d+) is (stopped|active)$")]
fn series_state(w: &mut Gui, n: String, state: String) {
    let shown = w.ask(Request::new("series.show").text("number", &n));
    assert_eq!(shown["state"], state.as_str(), "{shown}");
}

#[given(regex = r#"^(task|series) (\d+) is titled "([^"]+)"$"#)]
#[when(regex = r#"^(task|series) (\d+) is titled "([^"]+)"$"#)]
#[then(regex = r#"^(task|series) (\d+) is titled "([^"]+)"$"#)]
fn titled(w: &mut Gui, thing: String, n: String, title: String) {
    let shown = w.ask(Request::new(&format!("{thing}.show")).text("number", &n));
    assert_eq!(shown["title"], title.as_str(), "{shown}");
}

#[given(regex = r"^there is no (task|series) (\d+)$")]
#[when(regex = r"^there is no (task|series) (\d+)$")]
#[then(regex = r"^there is no (task|series) (\d+)$")]
fn none(w: &mut Gui, thing: String, n: String) {
    let r = Request::new(&format!("{thing}.show")).text("number", &n);
    assert!(!found(w, r), "{thing} {n} is there");
}

#[given(regex = r#"^elsewhere task (\d+) is put in "([^"]+)" with "([^"]+)" spent$"#)]
#[when(regex = r#"^elsewhere task (\d+) is put in "([^"]+)" with "([^"]+)" spent$"#)]
#[then(regex = r#"^elsewhere task (\d+) is put in "([^"]+)" with "([^"]+)" spent$"#)]
fn changed_elsewhere(w: &mut Gui, n: String, column: String, spent: String) {
    w.ask(
        Request::new("task.edit")
            .text("number", &n)
            .text("column", &column)
            .text("spent", &spent),
    );
}

#[given(regex = r#"^task (\d+) is in the column "([^"]+)"$"#)]
#[when(regex = r#"^task (\d+) is in the column "([^"]+)"$"#)]
#[then(regex = r#"^task (\d+) is in the column "([^"]+)"$"#)]
fn in_column(w: &mut Gui, n: String, column: String) {
    assert_eq!(task(w, &n)["column"], column.as_str());
}

fn steps_done(w: &Gui, n: &str) -> Vec<bool> {
    let shown = task(w, n);
    shown["steps"]
        .as_array()
        .map(|s| {
            s.iter()
                .map(|s| s["done"].as_bool().unwrap_or(false))
                .collect()
        })
        .unwrap_or_default()
}

#[given(regex = r"^every step of task (\d+) is done$")]
#[when(regex = r"^every step of task (\d+) is done$")]
#[then(regex = r"^every step of task (\d+) is done$")]
fn every_step_done(w: &mut Gui, n: String) {
    assert!(steps_done(w, &n).iter().all(|d| *d));
}

#[given(regex = r"^no step of task (\d+) is done$")]
#[when(regex = r"^no step of task (\d+) is done$")]
#[then(regex = r"^no step of task (\d+) is done$")]
fn no_step_done(w: &mut Gui, n: String) {
    assert!(steps_done(w, &n).iter().all(|d| !*d));
}

fn scrolled(w: &Gui, lane: &str) -> bool {
    let ui = w.ui();
    let first = std::iter::once(ui.get_backlog())
        .chain(ui.get_columns().iter())
        .chain(ui.get_band().iter())
        .find(|c| c.column == lane)
        .and_then(|c| c.cards.row_data(0))
        .map(|c| c.title.to_string());
    read_column(w, lane).first() != first.as_ref()
}

#[given(regex = r#"^the lane "([^"]+)" is scrolled$"#)]
#[when(regex = r#"^the lane "([^"]+)" is scrolled$"#)]
#[then(regex = r#"^the lane "([^"]+)" is scrolled$"#)]
fn lane_scrolled(w: &mut Gui, lane: String) {
    assert!(scrolled(w, &lane), "{lane} is not scrolled");
}

#[then(regex = r#"^the title of the lane "([^"]+)" is at its top$"#)]
fn title_at_top(w: &mut Gui, lane: String) {
    let l = one(w, AccessibleRole::List, &lane);
    let (at, size) = (l.absolute_position(), l.size());
    let top = all(w, AccessibleRole::Text).into_iter().any(|t| {
        let p = t.absolute_position();
        t.accessible_label().is_some_and(|s| same(&s, &lane))
            && p.x >= at.x
            && p.x < at.x + size.width
            && p.y >= at.y
            && p.y < at.y + 40.0
    });
    assert!(top, "the title of {lane} left its top");
}

#[given(regex = r#"^the lane "([^"]+)" is not scrolled$"#)]
#[when(regex = r#"^the lane "([^"]+)" is not scrolled$"#)]
#[then(regex = r#"^the lane "([^"]+)" is not scrolled$"#)]
fn lane_not_scrolled(w: &mut Gui, lane: String) {
    assert!(!scrolled(w, &lane), "{lane} is scrolled");
}

#[given(regex = r"^the window asks to put task (\d+) in done, ticking its steps$")]
#[when(regex = r"^the window asks to put task (\d+) in done, ticking its steps$")]
#[then(regex = r"^the window asks to put task (\d+) in done, ticking its steps$")]
fn asks_done(w: &mut Gui, _n: String) {
    assert!(labelled(w, "Finish").is_some(), "the window asks nothing");
}

fn seeking(w: &Gui) -> bool {
    w.ui().get_seeking()
}

#[given(regex = r"^the search box is open$")]
#[when(regex = r"^the search box is open$")]
#[then(regex = r"^the search box is open$")]
fn search_open(w: &mut Gui) {
    assert!(seeking(w));
}

#[given(regex = r"^the window is asking what to look for$")]
#[when(regex = r"^the window is asking what to look for$")]
#[then(regex = r"^the window is asking what to look for$")]
fn asking_what(w: &mut Gui) {
    assert!(seeking(w));
}

#[given(regex = r#"^the search reads "([^"]*)"$"#)]
#[when(regex = r#"^the search reads "([^"]*)"$"#)]
#[then(regex = r#"^the search reads "([^"]*)"$"#)]
fn search_reads(w: &mut Gui, said: String) {
    assert_eq!(w.ui().get_search(), said.as_str());
}

#[given(regex = r#"^the search "([^"]*)" is kept as a pill$"#)]
#[when(regex = r#"^the search "([^"]*)" is kept as a pill$"#)]
#[then(regex = r#"^the search "([^"]*)" is kept as a pill$"#)]
fn search_kept(w: &mut Gui, said: String) {
    assert_eq!(w.ui().get_search(), said.as_str());
    assert!(!seeking(w));
}

#[given(regex = r"^no search is kept$")]
#[when(regex = r"^no search is kept$")]
#[then(regex = r"^no search is kept$")]
fn no_search(w: &mut Gui) {
    assert_eq!(w.ui().get_search(), "");
}

#[given(regex = r"^I click the search box$")]
#[when(regex = r"^I click the search box$")]
#[then(regex = r"^I click the search box$")]
fn click_search(w: &mut Gui) {
    let field = all(w, AccessibleRole::TextInput)
        .into_iter()
        .find(|e| e.accessible_label().is_some_and(|l| l.contains('/')))
        .unwrap_or_else(|| search_pill(w));
    press_at(w, &field, 1);
}

fn search_pill(w: &Gui) -> ElementHandle {
    all(w, AccessibleRole::Button)
        .into_iter()
        .find(|b| b.accessible_label().is_some_and(|l| l.starts_with("⌕ ")))
        .unwrap_or_else(|| unreachable!("no search pill"))
}

fn says(w: &Gui, column: &str, said: &str) -> bool {
    let column = one(w, AccessibleRole::List, column);
    ElementHandle::query_descendants(&w.ui().root_element())
        .match_accessible_label(said)
        .find_all()
        .iter()
        .any(|e| inside(&column, e))
}

#[given(regex = r#"^"([^"]+)" says "([^"]+)"$"#)]
#[when(regex = r#"^"([^"]+)" says "([^"]+)"$"#)]
#[then(regex = r#"^"([^"]+)" says "([^"]+)"$"#)]
fn column_says(w: &mut Gui, column: String, said: String) {
    assert!(says(w, &column, &said), "{column} does not say {said}");
}

#[given(regex = r#"^"([^"]+)" does not say "([^"]+)"$"#)]
#[when(regex = r#"^"([^"]+)" does not say "([^"]+)"$"#)]
#[then(regex = r#"^"([^"]+)" does not say "([^"]+)"$"#)]
fn column_does_not_say(w: &mut Gui, column: String, said: String) {
    assert!(!says(w, &column, &said), "{column} says {said}");
}

fn number(w: &Gui, title: &str) -> String {
    let ui = w.ui();
    std::iter::once(ui.get_backlog())
        .chain(ui.get_columns().iter())
        .chain(ui.get_band().iter())
        .flat_map(|c| c.cards.iter().collect::<Vec<_>>())
        .find(|c| c.title == title)
        .map(|c| c.number.trim_start_matches('#').to_string())
        .unwrap_or_default()
}

fn looks_again(w: &Gui) {
    w.ui().invoke_reread();
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(3));
    slint::platform::update_timers_and_animations();
}

type Seen = (String, bool, String, Vec<(String, bool)>);

fn state(w: &Gui) -> Seen {
    let ui = w.ui();
    let cards = all(w, AccessibleRole::ListItem)
        .iter()
        .filter_map(|c| {
            Some((
                c.accessible_label()?.to_string(),
                c.accessible_item_selected() == Some(true),
            ))
        })
        .collect();
    (
        ui.get_overlay().to_string(),
        ui.get_seeking(),
        ui.get_page().to_string(),
        cards,
    )
}

#[given(regex = r"^every key the bar offers does what it offers$")]
#[when(regex = r"^every key the bar offers does what it offers$")]
#[then(regex = r"^every key the bar offers does what it offers$")]
fn bar_keys_work(w: &mut Gui) {
    let chosen = all(w, AccessibleRole::ListItem)
        .into_iter()
        .find(|c| c.accessible_item_selected() == Some(true))
        .and_then(|c| c.accessible_label())
        .map(|l| l.to_string());
    let n = chosen.as_deref().map(|t| number(w, t)).unwrap_or_default();
    let caps: Vec<String> = w
        .ui()
        .get_bar()
        .iter()
        .map(|k| k.caps.to_string())
        .collect();
    for cap in caps {
        let cap = cap.replace('⌃', "⌘");
        let chord = match cap.as_str() {
            "⌘N" => "cmd+n",
            "⏎" => "enter",
            "⌘⌫" => "cmd+backspace",
            other => other,
        }
        .to_string();
        let before = state(w);
        press(w, chord.clone());
        assert_ne!(state(w), before, "{cap} did nothing");
        while !state(w).0.is_empty() || seeking(w) {
            press(w, "esc".into());
        }
        if let Some(title) = &chosen {
            if labelled(w, title).is_none() {
                let trashed = w.ask(Request::new("trash.list"))["trash"].to_string();
                let back = match trashed.contains(&format!("\"number\":{n}")) {
                    true => "trash.restore",
                    false => "task.unarchive",
                };
                w.ask(Request::new(back).text("number", &n));
                looks_again(w);
            }
            let held = all(w, AccessibleRole::ListItem)
                .iter()
                .any(|c| c.accessible_item_selected() == Some(true));
            if !held {
                click_card(w, title.clone());
            }
        }
    }
}

#[given(regex = r#"^I added a task titled "([^"]+)" with (\d+) paragraphs$"#)]
fn added_paragraphs(w: &mut Gui, title: String, n: usize) {
    let desc: Vec<String> = (1..=n)
        .map(|i| format!("Paragraph {i}: what was read and what is left to write."))
        .collect();
    w.ask(
        Request::new("task.new")
            .text("title", &title)
            .text("desc", &desc.join("\n\n")),
    );
}

#[given(regex = r#"^I added a task titled "([^"]+)" with the paragraphs "([^"]+)" and "([^"]+)"$"#)]
fn added_two_paragraphs(w: &mut Gui, title: String, one: String, two: String) {
    w.ask(
        Request::new("task.new")
            .text("title", &title)
            .text("desc", &format!("{one}\n\n{two}")),
    );
}

fn field(w: &Gui, name: &str) -> ElementHandle {
    ElementHandle::query_descendants(&w.ui().root_element())
        .match_predicate({
            let name = name.to_string();
            move |e| {
                matches!(
                    e.accessible_role(),
                    Some(AccessibleRole::TextInput | AccessibleRole::Combobox)
                ) && e.accessible_label().is_some_and(|l| same(&l, &name))
            }
        })
        .find_first()
        .unwrap_or_else(|| unreachable!("no field {name:?}"))
}

fn form(w: &Gui) -> ElementHandle {
    all(w, AccessibleRole::Form)
        .into_iter()
        .next()
        .unwrap_or_else(|| unreachable!("no form"))
}

#[given(regex = r#"^the field "([^"]+)" is as wide as the field "([^"]+)"$"#)]
#[when(regex = r#"^the field "([^"]+)" is as wide as the field "([^"]+)"$"#)]
#[then(regex = r#"^the field "([^"]+)" is as wide as the field "([^"]+)"$"#)]
fn as_wide(w: &mut Gui, one: String, two: String) {
    let (a, b) = (field(w, &one).size().width, field(w, &two).size().width);
    assert!((a - b).abs() < 1.0, "{one} {a}, {two} {b}");
}

#[given(regex = r#"^the form keeps its size through (".*)$"#)]
#[when(regex = r#"^the form keeps its size through (".*)$"#)]
#[then(regex = r#"^the form keeps its size through (".*)$"#)]
fn keeps_size(w: &mut Gui, chords: String) {
    let size = form(w).size();
    for c in quoted(&chords) {
        press(w, c.clone());
        assert_eq!(form(w).size(), size, "after {c}");
    }
}

#[given(regex = r"^I scroll down over the form (\d+) times$")]
#[when(regex = r"^I scroll down over the form (\d+) times$")]
#[then(regex = r"^I scroll down over the form (\d+) times$")]
fn scroll_form(w: &mut Gui, n: usize) {
    let position = centre(&form(w));
    let window = w.ui().window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    for _ in 0..n {
        window.dispatch_event(WindowEvent::PointerScrolled {
            position,
            delta_x: 0.0,
            delta_y: -120.0,
        });
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
    }
}

#[given(regex = r#"^every line of the field "([^"]+)" is seen in the form$"#)]
#[when(regex = r#"^every line of the field "([^"]+)" is seen in the form$"#)]
#[then(regex = r#"^every line of the field "([^"]+)" is seen in the form$"#)]
fn every_line_seen(w: &mut Gui, name: String) {
    let (f, d) = (form(w), field(w, &name));
    let lines = d.accessible_value().unwrap_or_default().lines().count() as f32;
    let (fa, fs, da, ds) = (
        f.absolute_position(),
        f.size(),
        d.absolute_position(),
        d.size(),
    );
    assert!(ds.height >= lines * 14.0, "{lines} lines in {}", ds.height);
    assert!(
        da.y >= fa.y && da.y + ds.height <= fa.y + fs.height,
        "{name} at {da:?} {ds:?}, form at {fa:?} {fs:?}"
    );
}

#[given(regex = r"^I type (\d+) lines$")]
#[when(regex = r"^I type (\d+) lines$")]
#[then(regex = r"^I type (\d+) lines$")]
fn type_lines(w: &mut Gui, n: usize) {
    for _ in 0..n {
        stroke(w, Key::Return.into());
        type_text(w, "line".into());
    }
}

#[given(regex = r#"^the box of the field "([^"]+)" is seen whole above the foot$"#)]
#[when(regex = r#"^the box of the field "([^"]+)" is seen whole above the foot$"#)]
#[then(regex = r#"^the box of the field "([^"]+)" is seen whole above the foot$"#)]
fn box_above_foot(w: &mut Gui, name: String) {
    let d = field(w, &name);
    let bottom = d.absolute_position().y + d.size().height + 8.0;
    let top = foot(w)
        .iter()
        .map(|b| b.absolute_position().y)
        .fold(f32::MAX, f32::min)
        - 12.0;
    assert!(
        bottom <= top,
        "{name} ends at {bottom}, the foot starts at {top}"
    );
}

#[given(regex = r"^the window has looked at the store (\d+) times?$")]
#[when(regex = r"^the window has looked at the store (\d+) times?$")]
#[then(regex = r"^the window has looked at the store (\d+) times?$")]
fn looked(w: &mut Gui, n: usize) {
    for _ in 0..n {
        looks_again(w);
    }
}

#[then("the window is asking")]
fn window_asking(w: &mut Gui) {
    assert_eq!(w.ui().get_overlay(), "ask");
}

#[then(regex = r"^there are (\d+) backups$")]
fn backups_made(w: &mut Gui, n: usize) {
    let list = w.ask(Request::new("backup.list"));
    assert_eq!(list["backups"].as_array().map_or(0, Vec::len), n);
}

#[given(regex = r"^the backups listed are (\d+)$")]
#[when(regex = r"^the backups listed are (\d+)$")]
#[then(regex = r"^the backups listed are (\d+)$")]
fn backups_listed(w: &mut Gui, n: usize) {
    assert_eq!(
        w.ui()
            .global::<cairn_desktop::Manage>()
            .get_backups()
            .row_count(),
        n
    );
}

#[then(regex = r"^task (\d+) is linked to task (\d+)$")]
fn is_linked(w: &mut Gui, n: String, to: u64) {
    let linked = task(w, &n)["linked"].clone();
    assert!(
        linked
            .as_array()
            .is_some_and(|a| a.iter().any(|x| x == to || x == to.to_string().as_str())),
        "linked: {linked}"
    );
}

#[given(regex = r#"^a file of my own exported from a store with a task titled "([^"]+)"$"#)]
fn a_file_of_mine(w: &mut Gui, title: String) {
    let file = serde_json::json!({"cairn": "tasks", "version": 8, "tasks": [{"number": 1, "title": title}]});
    let _ = std::fs::write(w.folder.join("mine.json"), file.to_string());
}

#[when("I pick that file in the dialog")]
fn pick_that_file(w: &mut Gui) {
    let path = w.folder.join("mine.json").display().to_string();
    w.ui().global::<cairn_desktop::Manage>().set_path("".into());
    type_text(w, path);
    press(w, "enter".into());
}

#[then(regex = r"^the time page shows a (day|week|month)$")]
fn time_shows(w: &mut Gui, scale: String) {
    assert_eq!(w.ui().global::<cairn_desktop::Pages>().get_scale(), scale);
}

fn card_texts(w: &Gui, title: &str) -> Vec<String> {
    let card = one(w, AccessibleRole::ListItem, title);
    ElementHandle::query_descendants(&card)
        .match_accessible_role(AccessibleRole::Text)
        .find_all()
        .into_iter()
        .filter_map(|t| t.accessible_label().map(|l| l.to_string()))
        .collect()
}

#[then(regex = r#"^the card "([^"]+)" says "([^"]+)"$"#)]
fn card_says(w: &mut Gui, title: String, said: String) {
    let texts = card_texts(w, &title);
    assert!(texts.iter().any(|t| t.contains(&said)), "{texts:?}");
}

#[then(regex = r#"^the card "([^"]+)" counts the labels it leaves out in a pill with no ring$"#)]
fn counts_left_out(w: &mut Gui, title: String) {
    let texts = card_texts(w, &title);
    assert!(
        texts.iter().any(|t| t
            .strip_prefix('+')
            .is_some_and(|n| n.parse::<u32>().is_ok())),
        "{texts:?}"
    );
}

#[then(regex = r#"^the keyboard is on the work "([^"]+)"$"#)]
fn keyboard_on_work(w: &mut Gui, title: String) {
    let on: Vec<String> = all(w, AccessibleRole::ListItem)
        .into_iter()
        .filter(|e| e.accessible_item_selected() == Some(true))
        .filter_map(|e| e.accessible_label().map(|l| l.to_string()))
        .collect();
    assert!(on.iter().any(|l| same(l, &title)), "{on:?}");
}

#[when(regex = r#"^I click the work "([^"]+)"$"#)]
fn click_work(w: &mut Gui, title: String) {
    let line = one(w, AccessibleRole::ListItem, &title);
    press_at(w, &line, 1);
}

#[when(regex = r#"^somebody else adds a task titled "([^"]*)"$"#)]
fn somebody_adds(w: &mut Gui, title: String) {
    w.ask(Request::new("task.new").text("title", &title));
}

#[given(regex = r#"^the form says "([^"]+)"$"#)]
#[when(regex = r#"^the form says "([^"]+)"$"#)]
#[then(regex = r#"^the form says "([^"]+)"$"#)]
fn form_says(w: &mut Gui, said: String) {
    let f = form(w);
    assert!(
        all(w, AccessibleRole::Text)
            .iter()
            .any(|t| inside(&f, t) && t.accessible_label().is_some_and(|l| l.starts_with(&said))),
        "the form does not say {said}"
    );
}

#[given(regex = r"^I click outside the form$")]
#[when(regex = r"^I click outside the form$")]
#[then(regex = r"^I click outside the form$")]
fn click_outside(w: &mut Gui) {
    let position = slint::LogicalPosition::new(8.0, w.size.1 / 2.0);
    let window = w.ui().window();
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

#[given(regex = r#"^I click the field "([^"]+)"$"#)]
#[when(regex = r#"^I click the field "([^"]+)"$"#)]
#[then(regex = r#"^I click the field "([^"]+)"$"#)]
fn click_field(w: &mut Gui, name: String) {
    let f = field(w, &name);
    press_at(w, &f, 1);
}

#[given(regex = r#"^I put the keyboard on "([^"]+)"$"#)]
#[when(regex = r#"^I put the keyboard on "([^"]+)"$"#)]
#[then(regex = r#"^I put the keyboard on "([^"]+)"$"#)]
fn keyboard_on(w: &mut Gui, name: String) {
    let f = field(w, &name);
    press_at(w, &f, 1);
    if f.accessible_role() == Some(AccessibleRole::Combobox) {
        press(w, "esc".into());
    }
}

#[given(regex = r#"^I set the field "([^"]+)" to "([^"]*)"$"#)]
#[when(regex = r#"^I set the field "([^"]+)" to "([^"]*)"$"#)]
#[then(regex = r#"^I set the field "([^"]+)" to "([^"]*)"$"#)]
fn set_field(w: &mut Gui, name: String, said: String) {
    keyboard_on(w, name);
    press(w, "cmd+a".into());
    type_text(w, said);
}

#[given(regex = r#"^the field "([^"]+)" reads "([^"]*)"$"#)]
#[when(regex = r#"^the field "([^"]+)" reads "([^"]*)"$"#)]
#[then(regex = r#"^the field "([^"]+)" reads "([^"]*)"$"#)]
fn field_reads(w: &mut Gui, name: String, said: String) {
    assert_eq!(
        field(w, &name).accessible_value().unwrap_or_default(),
        said.as_str()
    );
}

#[then(regex = r#"^the field "([^"]+)" names "([^"]+)"$"#)]
fn field_names(w: &mut Gui, name: String, said: String) {
    let value = field(w, &name).accessible_value().unwrap_or_default();
    assert!(value.contains(said.as_str()), "{value}");
}

#[when(regex = r#"^I double-click the list row "([^"]+)"$"#)]
fn double_click_row(w: &mut Gui, said: String) {
    let row = one(w, AccessibleRole::Checkbox, &said);
    press_at(w, &row, 2);
}

#[then("the window is choosing")]
fn choosing(w: &mut Gui) {
    assert_ne!(w.ui().global::<cairn_desktop::Form>().get_picking(), "");
}

#[then(regex = r#"^the form is still on the field "([^"]+)"$"#)]
fn still_on(w: &mut Gui, name: String) {
    assert_eq!(w.ui().get_overlay(), "task");
    assert_eq!(
        w.ui().global::<cairn_desktop::Form>().get_picking(),
        name.trim_end_matches('s')
    );
}

#[when("I click the line that narrows the list")]
fn click_narrowing_line(w: &mut Gui) {
    let first = all(w, AccessibleRole::Checkbox)
        .into_iter()
        .next()
        .unwrap_or_else(|| unreachable!("the list is not open"));
    let at = first.absolute_position();
    clicks_at(w, slint::LogicalPosition::new(at.x + 20.0, at.y - 20.0), 1);
}

#[given(regex = r#"^the list offers to create "([^"]+)"$"#)]
#[when(regex = r#"^the list offers to create "([^"]+)"$"#)]
#[then(regex = r#"^the list offers to create "([^"]+)"$"#)]
fn offers_to_create(w: &mut Gui, label: String) {
    let said = cairn_text::message("desktop-form-create", &[("label", &label)]).unwrap_or_default();
    assert!(labelled(w, &said).is_some(), "nothing offers {said:?}");
}

#[given(regex = r#"^task (\d+) carries (?:exactly )?the labels "([^"]*)"$"#)]
#[when(regex = r#"^task (\d+) carries (?:exactly )?the labels "([^"]*)"$"#)]
#[then(regex = r#"^task (\d+) carries (?:exactly )?the labels "([^"]*)"$"#)]
fn carries_labels(w: &mut Gui, n: String, labels: String) {
    let got: Vec<String> = task(w, &n)["labels"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| l.as_str().map(String::from))
        .collect();
    assert_eq!(got.join(", "), labels);
}

#[given(regex = r#"^task (\d+) carries the priority "([^"]+)"$"#)]
#[when(regex = r#"^task (\d+) carries the priority "([^"]+)"$"#)]
#[then(regex = r#"^task (\d+) carries the priority "([^"]+)"$"#)]
fn carries_priority(w: &mut Gui, n: String, priority: String) {
    assert_eq!(task(w, &n)["priority"], priority.as_str());
}

#[given(regex = r#"^task (\d+) is called "([^"]*)"$"#)]
#[when(regex = r#"^task (\d+) is called "([^"]*)"$"#)]
#[then(regex = r#"^task (\d+) is called "([^"]*)"$"#)]
fn is_called(w: &mut Gui, n: String, title: String) {
    assert_eq!(task(w, &n)["title"], title.as_str());
}

#[given(regex = r#"^task (\d+) has spent "([^"]*)"$"#)]
#[when(regex = r#"^task (\d+) has spent "([^"]*)"$"#)]
#[then(regex = r#"^task (\d+) has spent "([^"]*)"$"#)]
fn has_spent(w: &mut Gui, n: String, spent: String) {
    assert_eq!(task(w, &n)["time_spent"], spent.as_str());
}

#[given(regex = r#"^task (\d+) is blocked because "([^"]*)"$"#)]
#[when(regex = r#"^task (\d+) is blocked because "([^"]*)"$"#)]
#[then(regex = r#"^task (\d+) is blocked because "([^"]*)"$"#)]
fn blocked_because(w: &mut Gui, n: String, reason: String) {
    assert_eq!(task(w, &n)["reason"], reason.as_str());
}

fn step_rows(w: &Gui) -> Vec<ElementHandle> {
    let f = form(w);
    let mut rows: Vec<ElementHandle> = all(w, AccessibleRole::ListItem)
        .into_iter()
        .filter(|r| inside(&f, r))
        .collect();
    rows.sort_by(|a, b| {
        a.absolute_position()
            .y
            .partial_cmp(&b.absolute_position().y)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    rows
}

fn step_row(w: &Gui, title: &str) -> ElementHandle {
    step_rows(w)
        .into_iter()
        .find(|r| r.accessible_label().is_some_and(|l| same(&l, title)))
        .unwrap_or_else(|| unreachable!("no step {title:?}"))
}

fn held_click(w: &Gui, key: Key, e: &ElementHandle) {
    let window = w.ui().window();
    window.dispatch_event(WindowEvent::KeyPressed { text: key.into() });
    press_at(w, e, 1);
    window.dispatch_event(WindowEvent::KeyReleased { text: key.into() });
}

#[given(regex = r#"^I (click|⇧-click|⌘-click|double-click) the step "([^"]+)"$"#)]
#[when(regex = r#"^I (click|⇧-click|⌘-click|double-click) the step "([^"]+)"$"#)]
#[then(regex = r#"^I (click|⇧-click|⌘-click|double-click) the step "([^"]+)"$"#)]
fn click_step(w: &mut Gui, how: String, title: String) {
    let row = step_row(w, &title);
    match how.as_str() {
        "⇧-click" => held_click(w, Key::Shift, &row),
        "⌘-click" => held_click(w, Key::Control, &row),
        "double-click" => press_at(w, &row, 2),
        _ => press_at(w, &row, 1),
    }
}

#[given(regex = r#"^I drag the step "([^"]+)" onto the step "([^"]+)"$"#)]
#[when(regex = r#"^I drag the step "([^"]+)" onto the step "([^"]+)"$"#)]
#[then(regex = r#"^I drag the step "([^"]+)" onto the step "([^"]+)"$"#)]
fn drag_step(w: &mut Gui, from: String, onto: String) {
    let (a, b) = (step_row(w, &from), step_row(w, &onto));
    let to = b.absolute_position();
    let above = a.absolute_position().y > to.y;
    let y = if above {
        to.y + 4.0
    } else {
        to.y + b.size().height - 4.0
    };
    drag(w, centre(&a), slint::LogicalPosition::new(to.x + 40.0, y));
}

fn read_steps(w: &Gui, n: &str) -> Vec<(String, bool)> {
    task(w, n)["steps"]
        .as_array()
        .map(|s| {
            s.iter()
                .map(|s| {
                    (
                        s["title"].as_str().unwrap_or_default().to_string(),
                        s["done"].as_bool().unwrap_or(false),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

#[given(regex = r#"^task (\d+) carries the step "([^"]+)", (done|not done)$"#)]
#[when(regex = r#"^task (\d+) carries the step "([^"]+)", (done|not done)$"#)]
#[then(regex = r#"^task (\d+) carries the step "([^"]+)", (done|not done)$"#)]
fn carries_step(w: &mut Gui, n: String, title: String, done: String) {
    assert!(
        read_steps(w, &n).contains(&(title.clone(), done == "done")),
        "{title} {done}: {:?}",
        read_steps(w, &n)
    );
}

#[given(regex = r#"^the steps of task (\d+) read (".*)$"#)]
#[when(regex = r#"^the steps of task (\d+) read (".*)$"#)]
#[then(regex = r#"^the steps of task (\d+) read (".*)$"#)]
fn steps_read(w: &mut Gui, n: String, said: String) {
    let titles: Vec<String> = read_steps(w, &n).into_iter().map(|s| s.0).collect();
    assert_eq!(titles, quoted(&said));
}

#[given(regex = r#"^the form's steps read (".*)$"#)]
#[when(regex = r#"^the form's steps read (".*)$"#)]
#[then(regex = r#"^the form's steps read (".*)$"#)]
fn form_steps_read(w: &mut Gui, said: String) {
    let titles: Vec<String> = step_rows(w)
        .iter()
        .filter_map(|r| Some(r.accessible_label()?.to_string()))
        .collect();
    assert_eq!(titles, quoted(&said));
}

#[given(regex = r#"^the steps are drawn as a list to tick, "([^"]+)" first$"#)]
#[when(regex = r#"^the steps are drawn as a list to tick, "([^"]+)" first$"#)]
#[then(regex = r#"^the steps are drawn as a list to tick, "([^"]+)" first$"#)]
fn ticked_list_first(w: &mut Gui, title: String) {
    let rows = step_rows(w);
    assert!(rows.iter().all(|r| r.accessible_checked().is_some()));
    assert_eq!(
        rows.first()
            .and_then(|r| r.accessible_label())
            .map(|l| l.to_string()),
        Some(title)
    );
}

const RANKS: [&str; 3] = ["todo", "current", "done"];
const STALLS: [&str; 3] = ["blocked", "watching", "paused"];

fn width_of(w: &Gui, name: &str) -> f32 {
    one(w, AccessibleRole::List, name).size().width
}

fn gutter(w: &mut Gui, left: &str, right: &str) -> slint::LogicalPosition {
    if w.opened.is_empty() {
        w.opened = RANKS
            .iter()
            .chain(STALLS.iter())
            .map(|n| (n.to_string(), width_of(w, n)))
            .collect();
    }
    let (l, r) = (
        one(w, AccessibleRole::List, left),
        one(w, AccessibleRole::List, right),
    );
    let (lp, ls, rp) = (l.absolute_position(), l.size(), r.absolute_position());
    slint::LogicalPosition::new((lp.x + ls.width + rp.x) / 2.0, lp.y + ls.height / 2.0)
}

#[given(
    regex = r#"^I drag the gutter between (?:the )?"([^"]+)" and "([^"]+)"(?: lanes)? (\d+) to the right$"#
)]
#[when(
    regex = r#"^I drag the gutter between (?:the )?"([^"]+)" and "([^"]+)"(?: lanes)? (\d+) to the right$"#
)]
#[then(
    regex = r#"^I drag the gutter between (?:the )?"([^"]+)" and "([^"]+)"(?: lanes)? (\d+) to the right$"#
)]
fn drag_gutter(w: &mut Gui, left: String, right: String, dx: f32) {
    let from = gutter(w, &left, &right);
    drag(w, from, slint::LogicalPosition::new(from.x + dx, from.y));
}

#[given(
    regex = r#"^I double-click the gutter between (?:the )?"([^"]+)" and "([^"]+)"(?: lanes)?$"#
)]
#[when(
    regex = r#"^I double-click the gutter between (?:the )?"([^"]+)" and "([^"]+)"(?: lanes)?$"#
)]
#[then(
    regex = r#"^I double-click the gutter between (?:the )?"([^"]+)" and "([^"]+)"(?: lanes)?$"#
)]
fn double_click_gutter(w: &mut Gui, left: String, right: String) {
    let position = gutter(w, &left, &right);
    let window = w.ui().window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    for _ in 0..2 {
        let button = PointerEventButton::Left;
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
    }
}

fn even_widths(w: &Gui, names: &[&str]) {
    let widths: Vec<f32> = names.iter().map(|n| width_of(w, n)).collect();
    let (lo, hi) = widths
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(*x), hi.max(*x)));
    assert!(hi - lo <= 1.0, "{names:?} are {widths:?} wide");
}

#[given("every column is as wide as the others")]
#[when("every column is as wide as the others")]
#[then("every column is as wide as the others")]
fn columns_as_wide(w: &mut Gui) {
    even_widths(w, &RANKS);
}

#[given("every lane is as wide as the others")]
#[when("every lane is as wide as the others")]
#[then("every lane is as wide as the others")]
fn lanes_as_wide(w: &mut Gui) {
    even_widths(w, &STALLS);
}

#[given(regex = r#"^"([^"]+)" is (\d+) wider than it opened$"#)]
#[when(regex = r#"^"([^"]+)" is (\d+) wider than it opened$"#)]
#[then(regex = r#"^"([^"]+)" is (\d+) wider than it opened$"#)]
fn wider(w: &mut Gui, name: String, by: f32) {
    let was = w
        .opened
        .iter()
        .find(|(n, _)| *n == name)
        .map_or_else(|| unreachable!("{name} was not measured"), |(_, x)| *x);
    let now = width_of(w, &name);
    assert!(
        (now - was - by).abs() <= 2.0,
        "{name} went from {was} to {now}"
    );
}

#[given(regex = r"^the band is (\d+) taller than it opened$")]
#[when(regex = r"^the band is (\d+) taller than it opened$")]
#[then(regex = r"^the band is (\d+) taller than it opened$")]
fn band_taller(w: &mut Gui, by: f32) {
    let (_, was) = w
        .was
        .unwrap_or_else(|| unreachable!("the band was not dragged"));
    let (_, lane) = band_edge(w);
    let now = lane.size().height;
    assert!(
        (now - was.height - by).abs() <= 2.0,
        "the band went from {} to {now}",
        was.height
    );
}

#[given("the configuration keeps the window's sizes")]
#[when("the configuration keeps the window's sizes")]
#[then("the configuration keeps the window's sizes")]
fn keeps_sizes(w: &mut Gui) {
    w.ask(
        Request::new("config.set")
            .text("key", "window.keep_sizes")
            .text("value", "true")
            .text("level", "device"),
    );
}

fn band_edge(w: &Gui) -> (slint::LogicalPosition, ElementHandle) {
    let lane = one(w, AccessibleRole::List, "blocked");
    let at = lane.absolute_position();
    (slint::LogicalPosition::new(at.x + 40.0, at.y - 6.0), lane)
}

#[given(regex = r"^I drag the edge above the band (\d+) up$")]
#[when(regex = r"^I drag the edge above the band (\d+) up$")]
#[then(regex = r"^I drag the edge above the band (\d+) up$")]
fn drag_band_edge(w: &mut Gui, dy: f32) {
    let (from, lane) = band_edge(w);
    w.was = Some((lane.absolute_position(), lane.size()));
    w.heights = ["backlog"]
        .iter()
        .chain(RANKS.iter())
        .map(|n| (n.to_string(), one(w, AccessibleRole::List, n).size().height))
        .collect();
    drag(w, from, slint::LogicalPosition::new(from.x, from.y - dy));
}

#[then(regex = r#"^"([^"]+)" is (?:(\d+) shorter than|as tall as) it opened$"#)]
fn shorter(w: &mut Gui, name: String, by: String) {
    let by: f32 = by.parse().unwrap_or(0.0);
    let was = w
        .heights
        .iter()
        .find(|(n, _)| *n == name)
        .map_or_else(|| unreachable!("{name} was not measured"), |(_, h)| *h);
    let now = one(w, AccessibleRole::List, &name).size().height;
    assert!(
        (was - now - by).abs() <= 2.0,
        "{name} went from {was} to {now}"
    );
}

#[then("no card is being dragged")]
fn none_dragged(w: &mut Gui) {
    assert_eq!(w.ui().global::<cairn_desktop::Cards>().get_carrying(), "");
}

#[given(regex = r"^I double-click the edge above the band$")]
#[when(regex = r"^I double-click the edge above the band$")]
#[then(regex = r"^I double-click the edge above the band$")]
fn double_click_band_edge(w: &mut Gui) {
    let (position, _) = band_edge(w);
    let window = w.ui().window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    for _ in 0..2 {
        let button = PointerEventButton::Left;
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
    }
}

#[given(regex = r"^the band is as tall as it opened$")]
#[when(regex = r"^the band is as tall as it opened$")]
#[then(regex = r"^the band is as tall as it opened$")]
fn band_as_opened(w: &mut Gui) {
    let (_, was) = w
        .was
        .unwrap_or_else(|| unreachable!("the band was not dragged"));
    let (_, lane) = band_edge(w);
    assert_eq!(lane.size().height, was.height);
}

#[given(regex = r#"^every card of "([^"]+)" is as tall as the others$"#)]
#[when(regex = r#"^every card of "([^"]+)" is as tall as the others$"#)]
#[then(regex = r#"^every card of "([^"]+)" is as tall as the others$"#)]
fn cards_as_tall(w: &mut Gui, column: String) {
    let list = one(w, AccessibleRole::List, &column);
    let tall: Vec<f32> = list
        .query_descendants()
        .match_accessible_role(AccessibleRole::ListItem)
        .find_all()
        .iter()
        .map(|c| c.size().height)
        .collect();
    assert!(tall.len() > 1, "{column} holds {} cards", tall.len());
    assert!(tall.windows(2).all(|t| t[0] == t[1]), "{column}: {tall:?}");
}

#[given(regex = r#"^the card "([^"]+)" shows its number whole$"#)]
#[when(regex = r#"^the card "([^"]+)" shows its number whole$"#)]
#[then(regex = r#"^the card "([^"]+)" shows its number whole$"#)]
fn number_whole(w: &mut Gui, title: String) {
    let card = one(w, AccessibleRole::ListItem, &title);
    let number = card
        .query_descendants()
        .match_predicate(|e| e.accessible_label().is_some_and(|l| l.starts_with('#')))
        .find_first()
        .unwrap_or_else(|| unreachable!("{title} shows no number"));
    let (c, n) = (card.absolute_position(), number.absolute_position());
    let bottom = n.y + number.size().height;
    assert!(
        n.y >= c.y && bottom <= c.y + card.size().height - 4.0,
        "the number ends at {bottom}, the card at {}",
        c.y + card.size().height
    );
}

#[given(regex = r"^the window asks what becomes of the tasks of series (\d+)$")]
#[when(regex = r"^the window asks what becomes of the tasks of series (\d+)$")]
#[then(regex = r"^the window asks what becomes of the tasks of series (\d+)$")]
fn asks_fates(w: &mut Gui, n: u64) {
    assert_eq!(w.ui().get_overlay(), "fates");
    assert!(
        labelled(w, &format!("↻{n}")).is_some(),
        "series {n} is not the one shown"
    );
}

#[given(regex = r#"^the choice taken is "([^"]+)"$"#)]
#[when(regex = r#"^the choice taken is "([^"]+)"$"#)]
#[then(regex = r#"^the choice taken is "([^"]+)"$"#)]
fn choice_taken(w: &mut Gui, said: String) {
    assert_eq!(
        one(w, AccessibleRole::ListItem, &said).accessible_item_selected(),
        Some(true)
    );
}

#[given(regex = r#"^I click the choice "([^"]+)"$"#)]
#[when(regex = r#"^I click the choice "([^"]+)"$"#)]
#[then(regex = r#"^I click the choice "([^"]+)"$"#)]
fn click_choice(w: &mut Gui, said: String) {
    let row = one(w, AccessibleRole::ListItem, &said);
    press_at(w, &row, 1);
}

#[given(regex = r#"^the form says of its series "([^"]+)"$"#)]
#[when(regex = r#"^the form says of its series "([^"]+)"$"#)]
#[then(regex = r#"^the form says of its series "([^"]+)"$"#)]
fn form_says_series(w: &mut Gui, said: String) {
    let says = w.ui().global::<cairn_desktop::Form>().get_series_says();
    assert!(says.contains(&said), "the form says of its series {says:?}");
}

#[given(regex = r#"^the form offers "([^"]+)"$"#)]
#[when(regex = r#"^the form offers "([^"]+)"$"#)]
#[then(regex = r#"^the form offers "([^"]+)"$"#)]
fn form_offers(w: &mut Gui, said: String) {
    assert_eq!(w.ui().get_overlay(), "task");
    assert!(labelled(w, &said).is_some(), "the form offers no {said:?}");
}

fn read_back(w: &Gui) -> String {
    let f = w.ui().global::<cairn_desktop::Form>();
    format!("{} {}", f.get_rule_says(), f.get_rule_next())
}

#[then(regex = r#"^the window reads "([^"]+)"$"#)]
fn window_reads(w: &mut Gui, said: String) {
    assert!(
        labelled(w, &said).is_some(),
        "the window does not read {said:?}"
    );
}

#[then(regex = r#"^the window does not read "([^"]+)"$"#)]
fn window_reads_not(w: &mut Gui, said: String) {
    assert!(labelled(w, &said).is_none(), "the window reads {said:?}");
}

#[given(regex = r#"^under the field "[^"]+" the window reads "([^"]+)"$"#)]
#[when(regex = r#"^under the field "[^"]+" the window reads "([^"]+)"$"#)]
#[then(regex = r#"^under the field "[^"]+" the window reads "([^"]+)"$"#)]
fn reads_under(w: &mut Gui, said: String) {
    let read = read_back(w);
    assert!(
        read.contains(&said),
        "under the field the window reads {read:?}"
    );
}

#[given(regex = r#"^under the field "[^"]+" the window reads the next three days$"#)]
#[when(regex = r#"^under the field "[^"]+" the window reads the next three days$"#)]
#[then(regex = r#"^under the field "[^"]+" the window reads the next three days$"#)]
fn reads_three_days(w: &mut Gui) {
    let next = w.ui().global::<cairn_desktop::Form>().get_rule_next();
    assert_eq!(next.matches(" · ").count(), 2, "{next:?}");
}

#[given(regex = r#"^the window asks "([^"]+)"$"#)]
#[when(regex = r#"^the window asks "([^"]+)"$"#)]
#[then(regex = r#"^the window asks "([^"]+)"$"#)]
fn window_asks(w: &mut Gui, said: String) {
    assert!(labelled(w, &said).is_some(), "nothing asks {said:?}");
}

fn manage(w: &Gui) -> cairn_desktop::Manage<'_> {
    w.ui().global::<cairn_desktop::Manage>()
}

fn labels_open(w: &Gui) {
    assert_eq!(
        (w.ui().get_overlay(), manage(w).get_level()),
        ("settings".into(), "labels".into())
    );
}

fn label_row(w: &Gui, label: &str) -> ElementHandle {
    labels_open(w);
    one(w, AccessibleRole::ListItem, label)
}

fn listed_label(w: &mut Gui, label: &str) -> Option<J> {
    let listed = w.ask(Request::new("label.list"));
    listed["labels"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|l| l["label"] == label)
        .cloned()
}

#[given(regex = r"^the labels are listed$")]
#[when(regex = r"^the labels are listed$")]
#[then(regex = r"^the labels are listed$")]
fn labels_listed(w: &mut Gui) {
    labels_open(w);
}

#[given(regex = r#"^the labels list "([^"]+)" carried by (\d+) tasks? and (\d+) objectives?$"#)]
#[when(regex = r#"^the labels list "([^"]+)" carried by (\d+) tasks? and (\d+) objectives?$"#)]
#[then(regex = r#"^the labels list "([^"]+)" carried by (\d+) tasks? and (\d+) objectives?$"#)]
fn labels_list(w: &mut Gui, label: String, tasks: u64, objectives: u64) {
    label_row(w, &label);
    let l = listed_label(w, &label).unwrap_or_default();
    assert_eq!(
        (l["tasks"].as_u64(), l["objectives"].as_u64()),
        (Some(tasks), Some(objectives))
    );
}

#[given(regex = r#"^the labels list no "([^"]+)"$"#)]
#[when(regex = r#"^the labels list no "([^"]+)"$"#)]
#[then(regex = r#"^the labels list no "([^"]+)"$"#)]
fn labels_list_no(w: &mut Gui, label: String) {
    let shown = manage(w)
        .get_labels()
        .iter()
        .any(|l| l.label == label.as_str());
    assert!(!shown && listed_label(w, &label).is_none(), "{label}");
}

#[given(regex = r#"^I click the label "([^"]+)"$"#)]
#[when(regex = r#"^I click the label "([^"]+)"$"#)]
#[then(regex = r#"^I click the label "([^"]+)"$"#)]
fn click_label(w: &mut Gui, label: String) {
    let row = label_row(w, &label);
    press_at(w, &row, 1);
}

#[given(regex = r#"^I made the label "([^"]+)"$"#)]
#[when(regex = r#"^I made the label "([^"]+)"$"#)]
#[then(regex = r#"^I made the label "([^"]+)"$"#)]
fn made_label(w: &mut Gui, label: String) {
    w.ask(Request::new("label.new").text("label", &label));
}

#[given(regex = r#"^I coloured the label "([^"]+)" "([^"]+)"$"#)]
#[when(regex = r#"^I coloured the label "([^"]+)" "([^"]+)"$"#)]
#[then(regex = r#"^I coloured the label "([^"]+)" "([^"]+)"$"#)]
fn coloured_label(w: &mut Gui, label: String, colour: String) {
    w.ask(
        Request::new("label.colour")
            .text("label", &label)
            .text("colour", &colour),
    );
}

#[given(regex = r#"^the label "([^"]+)" wears "([^"]+)"$"#)]
#[when(regex = r#"^the label "([^"]+)" wears "([^"]+)"$"#)]
#[then(regex = r#"^the label "([^"]+)" wears "([^"]+)"$"#)]
fn label_wears(w: &mut Gui, label: String, colour: String) {
    let l = listed_label(w, &label).unwrap_or_default();
    assert_eq!(l["colour"].as_str(), Some(colour.as_str()));
}

#[given(regex = r#"^the labels in sight are "([^"]*)"$"#)]
#[when(regex = r#"^the labels in sight are "([^"]*)"$"#)]
#[then(regex = r#"^the labels in sight are "([^"]*)"$"#)]
fn labels_in_sight(w: &mut Gui, said: String) {
    let got: Vec<String> = manage(w)
        .get_labels()
        .iter()
        .map(|l| l.label.to_string())
        .collect();
    assert_eq!(got.join(", "), said);
}

#[given(regex = r#"^the labels offer to create "([^"]+)"$"#)]
#[when(regex = r#"^the labels offer to create "([^"]+)"$"#)]
#[then(regex = r#"^the labels offer to create "([^"]+)"$"#)]
fn labels_offer(w: &mut Gui, label: String) {
    assert_eq!(manage(w).get_offer().as_str(), label);
}

fn row_acts(w: &Gui, label: &str) -> Vec<ElementHandle> {
    ElementHandle::query_descendants(&label_row(w, label))
        .match_accessible_role(AccessibleRole::Button)
        .find_all()
        .into_iter()
        .filter(|b| b.accessible_description().is_some_and(|d| !d.is_empty()))
        .collect()
}

#[given(regex = r#"^the row of the label "([^"]+)" offers (".*)$"#)]
#[when(regex = r#"^the row of the label "([^"]+)" offers (".*)$"#)]
#[then(regex = r#"^the row of the label "([^"]+)" offers (".*)$"#)]
fn row_offers(w: &mut Gui, label: String, said: String) {
    let got: Vec<String> = row_acts(w, &label)
        .iter()
        .filter_map(|b| b.accessible_label().map(|l| l.to_string()))
        .collect();
    assert_eq!(got, quoted(&said));
}

#[given(regex = r#"^the row of the label "([^"]+)" offers nothing$"#)]
#[when(regex = r#"^the row of the label "([^"]+)" offers nothing$"#)]
#[then(regex = r#"^the row of the label "([^"]+)" offers nothing$"#)]
fn row_offers_nothing(w: &mut Gui, label: String) {
    assert!(row_acts(w, &label).is_empty(), "{label}");
}

#[given(regex = r#"^the panel offers ("[^"]+"(?:, "[^"]+")*(?: and "[^"]+")?)$"#)]
#[when(regex = r#"^the panel offers ("[^"]+"(?:, "[^"]+")*(?: and "[^"]+")?)$"#)]
#[then(regex = r#"^the panel offers ("[^"]+"(?:, "[^"]+")*(?: and "[^"]+")?)$"#)]
fn panel_offers(w: &mut Gui, said: String) {
    for s in quoted(&said) {
        one(w, AccessibleRole::Button, &s);
    }
}

#[given(regex = r#"^the panel offers "([^"]+)" under "([^"]+)"$"#)]
#[when(regex = r#"^the panel offers "([^"]+)" under "([^"]+)"$"#)]
#[then(regex = r#"^the panel offers "([^"]+)" under "([^"]+)"$"#)]
fn panel_offers_under(w: &mut Gui, said: String, caps: String) {
    let b = one(w, AccessibleRole::Button, &said);
    assert_eq!(
        b.accessible_description().unwrap_or_default().as_str(),
        caps
    );
}

#[given(regex = r#"^I click "([^"]+)" in the row of the label "([^"]+)"$"#)]
#[when(regex = r#"^I click "([^"]+)" in the row of the label "([^"]+)"$"#)]
#[then(regex = r#"^I click "([^"]+)" in the row of the label "([^"]+)"$"#)]
fn click_in_label_row(w: &mut Gui, said: String, label: String) {
    let b = row_acts(w, &label)
        .into_iter()
        .find(|b| b.accessible_label().is_some_and(|l| same(&l, &said)))
        .unwrap_or_else(|| unreachable!("the row of {label} offers no {said:?}"));
    press_at(w, &b, 1);
}

#[given(regex = r"^the labels offer (\d+) colours$")]
#[when(regex = r"^the labels offer (\d+) colours$")]
#[then(regex = r"^the labels offer (\d+) colours$")]
fn labels_offer_colours(w: &mut Gui, n: usize) {
    let shown = all(w, AccessibleRole::Button)
        .iter()
        .filter(|b| {
            b.accessible_label()
                .is_some_and(|l| cairn_core::model::colour::COLOURS.contains(&l.as_str()))
        })
        .count();
    assert_eq!(shown, n);
}

#[given(regex = r#"^I click the dot of the label "([^"]+)"$"#)]
#[when(regex = r#"^I click the dot of the label "([^"]+)"$"#)]
#[then(regex = r#"^I click the dot of the label "([^"]+)"$"#)]
fn click_label_dot(w: &mut Gui, label: String) {
    let said = cairn_text::message("desktop-labels-dot", &[("label", &label)]).unwrap_or_default();
    let dot = one(w, AccessibleRole::Button, &said);
    press_at(w, &dot, 1);
}

#[given(regex = r#"^I click the colour "([^"]+)"$"#)]
#[when(regex = r#"^I click the colour "([^"]+)"$"#)]
#[then(regex = r#"^I click the colour "([^"]+)"$"#)]
fn click_colour(w: &mut Gui, colour: String) {
    let swatch = one(w, AccessibleRole::Button, &colour);
    press_at(w, &swatch, 1);
}

fn panel(w: &Gui) -> Option<ElementHandle> {
    all(w, AccessibleRole::Form).into_iter().next()
}

#[given(expr = "I made {int} labels")]
#[when(expr = "I made {int} labels")]
#[then(expr = "I made {int} labels")]
fn made_labels(w: &mut Gui, n: usize) {
    for i in 1..=n {
        w.ask(Request::new("label.new").text("label", &format!("label-{i}")));
    }
}

#[given(
    regex = r"^I drag the (?:panel|form) from a place that holds no text (\d+) to the right and (\d+) down$"
)]
#[when(
    regex = r"^I drag the (?:panel|form) from a place that holds no text (\d+) to the right and (\d+) down$"
)]
#[then(
    regex = r"^I drag the (?:panel|form) from a place that holds no text (\d+) to the right and (\d+) down$"
)]
fn drag_panel(w: &mut Gui, dx: f32, dy: f32) {
    let p = panel(w).unwrap_or_else(|| unreachable!("no panel"));
    let at = p.absolute_position();
    w.was = Some((at, p.size()));
    let from = slint::LogicalPosition::new(at.x + 6.0, at.y + 6.0);
    drag(
        w,
        from,
        slint::LogicalPosition::new(from.x + dx, from.y + dy),
    );
}

#[given(regex = r"^I drag the (?:panel|form) from its heading (\d+) to the right and (\d+) down$")]
#[when(regex = r"^I drag the (?:panel|form) from its heading (\d+) to the right and (\d+) down$")]
#[then(regex = r"^I drag the (?:panel|form) from its heading (\d+) to the right and (\d+) down$")]
fn drag_heading(w: &mut Gui, dx: f32, dy: f32) {
    let p = panel(w).unwrap_or_else(|| unreachable!("no panel"));
    w.was = Some((p.absolute_position(), p.size()));
    let head = ElementHandle::query_descendants(&p)
        .match_accessible_role(AccessibleRole::Text)
        .find_all()
        .into_iter()
        .filter(|t| t.accessible_label().is_some_and(|l| !l.is_empty()))
        .min_by(|a, b| a.absolute_position().y.total_cmp(&b.absolute_position().y))
        .unwrap_or_else(|| unreachable!("the panel has no heading"));
    let (at, size) = (head.absolute_position(), head.size());
    let from = slint::LogicalPosition::new(at.x + 4.0, at.y + size.height / 2.0);
    drag(
        w,
        from,
        slint::LogicalPosition::new(from.x + dx, from.y + dy),
    );
}

#[given(regex = r"^the (?:panel|form) stands where it opened$")]
#[when(regex = r"^the (?:panel|form) stands where it opened$")]
#[then(regex = r"^the (?:panel|form) stands where it opened$")]
fn panel_stays(w: &mut Gui) {
    panel_moved(w, 0.0, 0.0);
}

#[given(regex = r"^I drag the (?:panel|form)'s grip (\d+) to the left and (\d+) up$")]
#[when(regex = r"^I drag the (?:panel|form)'s grip (\d+) to the left and (\d+) up$")]
#[then(regex = r"^I drag the (?:panel|form)'s grip (\d+) to the left and (\d+) up$")]
fn drag_grip(w: &mut Gui, dx: f32, dy: f32) {
    let p = panel(w).unwrap_or_else(|| unreachable!("no panel"));
    let (at, size) = (p.absolute_position(), p.size());
    w.was = Some((at, size));
    let from = slint::LogicalPosition::new(at.x + size.width - 5.0, at.y + size.height - 5.0);
    drag(
        w,
        from,
        slint::LogicalPosition::new(from.x - dx, from.y - dy),
    );
}

#[given(regex = r"^the (?:panel|form) stands (\d+) to the right and (\d+) lower than it opened$")]
#[when(regex = r"^the (?:panel|form) stands (\d+) to the right and (\d+) lower than it opened$")]
#[then(regex = r"^the (?:panel|form) stands (\d+) to the right and (\d+) lower than it opened$")]
fn panel_moved(w: &mut Gui, dx: f32, dy: f32) {
    let (was, _) = w.was.unwrap_or_else(|| unreachable!("not dragged"));
    let at = panel(w)
        .unwrap_or_else(|| unreachable!("no panel"))
        .absolute_position();
    assert_eq!((at.x - was.x, at.y - was.y), (dx, dy));
}

fn foot(w: &Gui) -> Vec<ElementHandle> {
    let f = panel(w).unwrap_or_else(|| unreachable!("no form"));
    let bottom = f.absolute_position().y + f.size().height;
    let mut b: Vec<_> = ElementHandle::query_descendants(&f)
        .match_accessible_role(AccessibleRole::Button)
        .find_all()
        .into_iter()
        .filter(|b| bottom - b.absolute_position().y - b.size().height < 40.0)
        .collect();
    b.sort_by(|l, r| l.absolute_position().x.total_cmp(&r.absolute_position().x));
    b
}

#[given(regex = r#"^the foot of the form holds (".+")$"#)]
#[when(regex = r#"^the foot of the form holds (".+")$"#)]
#[then(regex = r#"^the foot of the form holds (".+")$"#)]
fn foot_holds(w: &mut Gui, said: String) {
    let held: Vec<String> = foot(w)
        .iter()
        .filter_map(|b| Some(b.accessible_label()?.to_string()))
        .collect();
    assert_eq!(held, quoted(&said));
}

#[given(regex = r#"^I click "([^"]+)" at the foot of the form$"#)]
#[when(regex = r#"^I click "([^"]+)" at the foot of the form$"#)]
#[then(regex = r#"^I click "([^"]+)" at the foot of the form$"#)]
fn click_foot(w: &mut Gui, label: String) {
    let b = foot(w)
        .into_iter()
        .find(|b| b.accessible_label().is_some_and(|l| l == label.as_str()))
        .unwrap_or_else(|| unreachable!("no {label:?} at the foot"));
    press_at(w, &b, 1);
}

#[given(regex = r"^the (?:panel|form) stands inside the window$")]
#[when(regex = r"^the (?:panel|form) stands inside the window$")]
#[then(regex = r"^the (?:panel|form) stands inside the window$")]
fn panel_inside(w: &mut Gui) {
    let p = panel(w).unwrap_or_else(|| unreachable!("no panel"));
    let (at, size) = (p.absolute_position(), p.size());
    assert!(at.x >= 0.0 && at.y >= 0.0, "{at:?}");
    assert!(
        at.x + size.width <= w.size.0 && at.y + size.height <= w.size.1,
        "{at:?} {size:?}"
    );
}

#[given(regex = r"^the (?:panel|form) is (\d+) narrower and (\d+) shorter than it opened$")]
#[when(regex = r"^the (?:panel|form) is (\d+) narrower and (\d+) shorter than it opened$")]
#[then(regex = r"^the (?:panel|form) is (\d+) narrower and (\d+) shorter than it opened$")]
fn panel_resized(w: &mut Gui, dx: f32, dy: f32) {
    let (_, was) = w.was.unwrap_or_else(|| unreachable!("not dragged"));
    let size = panel(w).unwrap_or_else(|| unreachable!("no panel")).size();
    assert_eq!((was.width - size.width, was.height - size.height), (dx, dy));
}

#[given(regex = r"^I click outside the panel$")]
#[when(regex = r"^I click outside the panel$")]
#[then(regex = r"^I click outside the panel$")]
fn click_outside_panel(w: &mut Gui) {
    click_outside(w);
}

#[given(regex = r"^no panel is open$")]
#[when(regex = r"^no panel is open$")]
#[then(regex = r"^no panel is open$")]
fn no_panel(w: &mut Gui) {
    assert!(panel(w).is_none());
}

#[given(regex = r"^the panel is open$")]
#[when(regex = r"^the panel is open$")]
#[then(regex = r"^the panel is open$")]
fn a_panel(w: &mut Gui) {
    assert!(panel(w).is_some());
}

#[given(regex = r#"^the panel is headed "([^"]+)"$"#)]
#[when(regex = r#"^the panel is headed "([^"]+)"$"#)]
#[then(regex = r#"^the panel is headed "([^"]+)"$"#)]
fn panel_headed(w: &mut Gui, said: String) {
    let p = panel(w).unwrap_or_else(|| unreachable!("no panel"));
    assert!(
        all(w, AccessibleRole::Text)
            .iter()
            .any(|t| inside(&p, t) && t.accessible_label().is_some_and(|l| same(&l, &said))),
        "the panel is not headed {said:?}"
    );
}

fn calendar(w: &Gui) -> (String, String) {
    let f = w.ui().global::<cairn_desktop::Form>();
    (f.get_month().into(), f.get_year().into())
}

#[given("no list is open")]
#[when("no list is open")]
#[then("no list is open")]
fn no_list(w: &mut Gui) {
    let f = w.ui().global::<cairn_desktop::Form>();
    assert_eq!(f.get_picking(), "", "a list is open");
}

fn cells(w: &Gui) -> Vec<String> {
    let f = w.ui().global::<cairn_desktop::Form>();
    f.get_cells().iter().map(|c| c.said.to_string()).collect()
}

#[given(regex = r#"^the calendar is open on "([^"]+)"$"#)]
#[when(regex = r#"^the calendar is open on "([^"]+)"$"#)]
#[then(regex = r#"^the calendar is open on "([^"]+)"$"#)]
fn calendar_on(w: &mut Gui, day: String) {
    let d = one(w, AccessibleRole::Button, &day);
    assert_eq!(
        d.accessible_checked(),
        Some(true),
        "the calendar is not on {day}"
    );
}

#[given(regex = r#"^I click the day "([^"]+)" on the calendar$"#)]
#[when(regex = r#"^I click the day "([^"]+)" on the calendar$"#)]
#[then(regex = r#"^I click the day "([^"]+)" on the calendar$"#)]
fn click_day(w: &mut Gui, day: String) {
    let d = one(w, AccessibleRole::Button, &day);
    press_at(w, &d, 1);
}

#[given(regex = r"^I click the calendar's (month|year)$")]
#[when(regex = r"^I click the calendar's (month|year)$")]
#[then(regex = r"^I click the calendar's (month|year)$")]
fn click_head(w: &mut Gui, which: String) {
    let (month, year) = calendar(w);
    let said = if which == "month" { month } else { year };
    let h = one(w, AccessibleRole::Button, &said);
    press_at(w, &h, 1);
}

#[given(regex = r#"^I click the (?:month|year) "([^"]+)"$"#)]
#[when(regex = r#"^I click the (?:month|year) "([^"]+)"$"#)]
#[then(regex = r#"^I click the (?:month|year) "([^"]+)"$"#)]
fn click_cell(w: &mut Gui, said: String) {
    let c = one(w, AccessibleRole::Button, &said);
    press_at(w, &c, 1);
}

const SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[given("the calendar offers the twelve months")]
#[when("the calendar offers the twelve months")]
#[then("the calendar offers the twelve months")]
fn twelve_months(w: &mut Gui) {
    assert_eq!(cells(w), SHORT);
    for m in SHORT {
        one(w, AccessibleRole::Button, m);
    }
}

#[given(regex = r"^the calendar offers the twelve months of (\d+)$")]
#[when(regex = r"^the calendar offers the twelve months of (\d+)$")]
#[then(regex = r"^the calendar offers the twelve months of (\d+)$")]
fn twelve_months_of(w: &mut Gui, year: String) {
    twelve_months(w);
    assert_eq!(calendar(w).1, year);
}

#[given(regex = r"^the calendar shows ([A-Z][a-z]+)$")]
#[when(regex = r"^the calendar shows ([A-Z][a-z]+)$")]
#[then(regex = r"^the calendar shows ([A-Z][a-z]+)$")]
fn calendar_shows(w: &mut Gui, month: String) {
    assert_eq!(calendar(w).0, month);
    assert!(cells(w).is_empty(), "the calendar offers {:?}", cells(w));
    one(w, AccessibleRole::Button, &month);
}

#[given("the calendar offers the years around the one shown")]
#[when("the calendar offers the years around the one shown")]
#[then("the calendar offers the years around the one shown")]
fn years_around(w: &mut Gui) {
    let shown: i64 = calendar(w).1.parse().unwrap_or_default();
    let want: Vec<String> = (shown - 4..shown + 8).map(|y| y.to_string()).collect();
    assert_eq!(cells(w), want);
}

#[given(regex = r#"^today is "([^"]+)"$"#)]
#[when(regex = r#"^today is "([^"]+)"$"#)]
#[then(regex = r#"^today is "([^"]+)"$"#)]
fn today_is(w: &mut Gui, day: String) {
    w.today = day;
    if let Some(ui) = &w.ui {
        ui.set_today(w.today.clone().into());
    }
}

#[given(regex = r"^I added (\d+) objectives$")]
#[when(regex = r"^I added (\d+) objectives$")]
#[then(regex = r"^I added (\d+) objectives$")]
fn added_objectives(w: &mut Gui, n: u32) {
    for i in 1..=n {
        w.ask(Request::new("objective.new").text("title", &format!("Objective {i}")));
    }
}

#[given(regex = r#"^I added a task titled "([^"]+)" serving objectives (\d+) and (\d+)$"#)]
#[when(regex = r#"^I added a task titled "([^"]+)" serving objectives (\d+) and (\d+)$"#)]
#[then(regex = r#"^I added a task titled "([^"]+)" serving objectives (\d+) and (\d+)$"#)]
fn added_serving_two(w: &mut Gui, title: String, a: String, b: String) {
    w.ask(
        Request::new("task.new")
            .text("title", &title)
            .list("objective", &[&a, &b]),
    );
}

#[given(regex = r"^objective (\d+) is reached$")]
#[when(regex = r"^objective (\d+) is reached$")]
#[then(regex = r"^objective (\d+) is reached$")]
fn objective_reached(w: &mut Gui, n: String) {
    w.ask(
        Request::new("objective.edit")
            .text("number", &n)
            .text("state", "reached"),
    );
}

#[given(regex = r#"^objective (\d+) is due "([^"]+)"$"#)]
#[when(regex = r#"^objective (\d+) is due "([^"]+)"$"#)]
#[then(regex = r#"^objective (\d+) is due "([^"]+)"$"#)]
fn objective_due(w: &mut Gui, n: String, day: String) {
    w.ask(
        Request::new("objective.edit")
            .text("number", &n)
            .text("deadline", &day),
    );
}

fn objective_of(w: &Gui, n: u64) -> Option<J> {
    let all = w.ask(Request::new("objective.list"));
    all["objectives"]
        .as_array()?
        .iter()
        .find(|o| o["number"] == n)
        .cloned()
}

#[given(regex = r#"^objective (\d+) stands "([^"]+)"$"#)]
#[when(regex = r#"^objective (\d+) stands "([^"]+)"$"#)]
#[then(regex = r#"^objective (\d+) stands "([^"]+)"$"#)]
fn objective_stands(w: &mut Gui, n: u64, state: String) {
    assert_eq!(objective_of(w, n).unwrap()["state"], state.as_str());
}

#[given(regex = r"^objective (\d+) sits under objective (\d+)$")]
#[when(regex = r"^objective (\d+) sits under objective (\d+)$")]
#[then(regex = r"^objective (\d+) sits under objective (\d+)$")]
fn objective_under(w: &mut Gui, n: u64, parent: u64) {
    assert_eq!(objective_of(w, n).unwrap()["parent"], parent);
}

#[given(regex = r"^objective (\d+) (is gone|stands on its own|is still there)$")]
#[when(regex = r"^objective (\d+) (is gone|stands on its own|is still there)$")]
#[then(regex = r"^objective (\d+) (is gone|stands on its own|is still there)$")]
fn objective_is(w: &mut Gui, n: u64, is: String) {
    let o = objective_of(w, n);
    match is.as_str() {
        "is gone" => assert!(o.is_none(), "objective {n} is there"),
        "is still there" => assert!(o.is_some(), "objective {n} is gone"),
        _ => assert!(o.unwrap()["parent"].is_null()),
    }
}

fn task_of(w: &Gui, n: &str) -> J {
    w.ask(Request::new("task.show").text("number", n))
}

#[given(regex = r"^task (\d+) serves (nothing|objective \d+)$")]
#[when(regex = r"^task (\d+) serves (nothing|objective \d+)$")]
#[then(regex = r"^task (\d+) serves (nothing|objective \d+)$")]
fn task_serves(w: &mut Gui, n: String, what: String) {
    let served: Vec<u64> = task_of(w, &n)["objectives"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|o| o.as_u64().or_else(|| o["number"].as_u64()))
        .collect();
    let want: Vec<u64> = what
        .strip_prefix("objective ")
        .and_then(|x| x.parse().ok())
        .into_iter()
        .collect();
    assert_eq!(served, want);
}

fn tree(w: &Gui) -> ElementHandle {
    all(w, AccessibleRole::Tree)
        .into_iter()
        .next()
        .unwrap_or_else(|| unreachable!("no tree of objectives"))
}

fn objective_rows(w: &Gui) -> Vec<ElementHandle> {
    let mut rows: Vec<ElementHandle> = tree(w)
        .query_descendants()
        .match_accessible_role(AccessibleRole::ListItem)
        .find_all();
    rows.sort_by(|a, b| a.absolute_position().y.total_cmp(&b.absolute_position().y));
    rows
}

fn objective_row(w: &Gui, title: &str) -> ElementHandle {
    objective_rows(w)
        .into_iter()
        .find(|r| r.accessible_label().is_some_and(|l| same(&l, title)))
        .unwrap_or_else(|| unreachable!("no objective reads {title:?}"))
}

#[given(regex = r#"^the objectives (?:shown )?read (".*)$"#)]
#[when(regex = r#"^the objectives (?:shown )?read (".*)$"#)]
#[then(regex = r#"^the objectives (?:shown )?read (".*)$"#)]
fn objectives_read(w: &mut Gui, said: String) {
    let read: Vec<String> = objective_rows(w)
        .iter()
        .filter_map(|r| Some(r.accessible_label()?.to_string()))
        .collect();
    assert_eq!(read, quoted(&said));
}

#[given(regex = r#"^the objective "([^"]+)" is chosen$"#)]
#[when(regex = r#"^the objective "([^"]+)" is chosen$"#)]
#[then(regex = r#"^the objective "([^"]+)" is chosen$"#)]
fn objective_chosen(w: &mut Gui, title: String) {
    assert_eq!(
        objective_row(w, &title).accessible_item_selected(),
        Some(true)
    );
}

#[given(regex = r#"^I click the chevron of "([^"]+)"$"#)]
#[when(regex = r#"^I click the chevron of "([^"]+)"$"#)]
#[then(regex = r#"^I click the chevron of "([^"]+)"$"#)]
fn click_chevron(w: &mut Gui, title: String) {
    let chevron = tree(w)
        .query_descendants()
        .match_accessible_role(AccessibleRole::Button)
        .find_all()
        .into_iter()
        .find(|e| e.accessible_label().is_some_and(|l| same(&l, &title)))
        .unwrap_or_else(|| unreachable!("no chevron for {title:?}"));
    press_at(w, &chevron, 1);
}

fn detail(w: &Gui) -> ElementHandle {
    all(w, AccessibleRole::Groupbox)
        .into_iter()
        .next()
        .unwrap_or_else(|| unreachable!("no objective in detail"))
}

#[given(regex = r#"^I click the task "([^"]+)" in the detail$"#)]
#[when(regex = r#"^I click the task "([^"]+)" in the detail$"#)]
#[then(regex = r#"^I click the task "([^"]+)" in the detail$"#)]
fn click_detail_task(w: &mut Gui, title: String) {
    let line = detail(w)
        .query_descendants()
        .match_accessible_role(AccessibleRole::ListItem)
        .find_all()
        .into_iter()
        .find(|e| e.accessible_label().is_some_and(|l| same(&l, &title)))
        .unwrap_or_else(|| unreachable!("no task {title:?} in the detail"));
    press_at(w, &line, 1);
}

#[given(regex = r#"^the detail is headed "([^"]+)"$"#)]
#[when(regex = r#"^the detail is headed "([^"]+)"$"#)]
#[then(regex = r#"^the detail is headed "([^"]+)"$"#)]
fn detail_headed(w: &mut Gui, title: String) {
    assert_eq!(
        detail(w).accessible_label().unwrap_or_default(),
        title.as_str()
    );
}

#[given(regex = r#"^the detail says "([^"]+)"$"#)]
#[when(regex = r#"^the detail says "([^"]+)"$"#)]
#[then(regex = r#"^the detail says "([^"]+)"$"#)]
fn detail_says(w: &mut Gui, said: String) {
    let found = detail(w)
        .query_descendants()
        .match_predicate({
            let said = said.clone();
            move |e| e.accessible_label().is_some_and(|l| l.contains(&said))
        })
        .find_first();
    assert!(found.is_some(), "the detail does not say {said:?}");
}

fn row_point(row: &ElementHandle, part: f32, x: f32) -> slint::LogicalPosition {
    let (at, size) = (row.absolute_position(), row.size());
    slint::LogicalPosition::new(at.x + x, at.y + size.height * part)
}

fn take(w: &Gui, title: &str) {
    let from = row_point(&objective_row(w, title), 0.5, 120.0);
    let window = w.ui().window();
    window.dispatch_event(WindowEvent::PointerMoved { position: from });
    window.dispatch_event(WindowEvent::PointerPressed {
        position: from,
        button: PointerEventButton::Left,
    });
    for dy in [6.0, 12.0] {
        let position = slint::LogicalPosition::new(from.x, from.y + dy);
        window.dispatch_event(WindowEvent::PointerMoved { position });
    }
}

fn carry_to(w: &Gui, to: slint::LogicalPosition) {
    w.ui()
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position: to });
}

fn let_go(w: &Gui, at: slint::LogicalPosition) {
    w.ui()
        .window()
        .dispatch_event(WindowEvent::PointerReleased {
            position: at,
            button: PointerEventButton::Left,
        });
}

fn part_of(where_: &str) -> f32 {
    match where_ {
        "above" => 0.1,
        "below" => 0.9,
        _ => 0.5,
    }
}

#[given(regex = r#"^I drag the objective "([^"]+)" (above|below|onto) "([^"]+)"$"#)]
#[when(regex = r#"^I drag the objective "([^"]+)" (above|below|onto) "([^"]+)"$"#)]
#[then(regex = r#"^I drag the objective "([^"]+)" (above|below|onto) "([^"]+)"$"#)]
fn drag_objective(w: &mut Gui, title: String, where_: String, onto: String) {
    take(w, &title);
    let to = row_point(&objective_row(w, &onto), part_of(&where_), 120.0);
    carry_to(w, to);
    let_go(w, to);
}

#[given(regex = r#"^I hold the objective "([^"]+)" over "([^"]+)" for (\d+) ms$"#)]
#[when(regex = r#"^I hold the objective "([^"]+)" over "([^"]+)" for (\d+) ms$"#)]
#[then(regex = r#"^I hold the objective "([^"]+)" over "([^"]+)" for (\d+) ms$"#)]
fn hold_objective(w: &mut Gui, title: String, over: String, ms: u64) {
    take(w, &title);
    carry_to(w, row_point(&objective_row(w, &over), 0.5, 120.0));
    slint::platform::update_timers_and_animations();
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
    slint::platform::update_timers_and_animations();
}

#[given(regex = r#"^I hold the objective "([^"]+)" below "([^"]+)", left of its indent$"#)]
#[when(regex = r#"^I hold the objective "([^"]+)" below "([^"]+)", left of its indent$"#)]
#[then(regex = r#"^I hold the objective "([^"]+)" below "([^"]+)", left of its indent$"#)]
fn hold_left(w: &mut Gui, title: String, under: String) {
    take(w, &title);
    carry_to(w, row_point(&objective_row(w, &under), 0.9, 4.0));
}

#[given(regex = r#"^I let the objective go below "([^"]+)"$"#)]
#[when(regex = r#"^I let the objective go below "([^"]+)"$"#)]
#[then(regex = r#"^I let the objective go below "([^"]+)"$"#)]
fn let_objective_go(w: &mut Gui, under: String) {
    let to = row_point(&objective_row(w, &under), 0.9, 120.0);
    carry_to(w, to);
    let_go(w, to);
}

#[given(regex = r#"^the landing says "([^"]+)"$"#)]
#[when(regex = r#"^the landing says "([^"]+)"$"#)]
#[then(regex = r#"^the landing says "([^"]+)"$"#)]
fn landing_says(w: &mut Gui, said: String) {
    assert!(
        labelled(w, &said).is_some(),
        "the landing does not say {said:?}"
    );
}

fn late_ink(w: &Gui, title: &str) -> Option<String> {
    let row = objective_row(w, title);
    let found = row
        .query_descendants()
        .match_predicate(|e| e.accessible_description().is_some_and(|d| d == "late"))
        .find_first();
    found.and_then(|e| Some(e.accessible_label()?.to_string()))
}

#[given(regex = r#"^the objective "([^"]+)" ends in the late ink with "([^"]+)"$"#)]
#[when(regex = r#"^the objective "([^"]+)" ends in the late ink with "([^"]+)"$"#)]
#[then(regex = r#"^the objective "([^"]+)" ends in the late ink with "([^"]+)"$"#)]
fn ends_late(w: &mut Gui, title: String, said: String) {
    assert_eq!(late_ink(w, &title), Some(said));
}

#[given(regex = r#"^the objective "([^"]+)" says nothing in the late ink$"#)]
#[when(regex = r#"^the objective "([^"]+)" says nothing in the late ink$"#)]
#[then(regex = r#"^the objective "([^"]+)" says nothing in the late ink$"#)]
fn says_nothing_late(w: &mut Gui, title: String) {
    assert_eq!(late_ink(w, &title), None);
}

#[given(regex = r#"^I rest the pointer on what "([^"]+)" hides$"#)]
#[when(regex = r#"^I rest the pointer on what "([^"]+)" hides$"#)]
#[then(regex = r#"^I rest the pointer on what "([^"]+)" hides$"#)]
fn rest_on_hidden(w: &mut Gui, title: String) {
    let row = objective_row(w, &title);
    let said = row
        .query_descendants()
        .match_predicate(|e| e.accessible_description().is_some_and(|d| d == "late"))
        .find_first()
        .unwrap_or_else(|| unreachable!("{title:?} hides nothing"));
    let (at, size) = (said.absolute_position(), said.size());
    let position = slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    w.ui()
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
}

#[given(regex = r#"^the bubble holds the line "([^"]+)"$"#)]
#[when(regex = r#"^the bubble holds the line "([^"]+)"$"#)]
#[then(regex = r#"^the bubble holds the line "([^"]+)"$"#)]
fn bubble_holds(w: &mut Gui, said: String) {
    assert!(labelled(w, &said).is_some(), "no bubble says {said:?}");
}

#[given(regex = r#"^the list reads (".*)$"#)]
#[when(regex = r#"^the list reads (".*)$"#)]
#[then(regex = r#"^the list reads (".*)$"#)]
fn list_reads(w: &mut Gui, said: String) {
    let read: Vec<String> = all(w, AccessibleRole::ListItem)
        .into_iter()
        .filter(|e| e.accessible_description().is_some_and(|d| d == "choice"))
        .filter_map(|e| Some(e.accessible_label()?.to_string()))
        .collect();
    assert_eq!(read, quoted(&said));
}

fn deletion_rows(w: &Gui) -> Vec<String> {
    panel(w)
        .map(|p| {
            p.query_descendants()
                .match_accessible_role(AccessibleRole::ListItem)
                .find_all()
        })
        .unwrap_or_default()
        .into_iter()
        .filter_map(|e| Some(e.accessible_label()?.to_string()))
        .collect()
}

#[given(regex = r#"^the deletion asks about (".*)$"#)]
#[when(regex = r#"^the deletion asks about (".*)$"#)]
#[then(regex = r#"^the deletion asks about (".*)$"#)]
fn deletion_asks(w: &mut Gui, said: String) {
    let rows = deletion_rows(w);
    for want in quoted(&said) {
        assert!(
            rows.iter().any(|r| r.starts_with(&want)),
            "no row for {want:?} in {rows:?}"
        );
    }
}

#[given(regex = r#"^the deletion asks about the tasks "([^"]+)"$"#)]
#[when(regex = r#"^the deletion asks about the tasks "([^"]+)"$"#)]
#[then(regex = r#"^the deletion asks about the tasks "([^"]+)"$"#)]
fn deletion_asks_tasks(w: &mut Gui, said: String) {
    assert!(deletion_rows(w).contains(&said), "no tasks {said:?} asked");
}

fn confirm(w: &Gui) -> Option<ElementHandle> {
    all(w, AccessibleRole::Button)
        .into_iter()
        .find(|e| e.accessible_description().is_some_and(|d| d == "confirm"))
}

#[given(regex = r"^the deletion cannot be confirmed yet$")]
#[when(regex = r"^the deletion cannot be confirmed yet$")]
#[then(regex = r"^the deletion cannot be confirmed yet$")]
fn not_confirmable(w: &mut Gui) {
    assert!(confirm(w).is_none());
}

#[given(regex = r#"^the deletion is confirmed by "([^"]+)"$"#)]
#[when(regex = r#"^the deletion is confirmed by "([^"]+)"$"#)]
#[then(regex = r#"^the deletion is confirmed by "([^"]+)"$"#)]
fn confirmed_by(w: &mut Gui, said: String) {
    let c = confirm(w).unwrap_or_else(|| unreachable!("nothing confirms"));
    assert_eq!(c.accessible_label().unwrap_or_default(), said.as_str());
}

#[given(regex = r"^I confirm the deletion$")]
#[when(regex = r"^I confirm the deletion$")]
#[then(regex = r"^I confirm the deletion$")]
fn confirm_deletion(w: &mut Gui) {
    let c = confirm(w).unwrap_or_else(|| unreachable!("nothing confirms"));
    press_at(w, &c, 1);
}

#[given(regex = r#"^I choose "([^"]+)" for (?:the tasks|"([^"]+)")$"#)]
#[when(regex = r#"^I choose "([^"]+)" for (?:the tasks|"([^"]+)")$"#)]
#[then(regex = r#"^I choose "([^"]+)" for (?:the tasks|"([^"]+)")$"#)]
fn choose_for(w: &mut Gui, fate: String, who: String) {
    let rows = panel(w)
        .map(|p| {
            p.query_descendants()
                .match_accessible_role(AccessibleRole::ListItem)
                .find_all()
        })
        .unwrap_or_default();
    let row = match who.is_empty() {
        true => rows.last().cloned(),
        false => rows
            .into_iter()
            .find(|r| r.accessible_label().is_some_and(|l| l.starts_with(&who))),
    }
    .unwrap_or_else(|| unreachable!("no row for {who:?}"));
    let button = row
        .query_descendants()
        .match_predicate({
            let fate = fate.clone();
            move |e| e.accessible_label().is_some_and(|l| same(&l, &fate))
        })
        .find_first()
        .unwrap_or_else(|| unreachable!("no {fate:?} for {who:?}"));
    press_at(w, &button, 1);
}

#[given(regex = r"^what is chosen is in sight$")]
#[when(regex = r"^what is chosen is in sight$")]
#[then(regex = r"^what is chosen is in sight$")]
fn chosen_in_sight(w: &mut Gui) {
    let t = tree(w);
    let row = objective_rows(w)
        .into_iter()
        .find(|r| r.accessible_item_selected() == Some(true))
        .unwrap_or_else(|| unreachable!("nothing chosen"));
    let (top, high) = (t.absolute_position().y, t.size().height);
    let (y, h) = (row.absolute_position().y, row.size().height);
    assert!(
        y >= top && y + h <= top + high,
        "row at {y}..{} outside {top}..{}",
        y + h,
        top + high
    );
}

#[given(regex = r#"^the list says(?: under it)? "([^"]+)"$"#)]
#[when(regex = r#"^the list says(?: under it)? "([^"]+)"$"#)]
#[then(regex = r#"^the list says(?: under it)? "([^"]+)"$"#)]
fn list_says(w: &mut Gui, said: String) {
    assert!(
        labelled(w, &said).is_some(),
        "the list does not say {said:?}"
    );
}

#[given(regex = r"^objective (\d+) is (not )?ticked$")]
#[when(regex = r"^objective (\d+) is (not )?ticked$")]
#[then(regex = r"^objective (\d+) is (not )?ticked$")]
fn objective_ticked(w: &mut Gui, n: u64, not: String) {
    let title = objective_of(w, n).unwrap()["title"]
        .as_str()
        .unwrap()
        .to_string();
    let tick = all(w, AccessibleRole::Checkbox)
        .into_iter()
        .find(|e| e.accessible_label().is_some_and(|l| l.ends_with(&title)))
        .unwrap_or_else(|| unreachable!("no tick for {title:?}"));
    assert_eq!(tick.accessible_checked(), Some(not.is_empty()));
}

#[given(regex = r#"^the window tells "([^"]+)"$"#)]
#[when(regex = r#"^the window tells "([^"]+)"$"#)]
#[then(regex = r#"^the window tells "([^"]+)"$"#)]
fn window_tells(w: &mut Gui, said: String) {
    let said = cairn_text::keys(&said);
    assert!(
        labelled(w, &said).is_some(),
        "the window does not tell {said:?}"
    );
}

#[given(regex = r#"^I press "([^"]+)" (\d+) times$"#)]
#[when(regex = r#"^I press "([^"]+)" (\d+) times$"#)]
#[then(regex = r#"^I press "([^"]+)" (\d+) times$"#)]
fn press_times(w: &mut Gui, chord: String, n: usize) {
    for _ in 0..n {
        press(w, chord.clone());
    }
}

#[given(regex = r#"^the switch "([^"]+)" is (on|off)$"#)]
#[when(regex = r#"^the switch "([^"]+)" is (on|off)$"#)]
#[then(regex = r#"^the switch "([^"]+)" is (on|off)$"#)]
fn switch_is(w: &mut Gui, name: String, state: String) {
    let on = one(w, AccessibleRole::Switch, &name).accessible_checked();
    assert_eq!(on, Some(state == "on"), "{name}");
}

#[given(regex = r#"^I click the switch "([^"]+)"$"#)]
#[when(regex = r#"^I click the switch "([^"]+)"$"#)]
#[then(regex = r#"^I click the switch "([^"]+)"$"#)]
fn click_switch(w: &mut Gui, name: String) {
    let s = one(w, AccessibleRole::Switch, &name);
    press_at(w, &s, 1);
}

#[given(regex = r#"^the setting "([^"]+)" is "([^"]*)"$"#)]
#[when(regex = r#"^the setting "([^"]+)" is "([^"]*)"$"#)]
#[then(regex = r#"^the setting "([^"]+)" is "([^"]*)"$"#)]
fn setting_is(w: &mut Gui, key: String, value: String) {
    assert_eq!(setting_of(w, &key)["value"], value.as_str(), "{key}");
}

#[given(regex = r#"^I open the list "([^"]+)"$"#)]
#[when(regex = r#"^I open the list "([^"]+)"$"#)]
#[then(regex = r#"^I open the list "([^"]+)"$"#)]
fn open_list(w: &mut Gui, name: String) {
    let l = one(w, AccessibleRole::Combobox, &name);
    press_at(w, &l, 1);
}

#[given(regex = r#"^the list offers (".+")$"#)]
#[when(regex = r#"^the list offers (".+")$"#)]
#[then(regex = r#"^the list offers (".+")$"#)]
fn list_offers(w: &mut Gui, said: String) {
    for word in quoted(&said) {
        assert!(
            labelled(w, &word).is_some(),
            "the list does not offer {word}"
        );
    }
}

#[given(regex = r#"^the list does not offer "([^"]+)"$"#)]
#[when(regex = r#"^the list does not offer "([^"]+)"$"#)]
#[then(regex = r#"^the list does not offer "([^"]+)"$"#)]
fn list_does_not_offer(w: &mut Gui, word: String) {
    let offered = ElementHandle::query_descendants(&w.ui().root_element())
        .match_accessible_role(AccessibleRole::Checkbox)
        .match_accessible_label(&word)
        .find_all();
    assert!(offered.is_empty(), "the list offers {word}");
}

#[given(regex = r#"^the label "([^"]+)" is kept for objectives$"#)]
fn kept_for_objectives(w: &mut Gui, label: String) {
    w.ask(
        Request::new("label.new")
            .text("label", &label)
            .text("scope", "objectives"),
    );
}

#[given(regex = r#"^I choose "([^"]+)" in the list "([^"]+)"$"#)]
#[when(regex = r#"^I choose "([^"]+)" in the list "([^"]+)"$"#)]
#[then(regex = r#"^I choose "([^"]+)" in the list "([^"]+)"$"#)]
fn choose_in_list(w: &mut Gui, word: String, name: String) {
    let list = one(w, AccessibleRole::Combobox, &name);
    let item = one(w, AccessibleRole::Button, &word);
    let (at, size, from) = (
        list.absolute_position(),
        list.size(),
        item.absolute_position(),
    );
    let position = slint::LogicalPosition::new(
        at.x + from.x + item.size().width / 2.0,
        at.y + size.height + 4.0 + from.y + item.size().height / 2.0,
    );
    let window = w.ui().window();
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

#[given(regex = r#"^the slider "([^"]+)" stands at (\d+), said "([^"]+)"$"#)]
#[when(regex = r#"^the slider "([^"]+)" stands at (\d+), said "([^"]+)"$"#)]
#[then(regex = r#"^the slider "([^"]+)" stands at (\d+), said "([^"]+)"$"#)]
fn slider_at(w: &mut Gui, name: String, at: String, said: String) {
    let s = one(w, AccessibleRole::Slider, &name);
    assert_eq!(s.accessible_value().unwrap_or_default(), at.as_str());
    assert!(labelled(w, &said).is_some(), "nothing says {said}");
}

#[given(regex = r#"^I set the slider "([^"]+)" to (\d+)$"#)]
#[when(regex = r#"^I set the slider "([^"]+)" to (\d+)$"#)]
#[then(regex = r#"^I set the slider "([^"]+)" to (\d+)$"#)]
fn set_slider(w: &mut Gui, name: String, to: String) {
    one(w, AccessibleRole::Slider, &name).set_accessible_value(to);
}

#[given(regex = r"^the settings offer (\d+) swatches$")]
#[when(regex = r"^the settings offer (\d+) swatches$")]
#[then(regex = r"^the settings offer (\d+) swatches$")]
fn swatches(w: &mut Gui, n: usize) {
    assert_eq!(all(w, AccessibleRole::RadioButton).len(), n);
}

#[given(regex = r#"^I click the swatch "([^"]+)"$"#)]
#[when(regex = r#"^I click the swatch "([^"]+)"$"#)]
#[then(regex = r#"^I click the swatch "([^"]+)"$"#)]
fn click_swatch(w: &mut Gui, name: String) {
    let s = one(w, AccessibleRole::RadioButton, &name);
    press_at(w, &s, 1);
}

fn setting_of(w: &Gui, key: &str) -> J {
    w.ask(Request::new("config.show"))["settings"]
        .as_array()
        .and_then(|all| all.iter().find(|s| s["key"] == key).cloned())
        .unwrap_or_default()
}

#[given(regex = r#"^the settings of the workspace "[^"]+" are written by hand:$"#)]
#[when(regex = r#"^the settings of the workspace "[^"]+" are written by hand:$"#)]
#[then(regex = r#"^the settings of the workspace "[^"]+" are written by hand:$"#)]
fn written_by_hand(w: &mut Gui, step: &cucumber::gherkin::Step) {
    let mut section = String::new();
    for line in step
        .docstring
        .clone()
        .unwrap_or_default()
        .lines()
        .map(str::trim)
    {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = format!("{name}.");
        } else if let Some((key, value)) = line.split_once('=') {
            w.ask(
                Request::new("config.set")
                    .text("key", &format!("{section}{}", key.trim()))
                    .text("value", value.trim().trim_matches('"'))
                    .text("level", "device"),
            );
        }
    }
}

fn frame_after(ms: u64) {
    slint::platform::update_timers_and_animations();
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
    slint::platform::update_timers_and_animations();
}

#[given("the window draws its first frame")]
#[when("the window draws its first frame")]
#[then("the window draws its first frame")]
fn first_frame(_: &mut Gui) {
    frame_after(16);
}

#[given(regex = r"^the window draws a frame (\d+) seconds? later$")]
#[when(regex = r"^the window draws a frame (\d+) seconds? later$")]
#[then(regex = r"^the window draws a frame (\d+) seconds? later$")]
fn frame_later(_: &mut Gui, seconds: u64) {
    frame_after(seconds * 1000);
}

#[given(regex = r"^(a|no) cairn is being built$")]
#[when(regex = r"^(a|no) cairn is being built$")]
#[then(regex = r"^(a|no) cairn is being built$")]
fn being_built(w: &mut Gui, said: String) {
    let playing = w.ui().global::<cairn_desktop::Motion>().get_playing();
    assert_eq!(playing, said == "a", "a cairn is being built: {playing}");
}

#[given(regex = r#"^the board is arriving by "([^"]+)"$"#)]
#[when(regex = r#"^the board is arriving by "([^"]+)"$"#)]
#[then(regex = r#"^the board is arriving by "([^"]+)"$"#)]
fn arriving_by(w: &mut Gui, name: String) {
    let m = w.ui().global::<cairn_desktop::Motion>();
    assert!(
        m.get_playing() && m.get_name() == name,
        "the board is arriving by {:?}: {}",
        m.get_name(),
        m.get_playing()
    );
}

#[given("the help is open")]
#[when("the help is open")]
#[then("the help is open")]
fn help_open(w: &mut Gui) {
    assert_eq!(w.ui().get_overlay(), "help");
}

#[given(regex = r#"^I click the control of "([^"]+)"$"#)]
#[when(regex = r#"^I click the control of "([^"]+)"$"#)]
#[then(regex = r#"^I click the control of "([^"]+)"$"#)]
fn click_control(w: &mut Gui, key: String) {
    let name = key.rsplit('.').next().unwrap_or_default();
    let said = cairn_text::message(&format!("desktop-{name}-choose"), &[]).unwrap_or_default();
    let row = row_of(w, &key);
    let control = ElementHandle::query_descendants(&w.ui().root_element())
        .match_predicate({
            let said = said.clone();
            move |e| {
                e.accessible_label().is_some_and(|l| l == said.as_str())
                    || e.accessible_description()
                        .is_some_and(|d| d == said.as_str())
            }
        })
        .find_all()
        .into_iter()
        .find(|e| inside(&row, e))
        .unwrap_or_else(|| unreachable!("{key} offers no {said:?}"));
    press_at(w, &control, 1);
}

#[given(regex = r#"^I walk the intro chooser to "([^"]+)"$"#)]
#[when(regex = r#"^I walk the intro chooser to "([^"]+)"$"#)]
#[then(regex = r#"^I walk the intro chooser to "([^"]+)"$"#)]
fn walk_intros(w: &mut Gui, name: String) {
    for _ in 0..20 {
        if w.ui().global::<cairn_desktop::Motion>().get_name() == name {
            return;
        }
        press(w, "down".into());
    }
    unreachable!("the intro chooser never reached {name:?}");
}

#[given(
    regex = r#"^the settings of the workspace "[^"]+" (say|do not say) `([^ ]+) = "([^"]*)"`$"#
)]
#[when(regex = r#"^the settings of the workspace "[^"]+" (say|do not say) `([^ ]+) = "([^"]*)"`$"#)]
#[then(regex = r#"^the settings of the workspace "[^"]+" (say|do not say) `([^ ]+) = "([^"]*)"`$"#)]
fn settings_say(w: &mut Gui, says: String, key: String, value: String) {
    let all = w.ask(Request::new("config.show"))["settings"].clone();
    let found = all.as_array().into_iter().flatten().any(|s| {
        s["key"]
            .as_str()
            .is_some_and(|k| k.rsplit('.').next() == Some(&key))
            && s["value"] == value.as_str()
            && s["from"] == "device"
    });
    assert_eq!(
        found,
        says == "say",
        "the settings say {key} = {value:?}: {found}"
    );
}

#[given(regex = r#"^the configuration reads "([^"]+)" only here$"#)]
#[when(regex = r#"^the configuration reads "([^"]+)" only here$"#)]
#[then(regex = r#"^the configuration reads "([^"]+)" only here$"#)]
fn read_only_here(w: &mut Gui, key: String) {
    assert_eq!(
        setting_of(w, &key)["from"],
        "device",
        "{key} is read from elsewhere"
    );
}

fn row_of(w: &Gui, key: &str) -> ElementHandle {
    one(w, AccessibleRole::ListItem, key)
}

fn texts_in(w: &Gui, e: &ElementHandle) -> Vec<String> {
    all(w, AccessibleRole::Text)
        .iter()
        .filter(|t| inside(e, t))
        .filter_map(|t| t.accessible_label().map(|l| l.to_string()))
        .collect()
}

#[given(regex = r#"^the sections read (".*)$"#)]
#[when(regex = r#"^the sections read (".*)$"#)]
#[then(regex = r#"^the sections read (".*)$"#)]
fn sections_read(w: &mut Gui, said: String) {
    let words: Vec<String> = ["look", "tabs", "time", "archive", "agent"]
        .iter()
        .map(|s| cairn_text::message(&format!("desktop-section-{s}"), &[]).unwrap_or_default())
        .collect();
    let p = panel(w).unwrap_or_else(|| unreachable!("no panel"));
    let (at, size) = (p.absolute_position(), p.size());
    let mut got: Vec<String> = vec![];
    for _ in 0..30 {
        let mut seen: Vec<(f32, String)> = all(w, AccessibleRole::Text)
            .iter()
            .filter_map(|t| {
                let (x, y) = (t.absolute_position().x, t.absolute_position().y);
                let l = t.accessible_label()?.to_string();
                let within = x >= at.x && x <= at.x + size.width && y >= at.y;
                (within && words.contains(&l)).then_some((y, l))
            })
            .collect();
        seen.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, l) in seen {
            if !got.contains(&l) {
                got.push(l);
            }
        }
        let position = centre(&p);
        w.ui()
            .window()
            .dispatch_event(WindowEvent::PointerScrolled {
                position,
                delta_x: 0.0,
                delta_y: -120.0,
            });
        slint::platform::update_timers_and_animations();
    }
    let position = centre(&p);
    w.ui()
        .window()
        .dispatch_event(WindowEvent::PointerScrolled {
            position,
            delta_x: 0.0,
            delta_y: 30.0 * 120.0,
        });
    slint::platform::update_timers_and_animations();
    assert_eq!(got, quoted(&said), "the sections read {got:?}");
}

#[given(regex = r#"^the row "([^"]+)" is named "([^"]+)" over "([^"]+)"$"#)]
#[when(regex = r#"^the row "([^"]+)" is named "([^"]+)" over "([^"]+)"$"#)]
#[then(regex = r#"^the row "([^"]+)" is named "([^"]+)" over "([^"]+)"$"#)]
fn row_named(w: &mut Gui, key: String, name: String, says: String) {
    let texts = texts_in(w, &row_of(w, &key));
    assert!(
        texts.contains(&name),
        "{key} is not named {name:?}: {texts:?}"
    );
    assert!(
        texts.contains(&says),
        "{key} does not say {says:?}: {texts:?}"
    );
}

#[given(regex = r#"^I rest the pointer on the row "([^"]+)"$"#)]
#[when(regex = r#"^I rest the pointer on the row "([^"]+)"$"#)]
#[then(regex = r#"^I rest the pointer on the row "([^"]+)"$"#)]
fn rest_on_row(w: &mut Gui, key: String) {
    let position = centre(&row_of(w, &key));
    w.ui()
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    slint::platform::update_timers_and_animations();
}

#[given(regex = r#"^I click the middle of the slider "([^"]+)"$"#)]
#[when(regex = r#"^I click the middle of the slider "([^"]+)"$"#)]
#[then(regex = r#"^I click the middle of the slider "([^"]+)"$"#)]
fn click_slider(w: &mut Gui, name: String) {
    let s = one(w, AccessibleRole::Slider, &name);
    press_at(w, &s, 1);
}

fn slider_start(w: &Gui, name: &str) -> slint::LogicalPosition {
    let s = one(w, AccessibleRole::Slider, name);
    let at = s.absolute_position();
    slint::LogicalPosition::new(at.x + 1.0, at.y + s.size().height / 2.0)
}

#[given(regex = r#"^I hold the slider "([^"]+)" at its start$"#)]
#[when(regex = r#"^I hold the slider "([^"]+)" at its start$"#)]
#[then(regex = r#"^I hold the slider "([^"]+)" at its start$"#)]
fn hold_slider(w: &mut Gui, name: String) {
    let position = slider_start(w, &name);
    let window = w.ui().window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerMoved { position });
}

#[given(regex = r#"^I let go of the slider "([^"]+)"$"#)]
#[when(regex = r#"^I let go of the slider "([^"]+)"$"#)]
#[then(regex = r#"^I let go of the slider "([^"]+)"$"#)]
fn let_go_slider(w: &mut Gui, name: String) {
    let position = slider_start(w, &name);
    let button = PointerEventButton::Left;
    w.ui()
        .window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
}

#[given(regex = r#"^the choice "([^"]+)" is (not )?in force$"#)]
#[when(regex = r#"^the choice "([^"]+)" is (not )?in force$"#)]
#[then(regex = r#"^the choice "([^"]+)" is (not )?in force$"#)]
fn choice_in_force(w: &mut Gui, said: String, not: String) {
    let row = one(w, AccessibleRole::ListItem, &said);
    let in_force = cairn_text::message("desktop-in-force", &[]).unwrap_or_default();
    let is = row
        .accessible_description()
        .is_some_and(|d| d == in_force.as_str());
    assert_eq!(is, not.is_empty(), "{said} in force: {is}");
}

#[given(regex = r#"^the row "([^"]+)" says "([^"]+)"$"#)]
#[when(regex = r#"^the row "([^"]+)" says "([^"]+)"$"#)]
#[then(regex = r#"^the row "([^"]+)" says "([^"]+)"$"#)]
fn row_says(w: &mut Gui, key: String, said: String) {
    let texts = texts_in(w, &row_of(w, &key));
    assert!(
        texts.iter().any(|t| t.contains(&said)),
        "{key} does not say {said:?}: {texts:?}"
    );
}

#[given(regex = r#"^the row "([^"]+)" says nothing is refused$"#)]
#[when(regex = r#"^the row "([^"]+)" says nothing is refused$"#)]
#[then(regex = r#"^the row "([^"]+)" says nothing is refused$"#)]
fn row_refuses_nothing(w: &mut Gui, key: String) {
    let said = w.ui().global::<cairn_desktop::Manage>().get_said();
    assert!(said.is_empty(), "{key}: {said}");
}

#[given(regex = r#"^the window offers the tab "([^"]+)"$"#)]
#[when(regex = r#"^the window offers the tab "([^"]+)"$"#)]
#[then(regex = r#"^the window offers the tab "([^"]+)"$"#)]
fn offers_tab(w: &mut Gui, name: String) {
    one(w, AccessibleRole::Tab, &name);
}

fn theme_row(w: &Gui, name: &str) -> Option<(usize, cairn_desktop::ThemeRow)> {
    let themes = w.ui().global::<cairn_desktop::Manage>().get_themes();
    themes.iter().enumerate().find(|(_, t)| t.name == name)
}

#[given(regex = r#"^I walk the theme chooser to "([^"]+)"$"#)]
#[when(regex = r#"^I walk the theme chooser to "([^"]+)"$"#)]
#[then(regex = r#"^I walk the theme chooser to "([^"]+)"$"#)]
fn walk_themes(w: &mut Gui, name: String) {
    let at = |w: &Gui| w.ui().global::<cairn_desktop::Manage>().get_theme_at() as usize;
    for _ in 0..20 {
        if theme_row(w, &name).is_some_and(|(i, _)| i == at(w)) {
            return;
        }
        press(w, "down".into());
    }
    unreachable!("the theme chooser never reached {name:?}");
}

#[given(regex = r#"^the window wears "([^"]+)"$"#)]
#[when(regex = r#"^the window wears "([^"]+)"$"#)]
#[then(regex = r#"^the window wears "([^"]+)"$"#)]
fn wears(w: &mut Gui, name: String) {
    let (_, row) = theme_row(w, &name).unwrap_or_else(|| unreachable!("no theme {name:?}"));
    let back = w.ui().global::<cairn_desktop::Theme>().get_back();
    assert_eq!(
        Some(back),
        row.swatches.row_data(0),
        "the window does not wear {name}"
    );
}

fn level_of(said: &str) -> &'static str {
    match said {
        "for me" => "person",
        "on this device" => "device",
        "on this board" => "board",
        _ => "default",
    }
}

#[given(regex = r#"^the setting "([^"]+)" is "([^"]*)" (for me|on this device|on this board)$"#)]
fn setting_set_at(w: &mut Gui, key: String, value: String, at: String) {
    w.ask(
        Request::new("config.set")
            .text("key", &key)
            .text("value", &value)
            .text("level", level_of(&at)),
    );
}

#[when(
    regex = r#"^the setting "([^"]+)" is "([^"]*)" (for me|on this device|on this board|by default)$"#
)]
#[then(
    regex = r#"^the setting "([^"]+)" is "([^"]*)" (for me|on this device|on this board|by default)$"#
)]
fn setting_is_at(w: &mut Gui, key: String, value: String, at: String) {
    let s = setting_of(w, &key);
    assert_eq!(s["value"], value.as_str(), "{key}");
    assert_eq!(s["from"], level_of(&at), "{key}");
}

#[given(regex = r#"^I click "([^"]+)" on the row "([^"]+)"$"#)]
#[when(regex = r#"^I click "([^"]+)" on the row "([^"]+)"$"#)]
#[then(regex = r#"^I click "([^"]+)" on the row "([^"]+)"$"#)]
fn click_on_row(w: &mut Gui, said: String, key: String) {
    let row = row_of(w, &key);
    let offer = ElementHandle::query_descendants(&w.ui().root_element())
        .match_accessible_label(&said)
        .find_all()
        .into_iter()
        .find(|e| inside(&row, e))
        .unwrap_or_else(|| unreachable!("{key} offers no {said:?}"));
    press_at(w, &offer, 1);
}

#[given(regex = r#"^the board is the workspace "([^"]+)"$"#)]
fn board_named(w: &mut Gui, name: String) {
    let folder = w.folder.display().to_string();
    w.ask(
        Request::new("workspace.add")
            .text("name", &name)
            .text("folder", &folder),
    );
    w.named = Some(name);
}

#[given(regex = r"^the notes of task (\d+) hold an entry$")]
fn notes_hold(w: &mut Gui, task: u64) {
    let dir = w.folder.join("notes").join("tasks").join(task.to_string());
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("entry.md"), "kept").unwrap();
}

#[when("I scroll to the foot of the settings")]
fn scroll_to_foot(w: &mut Gui) {
    let position = centre(&panel(w).unwrap_or_else(|| unreachable!("no panel")));
    w.ui()
        .window()
        .dispatch_event(WindowEvent::PointerScrolled {
            position,
            delta_x: 0.0,
            delta_y: -30.0 * 120.0,
        });
    slint::platform::update_timers_and_animations();
}

#[then("the settings show the folder of the board")]
fn shows_board_folder(w: &mut Gui) {
    let folder = w.folder.display().to_string();
    assert!(labelled(w, &folder).is_some(), "nothing shows {folder}");
}

#[given("I name a notes folder of their own")]
#[when("I name a notes folder of their own")]
fn name_notes(w: &mut Gui) {
    let label = cairn_text::message("desktop-files-notes", &[]).unwrap_or_default();
    let vault = w.folder.join("vault").display().to_string();
    set_field(w, label, vault);
    press(w, "enter".into());
}

fn left_behind(w: &Gui) -> String {
    let were = w.folder.join("notes").display().to_string();
    cairn_text::message("desktop-files-were", &[("folder", &were)]).unwrap_or_default()
}

#[then("the settings say the notes are still where they were")]
fn says_left_behind(w: &mut Gui) {
    let said = left_behind(w);
    assert!(labelled(w, &said).is_some(), "nothing says {said:?}");
}

#[then("the settings say nothing of notes left behind")]
fn says_none_left(w: &mut Gui) {
    let said = left_behind(w);
    assert!(labelled(w, &said).is_none(), "the window says {said:?}");
}

#[then(regex = r"^the notes of task (\d+) are (in the folder of their own|where they were)$")]
fn notes_are(w: &mut Gui, task: u64, at: String) {
    let folder = match at.as_str() {
        "where they were" => "notes",
        _ => "vault",
    };
    let entry = w
        .folder
        .join(folder)
        .join("tasks")
        .join(task.to_string())
        .join("entry.md");
    assert!(entry.is_file(), "{} is not there", entry.display());
}

#[when(regex = r#"^the settings of this device are written by hand with "([^"]+)" as "([^"]*)"$"#)]
fn written_on_device(w: &mut Gui, key: String, value: String) {
    w.ask(Request::new("node.stop"));
    if let Some(mut node) = w.node.take() {
        let _ = node.wait();
    }
    let file = w.folder.join("local.toml");
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let line = format!("\"{key}\" = \"{value}\"\n");
    let text = match text.split_once("[settings]\n") {
        Some((head, tail)) => format!("{head}[settings]\n{line}{tail}"),
        None => format!("{text}\n[settings]\n{line}"),
    };
    std::fs::write(&file, text).unwrap();
    spawn_node(w);
}

#[then(regex = r#"^the window tells why "([^"]+)" cannot be read$"#)]
fn tells_unreadable(w: &mut Gui, key: String) {
    let said = w.ui().get_refused();
    assert!(said.contains(&key), "the window tells {said:?}");
}

#[then(regex = r#"^the window refuses with "([^"]+)"$"#)]
fn refuses_with(w: &mut Gui, reason: String) {
    let said = w.ui().get_refused();
    assert!(said.contains(&reason), "the window tells {said:?}");
}

#[then("the window tells nothing is wrong")]
fn tells_nothing(w: &mut Gui) {
    let said = w.ui().get_refused();
    assert!(said.is_empty(), "the window tells {said:?}");
}

#[then(regex = r#"^the window does not offer the tab "([^"]+)"$"#)]
fn offers_no_tab(w: &mut Gui, name: String) {
    let tabs = all(w, AccessibleRole::Tab);
    assert!(
        !tabs
            .iter()
            .any(|t| t.accessible_label().is_some_and(|l| same(&l, &name))),
        "the window offers the tab {name}"
    );
}

const FILTER_KINDS: [&str; 9] = [
    "view",
    "column",
    "priority",
    "label",
    "objective",
    "due",
    "unblocked",
    "focus",
    "archived",
];

fn kind_said(kind: &str) -> String {
    cairn_text::message(&format!("desktop-filter-{kind}"), &[]).unwrap_or_default()
}

fn filter_row(w: &Gui, said: &str) -> ElementHandle {
    all(w, AccessibleRole::ListItem)
        .into_iter()
        .rfind(|e| e.accessible_label().is_some_and(|l| same(&l, said)))
        .unwrap_or_else(|| unreachable!("the menu of filters offers no {said:?}"))
}

fn menu_open(w: &mut Gui) {
    if w.ui().get_overlay() != "filter" {
        press(w, "shift+f".into());
    }
    if !w
        .ui()
        .global::<cairn_desktop::Narrow>()
        .get_kind()
        .is_empty()
    {
        press(w, "left".into());
    }
}

#[given(regex = r#"^I set the filter "([^"]*)" to "([^"]*)"$"#)]
#[when(regex = r#"^I set the filter "([^"]*)" to "([^"]*)"$"#)]
#[then(regex = r#"^I set the filter "([^"]*)" to "([^"]*)"$"#)]
fn set_filter(w: &mut Gui, kind: String, value: String) {
    menu_open(w);
    let row = filter_row(w, &kind_said(&kind));
    press_at(w, &row, 1);
    let n = w.ui().global::<cairn_desktop::Narrow>();
    let said = n
        .get_rows()
        .iter()
        .find(|r| r.kind == kind.as_str() && (r.value == value.as_str() || same(&r.said, &value)))
        .map(|r| r.said.to_string())
        .unwrap_or_else(|| unreachable!("the filter {kind:?} offers no {value:?}"));
    let row = filter_row(w, &said);
    press_at(w, &row, 1);
    menu_open(w);
}

#[given(regex = r"^I clear every filter$")]
#[when(regex = r"^I clear every filter$")]
#[then(regex = r"^I clear every filter$")]
fn clear_filters(w: &mut Gui) {
    menu_open(w);
    press(w, "alt+backspace".into());
}

#[given(regex = r#"^the board says it is filtered by "([^"]*)"$"#)]
#[when(regex = r#"^the board says it is filtered by "([^"]*)"$"#)]
#[then(regex = r#"^the board says it is filtered by "([^"]*)"$"#)]
fn filtered_by(w: &mut Gui, said: String) {
    let got: Vec<String> = w
        .ui()
        .global::<cairn_desktop::Narrow>()
        .get_pills()
        .iter()
        .chain(w.ui().global::<cairn_desktop::Narrow>().get_folded().iter())
        .map(|p| pill_reads(&p.said))
        .collect();
    assert_eq!(
        got.join(", "),
        said,
        "the board says it is filtered by {got:?}"
    );
}

#[given(regex = r"^the window shows the filters$")]
#[when(regex = r"^the window shows the filters$")]
#[then(regex = r"^the window shows the filters$")]
fn shows_filters(w: &mut Gui) {
    assert_eq!(w.ui().get_overlay(), "filter");
}

#[then(regex = r"^the menu of filters shows (\d+) columns?( and a stub)?$")]
fn filter_columns(w: &mut Gui, n: usize, stub: String) {
    let kind = w.ui().global::<cairn_desktop::Narrow>().get_kind();
    let shown = if kind.is_empty() { 1 } else { 2 };
    assert_eq!(
        (shown, stub.is_empty()),
        (n, true),
        "the menu shows {shown} columns"
    );
}

#[given(regex = r#"^I click the filter "([^"]+)"$"#)]
#[when(regex = r#"^I click the filter "([^"]+)"$"#)]
#[then(regex = r#"^I click the filter "([^"]+)"$"#)]
fn click_filter(w: &mut Gui, kind: String) {
    let row = filter_row(w, &kind_said(&kind));
    press_at(w, &row, 1);
}

#[given(regex = r#"^the filter "([^"]+)" lists its values$"#)]
#[when(regex = r#"^the filter "([^"]+)" lists its values$"#)]
#[then(regex = r#"^the filter "([^"]+)" lists its values$"#)]
fn lists_values(w: &mut Gui, kind: String) {
    assert_eq!(w.ui().get_overlay(), "filter");
    assert_eq!(
        w.ui().global::<cairn_desktop::Narrow>().get_kind(),
        kind.as_str()
    );
}

#[given(regex = r#"^I click the pill "([^"]+)"$"#)]
#[when(regex = r#"^I click the pill "([^"]+)"$"#)]
#[then(regex = r#"^I click the pill "([^"]+)"$"#)]
fn click_filter_pill(w: &mut Gui, said: String) {
    let pill = all(w, AccessibleRole::Button)
        .into_iter()
        .find(|b| {
            b.accessible_label()
                .is_some_and(|l| same(&l, &said) || same(&pill_reads(&l), &said))
        })
        .unwrap_or_else(|| unreachable!("no pill reads {said:?}"));
    press_at(w, &pill, 1);
}

/// A pill as the scenarios write it: its kind's word, then its value.
fn pill_reads(said: &str) -> String {
    let (kind, value) = said.split_once(": ").unwrap_or((said, ""));
    let kind = FILTER_KINDS
        .iter()
        .find(|k| same(&kind_said(k), kind))
        .copied()
        .unwrap_or(kind);
    format!("{kind} {value}").trim().to_string()
}

fn narrow(w: &Gui) -> cairn_desktop::Narrow<'_> {
    w.ui().global::<cairn_desktop::Narrow>()
}

#[given(regex = r#"^the name proposed for the view is "([^"]*)"$"#)]
#[when(regex = r#"^the name proposed for the view is "([^"]*)"$"#)]
#[then(regex = r#"^the name proposed for the view is "([^"]*)"$"#)]
fn name_proposed(w: &mut Gui, name: String) {
    assert_eq!(w.ui().get_overlay(), "save");
    assert_eq!(narrow(w).get_name().as_str(), name);
}

#[given(regex = r#"^I kept the view "([^"]+)" holding the (label|priority|objective) "([^"]+)"$"#)]
#[when(regex = r#"^I kept the view "([^"]+)" holding the (label|priority|objective) "([^"]+)"$"#)]
#[then(regex = r#"^I kept the view "([^"]+)" holding the (label|priority|objective) "([^"]+)"$"#)]
fn kept_view(w: &mut Gui, name: String, kind: String, value: String) {
    let r = Request::new("view.new").text("name", &name);
    w.ask(match kind.as_str() {
        "priority" => r.text("priority", &value),
        _ => r.list(&kind, &[&value]),
    });
}

#[given(regex = r#"^the view "([^"]+)" holds the (label|priority|objective) "([^"]+)"$"#)]
#[when(regex = r#"^the view "([^"]+)" holds the (label|priority|objective) "([^"]+)"$"#)]
#[then(regex = r#"^the view "([^"]+)" holds the (label|priority|objective) "([^"]+)"$"#)]
fn view_holds(w: &mut Gui, name: String, kind: String, value: String) {
    let v = w.ask(Request::new("view.show").text("view", &name));
    let held = &v["holds"][&kind];
    let holds = held.as_str() == Some(value.as_str())
        || held.as_array().is_some_and(|a| {
            a.iter().any(|x| {
                x.as_str() == Some(&value) || x.as_u64().is_some_and(|n| n.to_string() == value)
            })
        });
    assert!(holds, "the view {name} holds {:?}", v["holds"]);
}

#[given(regex = r#"^the pills after the tabs read "(.*)"$"#)]
#[when(regex = r#"^the pills after the tabs read "(.*)"$"#)]
#[then(regex = r#"^the pills after the tabs read "(.*)"$"#)]
fn pills_after_tabs(w: &mut Gui, said: String) {
    let n = narrow(w);
    let mut got: Vec<String> = vec![];
    if !n.get_view_said().is_empty() {
        got.push(pill_reads(&n.get_view_said()));
    }
    got.extend(n.get_pills().iter().map(|p| pill_reads(&p.said)));
    let say = |id: &str| cairn_text::message(id, &[]).unwrap_or_default();
    if n.get_pills().row_count() > 0 || !w.ui().get_search().is_empty() {
        got.push(say("desktop-filter-clear"));
    }
    got.push(say("desktop-filter-add"));
    assert_eq!(got.join(", "), said);
}

#[given(regex = r#"^the tab "([^"]+)" counts "([^"]*)"$"#)]
#[when(regex = r#"^the tab "([^"]+)" counts "([^"]*)"$"#)]
#[then(regex = r#"^the tab "([^"]+)" counts "([^"]*)"$"#)]
fn tab_counts(w: &mut Gui, tab: String, count: String) {
    let ui = w.ui();
    let at = ui
        .get_pages()
        .iter()
        .position(|p| same(&p, &tab))
        .unwrap_or_else(|| unreachable!("no tab {tab:?}"));
    assert_eq!(
        ui.get_counts().row_data(at).unwrap_or_default().as_str(),
        count
    );
}

#[then("the chosen line of the filter menu is in sight")]
fn filter_chosen_in_sight(w: &mut Gui) {
    let at = narrow(w).get_at() as usize;
    let said = narrow(w)
        .get_rows()
        .row_data(at)
        .map(|r| r.said.to_string())
        .unwrap_or_default();
    let row = filter_row(w, &said);
    let size = w
        .ui()
        .window()
        .size()
        .to_logical(w.ui().window().scale_factor());
    let (y, h) = (row.absolute_position().y, row.size().height);
    assert!(
        y >= 0.0 && y + h <= size.height,
        "{said} at {y}..{} outside 0..{}",
        y + h,
        size.height
    );
}

#[then(regex = r#"^the filter menu reads (".*)$"#)]
fn filter_menu_reads(w: &mut Gui, said: String) {
    let got: Vec<String> = narrow(w)
        .get_rows()
        .iter()
        .filter(|r| !r.kind.is_empty())
        .map(|r| format!("{}{}", r.said, if r.more { " ›" } else { "" }))
        .collect();
    assert_eq!(got, quoted(&said));
}

#[given(regex = r#"^the filter menu lists the views (".*)$"#)]
#[when(regex = r#"^the filter menu lists the views (".*)$"#)]
#[then(regex = r#"^the filter menu lists the views (".*)$"#)]
fn menu_lists_views(w: &mut Gui, said: String) {
    assert_eq!(w.ui().get_overlay(), "filter");
    let got: Vec<String> = narrow(w)
        .get_rows()
        .iter()
        .filter(|r| r.kind == "view")
        .map(|r| format!("{} {} {}", r.said, r.count, r.caps))
        .collect();
    assert_eq!(got, quoted(&cairn_text::keys(&said)));
}

#[given(regex = r#"^I click the view "([^"]+)"$"#)]
#[when(regex = r#"^I click the view "([^"]+)"$"#)]
#[then(regex = r#"^I click the view "([^"]+)"$"#)]
fn click_view(w: &mut Gui, name: String) {
    let row = filter_row(w, &name);
    press_at(w, &row, 1);
}

#[given(regex = r"^the pill of the view is (not )?marked changed$")]
#[when(regex = r"^the pill of the view is (not )?marked changed$")]
#[then(regex = r"^the pill of the view is (not )?marked changed$")]
fn view_changed(w: &mut Gui, not: String) {
    let said = narrow(w).get_view_said();
    let marked = one(w, AccessibleRole::Button, &said)
        .accessible_description()
        .is_some_and(|d| !d.is_empty());
    assert_eq!(marked, not.is_empty(), "{said}");
}

fn views_read(w: &Gui) -> Vec<String> {
    narrow(w)
        .get_views()
        .iter()
        .map(|v| v.said.to_string())
        .collect()
}

#[given(regex = r#"^the views panel lists (".*)$"#)]
#[when(regex = r#"^the views panel lists (".*)$"#)]
#[then(regex = r#"^the views panel lists (".*)$"#)]
fn views_panel_lists(w: &mut Gui, said: String) {
    assert_eq!(w.ui().get_overlay(), "views");
    assert_eq!(views_read(w), quoted(&said));
}

#[given(regex = r#"^the views read (".*)$"#)]
#[when(regex = r#"^the views read (".*)$"#)]
#[then(regex = r#"^the views read (".*)$"#)]
fn the_views_read(w: &mut Gui, said: String) {
    assert_eq!(views_read(w), quoted(&said));
}

#[given(regex = r#"^the views panel warns "([^"]+)"$"#)]
#[when(regex = r#"^the views panel warns "([^"]+)"$"#)]
#[then(regex = r#"^the views panel warns "([^"]+)"$"#)]
fn views_panel_warns(w: &mut Gui, said: String) {
    assert_eq!(w.ui().get_overlay(), "views");
    let warned = all(w, AccessibleRole::ListItem).iter().any(|r| {
        r.accessible_description()
            .is_some_and(|d| d == said.as_str())
    });
    assert!(
        warned,
        "the views panel warns {:?}",
        narrow(w)
            .get_views()
            .iter()
            .map(|v| v.does)
            .collect::<Vec<_>>()
    );
}

#[then(regex = r#"^the window's menu is named "([^"]+)"$"#)]
fn menu_named(w: &mut Gui, name: String) {
    assert!(labelled(w, &name).is_some(), "no menu reads {name:?}");
}

#[given("the store holds the fixtures")]
fn holds_fixtures(w: &mut Gui) {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../assets/fixtures.json");
    w.ask(Request::new("task.import").text("from", &file.display().to_string()));
}

#[then(regex = r#"^the time page holds the card "([^"]+)"$"#)]
fn time_holds(w: &mut Gui, title: String) {
    one(w, AccessibleRole::ListItem, &title);
}

#[given(regex = r"^I deleted task (\d+)$")]
#[when(regex = r"^I deleted task (\d+)$")]
#[then(regex = r"^I deleted task (\d+)$")]
fn deleted_task(w: &mut Gui, n: String) {
    w.ask(Request::new("task.delete").text("number", &n).confirmed());
}

#[given(regex = r#"^I deleted the label "([^"]+)"$"#)]
#[when(regex = r#"^I deleted the label "([^"]+)"$"#)]
#[then(regex = r#"^I deleted the label "([^"]+)"$"#)]
fn deleted_label(w: &mut Gui, name: String) {
    w.ask(
        Request::new("label.delete")
            .text("label", &name)
            .confirmed(),
    );
}

#[given(regex = r#"^I edited task (\d+) with the objective "([^"]+)"$"#)]
#[when(regex = r#"^I edited task (\d+) with the objective "([^"]+)"$"#)]
#[then(regex = r#"^I edited task (\d+) with the objective "([^"]+)"$"#)]
fn edited_objective(w: &mut Gui, n: String, o: String) {
    w.ask(
        Request::new("task.edit")
            .text("number", &n)
            .list("objective", &[&o]),
    );
}

#[given(regex = r#"^the narrowing bar reads (".*)$"#)]
#[when(regex = r#"^the narrowing bar reads (".*)$"#)]
#[then(regex = r#"^the narrowing bar reads (".*)$"#)]
fn narrowing_bar(w: &mut Gui, said: String) {
    let got: Vec<String> = narrow(w)
        .get_segments()
        .iter()
        .map(|s| format!("{} {}", s.said, s.caps))
        .collect();
    assert_eq!(got, quoted(&said));
}

#[given(regex = r#"^I click the segment "([^"]+)"$"#)]
#[when(regex = r#"^I click the segment "([^"]+)"$"#)]
#[then(regex = r#"^I click the segment "([^"]+)"$"#)]
fn click_segment(w: &mut Gui, said: String) {
    let segment = one(w, AccessibleRole::Button, &said);
    press_at(w, &segment, 1);
}

#[given(regex = r"^I click the cross of the search's pill$")]
#[when(regex = r"^I click the cross of the search's pill$")]
#[then(regex = r"^I click the cross of the search's pill$")]
fn click_search_cross(w: &mut Gui) {
    let pill = search_pill(w);
    let (at, size) = (pill.absolute_position(), pill.size());
    let cross = slint::LogicalPosition::new(at.x + size.width - 9.0, at.y + size.height / 2.0);
    clicks_at(w, cross, 1);
}

fn main() {
    i_slint_backend_testing::init_integration_test_with_mock_time();
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let features = [
        here.join("features/gui.feature"),
        here.join("features/window.feature"),
    ];
    let _ = slint::spawn_local(async move {
        for feature in features {
            Gui::cucumber()
                .max_concurrent_scenarios(1)
                .after(|_, _, scenario, finished, _| {
                    let name = scenario.name.clone();
                    let red = !matches!(finished, ScenarioFinished::StepPassed);
                    Box::pin(async move {
                        if red {
                            RED.with(|r| r.borrow_mut().insert(name));
                        }
                    })
                })
                .run(feature)
                .await;
        }
        let _ = slint::quit_event_loop();
    });
    let _ = slint::run_event_loop_until_quit();
    let red = RED.with(|r| r.borrow().clone());
    assert!(red.is_empty(), "red: {red:#?}");
}

#[given(regex = r"^I stopped series (\d+)$")]
fn stopped_series(w: &mut Gui, n: String) {
    w.ask(Request::new("series.stop").text("number", &n));
}

#[given(regex = r#"^the tab "([^"]+)" says it holds (\d+)$"#)]
#[when(regex = r#"^the tab "([^"]+)" says it holds (\d+)$"#)]
#[then(regex = r#"^the tab "([^"]+)" says it holds (\d+)$"#)]
fn tab_holds(w: &mut Gui, name: String, n: String) {
    let tab = one(w, AccessibleRole::Tab, &name);
    assert_eq!(tab.accessible_value().unwrap_or_default(), n.as_str());
}

fn series_lines(w: &Gui) -> Vec<(bool, String)> {
    w.ui()
        .global::<cairn_desktop::Pages>()
        .get_series()
        .iter()
        .map(|s| (s.head, s.title.to_string()))
        .collect()
}

#[given(regex = r#"^the list of series reads (".*)$"#)]
#[when(regex = r#"^the list of series reads (".*)$"#)]
#[then(regex = r#"^the list of series reads (".*)$"#)]
fn series_list_reads(w: &mut Gui, said: String) {
    let read: Vec<String> = series_lines(w).into_iter().map(|(_, t)| t).collect();
    assert_eq!(read, quoted(&said));
}

#[given(regex = r#"^the series listed are (".*)$"#)]
#[when(regex = r#"^the series listed are (".*)$"#)]
#[then(regex = r#"^the series listed are (".*)$"#)]
fn series_listed(w: &mut Gui, said: String) {
    let read: Vec<String> = series_lines(w)
        .into_iter()
        .filter(|(head, _)| !head)
        .map(|(_, t)| t)
        .collect();
    assert_eq!(read, quoted(&said));
}

#[given(regex = r#"^the series shown (says|offers) (".*)$"#)]
#[when(regex = r#"^the series shown (says|offers) (".*)$"#)]
#[then(regex = r#"^the series shown (says|offers) (".*)$"#)]
fn series_shown_says(w: &mut Gui, _how: String, said: String) {
    for word in quoted(&said) {
        assert!(
            labelled(w, &word).is_some(),
            "the series shown does not say {word:?}"
        );
    }
}

#[given(regex = r#"^I click the series "([^"]+)"$"#)]
#[when(regex = r#"^I click the series "([^"]+)"$"#)]
#[then(regex = r#"^I click the series "([^"]+)"$"#)]
fn click_series_named(w: &mut Gui, title: String) {
    let row = all(w, AccessibleRole::ListItem)
        .into_iter()
        .find(|e| {
            e.accessible_description()
                .is_some_and(|d| d == title.as_str())
        })
        .unwrap_or_else(|| unreachable!("no series {title:?} listed"));
    press_at(w, &row, 1);
}

#[given(regex = r#"^I set the series' state to "([^"]+)"$"#)]
#[when(regex = r#"^I set the series' state to "([^"]+)"$"#)]
#[then(regex = r#"^I set the series' state to "([^"]+)"$"#)]
fn set_series_state(w: &mut Gui, state: String) {
    let name = cairn_text::message("desktop-series-state", &[]).unwrap_or_default();
    let word =
        cairn_text::message(&format!("desktop-series-state-{state}"), &[]).unwrap_or_default();
    open_list(w, name.clone());
    choose_in_list(w, word, name);
}

#[given(regex = r#"^the board shows the pill "([^"]+)"$"#)]
#[when(regex = r#"^the board shows the pill "([^"]+)"$"#)]
#[then(regex = r#"^the board shows the pill "([^"]+)"$"#)]
fn shows_pill(w: &mut Gui, said: String) {
    assert!(labelled(w, &said).is_some(), "no pill {said:?}");
}

#[given(regex = r#"^the occurrences read (".*)$"#)]
#[when(regex = r#"^the occurrences read (".*)$"#)]
#[then(regex = r#"^the occurrences read (".*)$"#)]
fn occurrences_read(w: &mut Gui, said: String) {
    let read: Vec<String> = w
        .ui()
        .global::<cairn_desktop::Pages>()
        .get_occurrences()
        .iter()
        .map(|o| format!("{} {}", o.number, o.is))
        .collect();
    assert_eq!(read, quoted(&said));
}

#[given(regex = r"^I deleted the tasks (\d+) to (\d+)$")]
#[when(regex = r"^I deleted the tasks (\d+) to (\d+)$")]
#[then(regex = r"^I deleted the tasks (\d+) to (\d+)$")]
fn deleted_tasks(w: &mut Gui, from: u64, to: u64) {
    for n in from..=to {
        deleted_task(w, n.to_string());
    }
}

#[given(regex = r#"^the sheet "([^"]+)" stands inside the window$"#)]
#[when(regex = r#"^the sheet "([^"]+)" stands inside the window$"#)]
#[then(regex = r#"^the sheet "([^"]+)" stands inside the window$"#)]
fn sheet_inside(w: &mut Gui, title: String) {
    let s = one(w, AccessibleRole::Form, &title);
    let (at, size) = (s.absolute_position(), s.size());
    assert!(
        at.y >= 0.0 && at.y + size.height <= w.size.1,
        "{title}: {at:?} {size:?} in {:?}",
        w.size
    );
}

#[given(regex = r#"^I scroll down over the sheet "([^"]+)"$"#)]
#[when(regex = r#"^I scroll down over the sheet "([^"]+)"$"#)]
#[then(regex = r#"^I scroll down over the sheet "([^"]+)"$"#)]
fn scroll_sheet(w: &mut Gui, title: String) {
    let position = centre(&one(w, AccessibleRole::Form, &title));
    let window = w.ui().window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    for _ in 0..20 {
        window.dispatch_event(WindowEvent::PointerScrolled {
            position,
            delta_x: 0.0,
            delta_y: -400.0,
        });
    }
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
}

#[given(regex = r#"^"([^"]+)" shows inside the sheet "([^"]+)"$"#)]
#[when(regex = r#"^"([^"]+)" shows inside the sheet "([^"]+)"$"#)]
#[then(regex = r#"^"([^"]+)" shows inside the sheet "([^"]+)"$"#)]
fn shows_in_sheet(w: &mut Gui, text: String, title: String) {
    let s = one(w, AccessibleRole::Form, &title);
    let (top, bottom) = (
        s.absolute_position().y,
        s.absolute_position().y + s.size().height,
    );
    let found = all(w, AccessibleRole::Text)
        .into_iter()
        .filter(|t| t.accessible_label().is_some_and(|l| same(&l, &text)))
        .any(|t| {
            let y = t.absolute_position().y;
            y >= top && y + t.size().height <= bottom.min(w.size.1)
        });
    assert!(found, "{text} does not show inside {title}");
}

#[then("the chosen line of the command bar is in sight")]
fn palette_chosen_in_sight(w: &mut Gui) {
    let at = w.ui().get_palette_at() as usize;
    let said = palette_rows(w)
        .get(at)
        .map(|(s, _)| s.clone())
        .unwrap_or_default();
    let list = one(w, AccessibleRole::List, "Search  /");
    let top = list.absolute_position().y.max(0.0);
    let bottom = (list.absolute_position().y + list.size().height).min(w.size.1);
    let seen = all(w, AccessibleRole::Text)
        .into_iter()
        .filter(|t| t.accessible_label().is_some_and(|l| same(&l, &said)))
        .any(|t| {
            let y = t.absolute_position().y;
            y >= top && y + t.size().height <= bottom
        });
    assert!(seen, "{said} (line {at}) not in {top}..{bottom}");
}
