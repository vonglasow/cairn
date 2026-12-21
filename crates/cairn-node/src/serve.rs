//! What the node answers on its socket: a request against a workspace's board, its status, its stop.

use crate::agent::{self, Machine, Places};
use crate::backup::Backups;
use crate::debug;
use crate::files;
use crate::pair::{Net, Shared, Shares, TICKET_MS, device_key, key_hex};
use crate::place::Place;
use crate::places::Env;
use crate::plugin;
use crate::store::{self, Local, Store, Ulids, now_ms};
use crate::upgrade;
use crate::v1;
use crate::workspace::{HOME, Registry, Why, Workspace};
use cairn_core::catalog::{self, Access};
use cairn_core::doc::{Board, Device, Person, format};
use cairn_core::engine::{Context, Request};
use cairn_core::input::day::moment;
use cairn_core::model::agent as a;
use cairn_core::model::colour;
use cairn_core::model::words::Surface;
use cairn_core::refusal::{Reason, Refusal};
use cairn_crypto::PersonKey;
use cairn_ipc::{refusal_line, request_of};
use serde_json::{Value as J, json};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Sender;

/// The boards the node holds open, and who watches them.
pub struct Node {
    env: Env,
    socket: String,
    stores: HashMap<PathBuf, Store>,
    person: Option<Person>,
    net: Option<Net>,
    shares: Shares,
    run: String,
    machine: Arc<dyn Machine>,
    spending: agent::Spending,
    reports: HashMap<String, agent::Report>,
    ended: HashMap<String, (J, u64, PathBuf)>,
    taking: HashMap<PathBuf, a::Taking>,
    sessions: Vec<(std::ffi::OsString, Option<std::time::SystemTime>, u64)>,
}

/// A device met this long ago, or less, is here: two rounds.
const HERE_MS: u64 = 150_000;

fn person(env: &Env) -> String {
    ["USER", "USERNAME"]
        .iter()
        .find_map(|k| env.vars.get(*k).filter(|v| !v.is_empty()).cloned())
        .unwrap_or_default()
}

fn registry(env: &Env) -> Result<Registry, Refusal> {
    let text = fs::read_to_string(env.data.join("cairn").join("device.toml")).unwrap_or_default();
    Registry::parse(&text)
}

impl Drop for Node {
    fn drop(&mut self) {
        self.stores.keys().for_each(|f| crate::vault::forget(f));
    }
}

/// The id of the board in a folder, read from its file.
fn board_id(folder: &Path) -> Option<String> {
    let bytes = crate::vault::read(folder, &folder.join("board.loro")).ok()??;
    Board::load(&bytes, 1).ok()?.id(String::new).ok()
}

impl Node {
    /// A node over the data of this environment, on this socket.
    pub fn new(env: Env, socket: &str) -> Node {
        Node {
            env,
            socket: socket.to_string(),
            stores: HashMap::new(),
            person: None,
            net: None,
            shares: Shares::default(),
            run: format!("{}-{}", local("%Y%m%d-%H%M%S"), std::process::id()),
            machine: Arc::new(agent::System::default()),
            spending: agent::Spending::default(),
            reports: HashMap::new(),
            ended: HashMap::new(),
            taking: HashMap::new(),
            sessions: vec![],
        }
    }

    /// The same node, asking another machine about processes and terminals.
    pub fn with_machine(mut self, machine: Arc<dyn Machine>) -> Node {
        self.machine = machine;
        self
    }

    /// Takes in one more watcher: each change of a board is sent to it.
    pub fn watch(&mut self, to: Sender<J>) {
        if let Ok(mut w) = self.shares.watchers.lock() {
            w.push(to);
        }
    }

