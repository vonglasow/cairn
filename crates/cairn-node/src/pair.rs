//! The network of the node: a device made the person's with a ticket used once, then kept in sync.

use crate::notes;
use crate::places::Env;
use crate::store::{self, now_ms};
use crate::sync::sync_with;
use crate::workspace::{HOME, Registry};
use cairn_core::doc::{Board, Person, Trace};
use cairn_core::numbers;
use cairn_core::refusal::{Reason, Refusal};
use cairn_crypto::DeviceKey;
use cairn_net::{ALPN, Connection, Endpoint, Relays, Ticket, answer, ask, bind, hear};
use serde_json::{Value as J, json};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;

/// How long a ticket works, in milliseconds.
pub const TICKET_MS: u64 = 10 * 60 * 1000;

/// How often the node syncs with no change to send.
const EVERY: Duration = Duration::from_secs(60);
/// How often the node looks at the notes folders for a change on disk.
const LOOK: Duration = Duration::from_secs(2);

/// How long a device has to answer.
const PATIENCE: Duration = Duration::from_secs(10);

type Codes = Arc<Mutex<HashMap<[u8; 16], u64>>>;

/// What the network saw: whether a device answered the last round, the changes made here since, and when each device was last met.
#[derive(Clone, Default)]
pub struct Seen {
    /// A device answered the last round.
    pub answered: bool,
    /// The changes made here no device took yet.
    pub waiting: usize,
    /// When each device was last met, by key.
    pub met: HashMap<String, u64>,
}

/// A board the node syncs: its documents, shared with the store that holds them, and its folder.
#[derive(Clone)]
pub struct Shared {
    /// The board.
    pub board: Board,
    /// Its trace.
    pub trace: Trace,
    /// The folder they are kept in.
    pub folder: PathBuf,
    /// The notes folder of the board.
    pub notes: PathBuf,
}

/// The boards the node syncs, by board id.
pub type Boards = Arc<Mutex<HashMap<String, Shared>>>;

/// Who watches the boards.
pub type Watchers = Arc<Mutex<Vec<Sender<J>>>>;

/// What the node and its network both hold: the boards that sync, who watches them, and the folders to open again.
#[derive(Clone, Default)]
pub struct Shares {
    /// The boards that sync, by board id.
    pub boards: Boards,
    /// Who watches the boards.
    pub watchers: Watchers,
    /// Folders whose board the network replaced: the node opens them again.
    pub stale: Arc<Mutex<HashSet<PathBuf>>>,
}

/// What a meeting with another device reads and writes.
#[derive(Clone)]
struct Ours {
    person: Person,
    codes: Codes,
    name: String,
    key: String,
    env: Env,
    shares: Shares,
    poke: Arc<Notify>,
    seen: Arc<Mutex<Seen>>,
    /// Held by the round that runs: one at a time.
    rounds: Arc<tokio::sync::Mutex<()>>,
    /// What was last left on the server, by name: its hash.
    left: Arc<Mutex<HashMap<String, String>>>,
}

/// The endpoint of this device, listening for the devices of the person and syncing with them.
pub struct Net {
    rt: tokio::runtime::Runtime,
    ep: Endpoint,
    ours: Ours,
}

/// The server a device syncs through, as a setting of this device says it.
fn server(env: &Env, shares: &Shares) -> Option<String> {
    let home = env
        .data
        .join("cairn")
        .join("workspaces")
        .join(crate::workspace::HOME);
    let mut folders = vec![home];
    folders.extend(
        shares
            .boards
            .lock()
            .ok()?
            .values()
            .map(|s| s.folder.clone()),
    );
    folders.iter().find_map(|f| {
        let set = store::Local::read(f).ok()?.settings();
        set.get("sync.server").filter(|l| !l.is_empty()).cloned()
    })
}

fn failed(e: impl std::fmt::Display) -> Refusal {
    Refusal::new(Reason::NodeUnreachable, e.to_string())
}

