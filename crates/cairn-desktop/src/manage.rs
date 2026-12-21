//! The screens that manage the board: settings, labels, backups, export and import.

use crate::ui::{App, BackupRow, Choice, DeviceRow, LabelRow, Manage, SettingRow, TrashRow};
use crate::{Held, Node, colour, role};
use cairn_core::engine::Request;
use cairn_core::model::colour::COLOURS;
use cairn_core::refusal::Refusal;
use cairn_text::{Style, refusal};
use cairn_view::theme::{Colours, label_pill};
use serde_json::Value as J;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

fn say(id: &str, args: &[(&str, &str)]) -> String {
    cairn_text::message(id, args).unwrap_or_default()
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn text_of(j: &J, k: &str) -> String {
    j[k].as_str().unwrap_or_default().to_string()
}

fn count(j: &J, k: &str) -> String {
    j[k].as_u64().unwrap_or_default().to_string()
}

/// Fills a screen from the node and shows it.
pub(crate) fn fill(
    ui: &App,
    node: &mut Node,
    colours: &Colours,
    what: &str,
) -> Result<(), Refusal> {
    let m = ui.global::<Manage>();
    match what {
        "settings" => {
            let shown = node.ask(&Request::new("config.show"))?;
            let rows = cairn_view::manage::settings(
                &shown,
                &m.get_level(),
                &m.get_query(),
                cairn_text::spoken(),
            );
            let mut last = String::new();
            let rows: Vec<SettingRow> = rows
                .into_iter()
                .map(|s| SettingRow {
                    head: std::mem::replace(&mut last, s.section.clone()) != s.section,
                    section: say(&format!("desktop-section-{}", s.section), &[]).into(),
                    said: match (s.kind.as_str(), s.value.as_str()) {
                        ("bool", "true") => say("desktop-setting-yes", &[]),
                        ("bool", _) => say("desktop-setting-no", &[]),
                        _ => s
                            .choices
                            .iter()
                            .find(|(w, _)| *w == s.value)
                            .map_or(s.value.clone(), |(_, said)| said.clone()),
                    }
                    .into(),
                    choices: model(
                        s.choices
                            .iter()
                            .map(|(w, said)| Choice {
                                word: w.into(),
                                said: said.into(),
                                colour: role(colours, &format!("label.{w}")),
                            })
                            .collect(),
                    ),
                    kind: s.kind.into(),
                    key: s.key.into(),
                    name: s.name.into(),
                    says: s.says.into(),
                    value: s.value.into(),
                    from: s.from.into(),
                    here: s.here,
                })
                .collect();
            let listed = match m.get_level() == "device" {
                true => node.ask(&Request::new("device.list")).ok(),
                false => None,
            };
            if m.get_level() == "person" {
                let made = node.ask(&Request::new("recovery.show")).unwrap_or_default();
                m.set_recovery_made(
                    text_of(&made, "made")
                        .chars()
                        .take(10)
                        .collect::<String>()
                        .into(),
                );
            }
            m.set_words(model(vec![]));
            if listed.is_some() {
                m.set_devices(model(device_rows(node)));
            }
            let at = node.ask(&Request::new("workspace.show"))?;
            m.set_workspace(text_of(&at, "workspace").into());
            m.set_password(at["password"] == true);
            m.set_store(text_of(&at, "folder").into());
            m.set_notes(text_of(&at, "notes").into());
            m.set_notes_were(text_of(&at, "notes_were").into());
            let shown = m.get_settings();
            let same = shown.row_count() == rows.len()
                && shown.iter().zip(&rows).all(|(a, b)| a.key == b.key);
            match same {
                true => rows
                    .into_iter()
                    .enumerate()
                    .for_each(|(i, r)| shown.set_row_data(i, r)),
                false => m.set_settings(model(rows)),
            }
        }
        "labels" => {
            let list = node.ask(&Request::new("label.list"))?;
            let sought = m.get_sought().trim().to_lowercase();
            let rows: Vec<J> = list["labels"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|l| l["label"].as_str().is_some_and(|n| n.contains(&sought)))
                .cloned()
                .collect();
            m.set_offer(match rows.is_empty() && !sought.is_empty() {
                true => m.get_sought().trim().into(),
                false => SharedString::new(),
            });
            m.set_label_at(m.get_label_at().min(rows.len() as i32 - 1));
            m.set_labels(model(
                rows.iter()
                    .map(|l| {
                        let text = |k: &str| l[k].as_str().unwrap_or_default().to_string();
                        let (back, ink) = label_pill(colours, &text("colour"));
                        let swatch = COLOURS.iter().position(|c| *c == text("colour"));
                        LabelRow {
                            label: text("label").into(),
                            swatch: swatch.unwrap_or_default() as i32,
                            back: colour(back),
                            ink: colour(ink),
                            tasks: say("desktop-labels-tasks", &[("tasks", &count(l, "tasks"))])
                                .into(),
                            scope: say(&format!("desktop-scope-{}", text("scope")), &[]).into(),
                        }
                    })
                    .collect(),
            ));
        }
        "devices" => {
            m.set_join_typed(SharedString::new());
            m.set_ticket(SharedString::new());
            m.set_devices(model(device_rows(node)));
        }
        "clash" => {
            let listed = node.ask(&Request::new("workspace.list"))?;
            let later = m.get_later().to_string();
            let all = listed["clashes"].as_array().cloned().unwrap_or_default();
            let next = all
                .iter()
                .find(|c| !later.split('\n').any(|l| *l == text_of(c, "name")));
            let Some(c) = next else {
                ui.set_overlay(SharedString::new());
                return Ok(());
            };
            let (name, there) = (text_of(c, "name"), text_of(c, "there"));
            let zone = cairn_core::input::day::Zone::system();
            let mut says = |w: &str| -> Result<String, Refusal> {
                let tasks = node.ask_on(&Request::new("task.list"), w)?;
                let acts = node.ask_on(&Request::new("trace.list"), w)?;
                let last = acts["acts"].as_array().and_then(|a| a.last()).cloned();
                let ms = last.and_then(|a| cairn_core::input::day::moment_ms(a["at"].as_str()?));
                let at = ms
                    .map(|ms| cairn_core::input::day::clock(ms, &zone))
                    .unwrap_or_default();
                let n = tasks["tasks"].as_array().map_or(0, Vec::len).to_string();
                Ok(say("desktop-clash-says", &[("tasks", &n), ("at", &at)]))
            };
            m.set_clash_here_says(says(&name)?.into());
            m.set_clash_there_says(says(&there)?.into());
            m.set_clash_as(format!("{name}-2").into());
            m.set_clash_keep("both".into());
            m.set_clash_name(name.into());
            m.set_clash_there(there.into());
        }
        "damaged" => {
            let c = node.ask(&Request::new("workspace.check"))?;
            let aside = c["aside"].as_array().cloned().unwrap_or_default();
            let aside: Vec<&str> = aside.iter().filter_map(J::as_str).collect();
            m.set_damaged_aside(aside.join(", ").into());
            m.set_damaged_back(
                c["back"]
                    .as_u64()
                    .map(|n| n.to_string())
                    .unwrap_or_default()
                    .into(),
            );
            let made = c["backups"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|b| b["number"] == c["back"]);
            m.set_damaged_made(
                made.and_then(|b| b["made"].as_str())
                    .unwrap_or_default()
                    .into(),
            );
            m.set_damaged_folder(c["folder"].as_str().unwrap_or_default().into());
            m.set_damaged_devices(c["devices"].as_u64().unwrap_or(0) > 0);
        }
        "backups" => {
            let shown = node.ask(&Request::new("config.show"))?;
            let value = |k: &str| {
                let all = shown["settings"].as_array().cloned().unwrap_or_default();
                let found = all.into_iter().find(|s| s["key"] == k).unwrap_or_default();
                SharedString::from(found["value"].as_str().unwrap_or_default())
            };
            m.set_backup_every(value("backup.every"));
            m.set_backup_kept(value("backup.kept"));
            m.set_backup_age(value("backup.age"));
            let list = node.ask(&Request::new("backup.list"))?;
            let p = &list["place"];
            let said = match (p["to"].as_str(), p["since"].as_str(), p["reached"].as_str()) {
                (None, _, _) => {
                    let ws = node.ask(&Request::new("workspace.show"))?;
                    let kept = format!("{}/backups", ws["folder"].as_str().unwrap_or_default());
                    say("desktop-backups-in-here", &[("folder", &kept)])
                }
                (Some(to), Some(since), _) => {
                    let waiting = p["waiting"].as_u64().unwrap_or(0).to_string();
                    let args = [("to", to), ("since", since), ("waiting", waiting.as_str())];
                    say("desktop-backups-in-out", &args)
                }
                (Some(to), None, Some(last)) => {
                    say("desktop-backups-in", &[("to", to), ("last", last)])
                }
                (Some(to), None, None) => say("desktop-backups-in-never", &[("to", to)]),
            };
            m.set_place_said(said.into());
            m.set_place_to(p["to"].as_str().unwrap_or_default().into());
            let mut rows = list["backups"].as_array().cloned().unwrap_or_default();
            rows.reverse();
            let mut out = vec![];
            for b in rows {
                let n = count(&b, "number");
                let holds = match b["damaged"] == true {
                    true => say("desktop-backups-damaged", &[]),
                    false => {
                        let shown = node.ask(&Request::new("backup.show").text("number", &n))?;
                        let holds = &shown["holds"];
                        say(
                            "desktop-backups-holds",
                            &[
                                ("tasks", &count(holds, "tasks")),
                                ("objectives", &count(holds, "objectives")),
                            ],
                        )
                    }
                };
                out.push(BackupRow {
                    number: n.into(),
                    made: b["made"].as_str().unwrap_or_default().into(),
                    why: b["why"].as_str().unwrap_or_default().into(),
                    holds: holds.into(),
                });
            }
            m.set_backups(model(out));
        }
        "trash" => {
            let list = node.ask(&Request::new("trash.list"))?;
            let rows = list["trash"].as_array().cloned().unwrap_or_default();
            let rows: Vec<TrashRow> = rows
                .iter()
                .map(|t| {
                    let at = t["at"].as_str().unwrap_or_default();
                    let args = [
                        ("at", at.get(..10).unwrap_or(at)),
                        ("steps", &count(t, "steps")),
                        ("until", t["until"].as_str().unwrap_or_default()),
                    ];
                    TrashRow {
                        number: count(t, "number").into(),
                        title: t["title"].as_str().unwrap_or_default().into(),
                        said: say("desktop-trash-said", &args).into(),
                    }
                })
                .collect();
            m.set_trash_at(m.get_trash_at().min(rows.len().saturating_sub(1) as i32));
            m.set_trash(model(rows));
        }
        _ => {}
    }
    ui.set_overlay(if what == "labels" { "settings" } else { what }.into());
    Ok(())
}

/// The link as a QR code, one pixel a module, with its quiet zone.
fn qr(link: &str) -> slint::Image {
    let Ok(code) = qrcode::QrCode::new(link) else {
        return slint::Image::default();
    };
    let (w, quiet) = (code.width(), 4);
    let side = (w + 2 * quiet) as u32;
    let mut px = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(side, side);
    let dark = code.to_colors();
    for (i, p) in px.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (i % side as usize, i / side as usize);
        let on = (quiet..quiet + w).contains(&x)
            && (quiet..quiet + w).contains(&y)
            && dark[(y - quiet) * w + x - quiet] == qrcode::Color::Dark;
        let v = if on { 0 } else { 255 };
        *p = slint::Rgb8Pixel { r: v, g: v, b: v };
    }
    slint::Image::from_rgb8(px)
}

