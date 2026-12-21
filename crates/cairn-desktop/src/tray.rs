//! The item in the menu bar: the task in focus and its time, while the node runs.

use crate::ui::{Tray, TrayLine};
use cairn_core::engine::Request;
use cairn_ipc::{Line, answer_of, ask_line};
use serde_json::Value as J;
use slint::{Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

/// How often the item reads the node again.
const EVERY: Duration = Duration::from_secs(20);

/// How many reads in a row may find no node before the item goes.
const LOST: u32 = 3;

fn say(id: &str, args: &[(&str, &str)]) -> String {
    cairn_text::message(id, args).unwrap_or_default()
}

/// The node on the socket, reached again when the line is lost, never started.
struct Node {
    socket: String,
    line: Option<Line>,
}

impl Node {
    fn ask(&mut self, r: &Request) -> Option<J> {
        if self.line.is_none() {
            self.line = Line::connect(&self.socket).ok();
        }
        let said = self.line.as_mut()?.ask(&ask_line(r, None, "desktop"));
        if said.is_err() {
            self.line = None;
        }
        answer_of(&said.ok()?).ok().map(|(_, body)| body)
    }
}

fn listed(filter: &str) -> Request {
    Request::new("task.list")
        .text("filter", filter)
        .list("fields", &["number", "title"])
}

/// The hour a moment of the node falls at here.
pub(crate) fn hour(moment: &str) -> String {
    moment
        .parse::<jiff::Timestamp>()
        .map(|t| {
            let d = jiff::tz::TimeZone::system().to_datetime(t);
            format!("{:02}:{:02}", d.hour(), d.minute())
        })
        .unwrap_or_default()
}

fn line(l: &cairn_view::tray::Line) -> TrayLine {
    TrayLine {
        number: l.number as i32,
        said: format!("#{} {}", l.number, l.title).into(),
        up: l.up.clone().into(),
    }
}

/// Reads the node and draws the item; false when the node does not answer.
fn read(t: &Tray, node: &mut Node) -> bool {
    let (Some(focus), Some(focused), Some(current)) = (
        node.ask(&Request::new("task.focus")),
        node.ask(&listed("focus")),
        node.ask(&listed("column:current")),
    ) else {
        return false;
    };
    let tray = cairn_view::tray::tray(&focus, &focused, &current);
    let title = tray.title();
    t.set_said(match title.is_empty() {
        true => say("desktop-tray-none", &[]).into(),
        false => title.into(),
    });
    t.set_since(match tray.since.is_empty() {
        true => Default::default(),
        false => say("desktop-tray-since", &[("time", &hour(&tray.since))]).into(),
    });
    t.set_focused(ModelRc::new(VecModel::from(
        tray.focused.iter().map(line).collect::<Vec<_>>(),
    )));
    t.set_current(ModelRc::new(VecModel::from(
        tray.current.iter().map(line).collect::<Vec<_>>(),
    )));
    true
}

/// Runs the item until the node on the socket is gone; fails when another holds the lock the node names.
pub fn run() -> ExitCode {
    let held = std::env::var_os("CAIRN_TRAY_LOCK").map(std::fs::File::create);
    if held
        .as_ref()
        .is_some_and(|f| !f.as_ref().is_ok_and(|f| f.try_lock().is_ok()))
    {
        return ExitCode::FAILURE;
    }
    match shown() {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

fn shown() -> Result<(), slint::PlatformError> {
    #[cfg(target_os = "macos")]
    {
        use slint::winit_030::winit::event_loop::EventLoop;
        use slint::winit_030::winit::platform::macos::{
            ActivationPolicy, EventLoopBuilderExtMacOS,
        };
        let mut built = EventLoop::with_user_event();
        built.with_activation_policy(ActivationPolicy::Accessory);
        slint::BackendSelector::new()
            .with_winit_event_loop_builder(built)
            .select()?;
    }
    let t = Tray::new()?;
    t.set_current_head(say("desktop-tray-current", &[]).into());
    t.set_leave(say("desktop-tray-leave", &[]).into());
    t.set_open(say("desktop-tray-open", &[]).into());
    t.set_quit(say("desktop-tray-quit", &[]).into());
    let node = Rc::new(RefCell::new(Node {
        socket: cairn_ipc::socket(),
        line: None,
    }));
    let again = {
        let (weak, node) = (t.as_weak(), node.clone());
        move || {
            if let Some(t) = weak.upgrade() {
                read(&t, &mut node.borrow_mut());
            }
        }
    };
    t.on_chose({
        let (node, again) = (node.clone(), again.clone());
        move |n| {
            node.borrow_mut()
                .ask(&Request::new("task.focus").text("number", &n.to_string()));
            again();
        }
    });
    t.on_left({
        let (weak, node, again) = (t.as_weak(), node.clone(), again.clone());
        move |n| {
            let Some(t) = weak.upgrade() else { return };
            let all: Vec<String> = match n {
                0 => t
                    .get_focused()
                    .iter()
                    .map(|l| l.number.to_string())
                    .collect(),
                n => vec![n.to_string()],
            };
            if let Some((first, rest)) = all.split_first() {
                let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
                let r = Request::new("task.unfocus").text("number", first);
                let r = match rest.is_empty() {
                    true => r,
                    false => r.list("also", &rest),
                };
                node.borrow_mut().ask(&r);
            }
            again();
        }
    });
    t.on_opened(|| {
        let bin = std::env::current_exe(); // nosemgrep: rust.lang.security.current-exe.current-exe
        if let Ok(bin) = bin {
            let _ = std::process::Command::new(bin).arg("gui").spawn();
        }
    });
    t.on_quitted({
        let node = node.clone();
        move || {
            node.borrow_mut().ask(&Request::new("node.stop").yes("all"));
            let _ = slint::quit_event_loop();
        }
    });
    crate::listen_to(cairn_ipc::socket(), Default::default());
    let lost = Rc::new(RefCell::new(0u32));
    let tick = {
        let (weak, node, lost) = (t.as_weak(), node.clone(), lost.clone());
        move || {
            let Some(t) = weak.upgrade() else { return };
            match read(&t, &mut node.borrow_mut()) {
                true => *lost.borrow_mut() = 0,
                false => *lost.borrow_mut() += 1,
            }
            if *lost.borrow() >= LOST {
                let _ = slint::quit_event_loop();
            }
        }
    };
    tick();
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, EVERY, tick);
    t.show()?;
    slint::run_event_loop_until_quit()
}