/// The device key, from the keychain of the system or the folder CAIRN_KEYCHAIN names.
pub fn device_key(env: &Env) -> Result<DeviceKey, Refusal> {
    DeviceKey::of(&*crate::vault::keep(env), "device").map_err(failed)
}

/// The public key of a device, as the person document holds it.
pub fn key_hex(key: &DeviceKey) -> String {
    key.public().iter().map(|b| format!("{b:02x}")).collect()
}

fn spend(codes: &Codes, code: &[u8], now: u64) -> bool {
    let Ok(mut c) = codes.lock() else {
        return false;
    };
    c.retain(|_, until| *until > now);
    <[u8; 16]>::try_from(code).is_ok_and(|k| c.remove(&k).is_some())
}

fn hello(code: &[u8; 16], name: &str, at: &str) -> Vec<u8> {
    [&code[..], format!("{name}\n{at}").as_bytes()].concat()
}

fn read_hello(said: &[u8]) -> Option<(&[u8], String, String)> {
    let (code, rest) = said.split_at_checked(16)?;
    let (name, at) = std::str::from_utf8(rest).ok()?.split_once('\n')?;
    Some((code, name.into(), at.into()))
}

fn at(ep: &Endpoint) -> String {
    Ticket {
        addr: ep.addr(),
        code: [0; 16],
    }
    .link()
}

/// The notes to get from a device: the board, the path and the hash.
type Wants = Vec<(Shared, String, String)>;

/// Notes found or not, one after the other: a byte for found, then the length and the bytes.
fn packed(found: &[Option<Vec<u8>>]) -> Vec<u8> {
    let mut out = vec![];
    for f in found {
        out.push(u8::from(f.is_some()));
        let b = f.as_deref().unwrap_or_default();
        out.extend((b.len() as u64).to_be_bytes());
        out.extend(b);
    }
    out
}

/// The notes found, packed and sealed with the key of the group.
fn sealed(group: &cairn_crypto::Key, found: &[Option<Vec<u8>>]) -> Result<Vec<u8>, Refusal> {
    cairn_crypto::seal(group, &packed(found)).map_err(|e| failed(e.to_string()))
}

/// The notes another device of the group sent.
fn opened(group: &cairn_crypto::Key, b: &[u8]) -> Result<Vec<Option<Vec<u8>>>, Refusal> {
    let b = cairn_crypto::open(group, b).map_err(|_| Refusal::new(Reason::BadSignature, ""))?;
    Ok(unpacked(&b))
}

fn unpacked(mut b: &[u8]) -> Vec<Option<Vec<u8>>> {
    let mut out = vec![];
    while let Some((&found, rest)) = b.split_first() {
        let Some((len, rest)) = rest.split_first_chunk::<8>() else {
            break;
        };
        let Some((bytes, rest)) = rest.split_at_checked(u64::from_be_bytes(*len) as usize) else {
            break;
        };
        out.push((found == 1).then(|| bytes.to_vec()));
        b = rest;
    }
    out
}