/// How long a ticket still works, as a person reads it.
fn left(until_ms: u64, now_ms: u64) -> String {
    match until_ms.checked_sub(now_ms).filter(|l| *l > 0) {
        Some(l) => {
            let s = l.div_ceil(1000);
            say(
                "desktop-pair-left",
                &[("left", &format!("{}:{:02}", s / 60, s % 60))],
            )
        }
        None => say("desktop-pair-expired", &[]),
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The devices of the person as rows: this one said so, the others with when each last synced.
fn device_rows(node: &mut Node) -> Vec<DeviceRow> {
    let listed = node.ask(&Request::new("device.list")).unwrap_or_default();
    let sync = node.ask(&Request::new("sync.show")).unwrap_or_default();
    let zone = cairn_core::input::day::Zone::system();
    let met = |name: &str| {
        let peer = sync["peers"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["name"] == name);
        let ms = peer.and_then(|p| cairn_core::input::day::moment_ms(p["met"].as_str()?));
        match ms {
            Some(ms) => say(
                "desktop-device-met",
                &[("at", &cairn_core::input::day::clock(ms, &zone))],
            ),
            None => say("desktop-device-never", &[]),
        }
    };
    listed["devices"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|d| DeviceRow {
            this: d["this"] == true,
            name: text_of(d, "name").into(),
            says: match d["this"] == true {
                true => say("desktop-device-this", &[]),
                false => met(&text_of(d, "name")),
            }
            .into(),
        })
        .collect()
}

/// The devices of the person: key and name.
fn devices(node: &RefCell<Node>) -> Vec<(String, String)> {
    let listed = node.borrow_mut().ask(&Request::new("device.list"));
    let all = listed.ok().and_then(|l| l["devices"].as_array().cloned());
    all.unwrap_or_default()
        .iter()
        .map(|d| (text_of(d, "key"), text_of(d, "name")))
        .collect()
}

/// What a screen does: asks the node, then fills the screen named.
type Act = Rc<dyn Fn(Vec<Request>, &str)>;

/// Wires the Devices sheet: a ticket as a QR code and a link, counting down, and Join with a link.
fn wire_devices(ui: &App, node: Rc<RefCell<Node>>, act: Act) {
    let m = ui.global::<Manage>();
    let tick = Rc::new(slint::Timer::default());
    m.on_pair({
        let (ui, node) = (ui.as_weak(), node.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let m = ui.global::<Manage>();
            m.set_done(SharedString::new());
            let made = node.borrow_mut().ask(&Request::new("device.pair"));
            let made = match made {
                Ok(t) => t,
                Err(no) => return m.set_said(refusal(&no, &Style::default()).trim_end().into()),
            };
            let link = text_of(&made, "link");
            let until = now_ms() + made["expires_in"].as_u64().unwrap_or_default() * 1000;
            m.set_said(SharedString::new());
            m.set_ticket(link.as_str().into());
            m.set_ticket_code(qr(&link));
            m.set_ticket_left(left(until, now_ms()).into());
            let (weak, node) = (ui.as_weak(), node.clone());
            let before = devices(&node);
            tick.start(
                slint::TimerMode::Repeated,
                std::time::Duration::from_secs(1),
                move || {
                    let Some(ui) = weak.upgrade() else { return };
                    let m = ui.global::<Manage>();
                    m.set_ticket_left(left(until, now_ms()).into());
                    if ui.get_overlay() != "devices" {
                        return;
                    }
                    let came = devices(&node).into_iter().find(|d| !before.contains(d));
                    let Some((_, device)) = came else { return };
                    ui.set_overlay("".into());
                    m.set_toast(say("desktop-device-joined", &[("device", &device)]).into());
                    let weak = ui.as_weak();
                    slint::Timer::single_shot(std::time::Duration::from_secs(5), move || {
                        if let Some(ui) = weak.upgrade() {
                            ui.global::<Manage>().set_toast(SharedString::new());
                        }
                    });
                },
            );
            ui.set_overlay("devices".into());
        }
    });
    m.on_recovery_new({
        let (ui, node) = (ui.as_weak(), node.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let m = ui.global::<Manage>();
            match node.borrow_mut().ask(&Request::new("recovery.new")) {
                Ok(made) => {
                    let words = made["words"].as_array().into_iter().flatten();
                    m.set_words(model(
                        words
                            .map(|w| w.as_str().unwrap_or_default().into())
                            .collect(),
                    ));
                    m.set_done(SharedString::new());
                    ui.set_overlay("words".into());
                }
                Err(no) => m.set_said(refusal(&no, &Style::default()).trim_end().into()),
            }
        }
    });
    let opened = {
        let (ui, node) = (ui.as_weak(), node.clone());
        move |asked: Request| {
            let Some(ui) = ui.upgrade() else { return };
            let m = ui.global::<Manage>();
            let opened = node.borrow_mut().ask(&asked);
            match opened {
                Ok(_) => {
                    m.set_said(SharedString::new());
                    ui.set_overlay(SharedString::new());
                    ui.invoke_reread();
                }
                Err(no) => m.set_said(refusal(&no, &Style::default()).trim_end().into()),
            }
        }
    };
    m.on_reveal(|folder| crate::task::open_folder(&folder));
    m.on_unlock({
        let opened = opened.clone();
        move |p| opened(Request::new("lock.open").text("password", &p))
    });
    m.on_recover(move |w| opened(Request::new("lock.recover").text("words", &w)));
    m.on_recovered({
        let (ui, node) = (ui.as_weak(), node.clone());
        move |server, words| {
            let Some(ui) = ui.upgrade() else { return };
            let m = ui.global::<Manage>();
            let set = Request::new("config.set")
                .text("key", "sync.server")
                .text("value", server.trim())
                .text("level", "device");
            let asked = [set, Request::new("device.recover").text("words", &words)];
            let done = {
                let n = &mut *node.borrow_mut();
                let first = |n: &mut Node| -> Result<Option<String>, Refusal> {
                    let listed = n.ask(&Request::new("workspace.list"))?;
                    Ok(listed["workspaces"]
                        .get(0)
                        .and_then(|w| w["name"].as_str())
                        .map(String::from))
                };
                let start = usize::from(server.trim().is_empty());
                asked[start..]
                    .iter()
                    .try_for_each(|r| n.ask(r).map(|_| ()))
                    .and_then(|()| first(n))
            };
            match done {
                Ok(first) => {
                    m.set_said(SharedString::new());
                    ui.set_overlay(SharedString::new());
                    if let Some(name) = first {
                        ui.invoke_open_workspace(name.into());
                    }
                }
                Err(no) => m.set_said(refusal(&no, &Style::default()).trim_end().into()),
            }
        }
    });
    m.on_password_set({
        let (ui, node, act) = (ui.as_weak(), node.clone(), act.clone());
        move |p| {
            let Some(ui) = ui.upgrade() else { return };
            let set = node
                .borrow_mut()
                .ask(&Request::new("lock.set").text("password", &p));
            match set {
                Ok(_) => act(vec![], "settings"),
                Err(no) => ui
                    .global::<Manage>()
                    .set_said(refusal(&no, &Style::default()).trim_end().into()),
            }
        }
    });
    m.on_password_remove({
        let act = act.clone();
        move || act(vec![Request::new("lock.remove")], "settings")
    });
    m.on_lock_now({
        let (ui, node) = (ui.as_weak(), node.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let m = ui.global::<Manage>();
            match node.borrow_mut().ask(&Request::new("lock.close")) {
                Ok(_) => {
                    m.set_said(SharedString::new());
                    ui.set_overlay("locked".into());
                }
                Err(no) => m.set_said(refusal(&no, &Style::default()).trim_end().into()),
            }
        }
    });
    m.on_copy_words({
        let ui = ui.as_weak();
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let m = ui.global::<Manage>();
            let words: Vec<String> = m.get_words().iter().map(String::from).collect();
            if crate::agents::copy(&words.join(" ")) {
                m.set_done(say("desktop-words-copied", &[]).into());
            }
        }
    });
    m.on_copy_ticket({
        let ui = ui.as_weak();
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let m = ui.global::<Manage>();
            if crate::agents::copy(&m.get_ticket()) {
                m.set_done(say("desktop-pair-copied", &[]).into());
            }
        }
    });
    m.on_joined({
        let ui = ui.as_weak();
        move |link| {
            let welcome = ui.upgrade().is_some_and(|u| u.get_overlay() == "joining");
            let (ui, node, act) = (ui.clone(), node.clone(), act.clone());
            let asked = Request::new("device.join").text("ticket", link.trim());
            let join = move || {
                let Some(ui) = ui.upgrade() else { return };
                let m = ui.global::<Manage>();
                let joined = node.borrow_mut().ask(&asked);
                match (joined, welcome) {
                    (Ok(_), true) => {
                        let listed = node.borrow_mut().ask(&Request::new("workspace.list"));
                        let first = listed.ok().and_then(|l| {
                            l["workspaces"].get(0)?["name"].as_str().map(String::from)
                        });
                        ui.set_overlay(SharedString::new());
                        if let Some(name) = first {
                            ui.invoke_open_workspace(name.into());
                        }
                    }
                    (Ok(a), false) => {
                        act(vec![], "settings");
                        let device = text_of(&a, "device");
                        m.set_done(say("desktop-devices-joined", &[("device", &device)]).into());
                    }
                    (Err(no), _) => {
                        m.set_said(refusal(&no, &Style::default()).trim_end().into());
                        match welcome {
                            true => ui.set_overlay("refused".into()),
                            false => m.set_said_of("join".into()),
                        }
                    }
                }
            };
            match welcome {
                true => slint::Timer::single_shot(std::time::Duration::from_millis(100), join),
                false => join(),
            }
        }
    });
}

