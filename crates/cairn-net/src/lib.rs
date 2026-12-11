//! The network of cairn: a device dials another by its key, not by an address.

use iroh::SecretKey;
pub use iroh::endpoint::Connection;
use iroh::endpoint::{RecvStream, RelayMode, SendStream, presets};
pub use iroh::{Endpoint, EndpointAddr, EndpointId, TransportAddr};

/// The protocol two devices of cairn speak.
pub const ALPN: &[u8] = b"cairn/sync/1";

/// The protocol a device speaks to an anchor.
pub const ANCHOR: &[u8] = b"cairn/anchor/1";

/// Which relays carry what a direct path cannot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Relays {
    /// None: only direct paths.
    Off,
    /// The public relays of n0.
    Public,
    /// The relay at this address, the person's own.
    Own(String),
}

/// Why the endpoint did not start.
#[derive(Debug, thiserror::Error)]
#[error("endpoint: {0}")]
pub struct NetError(String);

/// The endpoint of this device, dialed by the public half of its key.
pub async fn bind(secret: [u8; 32], relays: Relays) -> Result<Endpoint, NetError> {
    bind_for(secret, relays, ALPN, None).await
}

/// An endpoint that answers one protocol, on a port of its own when one is given.
pub async fn bind_for(
    secret: [u8; 32],
    relays: Relays,
    alpn: &[u8],
    port: Option<u16>,
) -> Result<Endpoint, NetError> {
    let mode = match &relays {
        Relays::Off => RelayMode::Disabled,
        Relays::Public => RelayMode::Default,
        Relays::Own(url) => RelayMode::Custom(iroh::RelayMap::from(
            url.parse::<iroh::RelayUrl>().map_err(lost)?,
        )),
    };
    let mut b = Endpoint::builder(presets::Minimal)
        .secret_key(SecretKey::from_bytes(&secret))
        .alpns(vec![alpn.to_vec()])
        .relay_mode(mode);
    if let Some(port) = port {
        b = b
            .bind_addr(std::net::SocketAddr::from(([0, 0, 0, 0], port)))
            .map_err(lost)?;
    }
    let b = match relays {
        Relays::Off => b.clear_address_lookup(),
        _ => b,
    };
    b.bind().await.map_err(lost)
}

/// A document two devices bring to the same state.
pub trait Replica: Send {
    /// What this side holds, as the other side reads it.
    fn version(&self) -> Vec<u8>;
    /// What a side at this version does not hold.
    fn missing(&self, theirs: &[u8]) -> Result<Vec<u8>, String>;
    /// Takes in what the other side sent.
    fn apply(&mut self, updates: &[u8]) -> Result<(), String>;
}

fn lost(e: impl std::fmt::Display) -> NetError {
    NetError(e.to_string())
}

async fn send_all(send: &mut SendStream, frames: &[Vec<u8>]) -> Result<(), NetError> {
    for f in frames {
        send.write_all(&(f.len() as u64).to_be_bytes())
            .await
            .map_err(lost)?;
        send.write_all(f).await.map_err(lost)?;
    }
    Ok(())
}

async fn read_all(recv: &mut RecvStream, n: usize) -> Result<Vec<Vec<u8>>, NetError> {
    let mut frames = Vec::with_capacity(n);
    for _ in 0..n {
        let mut len = [0u8; 8];
        recv.read_exact(&mut len).await.map_err(lost)?;
        let mut f = vec![0u8; u64::from_be_bytes(len) as usize];
        recv.read_exact(&mut f).await.map_err(lost)?;
        frames.push(f);
    }
    Ok(frames)
}

/// Brings each replica to the state of the other side's: the versions first, then what each lacks.
/// The side that dialed opens the stream; the side that accepted waits until the dialer holds what it sent. An interrupted sync applies nothing; the next one starts again.
pub async fn sync(
    c: &Connection,
    replicas: &mut [&mut dyn Replica],
    dialed: bool,
) -> Result<(), NetError> {
    let (mut send, mut recv) = match dialed {
        true => c.open_bi().await.map_err(lost)?,
        false => c.accept_bi().await.map_err(lost)?,
    };
    let n = replicas.len();
    let ours: Vec<Vec<u8>> = replicas.iter().map(|r| r.version()).collect();
    let (sent, theirs) = tokio::join!(send_all(&mut send, &ours), read_all(&mut recv, n));
    sent?;
    let theirs = theirs?;
    let missing = replicas
        .iter()
        .zip(&theirs)
        .map(|(r, v)| r.missing(v).map_err(NetError))
        .collect::<Result<Vec<_>, _>>()?;
    let (sent, updates) = tokio::join!(send_all(&mut send, &missing), read_all(&mut recv, n));
    sent?;
    let updates = updates?;
    send.finish().map_err(lost)?;
    match dialed {
        true => {}
        false => drop(send.stopped().await.map_err(lost)?),
    }
    for (r, u) in replicas.iter_mut().zip(&updates) {
        r.apply(u).map_err(NetError)?;
    }
    Ok(())
}