fn lines(b: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(b)
        .lines()
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

impl Ours {
    fn ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self
            .shares
            .boards
            .lock()
            .map(|b| b.keys().cloned().collect())
            .unwrap_or_default();
        ids.sort();
        ids
    }

    fn known(&self, key: &str) -> bool {
        self.person.devices().get(key).is_some()
    }

    /// Gives the other device a block of numbers on each board both hold, when this device made the board.
    fn refill(&self, ids: &[String], them: &str) -> Result<(), Refusal> {
        let b = self.shares.boards.lock().map_err(failed)?;
        for s in ids.iter().filter_map(|id| b.get(id)) {
            for range in ["", "/objective", "/series"] {
                let (me, to) = (format!("{}{range}", self.name), format!("{them}{range}"));
                numbers::refill(&s.board, &me, &to)?;
            }
        }
        Ok(())
    }

    /// Holds each workspace of the person this device lacks, and forgets each one the person forgot; true when it made one.
    fn follow(&self) -> Result<bool, Refusal> {
        let file = self.env.data.join("cairn").join("device.toml");
        let mut b = self.shares.boards.lock().map_err(failed)?;
        let mut stale = self.shares.stale.lock().map_err(failed)?;
        let mut r = Registry::parse(&std::fs::read_to_string(&file).unwrap_or_default())?;
        let all = self.person.workspace_list();
        let (kept, held): (Vec<_>, Vec<_>) = all
            .into_iter()
            .partition(|h| self.person.kept(&h.0).is_some());
        for k in &kept {
            b.remove(&k.0);
        }
        let gone: Vec<String> = b
            .keys()
            .filter(|id| !held.iter().any(|h| &h.0 == *id) && !kept.iter().any(|k| &k.0 == *id))
            .cloned()
            .collect();
        for s in gone.iter().filter_map(|id| b.remove(id)) {
            if let Some(l) = r.list(&self.env).into_iter().find(|l| l.folder == s.folder)
                && r.forget(&l.name).is_err()
                && held.iter().any(|h| h.1 == l.name)
            {
                r.remove(&l.name);
            }
            stale.insert(s.folder);
        }
        let mut made = false;
        let left = r.left();
        let lacked: Vec<_> = held
            .iter()
            .filter(|h| !b.contains_key(&h.0) && !left.iter().any(|l| l.0 == h.0))
            .cloned()
            .collect();
        for (id, name, colour) in lacked {
            let mut local = name.clone();
            let mut folder = r.folder_of(&local, &self.env);
            let board_in = |folder: &std::path::Path| -> Result<Option<Board>, Refusal> {
                if crate::vault::open(folder, &*crate::vault::keep(&self.env)).is_err() {
                    return Ok(None);
                }
                match crate::vault::read(folder, &folder.join("board.loro")) {
                    Err(r) if r.reason == Reason::StoreUnreadable => Ok(None),
                    read => Ok(read?.and_then(|bytes| Board::load(&bytes, store::random()).ok())),
                }
            };
            let other = |t: &Option<Board>| {
                t.as_ref().is_some_and(|t| {
                    t.id(String::new).ok() != Some(id.clone()) && !t.task_ids().is_empty()
                })
            };
            let mut there = board_in(&folder)?;
            if other(&there) || b.values().any(|s| s.folder == folder) {
                local = format!("{name}-{}", id[id.len().saturating_sub(6)..].to_lowercase());
                folder = r.folder_of(&local, &self.env);
                there = board_in(&folder)?;
                if other(&there) {
                    continue;
                }
            }
            if crate::vault::open(&folder, &*crate::vault::keep(&self.env)).is_err() {
                continue;
            }
            let same = there.as_ref().and_then(|t| t.id(String::new).ok()) == Some(id.clone());
            if same && r.list(&self.env).iter().any(|l| l.name == local && l.here) {
                continue;
            }
            let (board, trace) = match (there, same) {
                (Some(board), true) => {
                    let trace = crate::vault::read(&folder, &folder.join("trace.loro"))
                        .ok()
                        .flatten()
                        .and_then(|bytes| Trace::load(&bytes, store::random()).ok());
                    (
                        board,
                        trace.map_or_else(|| Trace::new(store::random()), Ok)?,
                    )
                }
                _ => {
                    let board = Board::new(store::random())?;
                    board.id(|| id.clone())?;
                    (board, Trace::new(store::random())?)
                }
            };
            if !r.list(&self.env).iter().any(|l| l.name == local)
                && r.add(&local, None, None, Some(&colour)).is_err()
            {
                continue;
            }
            let stamp = format!("{}", store::now_ms());
            let notes = folder.join("notes");
            let found = std::fs::read_dir(&notes).is_ok_and(|mut d| d.next().is_some());
            if !same && found {
                let orphan = folder.join(format!("notes.orphan-{stamp}"));
                std::fs::rename(&notes, orphan).map_err(failed)?;
            }
            std::fs::create_dir_all(&notes).map_err(failed)?;
            for name in [store::BOARD, store::TRACE] {
                store::aside(&folder, name, &stamp)?;
            }
            store::save_board(&folder, &board, &trace)?;
            stale.insert(folder.clone());
            b.insert(
                id,
                Shared {
                    board,
                    trace,
                    folder,
                    notes,
                },
            );
            made = true;
        }
        for _ in 0..2 {
            for (id, name, _) in &held {
                let Some(s) = b.get(id) else { continue };
                let home = r.folder_of(HOME, &self.env);
                let local = r
                    .name_of(&s.folder, &self.env)
                    .or_else(|| (s.folder == home).then(|| HOME.to_string()));
                let taken = r.list(&self.env).iter().any(|l| l.name == *name)
                    || (name == HOME && b.values().any(|o| o.folder == home));
                if let Some(local) = local.filter(|l| l != name && !taken)
                    && r.rename(&local, name, &self.env).is_ok()
                {
                    stale.insert(s.folder.clone());
                }
            }
        }
        store::write(&file, r.to_string().as_bytes())?;
        Ok(made)
    }

    fn shared(&self, ids: &[String]) -> Result<Vec<Shared>, Refusal> {
        let b = self.shares.boards.lock().map_err(failed)?;
        Ok(ids.iter().filter_map(|id| b.get(id).cloned()).collect())
    }

    /// Brings the person document, the boards both hold and their notes to the same state, then keeps them; answers whether it made a workspace, and the notes to get.
    async fn sync(
        &self,
        c: &Connection,
        ids: &[String],
        dialed: bool,
    ) -> Result<(bool, Wants), Refusal> {
        let shared = self.shared(ids)?;
        for s in &shared {
            notes::follow(s)?;
        }
        let docs: Vec<(&Board, &Trace)> = shared.iter().map(|s| (&s.board, &s.trace)).collect();
        let group = crate::vault::group(&self.env)?;
        sync_with(
            c,
            &self.person,
            &docs,
            dialed,
            &device_key(&self.env)?,
            &group,
        )
        .await?;
        store::save_person(&self.env.data, &self.person)?;
        let mut wants = vec![];
        for s in &shared {
            for (path, hash) in notes::follow(s)? {
                wants.push((s.clone(), path, hash));
            }
            store::save_board(&s.folder, &s.board, &s.trace)?;
            let changed = json!({"changed": s.folder.display().to_string()});
            if let Ok(mut w) = self.shares.watchers.lock() {
                w.retain(|w| w.send(changed.clone()).is_ok());
            }
        }
        let made = self.follow()?;
        if made || (!dialed && !wants.is_empty()) {
            self.poke.notify_one();
        }
        Ok((made, wants))
    }

    /// Answers the notes the dialer asks for by hash, each found here or not.
    async fn give(&self, c: &Connection, ids: &[String]) -> Result<(), Refusal> {
        let (asked, send) = hear(c).await.map_err(failed)?;
        let shared = self.shared(ids)?;
        let found: Vec<Option<Vec<u8>>> = lines(&asked)
            .iter()
            .map(|h| notes::find(&shared, h))
            .collect();
        let group = crate::vault::group(&self.env)?;
        answer(send, &sealed(&group, &found)?).await.map_err(failed)
    }

    /// Notes a device met: it holds every change made here.
    fn saw(&self, key: &str) {
        if let Ok(mut s) = self.seen.lock() {
            s.met.insert(key.to_string(), now_ms());
            (s.answered, s.waiting) = (true, 0);
        }
    }

    async fn welcome(self, c: Connection, here: String) {
        let Ok((said, send)) = hear(&c).await else {
            return;
        };
        let them = c.remote_id().to_string();
        let hello =
            read_hello(&said).filter(|h| self.known(&them) || spend(&self.codes, h.0, now_ms()));
        let Some((_, theirs, there)) = hello else {
            if answer(send, b"").await.is_ok() {
                c.closed().await;
            }
            return;
        };
        let Ok(group) = crate::vault::group(&self.env) else {
            return;
        };
        let group: String = group.iter().map(|b| format!("{b:02x}")).collect();
        let made = crate::vault::group_at(&self.env);
        if self.person.hold_device(&them, &theirs, &there).is_err()
            || answer(
                send,
                format!("{}\n{here}\n{group}\n{made}", self.name).as_bytes(),
            )
            .await
            .is_err()
        {
            return;
        }
        let Ok((asked, send)) = hear(&c).await else {
            return;
        };
        let ours = self.ids();
        let both: Vec<String> = lines(&asked)
            .into_iter()
            .filter(|i| ours.contains(i))
            .collect();
        if self.refill(&both, &theirs).is_ok()
            && answer(send, both.join("\n").as_bytes()).await.is_ok()
            && self.sync(&c, &both, false).await.is_ok()
            && self.give(&c, &both).await.is_ok()
        {
            self.saw(&them);
            c.closed().await;
        }
        c.close(0u32.into(), b"done");
    }

    /// Dials a device, says the code, then syncs; answers the name it gives.
    async fn meet(
        &self,
        ep: &Endpoint,
        ticket: &Ticket,
        link: &str,
    ) -> Result<(String, bool), Refusal> {
        let c = ep
            .connect(ticket.addr.clone(), ALPN)
            .await
            .map_err(failed)?;
        let heard = ask(&c, &hello(&ticket.code, &self.name, &at(ep)))
            .await
            .map_err(failed)?;
        let heard = std::str::from_utf8(&heard).unwrap_or_default();
        let mut said = heard.splitn(4, '\n');
        let (Some(theirs), Some(there), Some(group)) = (said.next(), said.next(), said.next())
        else {
            return Err(Refusal::new(Reason::TicketSpent, link));
        };
        let made = said.next().and_then(|m| m.parse().ok()).unwrap_or(0);
        crate::vault::join_group(&self.env, group, made)?;
        self.person
            .hold_device(&c.remote_id().to_string(), theirs, there)?;
        let both = ask(&c, self.ids().join("\n").as_bytes())
            .await
            .map_err(failed)?;
        let both = lines(&both);
        self.refill(&both, theirs)?;
        let (made, wants) = self.sync(&c, &both, true).await?;
        let hashes: Vec<&str> = wants.iter().map(|w| w.2.as_str()).collect();
        let got = ask(&c, hashes.join("\n").as_bytes())
            .await
            .map_err(failed)?;
        let got = opened(&crate::vault::group(&self.env)?, &got)?;
        for ((s, path, hash), bytes) in wants.iter().zip(got) {
            if let Some(b) = bytes {
                notes::write(s, path, hash, &b)?;
            }
        }
        c.close(0u32.into(), b"done");
        self.saw(&c.remote_id().to_string());
        Ok((theirs.to_string(), made))
    }

    /// How long a device or the server may take to answer: CAIRN_PATIENCE_MS, or ten seconds.
    fn patience(&self) -> Duration {
        let ms = self
            .env
            .vars
            .get("CAIRN_PATIENCE_MS")
            .and_then(|v| v.parse().ok());
        ms.map_or(PATIENCE, Duration::from_millis)
    }

    /// The server this device syncs through, when one is set.
    fn server(&self) -> Option<String> {
        server(&self.env, &self.shares)
    }

    /// Leaves on the server what changed here, sealed, and takes what the other devices left.
    async fn anchor(&self, ep: &Endpoint, link: &str) -> Result<(), Refusal> {
        let t = Ticket::read(link).map_err(failed)?;
        let c = ep
            .connect(t.addr, cairn_net::ANCHOR)
            .await
            .map_err(failed)?;
        let group = crate::vault::group(&self.env)?;
        let key = device_key(&self.env)?;
        let seal =
            |b: &[u8]| cairn_crypto::seal(&group, &[&key.sign(b)[..], b].concat()).map_err(failed);
        let got = crate::anchor::answered(&ask(&c, crate::anchor::GET).await.map_err(failed)?)?;
        let opened = |device: &str, sealed: &[u8]| -> Option<Vec<u8>> {
            let signed = cairn_crypto::open(&group, sealed).ok()?;
            let (sig, plain) = signed.split_at_checked(64)?;
            let public: [u8; 32] = crate::vault::unhex(device).try_into().ok()?;
            cairn_crypto::signed(&public, plain, &sig.try_into().ok()?).then(|| plain.to_vec())
        };
        for (device, _, b) in got.iter().filter(|g| g.1 == "person") {
            if let Some(plain) = opened(device, b) {
                self.person.apply(&plain)?;
            }
        }
        let known = self.person.devices();
        let got: Vec<_> = got
            .into_iter()
            .filter(|g| known.get(&g.0).is_some())
            .collect();
        store::save_person(&self.env.data, &self.person)?;
        self.follow()?;
        let shared: Vec<Shared> = self
            .shares
            .boards
            .lock()
            .map_err(failed)?
            .values()
            .cloned()
            .collect();
        for s in &shared {
            let id = s.board.id(String::new)?;
            for (device, name, b) in &got {
                let plain = opened(device, b);
                match (
                    name.strip_prefix("board/"),
                    name.strip_prefix("trace/"),
                    plain,
                ) {
                    (Some(i), _, Some(p)) if i == id => s.board.apply(&p)?,
                    (_, Some(i), Some(p)) if i == id => s.trace.apply(&p)?,
                    _ => {}
                }
            }
            for (path, hash) in notes::follow(s)? {
                let note = got.iter().find(|g| g.1 == format!("note/{hash}"));
                if let Some(plain) = note.and_then(|(d, _, b)| opened(d, b)) {
                    notes::write(s, &path, &hash, &plain)?;
                }
            }
            store::save_board(&s.folder, &s.board, &s.trace)?;
            let changed = json!({"changed": s.folder.display().to_string()});
            if let Ok(mut w) = self.shares.watchers.lock() {
                w.retain(|w| w.send(changed.clone()).is_ok());
            }
        }
        let mut out = vec![("person".to_string(), self.person.snapshot()?)];
        for s in &shared {
            let id = s.board.id(String::new)?;
            out.push((format!("board/{id}"), s.board.snapshot()?));
            out.push((format!("trace/{id}"), s.trace.snapshot()?));
            for hash in s.board.notes().into_values() {
                if let Some(b) = notes::find(std::slice::from_ref(s), &hash) {
                    out.push((format!("note/{hash}"), b));
                }
            }
        }
        for (name, plain) in out {
            let sum = store::sum(&plain);
            if self.left.lock().map_err(failed)?.get(&name) == Some(&sum) {
                continue;
            }
            let said = ask(&c, &crate::anchor::put(&name, &seal(&plain)?))
                .await
                .map_err(failed)?;
            crate::anchor::answered(&said)?;
            self.left.lock().map_err(failed)?.insert(name, sum);
        }
        if let Some(sealing) = self.person.sealing() {
            let name = format!("recovery/{sealing}");
            if !self.left.lock().map_err(failed)?.contains_key(&name) {
                let public: [u8; 32] = crate::vault::unhex(&sealing)
                    .try_into()
                    .map_err(|_| failed("recovery"))?;
                let sealed = cairn_crypto::by_recovery(&group, &public).map_err(failed)?;
                crate::anchor::answered(
                    &ask(&c, &crate::anchor::put(&name, &sealed))
                        .await
                        .map_err(failed)?,
                )?;
                self.left
                    .lock()
                    .map_err(failed)?
                    .insert(name, String::new());
            }
        }
        c.close(0u32.into(), b"done");
        Ok(())
    }

    /// Syncs with each other device of the person, one round at a time.
    async fn round(&self, ep: &Endpoint) -> usize {
        let _one = self.rounds.lock().await;
        self.meet_all(ep).await
    }

    /// Syncs with each other device of the person; one that does not answer waits for the next round.
    async fn meet_all(&self, ep: &Endpoint) -> usize {
        let mut met = 0;
        let mut made = false;
        for d in self.person.device_list() {
            let Ok(t) = Ticket::read(&d.at) else { continue };
            if d.key == self.key {
                continue;
            }
            let meeting = tokio::time::timeout(self.patience(), self.meet(ep, &t, &d.at)).await;
            if let Ok(Ok((_, m))) = meeting {
                met += 1;
                made |= m;
            }
        }
        if let Some(link) = self.server() {
            let kept = tokio::time::timeout(self.patience(), self.anchor(ep, &link)).await;
            met += usize::from(matches!(kept, Ok(Ok(()))));
        }
        if let Ok(mut s) = self.seen.lock() {
            s.answered = met > 0;
        }
        if made {
            Box::pin(self.meet_all(ep)).await;
        }
        met
    }
}