/// Wires the screens: each change goes to the node, and the screen is filled again with what it answers.
pub fn wire(
    ui: &App,
    node: Rc<RefCell<Node>>,
    held: Rc<RefCell<Held>>,
    sends: impl Fn(Vec<Request>) + Clone + 'static,
    refresh: impl Fn() + Clone + 'static,
) {
    let m = ui.global::<Manage>();
    let act = {
        let (ui, node, held, refresh) = (ui.as_weak(), node.clone(), held.clone(), refresh.clone());
        Rc::new(move |asked: Vec<Request>, what: &str| {
            let Some(ui) = ui.upgrade() else { return };
            let m = ui.global::<Manage>();
            let colours = held.borrow().colours.clone();
            let done = {
                let n = &mut *node.borrow_mut();
                asked
                    .iter()
                    .try_for_each(|r| n.ask(r).map(|_| ()))
                    .and_then(|_| fill(&ui, n, &colours, what))
            };
            m.set_said_of(SharedString::new());
            m.set_said(match done {
                Ok(()) => SharedString::new(),
                Err(no) => refusal(&no, &Style::default()).trim_end().into(),
            });
            refresh();
        })
    };
    wire_devices(ui, node.clone(), act.clone());
    m.on_settle({
        let (act, ui) = (act.clone(), ui.as_weak());
        move |keep, named| {
            let Some(ui) = ui.upgrade() else { return };
            let name = ui.global::<Manage>().get_clash_name();
            let r = Request::new("workspace.settle")
                .text("name", &name)
                .text("keep", &keep)
                .text("as", &named);
            act(vec![r], "clash");
        }
    });
    m.on_rename_workspace({
        let (ui, node) = (ui.as_weak(), node.clone());
        move |name, to| {
            let Some(ui) = ui.upgrade() else { return };
            let m = ui.global::<Manage>();
            let r = Request::new("workspace.rename")
                .text("name", &name)
                .text("to", &to);
            let n = &mut *node.borrow_mut();
            match n.ask(&r) {
                Ok(_) => {
                    if n.workspace.as_deref() == Some(name.as_str()) {
                        n.workspace = Some(to.to_string());
                    }
                    m.set_rename_refused(SharedString::new());
                    m.set_renaming_workspace(SharedString::new());
                }
                Err(no) => m.set_rename_refused(refusal(&no, &Style::default()).trim_end().into()),
            }
        }
    });
    m.on_sync_workspace({
        let (ui, node) = (ui.as_weak(), node.clone());
        move |name, here| {
            let Some(ui) = ui.upgrade() else { return };
            let r = Request::new("workspace.sync")
                .text("name", &name)
                .yes(if here { "here" } else { "everywhere" });
            told(&ui, node.borrow_mut().ask(&r));
        }
    });
    m.on_leave_workspace({
        let (ui, node) = (ui.as_weak(), node.clone());
        move |name, delete| {
            let Some(ui) = ui.upgrade() else { return };
            let mut r = Request::new("workspace.leave")
                .text("name", &name)
                .confirmed();
            if delete {
                r = r.yes("delete");
            }
            told(&ui, node.borrow_mut().ask(&r));
        }
    });
    m.on_take_workspace({
        let (ui, node) = (ui.as_weak(), node.clone());
        move |name| {
            let Some(ui) = ui.upgrade() else { return };
            let r = Request::new("workspace.take").text("name", &name);
            told(&ui, node.borrow_mut().ask(&r));
        }
    });
    m.on_opened({
        let (act, ui, held, node) = (act.clone(), ui.as_weak(), held.clone(), node.clone());
        move |what| {
            if let Some(ui) = ui.upgrade() {
                let m = ui.global::<Manage>();
                m.set_done(SharedString::new());
                m.set_devices_tab("add".into());
                if what == "labels" {
                    m.set_level("labels".into());
                    m.set_label_at(-1);
                    m.set_making(false);
                    m.set_seeking(false);
                    m.set_sought(SharedString::new());
                    m.set_renaming(SharedString::new());
                    m.set_colouring(SharedString::new());
                }
                if what == "update" {
                    let said = node.borrow_mut().ask(&Request::new("upgrade"));
                    match said {
                        Ok(a) => {
                            let (from, to) = (text_of(&a, "from"), text_of(&a, "to"));
                            let id = match from == to {
                                true => "desktop-update-none",
                                false => "desktop-update-done",
                            };
                            m.set_said(SharedString::new());
                            m.set_done(say(id, &[("from", &from), ("to", &to)]).into());
                        }
                        Err(no) => m.set_said(refusal(&no, &Style::default()).trim_end().into()),
                    }
                    return ui.set_overlay("update".into());
                }
                if what == "intros" {
                    m.set_said(SharedString::new());
                    return crate::intro::choose(&ui, &mut held.borrow_mut());
                }
                if what == "theme" {
                    m.set_said(SharedString::new());
                    crate::look::themes(&ui, &held.borrow());
                    return ui.set_overlay("theme".into());
                }
                if what == "export" || what == "import" {
                    m.set_mode(what.clone());
                    m.set_said(SharedString::new());
                    return ui.set_overlay("file".into());
                }
            }
            let labels = ui
                .upgrade()
                .is_some_and(|ui| ui.global::<Manage>().get_level() == "labels");
            match (what.as_str(), labels) {
                ("settings", true) => act(vec![], "labels"),
                _ => act(vec![], &what),
            }
        }
    });
    let level = |ui: &slint::Weak<App>| {
        ui.upgrade()
            .map(|ui| ui.global::<Manage>().get_level().to_string())
            .unwrap_or_default()
    };
    m.on_set({
        let (act, ui) = (act.clone(), ui.as_weak());
        move |key, value| {
            let r = Request::new("config.set")
                .text("key", &key)
                .text("value", &value)
                .text("level", &level(&ui));
            act(vec![r], "settings");
            if let Some(ui) = ui.upgrade() {
                let m = ui.global::<Manage>();
                if !m.get_said().is_empty() {
                    m.set_said_of(key);
                }
            }
        }
    });
    m.on_notes_named({
        let (act, ui) = (act.clone(), ui.as_weak());
        move |notes| {
            let Some(ui) = ui.upgrade() else { return };
            let r = Request::new("workspace.notes")
                .text("name", &ui.global::<Manage>().get_workspace())
                .text("notes", notes.trim());
            act(vec![r], "settings");
        }
    });
    m.on_notes_moved({
        let act = act.clone();
        move |leave| {
            let r = Request::new("notes.move");
            act(vec![if leave { r.yes("leave") } else { r }], "settings");
        }
    });
    m.on_unset({
        let (act, ui) = (act.clone(), ui.as_weak());
        move |key| {
            let r = Request::new("config.unset")
                .text("key", &key)
                .text("level", &level(&ui));
            act(vec![r], "settings");
        }
    });
    m.on_label_sought({
        let (act, ui) = (act.clone(), ui.as_weak());
        move |t| {
            if let Some(ui) = ui.upgrade() {
                ui.global::<Manage>().set_sought(t);
            }
            act(vec![], "labels");
        }
    });
    m.on_label_new({
        let (act, ui) = (act.clone(), ui.as_weak());
        move |name| {
            act(
                vec![Request::new("label.new").text("label", name.trim())],
                "labels",
            );
            if let Some(ui) = ui.upgrade() {
                ui.global::<Manage>().set_new_label(SharedString::new());
            }
        }
    });
    m.on_label_rename({
        let (act, ui) = (act.clone(), ui.as_weak());
        move |from, to| {
            if let Some(ui) = ui.upgrade() {
                ui.global::<Manage>().set_renaming(SharedString::new());
            }
            let r = Request::new("label.rename")
                .text("label", &from)
                .text("to", to.trim());
            act(vec![r], "labels");
        }
    });
    m.on_label_colour({
        let (act, ui) = (act.clone(), ui.as_weak());
        move |label, c| {
            if let Some(ui) = ui.upgrade() {
                ui.global::<Manage>().set_colouring(SharedString::new());
            }
            let r = Request::new("label.colour")
                .text("label", &label)
                .text("colour", &c);
            act(vec![r], "labels");
        }
    });
    m.on_label_scope({
        let (act, node) = (act.clone(), node.clone());
        move |label| {
            let list = node.borrow_mut().ask(&Request::new("label.list"));
            let now = list.ok().and_then(|l| {
                l["labels"]
                    .as_array()?
                    .iter()
                    .find(|x| x["label"] == label.as_str())
                    .and_then(|x| x["scope"].as_str().map(String::from))
            });
            let scopes = ["tasks", "objectives", "both"];
            let at = scopes.iter().position(|s| Some(*s) == now.as_deref());
            let next = scopes[at.map_or(0, |i| (i + 1) % scopes.len())];
            let r = Request::new("label.scope")
                .text("label", &label)
                .text("scope", next);
            act(vec![r], "labels");
        }
    });
    m.on_label_delete({
        let sends = sends.clone();
        move |label| sends(vec![Request::new("label.delete").text("label", &label)])
    });
    m.on_backup_set({
        let act = act.clone();
        move |key, value| {
            let r = Request::new("config.set")
                .text("key", &key)
                .text("value", &value)
                .text("level", "board");
            act(vec![r], "backups");
        }
    });
    m.on_place_open({
        let ui = ui.as_weak();
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let m = ui.global::<Manage>();
            let (kind, a, b) = place_fields(&m.get_place_to());
            m.set_place_kind(kind.into());
            m.set_place_a(a.into());
            m.set_place_b(b.into());
            m.set_place_key(SharedString::new());
            m.set_place_secret(SharedString::new());
            m.set_place_move(true);
            m.set_place_tried(SharedString::new());
            m.set_place_count(m.get_backups().row_count().to_string().into());
            ui.set_overlay("place".into());
        }
    });
    m.on_place_try({
        let (ui, node) = (ui.as_weak(), node.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let m = ui.global::<Manage>();
            let r = place_asked(&m).yes("try");
            let tried = match node.borrow_mut().ask(&r) {
                Ok(_) => say("desktop-place-reached", &[]),
                Err(no) => refusal(&no, &Style::default()).trim_end().to_string(),
            };
            m.set_place_tried(tried.into());
        }
    });
    m.on_place_save({
        let (act, ui) = (act.clone(), ui.as_weak());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let m = ui.global::<Manage>();
            let r = place_asked(&m);
            let r = if m.get_place_move() { r.yes("move") } else { r };
            act(vec![r], "backups");
        }
    });
    m.on_backup_new({
        let act = act.clone();
        move || act(vec![Request::new("backup.new")], "backups")
    });
    m.on_backup_restore({
        let sends = sends.clone();
        move |n| sends(vec![Request::new("backup.restore").text("number", &n)])
    });
    m.on_backup_delete({
        let sends = sends.clone();
        move |n| sends(vec![Request::new("backup.delete").text("number", &n)])
    });
    m.on_device_remove({
        let sends = sends.clone();
        move |d| sends(vec![Request::new("device.remove").text("device", &d)])
    });
    m.on_trash_restore({
        let act = act.clone();
        move |n| {
            act(
                vec![Request::new("trash.restore").text("number", &n)],
                "trash",
            )
        }
    });
    m.on_trash_purge({
        let sends = sends.clone();
        move |n| sends(vec![Request::new("trash.purge").text("number", &n)])
    });
    m.on_trash_empty({
        let sends = sends.clone();
        move || sends(vec![Request::new("trash.empty")])
    });
    m.on_file({
        let (ui, node, refresh) = (ui.as_weak(), node.clone(), refresh.clone());
        move |mode, path| {
            let Some(ui) = ui.upgrade() else { return };
            let m = ui.global::<Manage>();
            let (action, arg, id) = match mode.as_str() {
                "export" => ("task.export", "to", "desktop-file-exported"),
                _ => ("task.import", "from", "desktop-file-imported"),
            };
            let said = node
                .borrow_mut()
                .ask(&Request::new(action).text(arg, path.trim()));
            match said {
                Ok(a) => {
                    let holds = if mode == "export" {
                        &a["holds"]
                    } else {
                        &a["added"]
                    };
                    m.set_said(SharedString::new());
                    m.set_done(
                        say(
                            id,
                            &[
                                ("tasks", &count(holds, "tasks")),
                                ("objectives", &count(holds, "objectives")),
                                ("file", path.trim()),
                            ],
                        )
                        .into(),
                    );
                    refresh();
                }
                Err(no) => m.set_said(refusal(&no, &Style::default()).trim_end().into()),
            }
        }
    });
}