    /// Tells the watchers when a Claude session file came, went or changed since the last look.
    pub fn sessions_moved(&mut self) -> bool {
        let folder = Places::of(&self.env.vars).claude.join("sessions");
        let mut seen: Vec<_> = fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let m = e.metadata().ok()?;
                Some((e.file_name(), m.modified().ok(), m.len()))
            })
            .collect();
        seen.sort();
        let moved = seen != self.sessions;
        if moved {
            self.sessions = seen;
            self.tell_that("agents");
        }
        moved
    }

    /// Answers one message; true when the node is to stop.
    pub fn answer(&mut self, msg: &J) -> (J, bool) {
        let started = std::time::Instant::now();
        let asked = request_of(&msg["ask"]);
        let (req, wrong) = match cairn_core::input::filter::expand(&asked) {
            Ok(r) => (r, None),
            Err(no) => (asked, Some(no)),
        };
        let mut stop = req.action == "node.stop";
        let got = if let Some(no) = wrong {
            Err(no)
        } else {
            match req.action.as_str() {
                "upgrade" => self.upgrade(),
                "node.status" => Ok(("NodeStatus", self.status())),
                "node.stop" => {
                    if matches!(
                        req.args.get("all"),
                        Some(cairn_core::engine::Value::Bool(true))
                    ) {
                        self.tell(json!({"quit": true}));
                    }
                    Ok(("NodeStopped", json!({"stopped": true})))
                }
                "sync.show" => self.sync_state(),
                a if a.starts_with("recovery.") => self.recovery(&req),
                "plugin.show" | "plugin.write" => self.plugin(&req),
                "debug.report" => self.report(msg, &req),
                "workspace.settle" => self.settle(msg, &req),
                "workspace.rename" => self.rename(&req),
                "workspace.sync" => self.sync_where(&req),
                "workspace.check" => self.board(msg, req.clone()),
                a if a.starts_with("workspace.") => self.workspace(msg, &req),
                a if a.starts_with("agent.") => {
                    let got = self.agent(msg, &req);
                    let writes = !matches!(a, "agent.list" | "agent.terminals" | "agent.go");
                    if got.is_ok() && writes && msg["again"] != true {
                        self.tell_that("agents");
                    }
                    got
                }
                a if a.starts_with("device.") => self.device(&req),
                _ => self.board(msg, req.clone()),
            }
        };
        let on = msg["vars"]["CAIRN_DEBUG"]
            .as_str()
            .is_some_and(|d| !d.is_empty() && d != "0");
        if on {
            let surface = msg["surface"].as_str().unwrap_or("command-line");
            let at = local("%Y%m%d-%H%M%S%.3f");
            let mut said: String = msg["shown"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| s.as_str())
                .map(|s| debug::shown(&at, surface, s))
                .collect();
            said += &debug::line(
                &at,
                &req,
                surface,
                started.elapsed().as_millis(),
                got.as_ref().map(|(s, _)| *s),
            );
            let _ = debug::write(&self.debug_dir(), &self.run, &said);
        }
        stop |= got
            .as_ref()
            .is_ok_and(|(shape, b)| *shape == "Upgraded" && b["from"] != b["to"]);
        match got {
            Ok((shape, body)) => (json!({"answer": {"shape": shape, "body": body}}), stop),
            Err(r) => (refusal_line(&r), false),
        }
    }

    /// Listens for the person's other devices, when there are any.
    pub fn listen(&mut self) -> Result<(), Refusal> {
        if self.person()?.device_list().len() > 1 {
            self.net()?;
        }
        Ok(())
    }

    /// The id of the board in a folder, read from its file.
    fn board_id_of(&self, folder: &Path) -> Option<String> {
        match self.stores.get(folder) {
            Some(s) => s.id().ok(),
            None => board_id(folder),
        }
    }

    /// Takes a board out of the person's workspaces, so every device forgets it.
    fn forget(&self, folder: &Path) -> Result<(), Refusal> {
        let held = self.shares.boards.lock().ok().and_then(|mut b| {
            let id = b
                .iter()
                .find(|(_, s)| s.folder == folder)
                .map(|(id, _)| id.clone())?;
            b.remove(&id);
            Some(id)
        });
        let Some(id) = held.or_else(|| board_id(folder)) else {
            return Ok(());
        };
        let person = self.held()?;
        person.drop_workspace(&id)?;
        store::save_person(&self.env.data, &person)?;
        if let Ok(mut s) = self.shares.stale.lock() {
            s.insert(folder.to_path_buf());
        }
        if let Some(net) = &self.net {
            net.poke();
        }
        Ok(())
    }

    /// The folder each board that syncs is in, by id.
    fn folders(&self) -> HashMap<String, PathBuf> {
        let b = self.shares.boards.lock();
        b.map(|b| {
            b.iter()
                .map(|(id, s)| (id.clone(), s.folder.clone()))
                .collect()
        })
        .unwrap_or_default()
    }

    /// Writes the device file, takes the boards in these folders out of what syncs, and tells the other devices.
    fn settled(&mut self, r: &Registry, out: &[&str], folders: &[PathBuf]) -> Result<(), Refusal> {
        let file = self.env.data.join("cairn").join("device.toml");
        store::write(&file, r.to_string().as_bytes())?;
        if let Ok(mut b) = self.shares.boards.lock() {
            for id in out {
                b.remove(*id);
            }
        }
        for f in folders {
            self.stores.remove(f);
            if let Ok(mut s) = self.shares.stale.lock() {
                s.insert(f.clone());
            }
        }
        store::save_person(&self.env.data, &self.held()?)?;
        if let Some(net) = &self.net {
            net.poke();
        }
        Ok(())
    }

    /// Chooses what becomes of two workspaces of one name: both kept, merged, or one kept.
    fn settle(&mut self, msg: &J, req: &Request) -> Result<(&'static str, J), Refusal> {
        let (env, name, keep) = (
            self.env.clone(),
            req_text(req, "name"),
            req_text(req, "keep"),
        );
        let mut r = registry(&env)?;
        let person = self.held()?;
        let folders = self.folders();
        let local = |id: &str| -> Option<(PathBuf, String)> {
            let f = folders.get(id)?;
            let n = r
                .name_of(f, &env)
                .or_else(|| (*f == r.folder_of(HOME, &env)).then(|| HOME.to_string()))?;
            Some((f.clone(), n))
        };
        let same: Vec<_> = person
            .workspace_list()
            .into_iter()
            .filter(|w| w.1 == name)
            .collect();
        let here = same
            .iter()
            .find(|w| local(&w.0).is_some_and(|l| l.1 == name));
        let there = same.iter().find(|w| Some(&w.0) != here.map(|h| &h.0));
        let (Some(here), Some(there)) = (here, there) else {
            return Err(Refusal::new(Reason::NoClash, name));
        };
        let (Some((here_at, _)), Some((there_at, there_as))) = (local(&here.0), local(&there.0))
        else {
            return Err(Refusal::new(Reason::NoClash, name));
        };
        if matches!(keep, "both" | "here" | "merge" | "there") {
            for w in [name, there_as.as_str()] {
                let at = json!({"cwd": "/", "workspace": w, "vars": msg["vars"]});
                self.board(&at, Request::new("backup.new"))?;
            }
        }
        match keep {
            "both" => {
                let to = Some(req_text(req, "as"))
                    .filter(|t| !t.is_empty())
                    .map_or_else(|| format!("{name}-2"), String::from);
                if person.workspace_list().iter().any(|w| w.1 == to) {
                    return Err(Refusal::new(Reason::WorkspaceKnown, to));
                }
                r.rename(&there_as, &to, &env)?;
                person.hold_workspace(&there.0, &to, &there.2)?;
                self.settled(&r, &[], &[there_at])?;
            }
            "here" | "merge" => {
                if keep == "merge" {
                    let at = |w: &str| json!({"cwd": "/", "workspace": w, "vars": msg["vars"]});
                    let file = env
                        .data
                        .join("cairn")
                        .join(format!("merge-{}.json", now_ms()));
                    let to = file.display().to_string();
                    self.board(&at(&there_as), Request::new("task.export").text("to", &to))?;
                    let given = fs::read_to_string(&file);
                    let _ = fs::remove_file(&file);
                    let mut into = at(name);
                    into["given"] = J::String(
                        given.map_err(|e| Refusal::new(Reason::NotThere, e.to_string()))?,
                    );
                    self.board(&into, Request::new("task.import").text("from", &there_as))?;
                }
                person.drop_workspace(&there.0)?;
                r.remove(&there_as);
                self.settled(&r, &[&there.0], &[there_at])?;
            }
            "there" => {
                person.drop_workspace(&here.0)?;
                r.remove(name);
                r.rename(&there_as, name, &env)?;
                self.settled(&r, &[&here.0], &[here_at, there_at])?;
            }
            other => return Err(Refusal::new(Reason::NotUnderstood, other)),
        }
        Ok(("Settled", json!({"name": name, "kept": keep})))
    }

    /// Gives a workspace another name, on every device of the person.
    fn rename(&mut self, req: &Request) -> Result<(&'static str, J), Refusal> {
        let (env, name, to) = (self.env.clone(), req_text(req, "name"), req_text(req, "to"));
        let mut r = registry(&env)?;
        let person = self.held()?;
        if person.workspace_list().iter().any(|w| w.1 == to) {
            return Err(Refusal::new(Reason::WorkspaceKnown, to));
        }
        let folder = r.folder_of(name, &env);
        r.rename(name, to, &env)?;
        let id = self
            .folders()
            .into_iter()
            .find(|(_, f)| *f == folder)
            .map(|(id, _)| id);
        if let Some(w) = id.and_then(|id| person.workspace_list().into_iter().find(|w| w.0 == id)) {
            person.hold_workspace(&w.0, to, &w.2)?;
        }
        self.settled(&r, &[], &[folder])?;
        Ok(("Renamed", json!({"name": to, "was": name})))
    }

    /// Keeps a workspace on this device only, so no device syncs it, or lets it sync with every device again.
    fn sync_where(&mut self, req: &Request) -> Result<(&'static str, J), Refusal> {
        let (env, name) = (self.env.clone(), req_text(req, "name"));
        let flag = |k: &str| matches!(req.args.get(k), Some(cairn_core::engine::Value::Bool(true)));
        let here = match (flag("here"), flag("everywhere")) {
            (true, false) => true,
            (false, true) => false,
            _ => {
                return Err(Refusal::new(
                    Reason::NotUnderstood,
                    "--here or --everywhere",
                ));
            }
        };
        let mut r = registry(&env)?;
        let exists = |p: &Path| p.exists();
        let ws = r.resolve(Some(name), &env, Path::new("/"), &exists)?;
        if !self.stores.contains_key(&ws.folder) {
            self.open(&ws)?;
        }
        let id = self
            .stores
            .get(&ws.folder)
            .ok_or_else(|| Refusal::new(Reason::NoSuchWorkspace, name))?
            .id()?;
        let person = self.held()?;
        if !here || person.workspace_ids().contains(&id) {
            let device = match here {
                true => key_hex(&device_key(&env)?),
                false => String::new(),
            };
            person.keep_workspace(&id, &device)?;
        }
        r.keep_here(name, here);
        let out = [id.as_str()];
        self.settled(&r, if here { &out } else { &[] }, &[])?;
        if !here {
            let ws = registry(&env)?.resolve(Some(name), &env, Path::new("/"), &exists)?;
            self.share(&ws)?;
            store::save_person(&env.data, &person)?;
        }
        Ok(("Synced", json!({"name": name, "here": here})))
    }

    fn held(&self) -> Result<Person, Refusal> {
        match &self.person {
            Some(p) => Ok(p.clone()),
            None => store::person(&self.env.data),
        }
    }

    /// The reminders due after `from` and up to `to`, in ms, on every board this node holds.
    pub fn remind(&self, from: u64, to: u64) -> Vec<(PathBuf, cairn_core::engine::reminders::Due)> {
        let zone = jiff::tz::TimeZone::system();
        let due = |f: &Path, b: &Board| {
            cairn_core::engine::reminders::due(b, &zone, from, to)
                .into_iter()
                .map(|d| (f.to_path_buf(), d))
                .collect::<Vec<_>>()
        };
        let mut seen = std::collections::HashSet::new();
        let mut out: Vec<_> = self
            .stores
            .iter()
            .inspect(|(f, _)| {
                seen.insert((*f).clone());
            })
            .flat_map(|(f, s)| due(f, &s.engine.board))
            .collect();
        if let Ok(b) = self.shares.boards.lock() {
            for s in b.values().filter(|s| seen.insert(s.folder.clone())) {
                out.extend(due(&s.folder, &s.board));
            }
        }
        out
    }

    fn person(&mut self) -> Result<Person, Refusal> {
        if self.person.is_none() {
            self.person = Some(store::person(&self.env.data)?);
        }
        Ok(self.person.clone().unwrap_or_default())
    }

    fn tell_of(&self, folder: &Path) {
        self.tell_that(&folder.display().to_string());
    }

    fn tell_that(&self, what: &str) {
        self.tell(json!({"changed": what}));
    }

    fn tell(&self, said: J) {
        if let Ok(mut w) = self.shares.watchers.lock() {
            w.retain(|w| w.send(said.clone()).is_ok());
        }
    }

    fn open(&mut self, ws: &Workspace) -> Result<(), Refusal> {
        let person = self.person()?;
        let keep = crate::vault::keep(&self.env);
        let mut store = Store::open(ws, &person, &store::device_named(&self.env.vars), &*keep)?;
        let synced = self
            .shares
            .boards
            .lock()
            .ok()
            .and_then(|b| b.values().find(|s| s.folder == ws.folder).cloned());
        if let Some(s) = synced {
            (store.engine.board, store.engine.trace) = (s.board, s.trace);
        }
        self.stores.insert(ws.folder.clone(), store);
        self.share(ws)?;
        store::save_person(&self.env.data, &person)
    }

    /// Puts a workspace among the person's and the boards that sync, unless kept here; one not named in the device file only once it holds a task.
    fn share(&mut self, ws: &Workspace) -> Result<(), Refusal> {
        let person = self.person()?;
        let listed = registry(&self.env)?
            .list(&self.env)
            .into_iter()
            .find(|l| ws.name.as_ref() == Some(&l.name));
        let Some(store) = self.stores.get(&ws.folder) else {
            return Ok(());
        };
        if ws.here || (listed.is_none() && store.engine.board.task_ids().is_empty()) {
            return Ok(());
        }
        let name = ws
            .name
            .clone()
            .or_else(|| {
                ws.folder
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
            })
            .unwrap_or_default();
        let colour = listed.map_or_else(|| colour::of(&name).to_string(), |l| l.colour);
        let id = store.id()?;
        if person.kept(&id).is_some() {
            return Ok(());
        }
        let named = person.workspace_list().into_iter().find(|w| w.0 == id);
        let name = named.map_or(name, |w| w.1);
        person.hold_workspace(&id, &name, &colour)?;
        let shared = Shared {
            board: store.engine.board.clone(),
            trace: store.engine.trace.clone(),
            folder: ws.folder.clone(),
            notes: ws.notes.clone(),
        };
        if let Ok(mut b) = self.shares.boards.lock() {
            b.insert(id, shared);
        }
        Ok(())
    }

    /// Whether the board, its trace and each backup of a workspace read, and the ways back.
    fn check(&mut self, ws: &Workspace) -> Result<(&'static str, J), Refusal> {
        let said = |r: bool| if r { "reads" } else { "damaged" };
        let backups = self.backups(ws)?.list()?["backups"].clone();
        let back = backups
            .as_array()
            .into_iter()
            .flatten()
            .rev()
            .find(|b| b.get("damaged").is_none())
            .map(|b| b["number"].clone());
        let aside: Vec<String> = fs::read_dir(&ws.folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".damaged-") || n.starts_with("notes.orphan-"))
            .collect();
        let this = key_hex(&device_key(&self.env)?);
        let devices = self
            .person()?
            .device_list()
            .iter()
            .filter(|d| d.key != this)
            .count();
        let body = json!({
            "folder": ws.folder.display().to_string(),
            "board": said(store::reads(&ws.folder, store::BOARD)?),
            "trace": said(store::reads(&ws.folder, store::TRACE)?),
            "aside": aside,
            "backups": backups,
            "back": back,
            "devices": devices,
        });
        Ok(("Checked", body))
    }

    fn open_shared(&mut self) -> Result<(), Refusal> {
        let r = registry(&self.env)?;
        let mut names: Vec<String> = r.list(&self.env).into_iter().map(|l| l.name).collect();
        names.push(HOME.to_string());
        for name in names {
            let Ok(ws) = r.resolve(Some(&name), &self.env, Path::new("/"), &|p: &Path| {
                p.exists()
            }) else {
                continue;
            };
            let gone = name == HOME && !ws.folder.join("board.loro").exists();
            match (ws.here || gone, self.stores.contains_key(&ws.folder)) {
                (true, _) => {}
                (false, true) => self.share(&ws)?,
                (false, false) => match self.open(&ws) {
                    Err(r)
                        if matches!(
                            r.reason,
                            Reason::WorkspaceLocked | Reason::StoreUnreadable
                        ) => {}
                    done => done?,
                },
            }
        }
        let person = self.person()?;
        store::save_person(&self.env.data, &person)
    }

    fn net(&mut self) -> Result<&Net, Refusal> {
        if self.net.is_none() {
            self.open_shared()?;
            let person = self.person()?;
            self.net = Some(Net::start(&self.env, &person, self.shares.clone())?);
            store::save_person(&self.env.data, &person)?;
        }
        self.net
            .as_ref()
            .ok_or_else(|| Refusal::new(Reason::NodeUnreachable, "network"))
    }

    fn device(&mut self, req: &Request) -> Result<(&'static str, J), Refusal> {
        match req.action.as_str() {
            "device.pair" => {
                let link = self.net()?.pair(now_ms())?.link();
                let body = json!({"link": link, "expires_in": TICKET_MS / 1000});
                Ok(("Ticket", body))
            }
            "device.recover" => {
                let words = PersonKey::of_words(req_text(req, "words"))
                    .map_err(|e| Refusal::new(Reason::NotTheWords, e.to_string()))?;
                self.net()?.recover(&words)?;
                Ok(("Recovered", json!({"recovered": true})))
            }
            "device.join" => {
                let device = self.net()?.join(req_text(req, "ticket"))?;
                Ok(("Joined", json!({"device": device})))
            }
            "device.remove" if !req.confirmed => {
                Err(Refusal::new(Reason::NotConfirmed, req.action.clone()))
            }
            "device.remove" => {
                let named = req_text(req, "device");
                let this = key_hex(&device_key(&self.env)?);
                let person = self.person()?;
                let found = person.device_list().into_iter().find(|d| d.name == named);
                let d = match found {
                    Some(d) if d.key == this => Err(Refusal::new(Reason::DeviceIsThisOne, named)),
                    Some(d) => Ok(d),
                    None if named == store::device_named(&self.env.vars) => {
                        Err(Refusal::new(Reason::DeviceIsThisOne, named))
                    }
                    None => Err(Refusal::new(Reason::NoSuchDevice, named)),
                }?;
                person.drop_device(&d.key)?;
                store::save_person(&self.env.data, &person)?;
                crate::vault::new_group(&self.env, now_ms())?;
                Ok(("Removed", json!({"removed": d.name})))
            }
            _ => {
                let this = key_hex(&device_key(&self.env)?);
                let mut all = self.person()?.device_list();
                if all.iter().all(|d| d.key != this) {
                    let name = store::device_named(&self.env.vars);
                    all.push(Device {
                        key: this.clone(),
                        name,
                        at: String::new(),
                    });
                }
                let devices: Vec<J> = all
                    .into_iter()
                    .map(|d| json!({"name": d.name, "key": d.key, "this": d.key == this}))
                    .collect();
                Ok(("Devices", json!({ "devices": devices })))
            }
        }
    }

    fn lock(
        &mut self,
        ws: &Workspace,
        verb: &str,
        req: &Request,
    ) -> Result<(&'static str, J), Refusal> {
        let keep = crate::vault::keep(&self.env);
        let folder = &ws.folder;
        match verb {
            "open" => crate::vault::unlock(folder, req_text(req, "password"))?,
            "recover" => {
                let words = PersonKey::of_words(req_text(req, "words"))
                    .map_err(|e| Refusal::new(Reason::NotTheWords, e.to_string()))?;
                crate::vault::recover(folder, &words)?;
            }
            _ => {
                if !self.stores.contains_key(folder) {
                    self.open(ws)?;
                }
                match verb {
                    "set" => {
                        let sealing = self
                            .person()?
                            .sealing()
                            .map(|s| crate::vault::unhex(&s))
                            .and_then(|s| <[u8; 32]>::try_from(s).ok())
                            .ok_or_else(|| Refusal::new(Reason::NoRecoveryWords, ""))?;
                        crate::vault::set(folder, &*keep, req_text(req, "password"), &sealing)?
                    }
                    "remove" => crate::vault::remove(folder, &*keep)?,
                    _ => {
                        crate::vault::close(folder)?;
                        self.stores.remove(folder);
                        if let Ok(mut b) = self.shares.boards.lock() {
                            b.retain(|_, s| s.folder != *folder);
                        }
                    }
                }
            }
        }
        let locked = !self.stores.contains_key(folder) && verb == "close";
        Ok(("Locked", json!({"locked": locked})))
    }

    fn recovery(&mut self, req: &Request) -> Result<(&'static str, J), Refusal> {
        let person = self.person()?;
        let failed = |e: cairn_crypto::KeyError| Refusal::new(Reason::StoreUnusable, e.to_string());
        let hex = |k: &PersonKey| {
            k.public()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        };
        match req.action.as_str() {
            "recovery.new" => {
                let key = PersonKey::new().map_err(failed)?;
                let at = now_ms();
                let sealing = key.sealing();
                let sealed: String = sealing.iter().map(|b| format!("{b:02x}")).collect();
                person.hold_recovery(&hex(&key), &sealed, at)?;
                store::save_person(&self.env.data, &person)?;
                for folder in self.stores.keys() {
                    crate::vault::reseal(folder, &sealing)?;
                }
                Ok((
                    "RecoveryWords",
                    json!({"words": key.words(), "made": moment(at)}),
                ))
            }
            "recovery.check" => {
                let (public, _) = person
                    .recovery()
                    .ok_or_else(|| Refusal::new(Reason::NoRecoveryWords, ""))?;
                let key = PersonKey::of_words(req_text(req, "words"))
                    .map_err(|e| Refusal::new(Reason::NotTheWords, e.to_string()))?;
                if hex(&key) != public {
                    return Err(Refusal::new(Reason::OtherWords, ""));
                }
                Ok(("RecoveryChecked", json!({"checked": true})))
            }
            _ => match person.recovery() {
                Some((_, at)) => Ok(("Recovery", json!({ "made": moment(at) }))),
                None => Err(Refusal::new(Reason::NoRecoveryWords, "")),
            },
        }
    }

    fn sync_state(&mut self) -> Result<(&'static str, J), Refusal> {
        let all = self.person()?.device_list();
        let others: Vec<Device> = match all.len() {
            0 | 1 => vec![],
            _ => {
                let this = key_hex(&device_key(&self.env)?);
                all.into_iter().filter(|d| d.key != this).collect()
            }
        };
        let seen = self.net.as_ref().map(Net::seen).unwrap_or_default();
        let state = cairn_core::sync::state(others.len(), seen.answered, seen.waiting);
        let peers: Vec<J> = others
            .iter()
            .map(|d| {
                let met = seen.met.get(&d.key);
                let here = met.is_some_and(|ms| now_ms().saturating_sub(*ms) < HERE_MS);
                json!({"name": d.name, "met": met.map(|ms| moment(*ms)), "here": here})
            })
            .collect();
        let body = json!({"state": state.as_str(), "waiting": seen.waiting, "peers": peers});
        Ok(("SyncState", body))
    }

    fn status(&self) -> J {
        let mut boards: Vec<String> = self
            .stores
            .keys()
            .map(|p| p.display().to_string())
            .collect();
        boards.sort();
        json!({"pid": std::process::id(), "socket": self.socket, "boards": boards})
    }

    fn upgrade(&self) -> Result<(&'static str, J), Refusal> {
        let version = cairn_core::VERSION;
        if version == "0.0.0" {
            return Err(Refusal::new(Reason::BuiltFromSource, version));
        }
        let here = std::env::current_exe() // nosemgrep: rust.lang.security.current-exe.current-exe
            .map_err(|e| Refusal::new(Reason::NotWritable, e.to_string()))?;
        if here.components().any(|c| c.as_os_str() == "Cellar") {
            return Err(Refusal::new(
                Reason::KeptByHomebrew,
                here.display().to_string(),
            ));
        }
        let dir = here.parent().unwrap_or(Path::new("."));
        let asset = upgrade::asset();
        let r = upgrade::newest(&upgrade::fetch, &asset)?;
        let to = r.version();
        if to != version {
            upgrade::install(&upgrade::fetch, &r, &asset, dir)?;
        }
        Ok((
            "Upgraded",
            json!({"from": version, "to": to, "binary": dir.display().to_string()}),
        ))
    }

    fn debug_dir(&self) -> PathBuf {
        self.env.data.join("cairn").join("debug")
    }

    fn report(&self, msg: &J, req: &Request) -> Result<(&'static str, J), Refusal> {
        let (_, cwd) = self.place(msg);
        let to = cwd.join(req_text(req, "to"));
        let header = format!("cairn {}\nnode {}", cairn_core::VERSION, self.run);
        let made = debug::report(&self.debug_dir(), &to, &local("%Y%m%d-%H%M%S"), &header)?;
        Ok((
            "DebugReported",
            json!({"report": made.display().to_string()}),
        ))
    }

    fn plugin(&self, req: &Request) -> Result<(&'static str, J), Refusal> {
        let dir = self.env.data.join("cairn").join("claude-plugin");
        if req.action == "plugin.write" {
            plugin::write(&dir, cairn_core::VERSION)?;
        }
        let shown = dir.display().to_string();
        let body = json!({
            "version": cairn_core::VERSION,
            "plugin": shown,
            "written": dir.join(plugin::NAME).is_dir(),
            "install": [format!("/plugin marketplace add {shown}"), format!("/plugin install {0}@{0}", plugin::NAME)],
        });
        Ok((
            match req.action.as_str() {
                "plugin.write" => "PluginWritten",
                _ => "PluginShown",
            },
            body,
        ))
    }

    fn place(&self, msg: &J) -> (Env, PathBuf) {
        let vars = msg["vars"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
            .collect();
        let env = Env {
            vars,
            data: self.env.data.clone(),
        };
        (env, PathBuf::from(msg["cwd"].as_str().unwrap_or("/")))
    }

    fn workspace(&self, msg: &J, req: &Request) -> Result<(&'static str, J), Refusal> {
        let (env, cwd) = self.place(msg);
        let mut r = registry(&env)?;
        let name = req_text(req, "name");
        let home = PathBuf::from(self.env.vars.get("HOME").cloned().unwrap_or_default());
        let path = |p: &str| match p.strip_prefix("~/") {
            Some(rest) => home.join(rest),
            None => cwd.join(p),
        };
        let shown = |r: &Registry| -> Result<J, Refusal> {
            let w = r.resolve(msg["workspace"].as_str(), &env, &cwd, &|p: &Path| {
                p.exists()
            })?;
            let listed = r
                .list(&env)
                .into_iter()
                .find(|l| Some(&l.name) == w.name.as_ref());
            Ok(json!({
                "workspace": w.name,
                "folder": w.folder.display().to_string(),
                "notes": w.notes.display().to_string(),
                "why": w.why.as_str(),
                "file": w.file.as_ref().map(|f| f.display().to_string()),
                "colour": listed.map(|l| l.colour),
                "notes_were": Local::read(&w.folder)?
                    .notes()
                    .filter(|n| *n != w.notes && files::holds(n))
                    .map(|n| n.display().to_string()),
            }))
        };
        let (shape, body) = match req.action.as_str() {
            "workspace.show" => {
                let w = r.resolve(msg["workspace"].as_str(), &env, &cwd, &|p: &Path| {
                    p.exists()
                })?;
                if w.name.is_none() {
                    if !w.folder.is_dir() {
                        return Err(Refusal::new(
                            Reason::NotThere,
                            w.folder.display().to_string(),
                        ));
                    }
                    let _ = crate::recent::opened(&env.data, &w.folder, now_ms());
                }
                let mut body = shown(&r)?;
                let p = self.held()?;
                let alone = p.workspace_list().is_empty() && p.device_list().len() < 2;
                body["fresh"] = J::Bool(alone && body["why"] == "home");
                body["password"] = J::Bool(crate::vault::has_password(&w.folder));
                let open = self
                    .stores
                    .get(&w.folder)
                    .map(|s| format::open(&s.engine.board));
                body["read_only"] = J::Bool(matches!(open, Some(Ok(format::Open::ReadOnly))));
                return Ok(("Shown", body));
            }
            "workspace.list" => {
                let person = self.held()?;
                let listed: Vec<J> = r
                    .list(&env)
                    .into_iter()
                    .map(|l| {
                        let kept = || {
                            self.board_id_of(&l.folder)
                                .is_some_and(|id| person.kept(&id).is_some())
                        };
                        json!({
                            "name": l.name,
                            "folder": l.folder.display().to_string(),
                            "notes": l.notes.display().to_string(),
                            "default": l.default,
                            "colour": l.colour,
                            "here": l.here || kept(),
                            "projects": l.projects.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
                        })
                    })
                    .collect();
                let recent = crate::recent::listed(&env.data);
                let all = self.held()?.workspace_list();
                let folders = self.folders();
                let mut clashes: Vec<J> = vec![];
                for (id, name, _) in &all {
                    let local = folders.get(id).and_then(|f| r.name_of(f, &env));
                    let twin = all.iter().any(|w| w.1 == *name && w.0 != *id);
                    if let Some(l) = local.filter(|l| twin && l != name) {
                        clashes.push(json!({"name": name, "there": l}));
                    }
                }
                let left: Vec<J> = r.left().into_iter().map(|l| json!({"left": l.1})).collect();
                return Ok((
                    "Workspaces",
                    json!({"workspaces": listed, "recent": recent, "clashes": clashes, "left": left}),
                ));
            }
            "workspace.add" => {
                let named = Some(req_text(req, "folder"))
                    .filter(|f| !f.is_empty())
                    .map(path);
                let notes = Some(req_text(req, "notes"))
                    .filter(|n| !n.is_empty())
                    .map(path);
                let shown = |p: &Path| p.display().to_string();
                r.add(
                    name,
                    named.map(|f| shown(&f)).as_deref(),
                    notes.as_deref().map(shown).as_deref(),
                    Some(req_text(req, "colour")).filter(|c| !c.is_empty()),
                )?;
                if matches!(
                    req.args.get("here"),
                    Some(cairn_core::engine::Value::Bool(true))
                ) {
                    r.keep_here(name, true);
                }
                let folder = r.folder_of(name, &env);
                let made = notes.clone().unwrap_or_else(|| folder.join("notes"));
                fs::create_dir_all(&made).map_err(|e| {
                    Refusal::new(Reason::NotWritten, format!("{}: {e}", made.display()))
                })?;
                (
                    "Added",
                    json!({"name": name, "folder": shown(&folder), "notes": shown(&made)}),
                )
            }
            "workspace.use" => {
                r.use_(name)?;
                ("Used", json!({"name": name, "default": true}))
            }
            "workspace.link" => {
                let folder = path(req_text(req, "folder")).display().to_string();
                r.link(name, &folder)?;
                ("Linked", json!({"name": name, "folder": folder}))
            }
            "workspace.notes" => {
                let notes = Some(req_text(req, "notes"))
                    .filter(|n| !n.is_empty())
                    .map(path);
                let folder = r
                    .list(&env)
                    .into_iter()
                    .find(|l| l.name == name)
                    .map(|l| l.folder);
                if let (Some(n), Some(f)) = (&notes, &folder)
                    && f.starts_with(n)
                {
                    return Err(Refusal::new(
                        Reason::NotesHoldTheBoard,
                        n.display().to_string(),
                    ));
                }
                r.notes(
                    name,
                    notes.as_deref().map(|n| n.display().to_string()).as_deref(),
                )?;
                let named = notes.or_else(|| folder.map(|f| f.join("notes")));
                let named = named.map(|n| n.display().to_string());
                ("NotesNamed", json!({"name": name, "notes": named}))
            }
            "workspace.leave" => {
                if !req.confirmed {
                    return Err(Refusal::new(Reason::NotConfirmed, req.action.clone()));
                }
                let folder = r.folder_of(name, &env);
                let id = self
                    .board_id_of(&folder)
                    .ok_or_else(|| Refusal::new(Reason::NoSuchWorkspace, name))?;
                r.forget(name)?;
                r.leave(&id, name, &folder);
                if let Ok(mut b) = self.shares.boards.lock() {
                    b.remove(&id);
                }
                if let Ok(mut s) = self.shares.stale.lock() {
                    s.insert(folder.clone());
                }
                let delete = matches!(
                    req.args.get("delete"),
                    Some(cairn_core::engine::Value::Bool(true))
                );
                if delete && folder.exists() {
                    fs::remove_dir_all(&folder).map_err(|e| {
                        Refusal::new(Reason::NotWritten, format!("{}: {e}", folder.display()))
                    })?;
                }
                (
                    "Left",
                    json!({"name": name, "left": true, "deleted": delete}),
                )
            }
            "workspace.take" => {
                let (_, folder) = r
                    .take(name)
                    .ok_or_else(|| Refusal::new(Reason::NoSuchWorkspace, name))?;
                r.add(name, Some(&folder.display().to_string()), None, None)?;
                if let Some(net) = &self.net {
                    net.poke();
                }
                ("Taken", json!({"name": name, "taken": true}))
            }
            "workspace.forget" => {
                let folder = r.folder_of(name, &env);
                r.forget(name)?;
                self.forget(&folder)?;
                ("Removed", json!({"name": name, "forgotten": true}))
            }
            other => return Err(Refusal::new(Reason::NotUnderstood, other)),
        };
        let file = env.data.join("cairn").join("device.toml");
        file.parent()
            .map(fs::create_dir_all)
            .transpose()
            .map_err(|e| Refusal::new(Reason::NotWritten, format!("{}: {e}", file.display())))?;
        store::write(&file, r.to_string().as_bytes())?;
        Ok((shape, body))
    }

    /// The backups of a workspace, sent to the place `backup.to` names.
    fn backups(&self, ws: &Workspace) -> Result<Backups, Refusal> {
        if ws.folder.join(store::BOARD).exists() {
            let _ = crate::vault::open(&ws.folder, &*crate::vault::keep(&self.env));
        }
        let file = ws.folder.join("backups").join("place");
        let kept = fs::read_to_string(&file).unwrap_or_default();
        let to = match self.stores.get(&ws.folder) {
            Some(s) => s.engine.setting("backup.to"),
            None => kept.trim().to_string(),
        };
        if to != kept.trim() && (!to.is_empty() || file.exists()) {
            fs::create_dir_all(ws.folder.join("backups"))
                .map_err(|e| Refusal::new(Reason::NotWritten, e.to_string()))?;
            store::write(&file, to.as_bytes())?;
        }
        if to.is_empty() {
            return Ok(Backups::of(ws));
        }
        let keep = crate::vault::keep(&self.env);
        let said = keep
            .read(&format!("backup {to}"))
            .ok()
            .flatten()
            .unwrap_or_default();
        let said = String::from_utf8_lossy(&said);
        let (key, secret) = said.split_once('\n').unwrap_or(("", ""));
        let place = Place::of(&to, key, secret)?;
        Ok(Backups::of(ws).at(place, crate::vault::group(&self.env)?, &to))
    }

    fn board(&mut self, msg: &J, mut req: Request) -> Result<(&'static str, J), Refusal> {
        let (env, cwd) = self.place(msg);
        let ws = registry(&env)?.resolve(msg["workspace"].as_str(), &env, &cwd, &|p: &Path| {
            p.exists()
        })?;
        let at = |p: &str| cwd.join(p);
        let home = PathBuf::from(self.env.vars.get("HOME").cloned().unwrap_or_default());
        let v1 = match (req.action.as_str(), req_text(&req, "from")) {
            ("migration.show" | "migration.apply", from)
                if from == "v1" || from.starts_with("v1:") =>
            {
                let default = |n: &String| {
                    registry(&env)
                        .is_ok_and(|r| r.list(&env).iter().any(|l| l.default && l.name == *n))
                };
                let own = ws.name.as_ref().filter(|n| !default(n));
                Some(v1::store(from, &home, own.map_or("main", |n| n.as_str()))?)
            }
            _ => None,
        };
        let given = match (req.action.as_str(), msg["given"].as_str()) {
            (_, Some(text)) => Some(text.to_string()),
            _ if v1.is_some() => v1
                .as_deref()
                .map(|db| cairn_v1::read(db).map(|j| j.to_string()))
                .transpose()?,
            ("task.import", None) => {
                let from = at(req_text(&req, "from"));
                Some(fs::read_to_string(&from).map_err(|e| {
                    Refusal::new(Reason::NotThere, format!("{}: {e}", from.display()))
                })?)
            }
            _ => None,
        };
        if req.action == "migration.rollback" {
            if !req.confirmed {
                return Err(Refusal::new(Reason::NotConfirmed, "migration rollback"));
            }
            self.stores.remove(&ws.folder);
            let aside = v1::roll_back(&ws.folder, now_ms())?;
            let body = json!({"rolled_back": ws.folder.display().to_string(), "aside": aside.display().to_string()});
            return Ok(("RolledBack", body));
        }
        if let Some(verb) = req.action.strip_prefix("lock.") {
            return self.lock(&ws, verb, &req);
        }
        if req.action == "workspace.check" {
            return self.check(&ws);
        }
        if req.action == "backup.place" {
            let to = req_text(&req, "to").to_string();
            let (key, secret) = (req_text(&req, "key"), req_text(&req, "secret"));
            let place = Place::of(&to, key, secret)?.within(&ws.folder.join("backups"));
            if place != Place::Here {
                place.try_it()?;
            }
            if let Some(cairn_core::engine::Value::Bool(true)) = req.args.get("try") {
                return Ok(("ConfigChanged", json!({"tried": to, "reached": true})));
            }
            if !key.is_empty() || !secret.is_empty() {
                crate::vault::keep(&self.env)
                    .write(
                        &format!("backup {to}"),
                        format!("{key}\n{secret}").as_bytes(),
                    )
                    .map_err(|e| Refusal::new(Reason::StoreUnusable, e.to_string()))?;
            }
            let b = Backups::of(&ws).at(place, crate::vault::group(&self.env)?, &to);
            match req.args.get("move") {
                Some(cairn_core::engine::Value::Bool(true)) => b.send()?,
                _ => b.keep_here()?,
            }
            req = Request::new("config.set")
                .text("key", "backup.to")
                .text("value", &to)
                .text("level", "board");
        }
        if let Some(verb) = req.action.strip_prefix("backup.") {
            if matches!(verb, "delete" | "restore") && !req.confirmed {
                return Err(Refusal::new(Reason::NotConfirmed, req.action.clone()));
            }
            let b = self.backups(&ws)?;
            let n = req_text(&req, "number").parse::<u64>().ok();
            let made = local("%Y-%m-%d %H:%M");
            let named = || n.ok_or_else(|| Refusal::new(Reason::NoSuchBackup, ""));
            let got = match verb {
                "new" => ("BackupShape", b.make(&made)?),
                "list" => ("BackupsKept", b.list()?),
                "show" => ("BackupShape", b.show(named()?)?),
                "delete" => ("Deleted", b.delete(named()?)?),
                _ => {
                    self.stores.remove(&ws.folder);
                    let body = b.restore(n, &made)?;
                    self.tell_of(&ws.folder);
                    ("Restored", body)
                }
            };
            return Ok(got);
        }
        if let (Some(db), "migration.apply", true) = (&v1, req.action.as_str(), req.confirmed) {
            v1::keep_copy(db, &ws.folder)?;
        }
        let stale = self
            .shares
            .stale
            .lock()
            .is_ok_and(|mut s| s.remove(&ws.folder));
        if stale
            || self
                .stores
                .get(&ws.folder)
                .is_none_or(|s| s.notes != ws.notes)
        {
            match self.open(&ws) {
                Err(r) if r.reason == Reason::StoreUnreadable => {
                    let stamp = local("%Y-%m-%dT%H%M");
                    let mut put = vec![];
                    for name in [store::BOARD, store::TRACE] {
                        put.extend(store::aside(&ws.folder, name, &stamp)?);
                    }
                    let names: Vec<String> = put.iter().map(|p| p.display().to_string()).collect();
                    return Err(Refusal::new(Reason::BoardDamaged, names.join(", ")));
                }
                done => done?,
            }
        }
        let backups = self.backups(&ws)?;
        let store = self
            .stores
            .get_mut(&ws.folder)
            .ok_or_else(|| Refusal::new(Reason::StoreUnusable, ""))?;
        let were = store
            .local
            .notes()
            .filter(|w| *w != ws.notes && files::holds(w));
        if were.is_none() && store.local.notes().as_ref() != Some(&ws.notes) {
            store.local.set_notes(&ws.notes);
            store.save()?;
        }
        if req.action == "notes.move" {
            let to = &ws.notes;
            let shown = to.display().to_string();
            let from = were.ok_or_else(|| Refusal::new(Reason::NoNotesLeft, shown.clone()))?;
            if matches!(
                req.args.get("leave"),
                Some(cairn_core::engine::Value::Bool(true))
            ) {
                store.local.set_notes(to);
                store.save()?;
                let body = json!({"from": from.display().to_string(), "to": shown, "left": true});
                return Ok(("NotesMove", body));
            }
            if *to == ws.folder {
                return Err(Refusal::new(Reason::NotesHoldTheBoard, shown));
            }
            if files::holds(to) {
                return Err(Refusal::new(Reason::NotesNotMoved, shown));
            }
            files::copy_new(&from, to)?;
            fs::remove_dir_all(&from).map_err(|e| {
                Refusal::new(Reason::NotWritten, format!("{}: {e}", from.display()))
            })?;
            store.local.set_notes(to);
            store.save()?;
            let body = json!({"from": from.display().to_string(), "to": shown});
            return Ok(("NotesMove", body));
        }
        let before = match (req.action.as_str(), req.confirmed) {
            ("migration.apply", true) => Some("migration"),
            ("task.import", _) => Some("import"),
            _ => None,
        };
        if before.is_some() || catalog::find(&req.action).is_some_and(|a| a.access != Access::Read)
        {
            let set = |k: &str| store.engine.setting(k);
            let auto = backups.automatic(
                now_ms(),
                &local("%Y-%m-%d %H:%M"),
                before,
                &set("backup.every"),
                &set("backup.kept"),
                &set("backup.age"),
            );
            if before.is_some() {
                auto?;
            }
        }
        let surface = msg["surface"]
            .as_str()
            .and_then(Surface::from_word)
            .unwrap_or(Surface::CommandLine);
        let mut ids = Ulids;
        let mut cx = Context {
            person: person(&self.env),
            surface,
            now_ms: now_ms(),
            zone: jiff::tz::TimeZone::system(),
            ids: &mut ids,
            device: store.local.settings(),
            given,
        };
        let answer = store.engine.ask(&req, &mut cx)?;
        let mut body = answer.body;
        if matches!(req.action.as_str(), "task.show" | "task.list")
            && store.engine.setting("git.on") == "true"
        {
            let tasks = ws.notes.join("tasks");
            let mut shown: Vec<&mut J> = match body.get_mut("tasks").and_then(J::as_array_mut) {
                Some(listed) => listed.iter_mut().collect(),
                None => vec![&mut body],
            };
            for t in shown.iter_mut() {
                let tie = tasks.join(t["number"].to_string()).join("worktree.md");
                if let (Some(state), Some(o)) = (crate::agent::state(&tie), t.as_object_mut()) {
                    o.insert("git".into(), state);
                }
            }
        }
        if body["level"] == "device" {
            let key = body["key"].as_str().unwrap_or("");
            let to = (body["set"] == true).then(|| body["value"].as_str().unwrap_or(""));
            store.local.set(key, to);
        }
        if let (Some(file), Some(o)) = (body.get("file").cloned(), body.as_object_mut()) {
            files::write_new(&at(req_text(&req, "to")), &format!("{file:#}"))?;
            o.remove("file");
        }
        if let (Some(db), "migration.apply", Some(o)) =
            (&v1, req.action.as_str(), body.as_object_mut())
        {
            o.insert(
                "notes".into(),
                json!(files::copy_new(&v1::notes(db), &ws.notes.join("tasks"))?),
            );
        }
        let writes = catalog::find(&req.action).is_some_and(|a| a.access != Access::Read);
        if writes {
            store.save()?;
            store::save_person(&self.env.data, &store.engine.person_doc)?;
            self.tell_of(&ws.folder);
            if let Some(net) = &self.net {
                net.poke();
            }
        }
        if writes || stale {
            self.take(msg, &ws.folder);
        }
        for n in body["purged"].as_array().into_iter().flatten() {
            let _ = fs::remove_dir_all(ws.notes.join("tasks").join(n.to_string()));
        }
        let tasks: Vec<u64> = match req.action.as_str() {
            "task.show" => body["number"].as_u64().into_iter().collect(),
            "objective.show" => {
                let under = Request::new("task.list")
                    .list("objective", &[req_text(&req, "number")])
                    .yes("with-archived");
                let listed = self.board(msg, under)?.1;
                listed["tasks"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|t| t["number"].as_u64())
                    .collect()
            }
            _ => vec![],
        };
        self.spent(&ws.notes.join("tasks"), &tasks, &mut body);
        Ok((answer.shape, body))
    }

    fn spent(&mut self, notes: &Path, tasks: &[u64], body: &mut J) {
        let p = Places::of(&self.env.vars);
        let mut ids: Vec<String> = tasks
            .iter()
            .flat_map(|n| agent::sessions(notes, *n))
            .collect();
        ids.sort();
        ids.dedup();
        let (mut tokens_in, mut tokens_out) = (0, 0);
        for id in &ids {
            let s = p.spent(&mut self.spending, id);
            tokens_in += s.tokens_in;
            tokens_out += s.tokens_out;
        }
        if let (false, Some(o)) = (ids.is_empty(), body.as_object_mut()) {
            o.insert("tokens_in".into(), json!(tokens_in));
            o.insert("tokens_out".into(), json!(tokens_out));
            o.insert("sessions".into(), json!(ids.len()));
        }
    }
}