impl Net {
    /// Binds the endpoint of this device, listens for the devices of the person and syncs with them.
    pub fn start(env: &Env, person: &Person, shares: Shares) -> Result<Net, Refusal> {
        let key = device_key(env)?;
        let relays = match env.vars.get("CAIRN_RELAYS").map(String::as_str) {
            Some("off") => Relays::Off,
            _ => server(env, &shares)
                .and_then(|l| {
                    Ticket::read(&l)
                        .ok()?
                        .addr
                        .relay_urls()
                        .next()
                        .map(|u| u.to_string())
                })
                .map_or(Relays::Public, Relays::Own),
        };
        let rt = tokio::runtime::Runtime::new().map_err(failed)?;
        let ep = rt.block_on(async {
            let ep = bind(key.secret(), relays.clone()).await.map_err(failed)?;
            if relays != Relays::Off {
                let _ = tokio::time::timeout(Duration::from_secs(5), ep.online()).await;
            }
            Ok::<_, Refusal>(ep)
        })?;
        let name = store::device_named(&env.vars);
        let key = key_hex(&key);
        person.hold_device(&key, &name, &at(&ep))?;
        let net = Net {
            rt,
            ep,
            ours: Ours {
                person: person.clone(),
                codes: Codes::default(),
                name,
                key,
                env: env.clone(),
                shares,
                poke: Arc::new(Notify::new()),
                seen: Arc::default(),
                rounds: Arc::default(),
                left: Arc::default(),
            },
        };
        net.listen();
        Ok(net)
    }