/// The kind of a place and its two fields, as the sheet shows them.
fn place_fields(to: &str) -> (&'static str, String, String) {
    let kind = cairn_core::model::backup::place(to).unwrap_or("here");
    let rest = to.split_once("://").map_or(to, |(_, r)| r);
    match kind {
        "folder" | "webdav" => (kind, to.to_string(), String::new()),
        "s3" => {
            let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
            (kind, format!("https://{host}"), path.to_string())
        }
        "sftp" => {
            let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
            (kind, host.to_string(), format!("/{path}"))
        }
        _ => ("here", String::new(), String::new()),
    }
}

/// The request the place sheet makes from its fields.
fn place_asked(m: &Manage) -> Request {
    let (a, b) = (m.get_place_a(), m.get_place_b());
    let (a, b) = (a.trim(), b.trim().trim_matches('/'));
    let to = match m.get_place_kind().as_str() {
        "folder" | "webdav" => a.to_string(),
        "s3" => format!("s3://{}/{b}", a.split_once("://").map_or(a, |(_, h)| h)),
        "sftp" => format!("sftp://{a}/{b}"),
        _ => String::new(),
    };
    Request::new("backup.place")
        .text("to", &to)
        .text("key", m.get_place_key().trim())
        .text("secret", &m.get_place_secret())
}

/// Says under the workspace switcher what the node refused, or nothing.
fn told(ui: &App, got: Result<J, Refusal>) {
    let said = match got {
        Ok(_) => SharedString::new(),
        Err(no) => refusal(&no, &Style::default()).trim_end().into(),
    };
    ui.global::<Manage>().set_rename_refused(said);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ticket_counts_down_then_says_it_expired() {
        assert!(left(600_000, 18_000).contains("9:42"));
        assert!(left(600_000, 599_001).contains("0:01"));
        assert_eq!(left(600_000, 600_000), say("desktop-pair-expired", &[]));
    }
}