impl Node {
    #[allow(clippy::too_many_arguments)]
    fn start(
        &mut self,
        msg: &J,
        program: &str,
        given: &str,
        task: Option<u64>,
        tree: bool,
        agent_line: &str,
        access: Option<&str>,
    ) -> Result<J, Refusal> {
        let (_, cwd) = self.place(msg);
        let m = Arc::clone(&self.machine);
        let installed = m.terminals();
        let program = match program {
            "" => installed.first().map_or("", String::as_str),
            p => p,
        }
        .to_string();
        if !installed.contains(&program) {
            let why = format!(
                "{program} is not installed; installed: {}",
                installed.join(", ")
            );
            return Err(Refusal::new(Reason::TerminalNotInstalled, why));
        }
        let home = PathBuf::from(self.env.vars.get("HOME").cloned().unwrap_or_default());
        let mut folder = given
            .strip_prefix("~/")
            .map_or_else(|| cwd.join(given), |r| home.join(r));
        if !folder.is_dir() {
            return Err(Refusal::new(
                Reason::NotAFolder,
                folder.display().to_string(),
            ));
        }
        let number = |n: u64| Request::new("task.show").text("number", &n.to_string());
        let shown = match task {
            Some(n) => Some(self.board(msg, number(n))?.1),
            None => None,
        };
        if tree {
            if self.board(msg, Request::new("config.show"))?.1["settings"]
                .as_array()
                .into_iter()
                .flatten()
                .all(|s| s["key"] != "git.on" || s["value"] != "true")
            {
                return Err(Refusal::new(Reason::GitOff, ""));
            }
            let Some(t) = shown else {
                return Err(Refusal::new(Reason::WorktreeOfWhat, ""));
            };
            let branch = cairn_core::model::agent::branch(t["title"].as_str().unwrap_or(""));
            folder = agent::worktree(&folder, &branch)?;
            let notes = PathBuf::from(t["notes"].as_str().unwrap_or(""));
            let tie = format!("path: {}\nbranch: {branch}\n", folder.display());
            std::fs::create_dir_all(&notes)
                .and_then(|()| std::fs::write(notes.join("worktree.md"), tie))
                .map_err(|e| Refusal::new(Reason::NotWritten, e.to_string()))?;
        }
        let socket = self.env.vars.get("CAIRN_SOCKET").map(String::as_str);
        let command = cairn_core::model::agent::command_for(agent_line, task, socket, access);
        let folder = folder.display().to_string();
        m.start(&program, &folder, &command)
            .map_err(|e| Refusal::new(Reason::OutOfReach, e))?;
        Ok(json!({"terminal": program, "folder": folder, "command": command}))
    }

    fn take(&mut self, msg: &J, ws: &Path) {
        let Some(store) = self.stores.get(ws) else {
            return;
        };
        let set = |k: &str| store.engine.setting(k);
        if set("agents.todo") != "true" {
            self.taking.remove(ws);
            return;
        }
        let (label, at_once) = (set("agents.todo_label"), set("agents.todo_at_once"));
        let (agent_line, folder) = (set("agents.todo_agent"), set("agents.todo_folder"));
        let (terminal, access) = (set("agents.todo_terminal"), set("agents.todo_access"));
        let fields = ["number", "column", "labels"];
        let Ok((_, listed)) = self.board(msg, Request::new("task.list").list("fields", &fields))
        else {
            return;
        };
        let rows: Vec<(u64, String, Vec<String>)> = listed["tasks"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| {
                let labels = t["labels"].as_array().into_iter().flatten();
                let labels = labels.filter_map(|l| l.as_str().map(str::to_string));
                let column = t["column"].as_str().unwrap_or("").to_string();
                (t["number"].as_u64().unwrap_or(0), column, labels.collect())
            })
            .collect();
        let held: Vec<a::Held> = rows
            .iter()
            .map(|(number, column, labels)| a::Held {
                number: *number,
                column,
                labels,
            })
            .collect();
        let at_once = at_once.parse().unwrap_or(1);
        let now = self
            .taking
            .entry(ws.to_path_buf())
            .or_default()
            .look(&held, &label, at_once);
        for n in now {
            let started = self.start(
                msg,
                &terminal,
                &folder,
                Some(n),
                true,
                &agent_line,
                Some(&access),
            );
            if let Err(r) = started {
                let why = format!("the agent did not start: {}", r.reason.as_str());
                let blocked = Request::new("task.edit")
                    .text("number", &n.to_string())
                    .text("column", "blocked")
                    .text("reason", &why);
                let _ = self.board(msg, blocked);
            }
        }
    }