    fn listen(&self) {
        let (ep, ours) = (self.ep.clone(), self.ours.clone());
        self.rt.spawn(async move {
            while let Some(incoming) = ep.accept().await {
                let Ok(c) = incoming.await else { continue };
                tokio::spawn(ours.clone().welcome(c, at(&ep)));
            }
        });
        let (ep, ours) = (self.ep.clone(), self.ours.clone());
        let poke = ours.poke.clone();
        self.rt.spawn(async move {
            loop {
                ours.round(&ep).await;
                tokio::select! {
                    () = poke.notified() => {}
                    () = tokio::time::sleep(EVERY) => {}
                }
            }
        });
        let (boards, poke) = (self.ours.shares.boards.clone(), self.ours.poke.clone());
        self.rt.spawn(async move {
            let mut look = notes::Look::default();
            loop {
                tokio::time::sleep(LOOK).await;
                let mut folders: Vec<PathBuf> = boards
                    .lock()
                    .map(|b| b.values().map(|s| s.notes.clone()).collect())
                    .unwrap_or_default();
                folders.sort();
                let now: Vec<_> = folders.iter().map(|f| notes::stamps(f)).collect();
                if look.settled(now) {
                    poke.notify_one();
                }
            }
        });
    }

    /// Asks for a sync soon: something changed here.
    pub fn poke(&self) {
        if let Ok(mut s) = self.ours.seen.lock() {
            s.waiting += 1;
        }
        self.ours.poke.notify_one();
    }

