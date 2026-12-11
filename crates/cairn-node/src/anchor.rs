//! The anchor: a server that keeps the sealed documents of two devices, for when they are not on together.

use cairn_core::refusal::{Reason, Refusal};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

/// The most devices an anchor serves.
pub const DEVICES: usize = 2;

/// A sealed document a device left: its device, its name and its bytes.
pub type Left = (String, String, Vec<u8>);

/// What an anchor keeps, in its folder.
pub struct Anchor {
    dir: PathBuf,
    cap: u64,
    per_minute: u32,
    asked: Mutex<BTreeMap<String, (u64, u32)>>,
}

fn failed(e: impl std::fmt::Display) -> Refusal {
    Refusal::new(Reason::NotWritten, e.to_string())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

impl Anchor {
    /// An anchor in this folder, keeping at most `cap` bytes and `per_minute` requests of a device a minute.
    pub fn new(dir: PathBuf, cap: u64, per_minute: u32) -> Anchor {
        Anchor {
            dir,
            cap,
            per_minute,
            asked: Mutex::default(),
        }
    }

    fn admitted(&self) -> Vec<String> {
        fs::read_to_string(self.dir.join("devices"))
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }

    /// Lets a device in: one known, or a new one while there is room; counts its request.
    fn admit(&self, device: &str, now_ms: u64) -> Result<(), Refusal> {
        let mut known = self.admitted();
        if !known.iter().any(|d| d == device) {
            if known.len() >= DEVICES {
                return Err(Refusal::new(Reason::AnchorFull, "devices"));
            }
            known.push(device.to_string());
            fs::create_dir_all(&self.dir).map_err(failed)?;
            crate::store::write(&self.dir.join("devices"), known.join("\n").as_bytes())?;
        }
        let mut asked = self.asked.lock().map_err(failed)?;
        let (minute, n) = asked
            .entry(device.to_string())
            .or_insert((now_ms / 60_000, 0));
        if *minute != now_ms / 60_000 {
            (*minute, *n) = (now_ms / 60_000, 0);
        }
        *n += 1;
        match *n > self.per_minute {
            true => Err(Refusal::new(Reason::AnchorBusy, device)),
            false => Ok(()),
        }
    }

    fn used(&self) -> u64 {
        self.admitted()
            .iter()
            .filter_map(|d| fs::read_dir(self.dir.join(d)).ok())
            .flatten()
            .flatten()
            .filter_map(|e| e.metadata().ok())
            .map(|m| m.len())
            .sum()
    }

    /// Keeps what a device left under a name, in place of what it left there before.
    pub fn put(&self, device: &str, name: &str, bytes: &[u8], now_ms: u64) -> Result<(), Refusal> {
        self.admit(device, now_ms)?;
        let at = self.dir.join(device).join(hex(name.as_bytes()));
        let before = fs::metadata(&at).map_or(0, |m| m.len());
        if self.used() - before + bytes.len() as u64 > self.cap {
            return Err(Refusal::new(Reason::AnchorFull, "storage"));
        }
        fs::create_dir_all(self.dir.join(device)).map_err(failed)?;
        crate::store::write(&at, bytes)
    }

    /// What the other devices left.
    pub fn get(&self, device: &str, now_ms: u64) -> Result<Vec<Left>, Refusal> {
        self.admit(device, now_ms)?;
        let mut out = vec![];
        for d in self.admitted().into_iter().filter(|d| d != device) {
            for e in fs::read_dir(self.dir.join(&d))
                .into_iter()
                .flatten()
                .flatten()
            {
                let name = e.file_name().to_string_lossy().to_string();
                let name = (0..name.len() / 2)
                    .filter_map(|i| u8::from_str_radix(name.get(2 * i..2 * i + 2)?, 16).ok())
                    .collect::<Vec<u8>>();
                if let (Ok(name), Ok(bytes)) = (String::from_utf8(name), fs::read(e.path())) {
                    out.push((d.clone(), name, bytes));
                }
            }
        }
        Ok(out)
    }

    /// Frees the room of a device the person no longer has.
    pub fn forget(&self, device: &str) -> Result<(), Refusal> {
        let known: Vec<String> = self
            .admitted()
            .into_iter()
            .filter(|d| d != device)
            .collect();
        fs::create_dir_all(&self.dir).map_err(failed)?;
        crate::store::write(&self.dir.join("devices"), known.join("\n").as_bytes())?;
        let _ = fs::remove_dir_all(self.dir.join(device));
        Ok(())
    }
}

fn framed(b: &[u8]) -> Vec<u8> {
    [&(b.len() as u64).to_be_bytes()[..], b].concat()
}

fn unframed(b: &mut &[u8]) -> Option<Vec<u8>> {
    let (len, rest) = b.split_first_chunk::<8>()?;
    let (got, rest) = rest.split_at_checked(u64::from_be_bytes(*len) as usize)?;
    *b = rest;
    Some(got.to_vec())
}

/// Asks the anchor to keep these bytes under a name.
pub(crate) fn put(name: &str, bytes: &[u8]) -> Vec<u8> {
    [&b"P"[..], &framed(name.as_bytes()), bytes].concat()
}

/// Asks the anchor for what the other devices left.
pub(crate) const GET: &[u8] = b"G";

impl Anchor {
    /// The answer to what a device asked: a zero then what it gets, or a one then the reason it is refused.
    pub fn answer(&self, device: &str, asked: &[u8], now_ms: u64) -> Vec<u8> {
        let done = match asked.split_first() {
            Some((b'P', mut rest)) => unframed(&mut rest)
                .and_then(|n| String::from_utf8(n).ok())
                .ok_or_else(|| Refusal::new(Reason::NotUnderstood, "put"))
                .and_then(|name| self.put(device, &name, rest, now_ms))
                .map(|()| vec![]),
            Some((b'G', _)) => self.get(device, now_ms).map(|left| {
                left.iter()
                    .flat_map(|(d, n, b)| {
                        [framed(d.as_bytes()), framed(n.as_bytes()), framed(b)].concat()
                    })
                    .collect()
            }),
            _ => Err(Refusal::new(Reason::NotUnderstood, "anchor")),
        };
        match done {
            Ok(b) => [&[0u8][..], &b].concat(),
            Err(r) => [&[1u8][..], r.reason.to_string().as_bytes()].concat(),
        }
    }
}

/// An anchor on the network.
pub struct Server {
    rt: tokio::runtime::Runtime,
    ep: cairn_net::Endpoint,
}

impl Server {
    /// Binds the anchor with its key, and answers the devices that dial it.
    pub fn start(
        anchor: Anchor,
        secret: [u8; 32],
        relays: cairn_net::Relays,
        port: Option<u16>,
    ) -> Result<Server, Refusal> {
        let rt = tokio::runtime::Runtime::new().map_err(failed)?;
        let ep = rt
            .block_on(cairn_net::bind_for(secret, relays, cairn_net::ANCHOR, port))
            .map_err(|e| Refusal::new(Reason::NodeUnreachable, e.to_string()))?;
        let (on, anchor) = (ep.clone(), std::sync::Arc::new(anchor));
        rt.spawn(async move {
            while let Some(incoming) = on.accept().await {
                let anchor = anchor.clone();
                tokio::spawn(async move {
                    let Ok(c) = incoming.await else { return };
                    let device = c.remote_id().to_string();
                    while let Ok((asked, send)) = cairn_net::hear(&c).await {
                        let said = anchor.answer(&device, &asked, crate::store::now_ms());
                        if cairn_net::answer(send, &said).await.is_err() {
                            break;
                        }
                    }
                });
            }
        });
        Ok(Server { rt, ep })
    }

    /// The link the devices are given to reach it, at the public address given when there is one.
    pub fn link_at(&self, public: Option<std::net::SocketAddr>) -> String {
        let mut addr = self.ep.addr();
        if let Some(at) = public {
            addr = addr.with_ip_addr(at);
        }
        cairn_net::Ticket {
            addr,
            code: [0; 16],
        }
        .link()
    }

    /// The link the devices are given to reach it.
    pub fn link(&self) -> String {
        self.link_at(None)
    }

    /// Answers until the process ends.
    pub fn wait(&self) {
        self.rt.block_on(std::future::pending::<()>());
    }
}

/// Runs the anchor of this person's server and tells the link to give the devices, or frees the room of a device given.
pub fn run(forget: Option<String>, ready: &dyn Fn(&str)) -> Result<(), Refusal> {
    let env = crate::places::Env::of_system();
    let var = |k: &str| env.vars.get(k).filter(|v| !v.is_empty()).cloned();
    let number = |k: &str, or: u64| var(k).and_then(|v| v.parse().ok()).unwrap_or(or);
    let anchor = Anchor::new(
        env.data.join("cairn").join("anchor"),
        number("CAIRN_ANCHOR_BYTES", 1 << 30),
        number("CAIRN_ANCHOR_RATE", 120) as u32,
    );
    if let Some(device) = forget {
        return anchor.forget(&device);
    }
    let relays = var("CAIRN_RELAY_URL").map_or(cairn_net::Relays::Off, cairn_net::Relays::Own);
    let port = number("CAIRN_ANCHOR_PORT", 4919) as u16;
    let key = cairn_crypto::DeviceKey::of(&*crate::vault::keep(&env), "anchor")
        .map_err(|e| Refusal::new(Reason::StoreUnusable, e.to_string()))?;
    let server = Server::start(anchor, key.secret(), relays, Some(port))?;
    ready(&server.link_at(var("CAIRN_ANCHOR_ADDR").and_then(|a| a.parse().ok())));
    server.wait();
    Ok(())
}

/// What the anchor answered: what it gave, or why it refused.
pub(crate) fn answered(b: &[u8]) -> Result<Vec<Left>, Refusal> {
    match b.split_first() {
        Some((0, mut rest)) => {
            let mut out = vec![];
            while let (Some(d), Some(n), Some(b)) = (
                unframed(&mut rest),
                unframed(&mut rest),
                unframed(&mut rest),
            ) {
                out.push((
                    String::from_utf8_lossy(&d).into(),
                    String::from_utf8_lossy(&n).into(),
                    b,
                ));
            }
            Ok(out)
        }
        Some((_, why)) => {
            let why = String::from_utf8_lossy(why);
            let reason = Reason::ALL.iter().find(|r| r.to_string() == why).copied();
            Err(Refusal::new(reason.unwrap_or(Reason::NodeUnreachable), why))
        }
        None => Err(Refusal::new(Reason::NodeUnreachable, "anchor")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_anchor_keeps_two_devices_within_its_room_and_rate() {
        let dir = tempfile::tempdir().unwrap();
        let a = Anchor::new(dir.path().to_path_buf(), 10, 3);
        let reason = |r: Result<(), Refusal>| r.unwrap_err().reason;
        a.put("laptop", "board/1", b"sealed", 0).unwrap();
        a.put("laptop", "board/1", b"sealed2", 0).unwrap();
        assert_eq!(
            a.get("phone", 0).unwrap(),
            [("laptop".into(), "board/1".into(), b"sealed2".to_vec())]
        );
        assert!(a.get("laptop", 0).unwrap().is_empty());
        assert_eq!(reason(a.put("tablet", "x", b"", 0)), Reason::AnchorFull);
        assert_eq!(
            reason(a.put("phone", "big", b"too long", 0)),
            Reason::AnchorFull
        );
        assert_eq!(reason(a.put("laptop", "x", b"", 0)), Reason::AnchorBusy);
        a.put("laptop", "x", b"", 60_000).unwrap();
        a.forget("laptop").unwrap();
        a.put("tablet", "x", b"", 0).unwrap();
        assert!(a.get("tablet", 0).unwrap().is_empty());
    }

    #[test]
    fn an_anchor_answers_what_it_is_asked_over_the_wire() {
        let dir = tempfile::tempdir().unwrap();
        let a = Anchor::new(dir.path().join("new"), 100, 10);
        a.forget("never-seen").unwrap();
        assert_eq!(
            answered(&a.answer("laptop", &put("person", b"sealed"), 0)).unwrap(),
            []
        );
        let got = answered(&a.answer("phone", GET, 0)).unwrap();
        assert_eq!(
            got,
            [("laptop".into(), "person".into(), b"sealed".to_vec())]
        );
        a.answer("tablet", GET, 0);
        let refused = answered(&a.answer("tablet", GET, 0)).unwrap_err();
        assert_eq!(refused.reason, Reason::AnchorFull);
    }
}