    fn agent(&mut self, msg: &J, req: &Request) -> Result<(&'static str, J), Refusal> {
        let (env, cwd) = self.place(msg);
        let ws = registry(&env)?.resolve(msg["workspace"].as_str(), &env, &cwd, &|p: &Path| {
            p.exists()
        })?;
        let p = Places::of(&self.env.vars);
        let m = Arc::clone(&self.machine);
        let id = req_text(req, "session");
        let number = |n: u64| Request::new("task.show").text("number", &n.to_string());
        match req.action.as_str() {
            "agent.list" => {
                if req.args.contains_key("listening") {
                    p.listen(&ws.folder)?;
                }
                let running = p.running(&*m);
                let alive: Vec<&str> = running
                    .iter()
                    .map(|s| s.session_id.as_str())
                    .chain(self.reports.keys().map(String::as_str))
                    .collect();
                p.sweep(&*m, &alive);
                let set = self.board(msg, Request::new("config.show"))?.1;
                let value = |k: &str| {
                    set["settings"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .find(|s| s["key"] == k)
                        .map(|s| s["value"].as_str().unwrap_or("").to_string())
                        .unwrap_or_default()
                };
                let silent =
                    cairn_core::input::day::seconds(&value("agents.silent")).unwrap_or(600) * 1000;
                let numbers = |b: J| -> Vec<u64> {
                    b["tasks"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|t| t["number"].as_u64())
                        .collect()
                };
                let mut open = numbers(self.board(msg, Request::new("task.list").yes("focus"))?.1);
                for n in numbers(
                    self.board(msg, Request::new("task.list").text("column", "current"))?
                        .1,
                ) {
                    if !open.contains(&n) {
                        open.push(n);
                    }
                }
                let reg = registry(&env)?;
                let mut listed = vec![];
                let mut held_by = vec![];
                let here_of = |cwd: &str| {
                    Path::new(cwd).starts_with(&ws.folder)
                        || reg
                            .resolve(None, &env, Path::new(cwd), &|p: &Path| p.exists())
                            .is_ok_and(|w| {
                                w.folder == ws.folder && !matches!(w.why, Why::Default | Why::Home)
                            })
                };
                let ids: Vec<&str> = running.iter().map(|s| s.session_id.as_str()).collect();
                let holders = agent::holders(&ws.notes.join("tasks"), &ids);
                for s in &running {
                    let task = holders
                        .get(&s.session_id)
                        .copied()
                        .and_then(|n| self.board(msg, number(n)).ok())
                        .map(|(_, b)| holding(&b));
                    let here = here_of(&s.cwd);
                    let mut j = agent::shown(&p, &*m, s, silent);
                    if let Some(o) = j.as_object_mut() {
                        o.insert("tied".into(), json!(task.is_some() || here));
                        let state = o["state"].as_str().unwrap_or("").to_string();
                        let quiet = o.contains_key("silent");
                        let shown = a::state_shown(&state, quiet, None).unwrap_or("done");
                        o.insert("state".into(), json!(shown));
                    }
                    let spent = p.spent(&mut self.spending, &s.session_id);
                    if let Some(o) = j.as_object_mut() {
                        o.insert(
                            "spent".into(),
                            json!({"in": spent.tokens_in, "out": spent.tokens_out}),
                        );
                    }
                    if let (Some(t), Some(o)) = (task, j.as_object_mut()) {
                        held_by.extend(t["number"].as_u64());
                        o.insert("task".into(), t);
                    }
                    listed.push(j);
                }
                let now = m.now_ms();
                let live: Vec<String> = listed
                    .iter()
                    .filter_map(|j| j["id"].as_str().map(String::from))
                    .collect();
                for j in &listed {
                    if let Some(id) = j["id"].as_str() {
                        self.ended
                            .insert(id.into(), (j.clone(), 0, ws.folder.clone()));
                    }
                }
                for (id, r) in &self.reports {
                    if live.contains(id) {
                        continue;
                    }
                    let quiet = now.saturating_sub(r.at) >= silent;
                    let gone = (r.state == "done").then(|| now.saturating_sub(r.at));
                    let Some(state) = a::state_shown(&r.state, quiet, gone) else {
                        continue;
                    };
                    let mut j = agent::reported(&p, id, r, state, here_of(&r.folder));
                    if let (Some(ago), Some(o)) = (gone, j.as_object_mut()) {
                        o.insert("leaves_in".into(), json!(a::DONE_MS - ago));
                    }
                    listed.push(j);
                }
                self.reports
                    .retain(|_, r| r.state != "done" || now.saturating_sub(r.at) < a::DONE_MS);
                self.ended.retain(|id, (j, at, seen_in)| {
                    if live.contains(id) {
                        return true;
                    }
                    if *at == 0 {
                        *at = now;
                    }
                    let ago = now.saturating_sub(*at);
                    match a::state_shown("done", false, Some(ago)) {
                        Some(state) => {
                            let tied = (*seen_in == ws.folder && j.get("task").is_some())
                                || here_of(j["folder"].as_str().unwrap_or(""));
                            if let Some(o) = j.as_object_mut() {
                                o.insert("tied".into(), json!(tied));
                                o.insert("state".into(), json!(state));
                                o.insert("leaves_in".into(), json!(a::DONE_MS - ago));
                            }
                            true
                        }
                        None => false,
                    }
                });
                listed.extend(
                    self.ended
                        .iter()
                        .filter(|(id, _)| !live.contains(id))
                        .map(|(_, (j, _, _))| j.clone()),
                );
                let free: Vec<u64> = open.into_iter().filter(|n| !held_by.contains(n)).collect();
                for j in listed.iter_mut() {
                    let Some(n) = j
                        .get("task")
                        .is_none()
                        .then(|| {
                            cairn_core::model::agent::suggested(
                                &free,
                                j["branch"].as_str().unwrap_or(""),
                            )
                        })
                        .flatten()
                    else {
                        continue;
                    };
                    if let (Ok((_, b)), Some(o)) = (self.board(msg, number(n)), j.as_object_mut()) {
                        o.insert("suggested".into(), holding(&b));
                    }
                }
                Ok(("Agents", cairn_core::model::agent::counted(listed)))
            }
            "agent.go" => {
                let s = p.named(&*m, id)?;
                let t = agent::terminal(&*m, &s);
                let shown = agent::shown(&p, &*m, &s, u64::MAX);
                if t["reachable"] != true {
                    let program = t["program"]
                        .as_str()
                        .filter(|p| !p.is_empty())
                        .unwrap_or("its terminal");
                    let why = format!(
                        "cairn cannot bring {program} to the front: {} resumes the session",
                        shown["resume"].as_str().unwrap_or("")
                    );
                    return Err(Refusal::new(Reason::OutOfReach, why));
                }
                m.reach(
                    t["program"].as_str().unwrap_or(""),
                    t["tty"].as_str().unwrap_or(""),
                    s.pid,
                )
                .map_err(|e| Refusal::new(Reason::OutOfReach, e))?;
                Ok(("Agent", shown))
            }
            "agent.start" => {
                let task = req_text(req, "task").parse::<u64>().ok();
                let tree = matches!(
                    req.args.get("worktree"),
                    Some(cairn_core::engine::Value::Bool(true))
                );
                let folder = req_text(req, "folder");
                let body = self.start(
                    msg,
                    req_text(req, "terminal"),
                    folder,
                    task,
                    tree,
                    "claude",
                    None,
                )?;
                Ok(("Started", body))
            }
            "agent.terminals" => Ok(("Terminals", json!({"terminals": m.terminals()}))),
            "agent.report" => {
                let named = a::session_named(id);
                let id = named.as_str();
                let seq = req_text(req, "seq").parse::<u64>().ok();
                let kept = self.reports.get(id).map(|r| r.seq);
                let fresh = seq.is_none_or(|n| a::newer(kept.flatten(), n));
                if fresh {
                    let r = agent::Report {
                        agent: req_text(req, "agent").to_string(),
                        state: req_text(req, "state").to_string(),
                        seq: seq.or(kept.flatten()),
                        message: req_text(req, "message").to_string(),
                        at: m.now_ms(),
                        folder: cwd.display().to_string(),
                    };
                    self.reports.insert(id.to_string(), r);
                }
                Ok(("Reported", json!({"session": id, "kept": fresh})))
            }
            "agent.tie" => {
                let s = p.named(&*m, id)?;
                let (task, title) = (req_text(req, "task"), req_text(req, "title"));
                let n = match (task.parse::<u64>().ok(), title.is_empty()) {
                    (Some(n), true) => n,
                    (None, false) => {
                        let made = self
                            .board(msg, Request::new("task.new").text("title", title))?
                            .1;
                        made["number"].as_u64().unwrap_or_default()
                    }
                    _ => return Err(Refusal::new(Reason::TieToWhat, "")),
                };
                self.board(
                    msg,
                    Request::new("task.focus").text("number", &n.to_string()),
                )?;
                let was = agent::held(&ws.notes.join("tasks"), &s.session_id);
                let at = jiff::Timestamp::from_millisecond(m.now_ms() as i64)
                    .map(|t| t.to_string())
                    .unwrap_or_default();
                agent::tie(
                    &ws.notes.join("tasks"),
                    &s.session_id,
                    &s.cwd,
                    n,
                    &local("%Y-%m-%d"),
                    &at,
                )?;
                if let Some(w) = was.filter(|w| {
                    *w != n && !agent::other_holds(&ws.notes.join("tasks"), *w, &s.session_id)
                }) {
                    self.board(
                        msg,
                        Request::new("task.unfocus").text("number", &w.to_string()),
                    )?;
                }
                self.board(msg, number(n))
            }
            "agent.ask" => {
                let set = self.board(msg, Request::new("config.show"))?.1;
                let on = set["settings"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|s| s["key"] == "agents.permissions" && s["value"] == "true");
                if !on {
                    return Ok(("Decision", json!({})));
                }
                let request: J = serde_json::from_str(req_text(req, "request")).map_err(|e| {
                    Refusal::new(
                        Reason::NotUnderstood,
                        format!("the request is not JSON: {e}"),
                    )
                })?;
                Ok((
                    "Decision",
                    p.ask(&*m, &ws.folder, &request, msg["again"] == true)?,
                ))
            }
            "agent.answer" => {
                let choices = match req.args.get("choice") {
                    Some(cairn_core::engine::Value::List(l)) => l.clone(),
                    Some(cairn_core::engine::Value::Text(t)) => vec![t.clone()],
                    _ => vec![],
                };
                let id = p.named(&*m, id).map_or(id.to_string(), |s| s.session_id);
                Ok((
                    "Decision",
                    p.answer(&id, req_text(req, "answer"), &choices)?,
                ))
            }
            other => Err(Refusal::new(Reason::NotUnderstood, other)),
        }
    }
}

fn holding(task: &J) -> J {
    let open: Vec<&J> = task["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["done"] != true)
        .map(|s| &s["title"])
        .collect();
    let mut held = json!({"number": task["number"], "title": task["title"], "open": open});
    for k in ["tokens_in", "tokens_out"] {
        if let (Some(v), Some(o)) = (task.get(k), held.as_object_mut()) {
            o.insert(k.into(), v.clone());
        }
    }
    held
}

fn local(format: &str) -> String {
    jiff::Timestamp::from_millisecond(now_ms() as i64)
        .map(|t| {
            t.to_zoned_datetime(jiff::tz::TimeZone::system())
                .strftime(format)
                .to_string()
        })
        .unwrap_or_default()
}

fn req_text<'r>(req: &'r Request, name: &str) -> &'r str {
    match req.args.get(name) {
        Some(cairn_core::engine::Value::Text(s)) => s,
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_opened_by_path_is_kept_recent_and_one_not_there_is_refused() {
        let data_kept = tempfile::tempdir().unwrap();
        let data = data_kept
            .path()
            .join(format!("cairn-recent-{}", std::process::id()));
        let (scratch, trip) = (data.join("scratch"), data.join("trip"));
        fs::create_dir_all(&scratch).unwrap();
        fs::create_dir_all(&trip).unwrap();
        let env = Env {
            vars: HashMap::from([("HOME".to_string(), data.display().to_string())]),
            data: data.clone(),
        };
        let mut node = Node::new(env, "s");
        let mut ask = |action: &str, on: &Path| {
            let msg = json!({"ask": {"action": action, "args": {}}, "cwd": "/", "workspace": on.display().to_string()});
            node.answer(&msg).0
        };
        ask("workspace.show", &trip);
        ask("workspace.show", &scratch);
        fs::remove_dir_all(&trip).unwrap();
        let listed = &ask("workspace.list", &scratch)["answer"]["body"]["recent"];
        let said: Vec<(&str, bool)> = listed
            .as_array()
            .unwrap()
            .iter()
            .map(|r| (r["folder"].as_str().unwrap(), r["gone"].as_bool().unwrap()))
            .collect();
        let shown = |p: &Path| p.display().to_string();
        assert_eq!(
            said,
            [
                (shown(&scratch).as_str(), false),
                (shown(&trip).as_str(), true)
            ]
        );
        assert!(listed[0]["opened"].as_u64().is_some());
        assert_eq!(
            ask("workspace.show", &data.join("elsewhere"))["refused"]["reason"],
            "not-there"
        );
    }

    #[test]
    fn a_new_device_gets_every_workspace_and_what_comes_after() {
        let kept = tempfile::tempdir().unwrap();
        let node = |name: &str| {
            let data = kept.path().join(name);
            let vars = HashMap::from([
                ("HOME".to_string(), data.display().to_string()),
                ("USER".to_string(), "ana".to_string()),
                ("HOSTNAME".to_string(), name.to_string()),
                (
                    "CAIRN_KEYCHAIN".to_string(),
                    data.join("keys").display().to_string(),
                ),
                ("CAIRN_RELAYS".to_string(), "off".to_string()),
            ]);
            Node::new(Env { vars, data }, name)
        };
        let ask = |n: &mut Node, action: &str, args: J, on: &str| {
            let msg = json!({"ask": {"action": action, "args": args}, "cwd": "/", "workspace": on});
            n.answer(&msg).0
        };
        let names = |n: &mut Node| {
            let listed = ask(n, "workspace.list", json!({}), "");
            listed["answer"]["body"]["workspaces"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| {
                    format!(
                        "{} {}",
                        w["name"].as_str().unwrap(),
                        w["colour"].as_str().unwrap()
                    )
                })
                .collect::<Vec<_>>()
        };
        let titles = |n: &mut Node, on: &str| {
            let listed = ask(n, "task.list", json!({}), on);
            listed["answer"]["body"]["tasks"]
                .as_array()
                .map(|t| {
                    t.iter()
                        .map(|t| t["title"].as_str().unwrap().to_string())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        };
        let (mut laptop, mut phone) = (node("laptop"), node("phone"));
        ask(
            &mut laptop,
            "workspace.add",
            json!({"name": "work", "colour": "teal"}),
            "",
        );
        ask(
            &mut laptop,
            "task.new",
            json!({"title": "on the laptop"}),
            "work",
        );
        let made = ask(&mut laptop, "device.pair", json!({}), "work");
        let link = made["answer"]["body"]["link"].as_str().unwrap().to_string();
        let fresh = |n: &mut Node| {
            let msg = json!({"ask": {"action": "workspace.show", "args": {}}, "cwd": "/"});
            n.answer(&msg).0["answer"]["body"]["fresh"].clone()
        };
        assert_eq!(fresh(&mut phone), true);
        assert_eq!(fresh(&mut laptop), false);
        ask(&mut phone, "device.join", json!({"ticket": link}), "");
        assert_eq!(fresh(&mut phone), false);
        assert_eq!(names(&mut phone), ["work teal"]);
        assert_eq!(titles(&mut phone, "work"), ["on the laptop"]);
        ask(&mut laptop, "workspace.add", json!({"name": "garden"}), "");
        ask(&mut laptop, "task.new", json!({"title": "dig"}), "garden");
        laptop.net.as_ref().unwrap().sync_now();
        phone.net.as_ref().unwrap().sync_now();
        assert_eq!(titles(&mut phone, "garden"), ["dig"]);
        ask(
            &mut laptop,
            "workspace.forget",
            json!({"name": "garden"}),
            "",
        );
        laptop.net.as_ref().unwrap().sync_now();
        assert_eq!(names(&mut phone), ["work teal"]);
        let notes = |n: &mut Node| {
            let listed = ask(n, "workspace.list", json!({}), "");
            PathBuf::from(
                listed["answer"]["body"]["workspaces"][0]["notes"]
                    .as_str()
                    .unwrap(),
            )
        };
        let (here, there) = (
            notes(&mut laptop).join("tasks/1"),
            notes(&mut phone).join("tasks/1"),
        );
        fs::create_dir_all(&here).unwrap();
        fs::write(here.join("a.md"), "from the laptop").unwrap();
        laptop.net.as_ref().unwrap().sync_now();
        phone.net.as_ref().unwrap().sync_now();
        assert_eq!(
            fs::read_to_string(there.join("a.md")).unwrap(),
            "from the laptop"
        );
        fs::write(there.join("a.md"), "edited on the phone").unwrap();
        phone.net.as_ref().unwrap().sync_now();
        laptop.net.as_ref().unwrap().sync_now();
        assert_eq!(
            fs::read_to_string(here.join("a.md")).unwrap(),
            "edited on the phone"
        );
        fs::remove_file(here.join("a.md")).unwrap();
        laptop.net.as_ref().unwrap().sync_now();
        phone.net.as_ref().unwrap().sync_now();
        assert!(!there.join("a.md").exists());
        fs::write(here.join("b.md"), "one\ntwo\nthree\n").unwrap();
        laptop.net.as_ref().unwrap().sync_now();
        phone.net.as_ref().unwrap().sync_now();
        fs::write(here.join("b.md"), "ONE\ntwo\nthree\n").unwrap();
        fs::write(there.join("b.md"), "one\ntwo\nTHREE\n").unwrap();
        for _ in 0..2 {
            laptop.net.as_ref().unwrap().sync_now();
            phone.net.as_ref().unwrap().sync_now();
        }
        for at in [&here, &there] {
            assert_eq!(
                fs::read_to_string(at.join("b.md")).unwrap(),
                "ONE\ntwo\nTHREE\n"
            );
        }
    }

    /// Two nodes of one test, each in its own folder, off the public relays.
    fn device(kept: &Path, name: &str) -> Node {
        let data = kept.join(name);
        let vars = HashMap::from([
            ("HOME".to_string(), data.display().to_string()),
            ("USER".to_string(), "ana".to_string()),
            ("HOSTNAME".to_string(), name.to_string()),
            (
                "CAIRN_KEYCHAIN".to_string(),
                data.join("keys").display().to_string(),
            ),
            ("CAIRN_RELAYS".to_string(), "off".to_string()),
        ]);
        Node::new(Env { vars, data }, name)
    }

    fn on(n: &mut Node, action: &str, args: J, workspace: &str) -> J {
        let msg =
            json!({"ask": {"action": action, "args": args}, "cwd": "/", "workspace": workspace});
        n.answer(&msg).0
    }

    fn spaces(n: &mut Node) -> Vec<String> {
        let listed = on(n, "workspace.list", json!({}), "");
        let mut all: Vec<String> = listed["answer"]["body"]["workspaces"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|w| w["name"].as_str().unwrap_or_default().to_string())
            .collect();
        all.sort();
        all
    }

    fn titled(n: &mut Node, workspace: &str) -> Vec<String> {
        let listed = on(n, "task.list", json!({}), workspace);
        let mut all: Vec<String> = listed["answer"]["body"]["tasks"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| t["title"].as_str().unwrap_or_default().to_string())
            .collect();
        all.sort();
        all
    }

    fn join(from: &mut Node, to: &mut Node, args: J) -> J {
        let made = on(from, "device.pair", json!({}), "");
        let mut args = args;
        args["ticket"] = made["answer"]["body"]["link"].clone();
        let joined = on(to, "device.join", args, "");
        for _ in 0..2 {
            from.net.as_ref().unwrap().sync_now();
            to.net.as_ref().unwrap().sync_now();
        }
        joined
    }

    #[test]
    fn a_device_with_workspaces_of_its_own_joins_and_both_hold_them_all() {
        let kept = tempfile::tempdir().unwrap();
        let (mut laptop, mut phone) = (device(kept.path(), "laptop"), device(kept.path(), "phone"));
        on(&mut laptop, "workspace.add", json!({"name": "work"}), "");
        on(&mut laptop, "task.new", json!({"title": "report"}), "work");
        on(&mut phone, "workspace.add", json!({"name": "garden"}), "");
        on(&mut phone, "task.new", json!({"title": "dig"}), "garden");
        let joined = join(&mut laptop, &mut phone, json!({}));
        assert!(joined["answer"].is_object(), "{joined}");
        for n in [&mut laptop, &mut phone] {
            assert_eq!(spaces(n), ["garden", "work"]);
            assert_eq!(titled(n, "work"), ["report"]);
            assert_eq!(titled(n, "garden"), ["dig"]);
        }
    }

    #[test]
    fn a_workspace_from_another_device_puts_the_notes_it_finds_aside() {
        let kept = tempfile::tempdir().unwrap();
        let (mut laptop, mut phone) = (device(kept.path(), "laptop"), device(kept.path(), "phone"));
        on(&mut laptop, "workspace.add", json!({"name": "work"}), "");
        on(&mut phone, "workspace.add", json!({"name": "garden"}), "");
        on(&mut phone, "task.new", json!({"title": "dig"}), "garden");
        let folder = registry(&laptop.env)
            .unwrap()
            .folder_of("garden", &laptop.env);
        fs::create_dir_all(folder.join("notes/tasks/1")).unwrap();
        fs::write(folder.join("notes/tasks/1/old.md"), "left by v1").unwrap();
        join(&mut laptop, &mut phone, json!({}));
        let theirs = registry(&phone.env)
            .unwrap()
            .folder_of("garden", &phone.env);
        assert!(!folder.join("notes/tasks/1/old.md").exists());
        assert!(!theirs.join("notes/tasks/1/old.md").exists());
        let checked = on(&mut laptop, "workspace.check", json!({}), "garden");
        let aside = checked["answer"]["body"]["aside"].clone();
        let orphan = aside[0].as_str().unwrap_or_default();
        assert!(orphan.starts_with("notes.orphan-"), "{checked}");
        assert!(folder.join(orphan).join("tasks/1/old.md").exists());
    }

    #[test]
    fn a_damaged_board_is_put_aside_and_comes_back_from_a_backup_or_a_device() {
        let kept = tempfile::tempdir().unwrap();
        let (mut laptop, mut phone) = (device(kept.path(), "laptop"), device(kept.path(), "phone"));
        on(&mut laptop, "workspace.add", json!({"name": "work"}), "");
        on(&mut laptop, "task.new", json!({"title": "report"}), "work");
        join(&mut laptop, &mut phone, json!({}));
        let shown = on(&mut phone, "workspace.show", json!({}), "work");
        let folder = PathBuf::from(shown["answer"]["body"]["folder"].as_str().unwrap());
        on(&mut phone, "backup.new", json!({}), "work");
        on(&mut phone, "backup.new", json!({}), "work");
        fs::write(folder.join("backups/2/board.loro"), "damaged").unwrap();
        let sealed = fs::read(folder.join("board.loro")).unwrap();
        let cut = sealed[..sealed.len() / 2].to_vec();
        fs::write(folder.join("board.loro"), &cut).unwrap();
        drop(phone);
        let mut phone = device(kept.path(), "phone");
        let refused = on(&mut phone, "task.list", json!({}), "work");
        assert_eq!(refused["refused"]["reason"], "board-damaged", "{refused}");
        let aside = |f: &Path| -> Vec<PathBuf> {
            fs::read_dir(f)
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.to_string_lossy().contains("board.damaged-"))
                .collect()
        };
        let put = aside(&folder);
        assert_eq!(put.len(), 1, "{put:?}");
        assert_eq!(fs::read(&put[0]).unwrap(), cut);
        on(&mut phone, "task.list", json!({}), "work");
        assert_eq!(aside(&folder), put);
        let checked = on(&mut phone, "workspace.check", json!({}), "work");
        let body = &checked["answer"]["body"];
        assert_eq!(
            (&body["board"], &body["trace"], &body["back"]),
            (&json!("damaged"), &json!("reads"), &json!(1)),
            "{checked}"
        );
        assert_eq!(body["backups"][1]["damaged"], true, "{checked}");
        assert_eq!(body["backups"][0].get("damaged"), None, "{checked}");
        assert_eq!(body["devices"], 1, "{checked}");
        phone.listen().unwrap();
        for _ in 0..2 {
            laptop.net.as_ref().unwrap().sync_now();
            phone.net.as_ref().unwrap().sync_now();
        }
        assert_eq!(titled(&mut phone, "work"), ["report"]);
        assert_eq!(aside(&folder), put);
        assert_eq!(fs::read(&put[0]).unwrap(), cut);
    }

    /// A laptop and a phone, each with a task in a workspace of this name, the phone joined to the laptop.
    fn clashed(kept: &Path, workspace: &str) -> (Node, Node) {
        let (mut laptop, mut phone) = (device(kept, "laptop"), device(kept, "phone"));
        for (n, title) in [(&mut laptop, "report"), (&mut phone, "dig")] {
            if workspace != "home" {
                on(n, "workspace.add", json!({"name": workspace}), "");
            }
            on(n, "task.new", json!({"title": title}), workspace);
        }
        join(&mut laptop, &mut phone, json!({}));
        (laptop, phone)
    }

    fn clashes(n: &mut Node) -> Vec<String> {
        let listed = on(n, "workspace.list", json!({}), "");
        let all = listed["answer"]["body"]["clashes"].as_array().cloned();
        all.unwrap_or_default()
            .iter()
            .map(|c| c["name"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    fn settle(n: &mut Node, args: J) -> J {
        let settled = on(n, "workspace.settle", args, "");
        n.net.as_ref().unwrap().sync_now();
        settled
    }

    fn both_sync(a: &mut Node, b: &mut Node) {
        for _ in 0..2 {
            a.net.as_ref().unwrap().sync_now();
            b.net.as_ref().unwrap().sync_now();
        }
    }

    #[test]
    fn a_workspace_of_the_same_name_on_both_devices_waits_for_a_choice_and_loses_nothing() {
        let kept = tempfile::tempdir().unwrap();
        let (mut laptop, mut phone) = clashed(kept.path(), "work");
        assert_eq!(clashes(&mut laptop), ["work"]);
        assert_eq!(clashes(&mut phone), ["work"]);
        assert_eq!(titled(&mut laptop, "work"), ["report"]);
        assert_eq!(titled(&mut phone, "work"), ["dig"]);
        let refused = on(
            &mut phone,
            "workspace.settle",
            json!({"name": "garden", "keep": "both"}),
            "",
        );
        assert_eq!(refused["refused"]["reason"], "no-clash", "{refused}");
    }

    #[test]
    fn both_are_kept_under_two_names_and_renamed_on_every_device() {
        let kept = tempfile::tempdir().unwrap();
        let (mut laptop, mut phone) = clashed(kept.path(), "work");
        let settled = settle(
            &mut phone,
            json!({"name": "work", "keep": "both", "as": "garden"}),
        );
        assert!(settled["answer"].is_object(), "{settled}");
        both_sync(&mut laptop, &mut phone);
        for n in [&mut laptop, &mut phone] {
            assert!(clashes(n).is_empty());
            assert_eq!(titled(n, "work"), ["dig"]);
            assert_eq!(titled(n, "garden"), ["report"]);
        }
        let renamed = on(
            &mut laptop,
            "workspace.rename",
            json!({"name": "garden", "to": "office"}),
            "",
        );
        assert!(renamed["answer"].is_object(), "{renamed}");
        both_sync(&mut laptop, &mut phone);
        for n in [&mut laptop, &mut phone] {
            assert!(spaces(n).contains(&"office".to_string()), "{:?}", spaces(n));
            assert!(!spaces(n).contains(&"garden".to_string()));
            assert_eq!(titled(n, "office"), ["report"]);
        }
        let taken = on(
            &mut laptop,
            "workspace.rename",
            json!({"name": "office", "to": "work"}),
            "",
        );
        assert_eq!(taken["refused"]["reason"], "workspace-known", "{taken}");
    }

    #[test]
    fn two_home_boards_merge_into_one_with_every_task() {
        let kept = tempfile::tempdir().unwrap();
        let (mut laptop, mut phone) = clashed(kept.path(), "home");
        assert_eq!(clashes(&mut phone), ["home"]);
        let listed = on(&mut phone, "workspace.list", json!({}), "");
        let there = listed["answer"]["body"]["clashes"][0]["there"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(there.starts_with("home-"), "{listed}");
        settle(&mut phone, json!({"name": "home", "keep": "merge"}));
        let kept = on(&mut phone, "backup.list", json!({}), "home");
        let by_hand = kept["answer"]["body"]["backups"]
            .as_array()
            .map(|b| b.iter().filter(|b| b.get("why").is_none()).count());
        assert_eq!(by_hand, Some(1), "{kept}");
        both_sync(&mut laptop, &mut phone);
        for n in [&mut laptop, &mut phone] {
            assert!(clashes(n).is_empty());
            assert_eq!(titled(n, "home"), ["dig", "report"]);
        }
    }

    #[test]
    fn one_of_the_two_is_kept_and_the_other_stays_on_the_disk() {
        for (keep, left) in [("here", "dig"), ("there", "report")] {
            let kept = tempfile::tempdir().unwrap();
            let (mut laptop, mut phone) = clashed(kept.path(), "work");
            settle(&mut phone, json!({"name": "work", "keep": keep}));
            both_sync(&mut laptop, &mut phone);
            let first = kept.path().join("laptop/cairn/workspaces/work/board.loro");
            assert!(
                first.exists(),
                "{keep}: the board of the laptop left its folder"
            );
            for n in [&mut laptop, &mut phone] {
                assert!(clashes(n).is_empty(), "{keep}");
                assert_eq!(spaces(n), ["work"], "{keep}");
                assert_eq!(titled(n, "work"), [left], "{keep}");
            }
        }
    }

    #[test]
    fn two_devices_converge_on_every_workspace_but_one_kept_here() {
        let kept = tempfile::tempdir().unwrap();
        let node = |name: &str| {
            let data = kept.path().join(name);
            let vars = HashMap::from([
                ("HOME".to_string(), data.display().to_string()),
                ("USER".to_string(), "ana".to_string()),
                ("HOSTNAME".to_string(), name.to_string()),
                (
                    "CAIRN_KEYCHAIN".to_string(),
                    data.join("keys").display().to_string(),
                ),
                ("CAIRN_RELAYS".to_string(), "off".to_string()),
            ]);
            Node::new(Env { vars, data }, name)
        };
        let ask = |n: &mut Node, action: &str, args: J, on: &str| {
            let msg = json!({"ask": {"action": action, "args": args}, "cwd": "/", "workspace": on});
            n.answer(&msg).0
        };
        let titles = |n: &mut Node, on: &str| {
            let listed = ask(n, "task.list", json!({}), on);
            let mut t: Vec<String> = listed["answer"]["body"]["tasks"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t["title"].as_str().unwrap().to_string())
                .collect();
            t.sort();
            t
        };
        let (mut laptop, mut phone) = (node("laptop"), node("phone"));
        for (ws, here) in [("work", false), ("home", false), ("secret", true)] {
            ask(
                &mut laptop,
                "workspace.add",
                json!({"name": ws, "here": here}),
                "",
            );
            ask(
                &mut laptop,
                "task.new",
                json!({"title": format!("{ws} on the laptop")}),
                ws,
            );
            let from = kept
                .path()
                .join("laptop")
                .join("cairn")
                .join("workspaces")
                .join(ws);
            let to = kept.path().join("phone").join(ws);
            std::fs::create_dir_all(&to).unwrap();
            for f in ["board.loro", "trace.loro", "lock.json"] {
                std::fs::copy(from.join(f), to.join(f)).unwrap();
            }
            let lock: J = serde_json::from_slice(&fs::read(to.join("lock.json")).unwrap()).unwrap();
            let key = format!("workspace-{}", lock["id"].as_str().unwrap());
            let keys = |n: &str| kept.path().join(n).join("keys");
            std::fs::create_dir_all(keys("phone")).unwrap();
            std::fs::copy(keys("laptop").join(&key), keys("phone").join(&key)).unwrap();
            let folder = to.display().to_string();
            ask(
                &mut phone,
                "workspace.add",
                json!({"name": ws, "folder": folder}),
                "",
            );
        }
        let made = ask(&mut laptop, "device.pair", json!({}), "work");
        let link = made["answer"]["body"]["link"].as_str().unwrap().to_string();
        ask(
            &mut phone,
            "task.new",
            json!({"title": "work on the phone"}),
            "work",
        );
        ask(
            &mut phone,
            "task.new",
            json!({"title": "secret on the phone"}),
            "secret",
        );
        let sync = |n: &mut Node| ask(n, "sync.show", json!({}), "")["answer"]["body"].clone();
        assert_eq!(sync(&mut phone)["state"], "alone");
        ask(&mut phone, "device.join", json!({"ticket": link}), "work");
        assert_eq!(
            titles(&mut laptop, "work"),
            ["work on the laptop", "work on the phone"]
        );
        assert_eq!(titles(&mut laptop, "secret"), ["secret on the laptop"]);
        ask(
            &mut laptop,
            "task.new",
            json!({"title": "home later"}),
            "home",
        );
        let gone = "cairn://join/00?c=00";
        laptop
            .person
            .as_ref()
            .unwrap()
            .hold_device("00", "gone", gone)
            .unwrap();
        assert_eq!(laptop.net.as_ref().unwrap().sync_now(), 1);
        let shown = sync(&mut laptop);
        assert_eq!(shown["state"], "up-to-date", "{shown}");
        let peers = shown["peers"].as_array().unwrap();
        let met = |name: &str| peers.iter().find(|p| p["name"] == name).unwrap()["met"].is_string();
        assert!(met("phone") && !met("gone"), "{shown}");
        let here = |name: &str| peers.iter().find(|p| p["name"] == name).unwrap()["here"] == true;
        assert!(here("phone") && !here("gone"), "{shown}");
        let read_only = |n: &mut Node| {
            ask(n, "workspace.show", json!({}), "work")["answer"]["body"]["read_only"].clone()
        };
        assert_eq!(read_only(&mut laptop), false);
        let folder =
            ask(&mut laptop, "workspace.show", json!({}), "work")["answer"]["body"]["folder"]
                .as_str()
                .unwrap()
                .to_string();
        let newer = cairn_core::doc::format::FORMAT + 1;
        laptop.stores[&PathBuf::from(folder)]
            .engine
            .board
            .meta()
            .insert("format", newer)
            .unwrap();
        assert_eq!(read_only(&mut laptop), true);
        assert_eq!(
            titles(&mut phone, "home"),
            ["home later", "home on the laptop"]
        );
        let made = ask(&mut phone, "task.new", json!({"title": "numbered"}), "home");
        assert!(
            made["answer"]["body"]["number"].as_u64().is_some(),
            "{made}"
        );
        assert_eq!(phone.net.as_ref().unwrap().sync_now(), 1);
        assert_eq!(titles(&mut laptop, "home").len(), 3);
        let listed = ask(&mut laptop, "workspace.list", json!({}), "");
        let here: Vec<bool> = listed["answer"]["body"]["workspaces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w["here"] == true)
            .collect();
        assert_eq!(here.iter().filter(|h| **h).count(), 1);
    }

    /// A laptop and a phone joined, both holding the workspace `work` with the task "one".
    fn joined_on_work() -> (tempfile::TempDir, Node, Node) {
        let kept = tempfile::tempdir().unwrap();
        let node = |name: &str| {
            let data = kept.path().join(name);
            let vars = HashMap::from([
                ("HOME".to_string(), data.display().to_string()),
                ("HOSTNAME".to_string(), name.to_string()),
                (
                    "CAIRN_KEYCHAIN".to_string(),
                    data.join("keys").display().to_string(),
                ),
                ("CAIRN_RELAYS".to_string(), "off".to_string()),
            ]);
            Node::new(Env { vars, data }, name)
        };
        let (mut laptop, mut phone) = (node("laptop"), node("phone"));
        asked(&mut laptop, "workspace.add", json!({"name": "work"}), "");
        asked(&mut laptop, "task.new", json!({"title": "one"}), "work");
        let from = kept
            .path()
            .join("laptop")
            .join("cairn")
            .join("workspaces")
            .join("work");
        let to = kept.path().join("phone").join("work");
        std::fs::create_dir_all(&to).unwrap();
        for f in ["board.loro", "trace.loro", "lock.json"] {
            std::fs::copy(from.join(f), to.join(f)).unwrap();
        }
        let lock: J = serde_json::from_slice(&fs::read(to.join("lock.json")).unwrap()).unwrap();
        let key = format!("workspace-{}", lock["id"].as_str().unwrap());
        let keys = |n: &str| kept.path().join(n).join("keys");
        std::fs::create_dir_all(keys("phone")).unwrap();
        std::fs::copy(keys("laptop").join(&key), keys("phone").join(&key)).unwrap();
        let folder = to.display().to_string();
        asked(
            &mut phone,
            "workspace.add",
            json!({"name": "work", "folder": folder}),
            "",
        );
        let made = asked(&mut laptop, "device.pair", json!({}), "work");
        let link = made["answer"]["body"]["link"].as_str().unwrap().to_string();
        asked(&mut phone, "device.join", json!({"ticket": link}), "work");
        (kept, laptop, phone)
    }

    fn asked(n: &mut Node, action: &str, args: J, on: &str) -> J {
        let msg = json!({"ask": {"action": action, "args": args}, "cwd": "/", "workspace": on});
        n.answer(&msg).0
    }

    fn work_titles(n: &mut Node) -> Vec<String> {
        let listed = asked(n, "task.list", json!({}), "work");
        let mut t: Vec<String> = listed["answer"]["body"]["tasks"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| t["title"].as_str().unwrap_or_default().to_string())
            .collect();
        t.sort();
        t
    }

    fn sync_both(laptop: &Node, phone: &Node) {
        laptop.net.as_ref().unwrap().sync_now();
        phone.net.as_ref().unwrap().sync_now();
        laptop.net.as_ref().unwrap().sync_now();
    }

    #[test]
    fn a_device_leaves_a_workspace_out_keeping_or_deleting_its_files_and_takes_it_back() {
        let (_kept, mut laptop, mut phone) = joined_on_work();
        let folder = PathBuf::from(
            asked(&mut phone, "workspace.show", json!({}), "work")["answer"]["body"]["folder"]
                .as_str()
                .unwrap(),
        );
        let leave = |n: &mut Node, args: J, yes: bool| {
            let msg = json!({"ask": {"action": "workspace.leave", "args": args, "confirmed": yes},
                "cwd": "/", "workspace": ""});
            n.answer(&msg).0
        };
        let refused = leave(&mut phone, json!({"name": "work"}), false);
        assert_eq!(refused["refused"]["reason"], "not-confirmed", "{refused}");
        asked(&mut phone, "workspace.use", json!({"name": "work"}), "");
        let refused = leave(&mut phone, json!({"name": "work"}), true);
        assert_eq!(
            refused["refused"]["reason"], "removing-the-default",
            "{refused}"
        );
        asked(&mut phone, "workspace.add", json!({"name": "home"}), "");
        asked(&mut phone, "workspace.use", json!({"name": "home"}), "");
        let left = leave(&mut phone, json!({"name": "work"}), true);
        assert_eq!(left["answer"]["body"]["left"], true, "{left}");
        asked(&mut laptop, "task.new", json!({"title": "two"}), "work");
        sync_both(&laptop, &phone);
        let listed = asked(&mut phone, "workspace.list", json!({}), "");
        let body = &listed["answer"]["body"];
        assert!(
            !body["workspaces"].to_string().contains("\"work\""),
            "{body}"
        );
        assert_eq!(body["left"], json!([{"left": "work"}]), "{body}");
        assert!(folder.join("board.loro").exists(), "its files stay");
        let taken = asked(&mut phone, "workspace.take", json!({"name": "work"}), "");
        assert_eq!(taken["answer"]["body"]["taken"], true, "{taken}");
        sync_both(&laptop, &phone);
        assert_eq!(work_titles(&mut phone), ["one", "two"]);
        let left = leave(&mut phone, json!({"name": "work", "delete": true}), true);
        assert_eq!(left["answer"]["body"]["deleted"], true, "{left}");
        sync_both(&laptop, &phone);
        assert!(!folder.exists(), "its files are deleted");
        assert_eq!(work_titles(&mut laptop), ["one", "two"]);
    }

    #[test]
    fn a_workspace_kept_here_stops_syncing_everywhere_and_syncs_again_when_shared() {
        let (_kept, mut laptop, mut phone) = joined_on_work();
        let ask = asked;
        let titles = work_titles;
        let here = |n: &mut Node| {
            let listed = ask(n, "workspace.list", json!({}), "");
            listed["answer"]["body"]["workspaces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|w| w["name"] == "work")
                .map(|w| w["here"].clone())
        };
        assert_eq!(titles(&mut phone), ["one"]);
        let refused = ask(&mut laptop, "workspace.sync", json!({"name": "work"}), "");
        assert_eq!(refused["refused"]["reason"], "not-understood", "{refused}");
        let synced = ask(
            &mut laptop,
            "workspace.sync",
            json!({"name": "work", "here": true}),
            "",
        );
        assert_eq!(synced["answer"]["body"]["here"], true, "{synced}");
        laptop.net.as_ref().unwrap().sync_now();
        phone.net.as_ref().unwrap().sync_now();
        ask(
            &mut laptop,
            "task.new",
            json!({"title": "laptop alone"}),
            "work",
        );
        ask(
            &mut phone,
            "task.new",
            json!({"title": "phone alone"}),
            "work",
        );
        laptop.net.as_ref().unwrap().sync_now();
        phone.net.as_ref().unwrap().sync_now();
        assert_eq!(titles(&mut laptop), ["laptop alone", "one"]);
        assert_eq!(titles(&mut phone), ["one", "phone alone"]);
        assert_eq!(
            (here(&mut laptop), here(&mut phone)),
            (Some(json!(true)), Some(json!(true)))
        );
        ask(
            &mut laptop,
            "workspace.sync",
            json!({"name": "work", "everywhere": true}),
            "",
        );
        laptop.net.as_ref().unwrap().sync_now();
        phone.net.as_ref().unwrap().sync_now();
        laptop.net.as_ref().unwrap().sync_now();
        assert_eq!(titles(&mut laptop), ["laptop alone", "one", "phone alone"]);
        assert_eq!(titles(&mut phone), ["laptop alone", "one", "phone alone"]);
        assert_eq!(
            (here(&mut laptop), here(&mut phone)),
            (Some(json!(false)), Some(json!(false)))
        );
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "the budget is the release build's")]
    fn a_change_reaches_the_other_device_on_in_under_a_second() {
        let kept = tempfile::tempdir().unwrap();
        let node = |name: &str| {
            let data = kept.path().join(name);
            let vars = HashMap::from([
                ("HOME".to_string(), data.display().to_string()),
                ("HOSTNAME".to_string(), name.to_string()),
                (
                    "CAIRN_KEYCHAIN".to_string(),
                    data.join("keys").display().to_string(),
                ),
                ("CAIRN_RELAYS".to_string(), "off".to_string()),
            ]);
            Node::new(Env { vars, data }, name)
        };
        let ask = |n: &mut Node, action: &str, args: J| {
            n.answer(
                &json!({"ask": {"action": action, "args": args}, "cwd": "/", "workspace": "work"}),
            )
            .0
        };
        let (mut laptop, mut phone) = (node("laptop"), node("phone"));
        ask(&mut laptop, "workspace.add", json!({"name": "work"}));
        let link = ask(&mut laptop, "device.pair", json!({}))["answer"]["body"]["link"]
            .as_str()
            .unwrap()
            .to_string();
        ask(&mut phone, "device.join", json!({"ticket": link}));
        for n in [&laptop, &phone] {
            n.net.as_ref().unwrap().sync_now();
        }
        let (tx, rx) = std::sync::mpsc::channel();
        phone.watch(tx);
        ask(&mut laptop, "task.new", json!({"title": "seen at once"}));
        let started = std::time::Instant::now();
        let (mut seen, mut took) = (false, std::time::Duration::MAX);
        while !seen && rx.recv_timeout(std::time::Duration::from_secs(1)).is_ok() {
            took = started.elapsed();
            let listed = ask(&mut phone, "task.list", json!({}));
            seen = listed.to_string().contains("seen at once");
        }
        assert!(seen && took < std::time::Duration::from_secs(1), "{took:?}");
    }

    /// Syncs until a round reaches a peer or the server: a slow run may miss the patience once.
    fn reached(n: &Node) {
        let net = n.net.as_ref().unwrap();
        assert!(
            (0..5).any(|_| net.sync_now() > 0),
            "no round reached a peer"
        );
    }

    #[test]
    fn a_server_carries_the_work_between_devices_never_on_together() {
        let kept = tempfile::tempdir().unwrap();
        let anchor = crate::anchor::Anchor::new(kept.path().join("anchor"), 1 << 20, 1000);
        let server =
            crate::anchor::Server::start(anchor, [5; 32], cairn_net::Relays::Off, None).unwrap();
        let node = |name: &str| {
            let data = kept.path().join(name);
            let vars = HashMap::from([
                ("HOME".to_string(), data.display().to_string()),
                ("HOSTNAME".to_string(), name.to_string()),
                (
                    "CAIRN_KEYCHAIN".to_string(),
                    data.join("keys").display().to_string(),
                ),
                ("CAIRN_RELAYS".to_string(), "off".to_string()),
                ("CAIRN_PATIENCE_MS".to_string(), "3000".to_string()),
            ]);
            Node::new(Env { vars, data }, name)
        };
        let ask = |n: &mut Node, action: &str, args: J| {
            n.answer(
                &json!({"ask": {"action": action, "args": args}, "cwd": "/", "workspace": "work"}),
            )
            .0
        };
        let titles = |n: &mut Node| {
            let listed = ask(n, "task.list", json!({}));
            let mut t: Vec<String> = listed["answer"]["body"]["tasks"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|t| t["title"].as_str().unwrap_or_default().to_string())
                .collect();
            t.sort();
            t
        };
        let (mut laptop, mut phone) = (node("laptop"), node("phone"));
        ask(&mut laptop, "workspace.add", json!({"name": "work"}));
        ask(&mut laptop, "task.new", json!({"title": "made together"}));
        let link = ask(&mut laptop, "device.pair", json!({}))["answer"]["body"]["link"]
            .as_str()
            .unwrap()
            .to_string();
        ask(&mut phone, "device.join", json!({"ticket": link}));
        for n in [&mut laptop, &mut phone] {
            let set = ask(
                n,
                "config.set",
                json!({"key": "sync.server", "value": server.link(), "level": "device"}),
            );
            assert!(set["answer"].is_object(), "{set}");
        }
        drop(phone);
        ask(
            &mut laptop,
            "task.new",
            json!({"title": "made while the phone is off"}),
        );
        for day in 1..=30 {
            let made = ask(
                &mut laptop,
                "task.new",
                json!({"title": format!("day {day}")}),
            );
            if day % 2 == 0 {
                let n = made["answer"]["body"]["number"].to_string();
                let edit = json!({"number": n, "column": "todo"});
                let got = ask(&mut laptop, "task.edit", edit);
                assert!(got["answer"].is_object(), "{got}");
            }
            if day % 10 == 0 {
                laptop.net.as_ref().unwrap().sync_now();
            }
        }
        let month = titles(&mut laptop);
        let current = |n: &mut Node| {
            let listed = ask(n, "task.list", json!({"column": "todo"}));
            listed["answer"]["body"]["tasks"]
                .as_array()
                .map_or(0, Vec::len)
        };
        assert_eq!((month.len(), current(&mut laptop)), (32, 15));
        let words = ask(&mut laptop, "recovery.new", json!({}))["answer"]["body"]["words"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w.as_str().unwrap())
            .collect::<Vec<_>>()
            .join(" ");
        let lost = ask(&mut laptop, "device.list", json!({}))["answer"]["body"]["devices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["this"] == true)
            .unwrap()["key"]
            .as_str()
            .unwrap()
            .to_string();
        reached(&laptop);
        drop(laptop);
        let mut phone = node("phone");
        phone.listen().unwrap();
        reached(&phone);
        assert_eq!(titles(&mut phone), month);
        assert_eq!(current(&mut phone), 15);
        drop(phone);
        let mut tablet = node("tablet");
        let refused = ask(&mut tablet, "device.recover", json!({"words": words}));
        assert_eq!(refused["refused"]["reason"], "no-server");
        let set = json!({"key": "sync.server", "value": server.link(), "level": "device"});
        tablet.answer(&json!({"ask": {"action": "config.set", "args": set}, "cwd": "/"}));
        let refused = ask(&mut tablet, "device.recover", json!({"words": words}));
        assert_eq!(refused["refused"]["reason"], "anchor-full");
        crate::anchor::Anchor::new(kept.path().join("anchor"), 0, 0)
            .forget(&lost)
            .unwrap();
        let wrong = cairn_crypto::PersonKey::new().unwrap().words().join(" ");
        let refused = ask(&mut tablet, "device.recover", json!({"words": wrong}));
        assert_eq!(refused["refused"]["reason"], "other-words");
        let back = ask(&mut tablet, "device.recover", json!({"words": words}));
        assert!(back["answer"].is_object(), "{back}");
        assert_eq!(titles(&mut tablet), month);
    }

    #[test]
    fn the_node_finds_the_reminders_due_on_its_boards() {
        let kept = tempfile::tempdir().unwrap();
        let vars = HashMap::from([
            ("HOME".to_string(), kept.path().display().to_string()),
            (
                "CAIRN_KEYCHAIN".to_string(),
                kept.path().join("keys").display().to_string(),
            ),
        ]);
        let data = kept.path().to_path_buf();
        let mut n = Node::new(Env { vars, data }, "r");
        let ask = |n: &mut Node, args: J| {
            n.answer(&json!({"ask": {"action": "task.new", "args": args}, "cwd": "/"}))
                .0
        };
        ask(
            &mut n,
            json!({"title": "Call", "deadline": "+1d 14:00", "remind": ["1h", "0"]}),
        );
        ask(&mut n, json!({"title": "No reminder", "deadline": "+1d"}));
        let due: Vec<(bool, u64, String)> = n
            .remind(0, u64::MAX)
            .into_iter()
            .map(|(folder, d)| (folder.join("board.loro").is_file(), d.number, d.before))
            .collect();
        assert_eq!(
            due,
            [(true, 1, "1h".to_string()), (true, 1, "0".to_string())]
        );
    }

    #[test]
    fn a_workspace_is_sealed_and_a_password_locks_it() {
        let kept = tempfile::tempdir().unwrap();
        let keys = kept.path().join("keys");
        let node = || {
            let vars = HashMap::from([
                ("HOME".to_string(), kept.path().display().to_string()),
                ("CAIRN_KEYCHAIN".to_string(), keys.display().to_string()),
            ]);
            Node::new(
                Env {
                    vars,
                    data: kept.path().to_path_buf(),
                },
                "s",
            )
        };
        let ask = |n: &mut Node, action: &str, args: J| {
            n.answer(
                &json!({"ask": {"action": action, "args": args}, "cwd": "/", "workspace": "work"}),
            )
            .0
        };
        let reason = |a: &J| {
            a["refused"]["reason"]
                .as_str()
                .unwrap_or_default()
                .to_string()
        };
        let tasks = |n: &mut Node| {
            ask(n, "task.list", json!({}))["answer"]["body"]["tasks"]
                .as_array()
                .map(Vec::len)
        };
        let in_keychain = || {
            fs::read_dir(&keys)
                .unwrap()
                .flatten()
                .any(|e| e.file_name().to_string_lossy().starts_with("workspace-"))
        };
        let mut n = node();
        ask(&mut n, "workspace.add", json!({"name": "work"}));
        ask(&mut n, "task.new", json!({"title": "secret plan"}));
        let folder = PathBuf::from(
            ask(&mut n, "workspace.show", json!({}))["answer"]["body"]["folder"]
                .as_str()
                .unwrap(),
        );
        let board = fs::read(folder.join("board.loro")).unwrap();
        assert!(board.starts_with(cairn_crypto::SEALED));
        assert!(!board.windows(11).any(|w| w == b"secret plan"));
        assert!(in_keychain());
        let pw = |p: &str| json!({"password": p});
        assert_eq!(
            reason(&ask(&mut n, "lock.set", pw("horse"))),
            "no-recovery-words"
        );
        let words = ask(&mut n, "recovery.new", json!({}))["answer"]["body"]["words"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w.as_str().unwrap())
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(reason(&ask(&mut n, "lock.close", json!({}))), "no-password");
        assert!(ask(&mut n, "lock.set", pw("horse"))["answer"].is_object());
        assert!(!in_keychain());
        assert_eq!(tasks(&mut n), Some(1));
        ask(&mut n, "lock.close", json!({}));
        assert_eq!(
            reason(&ask(&mut n, "task.list", json!({}))),
            "workspace-locked"
        );
        assert_eq!(
            reason(&ask(&mut n, "lock.open", pw("house"))),
            "wrong-password"
        );
        ask(&mut n, "lock.open", pw("horse"));
        assert_eq!(tasks(&mut n), Some(1));
        drop(n);
        let mut n = node();
        assert_eq!(
            reason(&ask(&mut n, "task.list", json!({}))),
            "workspace-locked"
        );
        assert_eq!(
            reason(&ask(&mut n, "lock.recover", json!({"words": "cairn"}))),
            "not-the-words"
        );
        ask(&mut n, "lock.recover", json!({"words": words}));
        assert_eq!(tasks(&mut n), Some(1));
        ask(&mut n, "lock.set", pw("stable"));
        ask(&mut n, "lock.close", json!({}));
        ask(&mut n, "lock.open", pw("stable"));
        ask(&mut n, "lock.remove", json!({}));
        assert!(in_keychain());
        drop(n);
        let mut n = node();
        assert_eq!(tasks(&mut n), Some(1));
    }

    #[test]
    fn the_recovery_words_are_shown_once_then_checked() {
        let kept = tempfile::tempdir().unwrap();
        let env = Env {
            vars: HashMap::from([("HOME".to_string(), kept.path().display().to_string())]),
            data: kept.path().to_path_buf(),
        };
        let mut node = Node::new(env, "s");
        let mut ask = |action: &str, args: J| {
            node.answer(&json!({"ask": {"action": action, "args": args}, "cwd": "/"}))
                .0
        };
        let reason = |a: &J| {
            a["refused"]["reason"]
                .as_str()
                .unwrap_or_default()
                .to_string()
        };
        assert_eq!(
            reason(&ask("recovery.show", json!({}))),
            "no-recovery-words"
        );
        assert_eq!(
            reason(&ask("recovery.check", json!({"words": "abandon"}))),
            "no-recovery-words"
        );
        let made = ask("recovery.new", json!({}));
        let words: Vec<String> =
            serde_json::from_value(made["answer"]["body"]["words"].clone()).unwrap();
        assert_eq!(words.len(), 24);
        assert!(ask("recovery.show", json!({}))["answer"]["body"]["made"].is_string());
        let checked = ask("recovery.check", json!({"words": words.join(" ")}));
        assert_eq!(checked["answer"]["body"]["checked"], true, "{checked}");
        assert_eq!(
            reason(&ask("recovery.check", json!({"words": "cairn"}))),
            "not-the-words"
        );
        let other = cairn_crypto::PersonKey::new().unwrap().words().join(" ");
        assert_eq!(
            reason(&ask("recovery.check", json!({"words": other}))),
            "other-words"
        );
    }

    #[test]
    fn a_device_joins_the_person_with_a_ticket_used_once() {
        let kept = tempfile::tempdir().unwrap();
        let node = |name: &str| {
            let data = kept.path().join(name);
            let vars = HashMap::from([
                ("HOME".to_string(), data.display().to_string()),
                ("HOSTNAME".to_string(), name.to_string()),
                (
                    "CAIRN_KEYCHAIN".to_string(),
                    data.join("keys").display().to_string(),
                ),
                ("CAIRN_RELAYS".to_string(), "off".to_string()),
            ]);
            Node::new(Env { vars, data }, name)
        };
        let ask = |n: &mut Node, action: &str, args: J| {
            n.answer(&json!({"ask": {"action": action, "args": args}, "cwd": "/"}))
                .0
        };
        let (mut laptop, mut phone) = (node("laptop"), node("phone"));
        let alone = ask(&mut laptop, "device.list", json!({}));
        assert_eq!(alone["answer"]["body"]["devices"][0]["name"], "laptop");
        let made = ask(&mut laptop, "device.pair", json!({}));
        assert_eq!(made["answer"]["body"]["expires_in"], 600);
        let link = made["answer"]["body"]["link"].as_str().unwrap().to_string();
        let joined = ask(&mut phone, "device.join", json!({"ticket": link}));
        assert_eq!(joined["answer"]["body"]["device"], "laptop");
        let names = |n: &mut Node| {
            let listed = ask(n, "device.list", json!({}));
            listed["answer"]["body"]["devices"]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| {
                    format!(
                        "{}{}",
                        d["name"].as_str().unwrap(),
                        if d["this"] == true { "*" } else { "" }
                    )
                })
                .collect::<std::collections::BTreeSet<_>>()
        };
        assert_eq!(
            names(&mut phone),
            ["laptop".to_string(), "phone*".to_string()].into()
        );
        assert_eq!(
            names(&mut laptop),
            ["laptop*".to_string(), "phone".to_string()].into()
        );
        let mut again = node("laptop");
        again.listen().unwrap();
        assert!(again.net.is_some());
        drop(again);
        let again = ask(&mut node("tablet"), "device.join", json!({"ticket": link}));
        assert_eq!(again["refused"]["reason"], "ticket-spent");
        let bad = ask(
            &mut phone,
            "device.join",
            json!({"ticket": "cairn://join/x"}),
        );
        assert_eq!(bad["refused"]["reason"], "not-a-ticket");
        let group = |n: &Node| crate::vault::group(&n.env).unwrap();
        assert_eq!(group(&laptop), group(&phone));
        let remove = |n: &mut Node, d: &str| {
            n.answer(&json!({"ask": {"action": "device.remove", "args": {"device": d}, "confirmed": true}, "cwd": "/"}))
                .0
        };
        assert_eq!(
            remove(&mut laptop, "laptop")["refused"]["reason"],
            "device-is-this-one"
        );
        assert_eq!(
            remove(&mut laptop, "watch")["refused"]["reason"],
            "no-such-device"
        );
        let asked =
            json!({"ask": {"action": "device.remove", "args": {"device": "phone"}}, "cwd": "/"});
        assert_eq!(
            laptop.answer(&asked).0["refused"]["reason"],
            "not-confirmed"
        );
        let mut slate = node("slate");
        let made = ask(&mut laptop, "device.pair", json!({}));
        let link = made["answer"]["body"]["link"].as_str().unwrap().to_string();
        ask(&mut slate, "device.join", json!({"ticket": link}));
        let gone = remove(&mut laptop, "phone");
        assert_eq!(gone["answer"]["body"]["removed"], "phone", "{gone}");
        assert_eq!(
            names(&mut laptop),
            ["laptop*".to_string(), "slate".to_string()].into()
        );
        assert_ne!(group(&laptop), group(&phone));
        phone.net.as_ref().unwrap().sync_now();
        assert_ne!(group(&laptop), group(&phone));
        slate.net.as_ref().unwrap().sync_now();
        assert_eq!(group(&laptop), group(&slate));
    }

    #[test]
    fn debug_mode_writes_what_a_surface_measured_before_its_request() {
        let data_kept = tempfile::tempdir().unwrap();
        let data = data_kept.path().to_path_buf();
        let env = Env {
            vars: HashMap::from([("HOME".to_string(), data.display().to_string())]),
            data: data.clone(),
        };
        let mut node = Node::new(env, "s");
        let msg = json!({"ask": {"action": "task.list", "args": {}}, "cwd": "/",
            "workspace": data.join("w").display().to_string(), "surface": "desktop",
            "vars": {"CAIRN_DEBUG": "1"}, "shown": ["turn time loaded 4ms drawn 9ms"]});
        node.answer(&msg);
        let dir = data.join("cairn").join("debug");
        let log = fs::read_dir(&dir).unwrap().next().unwrap().unwrap().path();
        let lines: Vec<String> = fs::read_to_string(log)
            .unwrap()
            .lines()
            .map(|l| l.split_once(' ').unwrap().1.to_string())
            .collect();
        assert_eq!(lines[0], "desktop turn time loaded 4ms drawn 9ms");
        assert!(lines[1].starts_with("desktop task.list → "), "{}", lines[1]);
        assert!(lines[1].ends_with("ms"), "{}", lines[1]);
    }

    #[test]
    fn the_person_document_follows_the_person_across_workspaces_and_runs() {
        let data_kept = tempfile::tempdir().unwrap();
        let data = data_kept
            .path()
            .join(format!("cairn-person-{}", std::process::id()));
        let (work, home) = (data.join("work"), data.join("home"));
        let env = Env {
            vars: HashMap::from([
                ("HOME".to_string(), data.display().to_string()),
                ("USER".to_string(), "ana".to_string()),
            ]),
            data: data.clone(),
        };
        let ask = |node: &mut Node, action: &str, args: J, on: &Path| {
            let msg = json!({"ask": {"action": action, "args": args}, "cwd": "/", "workspace": on.display().to_string()});
            node.answer(&msg).0["answer"]["body"].clone()
        };
        let mut node = Node::new(env.clone(), "s");
        ask(
            &mut node,
            "config.set",
            json!({"key": "pages.time", "value": "off", "level": "person"}),
            &work,
        );
        let time = |got: J| {
            got["settings"]
                .as_array()
                .unwrap()
                .iter()
                .find(|k| k["key"] == "pages.time")
                .cloned()
                .unwrap()
        };
        let got = time(ask(&mut node, "config.show", json!({}), &home));
        assert_eq!(got["from"], "person");
        let mut again = Node::new(env, "s");
        let got = time(ask(&mut again, "config.show", json!({}), &home));
        assert_eq!(got["value"], "off");
        ask(&mut again, "task.new", json!({"title": "kept"}), &work);
        let mut third = Node::new(again.env.clone(), "s");
        ask(&mut third, "config.show", json!({}), &work);
        let person = Person::load(
            &fs::read(data.join("cairn").join("person.loro")).unwrap(),
            9,
        )
        .unwrap();
        assert_eq!(person.workspace_ids().len(), 1);
    }

    #[test]
    fn workspaces_are_added_used_linked_shown_and_forgotten() {
        let data_kept = tempfile::tempdir().unwrap();
        let data = data_kept
            .path()
            .join(format!("cairn-serve-{}", std::process::id()));
        let env = Env {
            vars: HashMap::from([("HOME".to_string(), data.display().to_string())]),
            data: data.clone(),
        };
        let mut node = Node::new(env, "s");
        let mut ask = |action: &str, args: &[(&str, &str)], cwd: &str| {
            let args: serde_json::Map<String, J> = args
                .iter()
                .map(|(k, v)| (k.to_string(), json!(v)))
                .collect();
            let msg =
                json!({"ask": {"action": action, "args": args, "confirmed": true}, "cwd": cwd});
            node.answer(&msg).0
        };
        let work = data.join("work").display().to_string();
        assert_eq!(
            ask(
                "workspace.add",
                &[("name", "work"), ("folder", "~/work")],
                "/"
            )["answer"]["body"]["folder"],
            work
        );
        assert!(data.join("work").join("notes").is_dir());
        let garden = data.join("cairn").join("workspaces").join("garden");
        assert_eq!(
            ask("workspace.add", &[("name", "garden")], "/")["answer"]["body"]["folder"],
            garden.display().to_string()
        );
        assert!(garden.join("notes").is_dir());
        assert_eq!(
            ask("workspace.add", &[("name", "work"), ("folder", "/x")], "/")["refused"]["reason"],
            "workspace-known"
        );
        ask("workspace.use", &[("name", "work")], "/");
        ask("workspace.add", &[("name", "play"), ("folder", "~/p")], "/");
        ask(
            "workspace.link",
            &[("name", "play"), ("folder", "/code/x")],
            "/",
        );
        let shown = &ask("workspace.show", &[], "/code/x/src")["answer"]["body"];
        assert_eq!(
            (shown["workspace"].as_str(), shown["why"].as_str()),
            (Some("play"), Some("project"))
        );
        let shown = &ask("workspace.show", &[], "/")["answer"]["body"];
        assert_eq!(
            (shown["folder"].as_str(), shown["why"].as_str()),
            (Some(work.as_str()), Some("default"))
        );
        assert_eq!(
            ask("workspace.forget", &[("name", "work")], "/")["refused"]["reason"],
            "removing-the-default"
        );
        ask("workspace.forget", &[("name", "play")], "/");
        ask("workspace.forget", &[("name", "garden")], "/");
        let listed = &ask("workspace.list", &[], "/")["answer"]["body"]["workspaces"];
        assert_eq!(listed.as_array().map(Vec::len), Some(1));
        assert_eq!(listed[0]["default"], true);
    }

    type Ask<'a> = &'a mut dyn FnMut(&str, &[(&str, &str)]) -> J;

    #[test]
    fn the_notes_of_a_task_go_only_when_it_leaves_the_trash_for_good() {
        let kept = tempfile::tempdir().unwrap();
        let data = kept.path().join("d");
        let env = Env {
            vars: HashMap::from([("HOME".to_string(), data.display().to_string())]),
            data: data.clone(),
        };
        let mut node = Node::new(env, "s");
        let add = json!({"ask": {"action": "workspace.add", "args": {"name": "work", "folder": "~/work"}}, "cwd": "/", "workspace": "work"});
        node.answer(&add);
        let mut ask = |action: &str, n: &str| {
            let key = if action == "task.new" {
                "title"
            } else {
                "number"
            };
            let msg = json!({"ask": {"action": action, "args": {key: n}, "confirmed": true}, "cwd": "/", "workspace": "work"});
            node.answer(&msg).0
        };
        ask("task.new", "One");
        let shown = ask("task.show", "1");
        let notes = std::path::PathBuf::from(shown["answer"]["body"]["notes"].as_str().unwrap());
        fs::create_dir_all(&notes).unwrap();
        fs::write(notes.join("a.md"), "a").unwrap();
        ask("task.delete", "1");
        assert!(notes.join("a.md").exists());
        let got = ask("trash.purge", "1");
        assert_eq!(got["answer"]["body"]["purged"], json!([1]), "{got}");
        assert!(!notes.exists());
    }

    #[test]
    fn notes_move_only_when_asked_and_only_into_an_empty_folder() {
        let data_kept = tempfile::tempdir().unwrap();
        let data = data_kept
            .path()
            .join(format!("cairn-serve-notes-{}", std::process::id()));
        let env = Env {
            vars: HashMap::from([("HOME".to_string(), data.display().to_string())]),
            data: data.clone(),
        };
        let mut node = Node::new(env, "s");
        let mut ask = |action: &str, args: &[(&str, &str)]| {
            let args: serde_json::Map<String, J> = args
                .iter()
                .map(|(k, v)| (k.to_string(), json!(v)))
                .collect();
            let msg = json!({"ask": {"action": action, "args": args, "confirmed": true}, "cwd": "/", "workspace": "work"});
            let got = node.answer(&msg).0;
            got["answer"]["body"].clone().as_object().map_or_else(
                || got["refused"]["reason"].clone(),
                |_| got["answer"]["body"].clone(),
            )
        };
        let notes_at = |ask: Ask, to: &str| {
            ask("workspace.forget", &[("name", "work")]);
            ask(
                "workspace.add",
                &[("name", "work"), ("folder", "~/work"), ("notes", to)],
            );
        };
        notes_at(&mut ask, "~/a");
        ask("task.new", &[("title", "One")]);
        fs::create_dir_all(data.join("a/1")).unwrap();
        fs::write(data.join("a/1/entry.md"), "kept").unwrap();
        notes_at(&mut ask, "~/b");
        let a = data.join("a").display().to_string();
        assert_eq!(ask("workspace.show", &[])["notes_were"], a.as_str());
        assert_eq!(
            ask("task.show", &[("number", "1")])["notes"],
            format!("{}/tasks/1", data.join("b").display())
        );
        let moved = ask("notes.move", &[]);
        assert_eq!(moved["from"], a.as_str());
        assert_eq!(
            fs::read_to_string(data.join("b/1/entry.md")).unwrap(),
            "kept"
        );
        assert!(!data.join("a").exists());
        assert_eq!(ask("workspace.show", &[])["notes_were"], J::Null);
        assert_eq!(ask("notes.move", &[]), "no-notes-left");
        fs::create_dir_all(data.join("c")).unwrap();
        fs::write(data.join("c/other.md"), "").unwrap();
        notes_at(&mut ask, "~/c");
        assert_eq!(ask("notes.move", &[]), "notes-not-moved");
        notes_at(&mut ask, "~/work");
        assert_eq!(ask("notes.move", &[]), "notes-hold-the-board");
        assert!(data.join("b/1/entry.md").is_file());
    }

    #[test]
    fn a_workspace_names_its_notes_elsewhere_then_leaves_them_or_goes_back() {
        let data_kept = tempfile::tempdir().unwrap();
        let data = data_kept
            .path()
            .join(format!("cairn-serve-named-{}", std::process::id()));
        let env = Env {
            vars: HashMap::from([("HOME".to_string(), data.display().to_string())]),
            data: data.clone(),
        };
        let mut node = Node::new(env, "s");
        let mut ask = |action: &str, args: &[(&str, &str)]| {
            let args: serde_json::Map<String, J> = args
                .iter()
                .map(|(k, v)| {
                    (
                        k.to_string(),
                        if *v == "yes" { json!(true) } else { json!(v) },
                    )
                })
                .collect();
            let msg = json!({"ask": {"action": action, "args": args, "confirmed": true}, "cwd": "/", "workspace": "work"});
            let got = node.answer(&msg).0;
            got["answer"]["body"].clone().as_object().map_or_else(
                || got["refused"]["reason"].clone(),
                |_| got["answer"]["body"].clone(),
            )
        };
        ask("workspace.add", &[("name", "work"), ("folder", "~/work")]);
        ask("task.new", &[("title", "One")]);
        fs::create_dir_all(data.join("work/notes/1")).unwrap();
        fs::write(data.join("work/notes/1/entry.md"), "kept").unwrap();
        let vault = data.join("vault").display().to_string();
        assert_eq!(
            ask("workspace.notes", &[("name", "work"), ("notes", "~/vault")])["notes"],
            vault.as_str()
        );
        let shown = ask("workspace.show", &[]);
        assert_eq!(shown["notes"], vault.as_str());
        let were = data.join("work/notes").display().to_string();
        assert_eq!(shown["notes_were"], were.as_str());
        assert_eq!(
            ask("notes.move", &[("leave", "yes")])["from"],
            were.as_str()
        );
        assert_eq!(ask("workspace.show", &[])["notes_were"], J::Null);
        assert!(data.join("work/notes/1/entry.md").is_file());
        ask("workspace.notes", &[("name", "work")]);
        assert_eq!(ask("workspace.show", &[])["notes"], were.as_str());
        assert_eq!(
            ask("workspace.notes", &[("name", "work"), ("notes", "~/work")]),
            "notes-hold-the-board"
        );
        assert_eq!(
            ask("workspace.notes", &[("name", "ghost"), ("notes", "~/x")]),
            "no-such-workspace"
        );
    }

    #[test]
    fn the_plugin_is_shown_then_written_in_the_data_folder() {
        let data_kept = tempfile::tempdir().unwrap();
        let data = data_kept
            .path()
            .join(format!("cairn-serve-plugin-{}", std::process::id()));
        let mut node = Node::new(
            Env {
                vars: HashMap::new(),
                data: data.clone(),
            },
            "s",
        );
        let mut ask = |action: &str| {
            node.answer(&json!({"ask": {"action": action}})).0["answer"]["body"].clone()
        };
        assert_eq!(ask("plugin.show")["written"], false);
        assert_eq!(ask("plugin.write")["written"], true);
        assert!(
            data.join("cairn/claude-plugin/cairn/hooks/cairn-session.sh")
                .is_file()
        );
    }

    struct Fake(
        std::sync::Mutex<Vec<String>>,
        std::sync::atomic::AtomicU64,
        std::sync::atomic::AtomicU64,
    );

    impl Machine for Fake {
        fn alive(&self, pid: u32) -> bool {
            self.2.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            pid < 3 || pid == 4
        }
        fn ancestors(&self, _: u32) -> Vec<String> {
            vec!["/Applications/iTerm.app/Contents/MacOS/iTerm2".into()]
        }
        fn tty(&self, _: u32) -> String {
            "ttys004".into()
        }
        fn reach(&self, program: &str, tty: &str, _: u32) -> Result<(), String> {
            self.0
                .lock()
                .unwrap()
                .push(format!("reach {program} {tty}"));
            Ok(())
        }
        fn start(&self, program: &str, folder: &str, command: &str) -> Result<(), String> {
            self.0
                .lock()
                .unwrap()
                .push(format!("start {program} {folder} {command}"));
            Ok(())
        }
        fn terminals(&self) -> Vec<String> {
            vec!["Terminal".into()]
        }
        fn now_ms(&self) -> u64 {
            now_ms() + self.1.load(std::sync::atomic::Ordering::Relaxed)
        }
    }

    #[test]
    fn a_session_on_a_task_gets_a_worktree_of_its_own_in_the_repository() {
        let kept = tempfile::tempdir().unwrap();
        let data = kept.path().canonicalize().unwrap();
        let repo = data.join("repo");
        fs::create_dir_all(&repo).unwrap();
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .env_remove("GIT_INDEX_FILE")
                .arg("-C")
                .arg(&repo)
                .args([
                    "-c",
                    "user.name=t",
                    "-c",
                    "user.email=t@t",
                    "-c",
                    "commit.gpgsign=false",
                ])
                .args(args)
                .output()
                .unwrap()
        };
        git(&["init", "-q"]);
        git(&["commit", "-q", "--allow-empty", "-m", "first"]);
        let env = Env {
            vars: HashMap::from([("HOME".to_string(), data.display().to_string())]),
            data: data.clone(),
        };
        let fake = Arc::new(Fake(
            std::sync::Mutex::new(vec![]),
            Default::default(),
            Default::default(),
        ));
        let mut node = Node::new(env, "s").with_machine(fake.clone());
        let mut ask = |action: &str, args: J| {
            let msg = json!({"ask": {"action": action, "args": args, "confirmed": true}, "cwd": repo, "again": false});
            node.answer(&msg).0
        };
        ask("workspace.add", json!({"name": "w", "folder": "~/w"}));
        ask("workspace.use", json!({"name": "w"}));
        ask("task.new", json!({"title": "Write the sync protocol"}));
        let start =
            json!({"folder": "~/repo", "terminal": "Terminal", "task": "1", "worktree": true});
        assert_eq!(
            ask("agent.start", start.clone())["refused"]["reason"],
            "git-off"
        );
        ask("config.set", json!({"key": "git.on", "value": "true"}));
        let tree = repo.join(".worktrees").join("write-the-sync-protocol");
        for _ in 0..2 {
            let started = ask("agent.start", start.clone());
            assert_eq!(
                started["answer"]["body"]["folder"],
                tree.display().to_string()
            );
        }
        assert_eq!(
            String::from_utf8_lossy(
                &git(&[
                    "-C",
                    ".worktrees/write-the-sync-protocol",
                    "branch",
                    "--show-current"
                ])
                .stdout
            )
            .trim(),
            "write-the-sync-protocol"
        );
        let notes = ask("task.show", json!({"number": "1"}))["answer"]["body"]["notes"].clone();
        let tie =
            fs::read_to_string(Path::new(notes.as_str().unwrap()).join("worktree.md")).unwrap();
        assert!(tie.contains(&format!("path: {}", tree.display())), "{tie}");
        let wt = ".worktrees/write-the-sync-protocol";
        git(&["-C", wt, "commit", "-q", "--allow-empty", "-m", "one"]);
        fs::write(tree.join("a.txt"), "a").unwrap();
        let shown = ask("task.show", json!({"number": "1"}))["answer"]["body"]["git"].clone();
        assert_eq!(
            shown,
            json!({"branch": "write-the-sync-protocol", "ahead": 1, "changes": 1, "there": true, "path": tree.display().to_string()})
        );
        let listed =
            ask("task.list", json!({}))["answer"]["body"]["tasks"][0]["git"]["ahead"].clone();
        assert_eq!(listed, 1);
        ask("config.set", json!({"key": "git.on", "value": "false"}));
        assert_eq!(
            ask("task.show", json!({"number": "1"}))["answer"]["body"]["git"],
            J::Null
        );
        ask("config.set", json!({"key": "git.on", "value": "true"}));
        let alone = json!({"folder": "~/repo", "terminal": "Terminal", "worktree": true});
        assert_eq!(
            ask("agent.start", alone)["refused"]["reason"],
            "worktree-of-what"
        );
        let plain = data.join("plain");
        fs::create_dir_all(&plain).unwrap();
        let outside =
            json!({"folder": "~/plain", "terminal": "Terminal", "task": "1", "worktree": true});
        assert_eq!(
            ask("agent.start", outside)["refused"]["reason"],
            "not-a-repository"
        );
    }

    #[test]
    fn each_task_put_in_todo_starts_an_agent_when_this_device_says_so() {
        let kept = tempfile::tempdir().unwrap();
        let data = kept.path().canonicalize().unwrap();
        let repo = data.join("repo");
        fs::create_dir_all(&repo).unwrap();
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .env_remove("GIT_INDEX_FILE")
                .arg("-C")
                .arg(&repo)
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(["-c", "commit.gpgsign=false"])
                .args(args)
                .output()
                .unwrap()
        };
        git(&["init", "-q"]);
        git(&["commit", "-q", "--allow-empty", "-m", "first"]);
        let env = Env {
            vars: HashMap::from([("HOME".to_string(), data.display().to_string())]),
            data: data.clone(),
        };
        let fake = Arc::new(Fake(
            std::sync::Mutex::new(vec![]),
            Default::default(),
            Default::default(),
        ));
        let mut node = Node::new(env, "s").with_machine(fake.clone());
        let mut ask = |action: &str, args: J| {
            let msg = json!({"ask": {"action": action, "args": args, "confirmed": true}, "cwd": data, "again": false});
            node.answer(&msg).0
        };
        let started = || std::mem::take(&mut *fake.0.lock().unwrap());
        ask("workspace.add", json!({"name": "w", "folder": "~/w"}));
        ask("workspace.use", json!({"name": "w"}));
        ask("config.set", json!({"key": "git.on", "value": "true"}));
        ask("task.new", json!({"title": "Before", "column": "todo"}));
        ask("task.new", json!({"title": "Off", "column": "todo"}));
        assert_eq!(started(), Vec::<String>::new(), "off by default");
        for (k, v) in [
            ("agents.todo", "true"),
            ("agents.todo_folder", "~/repo"),
            ("agents.todo_terminal", "Terminal"),
        ] {
            let set = json!({"key": k, "value": v, "level": "device"});
            assert_eq!(ask("config.set", set)["refused"], J::Null, "{k}");
        }
        ask(
            "task.new",
            json!({"title": "Write the spec", "column": "todo"}),
        );
        ask(
            "task.new",
            json!({"title": "Then the code", "column": "backlog"}),
        );
        ask("task.move", json!({"number": "4", "column": "todo"}));
        let tree = |b: &str| repo.join(".worktrees").join(b).display().to_string();
        let line = |n: u64| format!(r"CAIRN_ACCESS='write' claude 'let'\''s work on cairn#{n}'");
        assert_eq!(
            started(),
            [format!(
                "start Terminal {} {}",
                tree("write-the-spec"),
                line(3)
            )],
            "one at a time"
        );
        ask("task.edit", json!({"number": "3", "column": "done"}));
        assert_eq!(
            started(),
            [format!(
                "start Terminal {} {}",
                tree("then-the-code"),
                line(4)
            )]
        );
        ask("task.edit", json!({"number": "4", "column": "done"}));
        ask("config.set", json!({"key": "git.on", "value": "false"}));
        ask("task.new", json!({"title": "No tree", "column": "todo"}));
        assert_eq!(started(), Vec::<String>::new());
        let shown = ask("task.show", json!({"number": "5"}))["answer"]["body"].clone();
        assert_eq!(shown["column"], "blocked");
        assert_eq!(shown["reason"], "the agent did not start: git-off");
    }

    #[test]
    fn the_sessions_running_are_listed_reached_started_tied_and_asked() {
        let data_kept = tempfile::tempdir().unwrap();
        let data = data_kept
            .path()
            .join(format!("cairn-agents-{}", std::process::id()));
        let home = data.display().to_string();
        let w = data.join("w").display().to_string();
        let claude = data.join(".claude");
        fs::create_dir_all(claude.join("sessions")).unwrap();
        fs::create_dir_all(claude.join("projects").join("w")).unwrap();
        let sessions = [
            (1, "1-term-a3f9c1", "busy", "permission", ""),
            (2, "2-desk-b5d0e4", "idle", "", "claude-desktop"),
            (3, "3-gone-c04d77", "busy", "", ""),
            (4, "4-else-e5f6a7", "idle", "", ""),
        ];
        let garden = data.join("garden").display().to_string();
        for (pid, id, status, waiting, entry) in sessions {
            let cwd = if pid == 4 { &garden } else { &w };
            let s = json!({"pid": pid, "sessionId": id, "cwd": cwd, "status": status, "waitingFor": waiting,
                "statusUpdatedAt": 1795966226461_i64, "entrypoint": entry});
            fs::write(
                claude.join("sessions").join(format!("{pid}.json")),
                s.to_string(),
            )
            .unwrap();
        }
        let said = json!({"type": "assistant", "gitBranch": "fix/1-spec", "message": {"model": "claude-opus-5-5",
            "usage": {"input_tokens": 144000}, "content": [{"type": "tool_use", "name": "Read", "input": {"file_path": "/w/card.rs"}}]}});
        fs::write(
            claude
                .join("projects")
                .join("w")
                .join("1-term-a3f9c1.jsonl"),
            format!("{said}\n"),
        )
        .unwrap();
        let env = Env {
            vars: HashMap::from([("HOME".to_string(), home)]),
            data: data.clone(),
        };
        let fake = Arc::new(Fake(
            std::sync::Mutex::new(vec![]),
            Default::default(),
            Default::default(),
        ));
        let mut node = Node::new(env, "s").with_machine(fake.clone());
        let mut ask = |action: &str, args: J, again: bool| {
            let msg = json!({"ask": {"action": action, "args": args, "confirmed": true}, "cwd": w, "again": again});
            node.answer(&msg).0
        };
        let body = |a: J| a["answer"]["body"].clone();
        let reason = |a: J| a["refused"]["reason"].clone();
        ask(
            "workspace.add",
            json!({"name": "w", "folder": "~/w"}),
            false,
        );
        ask("workspace.use", json!({"name": "w"}), false);
        ask(
            "task.new",
            json!({"title": "Spec", "steps": "Read\nWrite"}),
            false,
        );
        assert_eq!(
            reason(ask("agent.tie", json!({"session": "a3f9c1"}), false)),
            "tie-to-what"
        );
        assert_eq!(
            body(ask(
                "agent.tie",
                json!({"session": "a3f9c1", "task": "1"}),
                false
            ))["number"],
            1
        );
        assert_eq!(
            reason(ask(
                "agent.tie",
                json!({"session": "c04d77", "task": "1"}),
                false
            )),
            "no-such-session"
        );
        fake.2.store(0, std::sync::atomic::Ordering::Relaxed);
        let listed = body(ask("agent.list", json!({}), false));
        let agents = listed["agents"].as_array().unwrap();
        assert_eq!(agents.len(), 3);
        let files = fs::read_dir(claude.join("sessions")).unwrap().count() as u64;
        assert_eq!(fake.2.load(std::sync::atomic::Ordering::Relaxed), files);
        let tied: Vec<(&J, &J)> = agents.iter().map(|a| (&a["short"], &a["tied"])).collect();
        assert_eq!(
            tied,
            [
                (&json!("a3f9c1"), &json!(true)),
                (&json!("b5d0e4"), &json!(true)),
                (&json!("e5f6a7"), &json!(false))
            ]
        );
        let held = agents.iter().find(|a| a["short"] == "a3f9c1").unwrap();
        assert_eq!(
            (&held["spent"], &held["task"]["tokens_in"]),
            (&json!({"in": 144000, "out": 0}), &json!(144000))
        );
        let shown = body(ask("task.show", json!({"number": "1"}), false));
        assert_eq!(
            (
                &shown["tokens_in"],
                &shown["tokens_out"],
                &shown["sessions"]
            ),
            (&json!(144000), &json!(0), &json!(1))
        );
        ask("objective.new", json!({"title": "Ship"}), false);
        ask(
            "task.edit",
            json!({"number": "1", "objective": ["1"]}),
            false,
        );
        let reached = body(ask("objective.show", json!({"number": "1"}), false));
        assert_eq!(
            (&reached["tokens_in"], &reached["sessions"]),
            (&json!(144000), &json!(1))
        );
        assert_eq!(listed["waiting"], 1);
        let a = &agents[0];
        assert_eq!(
            (
                a["state"].clone(),
                a["task"]["number"].clone(),
                a["task"]["open"].clone()
            ),
            (json!("waiting"), json!(1), json!(["Read", "Write"]))
        );
        assert_eq!(
            (
                a["branch"].clone(),
                a["context"].clone(),
                a["doing"].clone()
            ),
            (
                json!("fix/1-spec"),
                json!(72),
                json!({"is": "reads", "on": "card.rs"})
            )
        );
        assert_eq!(
            a["terminal"],
            json!({"program": "iTerm2", "tty": "ttys004", "pid": 1, "reachable": true})
        );
        let d = &agents[1];
        assert_eq!(
            (
                d["state"].clone(),
                d["terminal"]["program"].clone(),
                d["terminal"]["reachable"].clone()
            ),
            (json!("idle"), json!("Claude Desktop"), json!(false))
        );
        assert_eq!(
            reason(ask("agent.go", json!({"session": "b5d0e4"}), false)),
            "out-of-reach"
        );
        assert_eq!(
            body(ask("agent.go", json!({"session": "a3f9c1"}), false))["id"],
            "1-term-a3f9c1"
        );
        assert_eq!(
            reason(ask(
                "agent.start",
                json!({"folder": "~/w", "terminal": "kitty"}),
                false
            )),
            "terminal-not-installed"
        );
        assert_eq!(
            reason(ask(
                "agent.start",
                json!({"folder": "~/nope", "terminal": "Terminal"}),
                false
            )),
            "not-a-folder"
        );
        let started = body(ask(
            "agent.start",
            json!({"folder": "~/w", "terminal": "Terminal", "task": "1"}),
            false,
        ));
        assert_eq!(started["command"], r"claude 'let'\''s work on cairn#1'");
        assert_eq!(
            body(ask("agent.terminals", json!({}), false))["terminals"],
            json!(["Terminal"])
        );
        let request = json!({"session_id": "1-term-a3f9c1", "tool_name": "Bash", "tool_input": {"command": "make test"}}).to_string();
        assert_eq!(
            body(ask("agent.ask", json!({"request": request}), false)),
            json!({})
        );
        ask(
            "config.set",
            json!({"key": "agents.permissions", "value": "true", "level": "device"}),
            false,
        );
        assert_eq!(
            body(ask("agent.ask", json!({"request": request}), false)),
            json!({})
        );
        ask("agent.list", json!({"listening": true}), false);
        assert_eq!(
            body(ask("agent.ask", json!({"request": request}), false)),
            json!({"waits": true})
        );
        let listed = body(ask("agent.list", json!({}), false));
        assert_eq!(
            listed["agents"][0]["asks"],
            json!({"tool": "Bash", "on": "make test", "always": false})
        );
        assert_eq!(
            reason(ask(
                "agent.answer",
                json!({"session": "1-term-a3f9c1", "answer": "maybe"}),
                false
            )),
            "not-understood"
        );
        assert_eq!(
            body(ask(
                "agent.answer",
                json!({"session": "a3f9c1", "answer": "allow"}),
                false
            ))["answer"],
            "allow"
        );
        let decided = body(ask("agent.ask", json!({"request": request}), true));
        assert_eq!(
            decided["hook"]["hookSpecificOutput"]["decision"],
            json!({"behavior": "allow"})
        );
        assert_eq!(
            reason(ask(
                "agent.answer",
                json!({"session": "1-term-a3f9c1", "answer": "allow"}),
                false
            )),
            "asks-nothing"
        );
        let done = fake.0.lock().unwrap().clone();
        assert_eq!(
            done,
            [
                "reach iTerm2 ttys004".to_string(),
                format!("start Terminal {w} claude 'let'\\''s work on cairn#1'")
            ]
        );
        let folder = data.join("p");
        let s = json!({"pid": 2, "sessionId": "path-d1e2f3", "cwd": folder.join("src"), "status": "busy",
            "statusUpdatedAt": 1795966226461_i64});
        fs::write(claude.join("sessions").join("2.json"), s.to_string()).unwrap();
        let msg =
            json!({"ask": {"action": "agent.list", "args": {}}, "cwd": w, "workspace": folder});
        let listed = node.answer(&msg).0["answer"]["body"]["agents"].clone();
        let shorts: Vec<J> = listed
            .as_array()
            .into_iter()
            .flatten()
            .filter(|a| a["tied"] == true)
            .map(|a| a["short"].clone())
            .collect();
        assert_eq!(shorts, [json!("d1e2f3")]);
        let mut said = |action: &str, args: J| {
            let msg = json!({"ask": {"action": action, "args": args}, "cwd": w});
            node.answer(&msg).0["answer"]["body"].clone()
        };
        let report = json!({"session": "codex-c0d3x9", "state": "working", "agent": "codex",
            "seq": "2", "message": "Runs the tests"});
        assert_eq!(said("agent.report", report)["kept"], true);
        let late = json!({"session": "codex-c0d3x9", "state": "idle", "seq": "1"});
        assert_eq!(said("agent.report", late)["kept"], false);
        let states = |listed: J| -> Vec<(String, String)> {
            listed["agents"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|a| {
                    (
                        a["short"].as_str().unwrap().into(),
                        a["state"].as_str().unwrap().into(),
                    )
                })
                .collect()
        };
        let pair = |s: &str, t: &str| (s.to_string(), t.to_string());
        let listed = said("agent.list", json!({}));
        assert!(states(listed.clone()).contains(&pair("c0d3x9", "working")));
        let codex = listed["agents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["short"] == "c0d3x9")
            .unwrap()
            .clone();
        assert_eq!(
            (codex["name"].as_str(), codex["doing"]["is"].as_str()),
            (Some("codex"), Some("Runs the tests"))
        );
        said("agent.list", json!({"listening": true}));
        let request = json!({"session_id": "codex-c0d3x9", "hook_event_name": "PermissionRequest",
            "tool_name": "Bash", "tool_input": {"command": "cargo test"}});
        assert_eq!(
            said("agent.ask", json!({"request": request.to_string()})),
            json!({"waits": true})
        );
        let asks = said("agent.list", json!({}))["agents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["short"] == "c0d3x9")
            .unwrap()["asks"]
            .clone();
        assert_eq!(
            asks,
            json!({"tool": "Bash", "on": "cargo test", "always": false})
        );
        assert_eq!(
            said(
                "agent.answer",
                json!({"session": "codex-c0d3x9", "answer": "allow"})
            )["answer"],
            "allow"
        );
        fs::remove_file(claude.join("sessions").join("2.json")).unwrap();
        fake.1
            .store(11 * 60 * 1000, std::sync::atomic::Ordering::Relaxed);
        let listed = states(said("agent.list", json!({})));
        assert!(listed.contains(&pair("c0d3x9", "unknown")), "{listed:?}");
        assert!(listed.contains(&pair("d1e2f3", "done")), "{listed:?}");
        let ended = said("agent.list", json!({}))["agents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["short"] == "d1e2f3")
            .unwrap()
            .clone();
        let leaves = ended["leaves_in"].as_u64().unwrap();
        assert!(
            leaves <= a::DONE_MS && leaves > a::DONE_MS - 60_000,
            "{leaves}"
        );
        said(
            "agent.report",
            json!({"session": "codex-c0d3x9", "state": "done", "seq": "3"}),
        );
        assert!(states(said("agent.list", json!({}))).contains(&pair("c0d3x9", "done")));
        fake.1
            .store(17 * 60 * 1000, std::sync::atomic::Ordering::Relaxed);
        let listed = states(said("agent.list", json!({})));
        assert!(
            listed.iter().all(|(s, _)| s != "c0d3x9" && s != "d1e2f3"),
            "{listed:?}"
        );
        let (tx, rx) = std::sync::mpsc::channel();
        node.watch(tx);
        let report = json!({"session": "codex-c0d3x9", "state": "working", "seq": "4"});
        node.answer(&json!({"ask": {"action": "agent.report", "args": report}, "cwd": w}));
        assert_eq!(rx.try_recv().ok(), Some(json!({"changed": "agents"})));
        node.sessions_moved();
        assert!(!node.sessions_moved());
        fs::write(claude.join("sessions").join("5.json"), "{}").unwrap();
        assert!(node.sessions_moved());
        assert_eq!(rx.try_recv().ok(), Some(json!({"changed": "agents"})));
    }

    #[test]
    fn a_node_stopped_with_all_tells_the_windows_to_quit() {
        let kept = tempfile::tempdir().unwrap();
        let mut node = device(kept.path(), "s");
        let (tx, rx) = std::sync::mpsc::channel();
        node.watch(tx);
        let (_, stop) = node.answer(&json!({"ask": {"action": "node.stop", "args": {}}}));
        assert!(stop && rx.try_recv().is_err());
        let (_, stop) =
            node.answer(&json!({"ask": {"action": "node.stop", "args": {"all": true}}}));
        assert!(stop);
        assert_eq!(rx.try_recv().ok(), Some(json!({"quit": true})));
    }
}