/// What a new device needs to join: where to dial, and a code used once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    /// The device that made the ticket, and where it listens.
    pub addr: EndpointAddr,
    /// The code the new device says back.
    pub code: [u8; 16],
}

const JOIN: &str = "cairn://join/";

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

impl Ticket {
    /// The ticket as a link a person copies or scans.
    pub fn link(&self) -> String {
        let mut l = format!("{JOIN}{}?c={}", self.addr.id, hex(&self.code));
        for a in &self.addr.addrs {
            match a {
                TransportAddr::Relay(r) => l.push_str(&format!("&r={r}")),
                TransportAddr::Ip(ip) => l.push_str(&format!("&a={ip}")),
                _ => {}
            }
        }
        l
    }

    /// Reads a link back into a ticket.
    pub fn read(link: &str) -> Result<Ticket, NetError> {
        let bad = || NetError(format!("not a cairn link: {link}"));
        let (id, query) = link
            .trim()
            .strip_prefix(JOIN)
            .and_then(|r| r.split_once('?'))
            .ok_or_else(bad)?;
        let id: EndpointId = id.parse().map_err(|_| bad())?;
        let mut code = None;
        let mut addrs = Vec::new();
        for pair in query.split('&') {
            match pair.split_once('=').ok_or_else(bad)? {
                ("c", c) if c.len() == 32 => {
                    let mut b = [0u8; 16];
                    for (i, x) in b.iter_mut().enumerate() {
                        *x = u8::from_str_radix(&c[2 * i..2 * i + 2], 16).map_err(|_| bad())?;
                    }
                    code = Some(b);
                }
                ("r", r) => addrs.push(TransportAddr::Relay(r.parse().map_err(|_| bad())?)),
                ("a", a) => addrs.push(TransportAddr::Ip(a.parse().map_err(|_| bad())?)),
                _ => return Err(bad()),
            }
        }
        Ok(Ticket {
            addr: EndpointAddr::from_parts(id, addrs),
            code: code.ok_or_else(bad)?,
        })
    }
}

/// Says one word on a new stream and waits for the one answered.
pub async fn ask(c: &Connection, said: &[u8]) -> Result<Vec<u8>, NetError> {
    let (mut send, mut recv) = c.open_bi().await.map_err(lost)?;
    send_all(&mut send, &[said.to_vec()]).await?;
    send.finish().map_err(lost)?;
    let mut heard = read_all(&mut recv, 1).await?;
    heard.pop().ok_or_else(|| NetError("no answer".into()))
}

/// Waits for the word the dialer says, and gives the stream to answer on.
pub async fn hear(c: &Connection) -> Result<(Vec<u8>, SendStream), NetError> {
    let (send, mut recv) = c.accept_bi().await.map_err(lost)?;
    let mut heard = read_all(&mut recv, 1).await?;
    let said = heard.pop().ok_or_else(|| NetError("nothing said".into()))?;
    Ok((said, send))
}