    /// What the network saw.
    pub fn seen(&self) -> Seen {
        self.ours.seen.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Syncs with each other device of the person now; answers how many answered.
    pub fn sync_now(&self) -> usize {
        self.rt.block_on(self.ours.round(&self.ep))
    }

    /// A ticket that works once, for ten minutes from now.
    pub fn pair(&self, now: u64) -> Result<Ticket, Refusal> {
        let mut code = [0u8; 16];
        for half in code.chunks_mut(8) {
            half.copy_from_slice(&store::random().to_le_bytes());
        }
        self.ours
            .codes
            .lock()
            .map_err(failed)?
            .insert(code, now + TICKET_MS);
        Ok(Ticket {
            addr: self.ep.addr(),
            code,
        })
    }

    /// Takes the key of the group the recovery words open on the server, then gets every workspace from it.
    pub fn recover(&self, words: &cairn_crypto::PersonKey) -> Result<(), Refusal> {
        let link = self
            .ours
            .server()
            .ok_or_else(|| Refusal::new(Reason::NoServer, ""))?;
        let t = Ticket::read(&link).map_err(failed)?;
        self.rt.block_on(async {
            let c = self
                .ep
                .connect(t.addr, cairn_net::ANCHOR)
                .await
                .map_err(failed)?;
            let got = ask(&c, crate::anchor::GET).await.map_err(failed);
            c.close(0u32.into(), b"done");
            let sealing: String = words.sealing().iter().map(|b| format!("{b:02x}")).collect();
            let group = crate::anchor::answered(&got?)?
                .into_iter()
                .filter(|g| g.1 == format!("recovery/{sealing}"))
                .find_map(|g| words.unseal(&g.2).ok())
                .ok_or_else(|| Refusal::new(Reason::OtherWords, ""))?;
            let group: String = group.iter().map(|b| format!("{b:02x}")).collect();
            crate::vault::join_group(&self.ours.env, &group, 0)?;
            self.ours.round(&self.ep).await;
            Ok(())
        })
    }

    /// Joins the person of the device that made the ticket; answers that device's name.
    pub fn join(&self, link: &str) -> Result<String, Refusal> {
        let t = Ticket::read(link).map_err(|e| Refusal::new(Reason::NotATicket, e.to_string()))?;
        self.rt.block_on(async {
            let (name, made) = self.ours.meet(&self.ep, &t, link).await?;
            if made {
                self.ours.round(&self.ep).await;
            }
            Ok(name)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_leave_sealed_and_only_the_group_opens_them() {
        let found = vec![Some(b"a private note".to_vec()), None];
        let out = sealed(&[7; 32], &found).unwrap();
        assert!(!out.windows(7).any(|w| w == b"private"));
        assert_eq!(opened(&[7; 32], &out).unwrap(), found);
        assert!(opened(&[8; 32], &out).is_err());
    }

    #[test]
    fn a_code_works_once_and_only_before_it_expires() {
        let codes = Codes::default();
        codes.lock().unwrap().insert([1; 16], 1_000);
        codes.lock().unwrap().insert([2; 16], 1_000);
        assert!(!spend(&codes, &[1; 16], 1_000));
        assert!(!spend(&codes, &[2; 16], 1_000));
        codes.lock().unwrap().insert([3; 16], 1_000);
        assert!(spend(&codes, &[3; 16], 999));
        assert!(!spend(&codes, &[3; 16], 999));
        assert!(!spend(&codes, b"short", 0));
        assert_eq!(read_hello(b"short"), None);
    }
}