/// Answers the word heard.
pub async fn answer(mut send: SendStream, word: &[u8]) -> Result<(), NetError> {
    send_all(&mut send, &[word.to_vec()]).await?;
    send.finish().map_err(lost)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[derive(Default)]
    struct Words(BTreeSet<String>);

    impl Replica for Words {
        fn version(&self) -> Vec<u8> {
            self.0
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
                .into_bytes()
        }
        fn missing(&self, theirs: &[u8]) -> Result<Vec<u8>, String> {
            let theirs: BTreeSet<&str> = std::str::from_utf8(theirs)
                .map_err(|e| e.to_string())?
                .lines()
                .collect();
            Ok(self
                .0
                .iter()
                .filter(|w| !theirs.contains(w.as_str()))
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
                .into_bytes())
        }
        fn apply(&mut self, updates: &[u8]) -> Result<(), String> {
            let said = std::str::from_utf8(updates).map_err(|e| e.to_string())?;
            self.0
                .extend(said.lines().filter(|l| !l.is_empty()).map(String::from));
            Ok(())
        }
    }

    fn words(w: &[&str]) -> Words {
        Words(w.iter().map(|x| x.to_string()).collect())
    }

    #[tokio::test]
    async fn a_sync_cut_short_applies_nothing_and_the_next_one_ends_it() {
        let a = bind([3; 32], Relays::Off).await.unwrap();
        let b = bind([4; 32], Relays::Off).await.unwrap();
        let cut = tokio::spawn({
            let b = b.clone();
            async move {
                let c = b.accept().await.unwrap().await.unwrap();
                let (_send, mut recv) = c.accept_bi().await.unwrap();
                let mut first = [0u8; 8];
                recv.read_exact(&mut first).await.unwrap();
                c.close(1u32.into(), b"gone");
            }
        });
        let mut ours = words(&["from a"]);
        let c = a.connect(b.addr(), ALPN).await.unwrap();
        assert!(sync(&c, &mut [&mut ours], true).await.is_err());
        cut.await.unwrap();
        assert_eq!(ours.0.len(), 1);

        let answered = tokio::spawn({
            let b = b.clone();
            async move {
                let mut theirs = words(&["from b"]);
                let c = b.accept().await.unwrap().await.unwrap();
                sync(&c, &mut [&mut theirs], false).await.unwrap();
                c.close(0u32.into(), b"done");
            }
        });
        let c = a.connect(b.addr(), ALPN).await.unwrap();
        sync(&c, &mut [&mut ours], true).await.unwrap();
        answered.await.unwrap();
        assert_eq!(ours.0.len(), 2);
        a.close().await;
        b.close().await;
    }

    #[tokio::test]
    async fn two_devices_end_with_what_each_was_missing() {
        let a = bind([1; 32], Relays::Off).await.unwrap();
        let b = bind([2; 32], Relays::Off).await.unwrap();
        let mut theirs = (words(&["shared", "from b"]), words(&["b's trace"]));
        let answered = tokio::spawn({
            let b = b.clone();
            async move {
                let c = b.accept().await.unwrap().await.unwrap();
                sync(&c, &mut [&mut theirs.0, &mut theirs.1], false)
                    .await
                    .unwrap();
                c.close(0u32.into(), b"done");
                theirs
            }
        });
        let mut ours = (words(&["shared", "from a"]), words(&[]));
        let c = a.connect(b.addr(), ALPN).await.unwrap();
        sync(&c, &mut [&mut ours.0, &mut ours.1], true)
            .await
            .unwrap();
        let theirs = answered.await.unwrap();
        assert_eq!(ours.0.0, theirs.0.0);
        assert_eq!(ours.0.0.len(), 3);
        assert_eq!(ours.1.0, theirs.1.0);
        a.close().await;
        b.close().await;
    }

    #[tokio::test]
    async fn a_device_dials_another_by_its_key() {
        let a = bind([1; 32], Relays::Off).await.unwrap();
        let b = bind([2; 32], Relays::Off).await.unwrap();
        let heard = tokio::spawn({
            let b = b.clone();
            async move {
                let c = b.accept().await.unwrap().await.unwrap();
                let (mut send, mut recv) = c.accept_bi().await.unwrap();
                let got = recv.read_to_end(64).await.unwrap();
                send.write_all(&got).await.unwrap();
                send.finish().unwrap();
                c.closed().await;
                c.remote_id()
            }
        });
        let c = a.connect(b.addr(), ALPN).await.unwrap();
        let (mut send, mut recv) = c.open_bi().await.unwrap();
        send.write_all(b"hello").await.unwrap();
        send.finish().unwrap();
        assert_eq!(recv.read_to_end(64).await.unwrap(), b"hello");
        assert_eq!(c.remote_id(), b.id());
        c.close(0u32.into(), b"done");
        assert_eq!(heard.await.unwrap(), a.id());
        assert_eq!(
            a.id().as_bytes(),
            SecretKey::from_bytes(&[1; 32]).public().as_bytes()
        );
        a.close().await;
        b.close().await;
    }

    #[tokio::test]
    async fn a_ticket_reads_back_and_one_word_goes_each_way() {
        let a = bind([1; 32], Relays::Off).await.unwrap();
        let b = bind([2; 32], Relays::Off).await.unwrap();
        let ticket = Ticket {
            addr: b.addr(),
            code: [7; 16],
        };
        let link = ticket.link();
        assert!(link.starts_with("cairn://join/"));
        assert_eq!(Ticket::read(&link).unwrap(), ticket);
        assert!(Ticket::read("cairn://join/nothing").is_err());
        let heard = tokio::spawn({
            let b = b.clone();
            async move {
                let c = b.accept().await.unwrap().await.unwrap();
                let (said, send) = hear(&c).await.unwrap();
                answer(send, b"laptop").await.unwrap();
                c.closed().await;
                said
            }
        });
        let c = a
            .connect(Ticket::read(&link).unwrap().addr, ALPN)
            .await
            .unwrap();
        assert_eq!(ask(&c, b"phone").await.unwrap(), b"laptop");
        c.close(0u32.into(), b"done");
        assert_eq!(heard.await.unwrap(), b"phone");
        a.close().await;
        b.close().await;
    }
}
