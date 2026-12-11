//! A board brought to the same state on two devices over the network.

use cairn_core::doc::{Board, Person, Trace};
use cairn_core::refusal::{Reason, Refusal};
use cairn_crypto::{DeviceKey, Key};
use cairn_net::{Connection, Replica};

/// A document whose updates go out signed by this device and come in checked against the other.
struct Doc<'a, T> {
    doc: &'a T,
    key: &'a DeviceKey,
    them: [u8; 32],
    group: &'a Key,
}

const BAD: &str = "bad-signature";

macro_rules! doc {
    ($t:ty) => {
        impl Replica for Doc<'_, $t> {
            fn version(&self) -> Vec<u8> {
                self.doc.version()
            }
            fn missing(&self, theirs: &[u8]) -> Result<Vec<u8>, String> {
                let updates = self.doc.missing(theirs).map_err(|r| r.to_string())?;
                let signed = [&self.key.sign(&updates)[..], &updates].concat();
                cairn_crypto::seal(self.group, &signed).map_err(|e| e.to_string())
            }
            fn apply(&mut self, sealed: &[u8]) -> Result<(), String> {
                let signed = cairn_crypto::open(self.group, sealed).map_err(|_| BAD)?;
                let (sig, updates) = signed.split_at_checked(64).ok_or(BAD)?;
                let sig: [u8; 64] = sig.try_into().map_err(|_| BAD)?;
                if !cairn_crypto::signed(&self.them, updates, &sig) {
                    return Err(BAD.into());
                }
                self.doc.apply(updates).map_err(|r| r.to_string())
            }
        }
    };
}
doc!(Board);
doc!(Trace);
doc!(Person);

/// Brings the person document, then each board and its trace, to the state of the other device's, when that device is the person's.
pub async fn sync_with(
    c: &Connection,
    p: &Person,
    boards: &[(&Board, &Trace)],
    dialed: bool,
    key: &DeviceKey,
    group: &Key,
) -> Result<(), Refusal> {
    let named = c.remote_id().to_string();
    if p.devices().get(&named).is_none() {
        return Err(Refusal::new(Reason::NotYourDevice, named));
    }
    let them = *c.remote_id().as_bytes();
    let mut person = Doc {
        doc: p,
        key,
        them,
        group,
    };
    let mut docs: Vec<(Doc<Board>, Doc<Trace>)> = boards
        .iter()
        .map(|(b, t)| {
            let board = Doc {
                doc: *b,
                key,
                them,
                group,
            };
            (
                board,
                Doc {
                    doc: *t,
                    key,
                    them,
                    group,
                },
            )
        })
        .collect();
    let mut all: Vec<&mut dyn Replica> = vec![&mut person];
    for (b, t) in &mut docs {
        all.push(b);
        all.push(t);
    }
    cairn_net::sync(c, &mut all, dialed)
        .await
        .map_err(|n| match n.to_string() {
            s if s.contains(BAD) => Refusal::new(Reason::BadSignature, named),
            s => Refusal::new(Reason::NodeUnreachable, s),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cairn_core::engine::{Context, Engine, IdSource, Request};
    use cairn_core::input::day::Zone;
    use cairn_core::model::task::Task;
    use cairn_core::model::words::Surface;
    use cairn_core::{doc::format, numbers};
    use cairn_net::{ALPN, Relays, bind};

    struct Count(&'static str, u32);

    impl IdSource for Count {
        fn next_id(&mut self) -> String {
            self.1 += 1;
            format!("{}{:04}", self.0, self.1)
        }
    }

    fn made(e: &mut Engine, ids: &mut Count, title: &str) {
        let mut cx = Context {
            person: "ana".into(),
            surface: Surface::CommandLine,
            now_ms: 1_795_000_000_000,
            zone: Zone::UTC,
            ids,
            device: Default::default(),
            given: None,
        };
        e.ask(&Request::new("task.new").text("title", title), &mut cx)
            .unwrap();
    }

    fn titles(e: &Engine) -> Vec<String> {
        let mut t: Vec<String> = e
            .board
            .task_ids()
            .iter()
            .filter_map(|id| Task::read(&e.board, id))
            .map(|t| t.title)
            .collect();
        t.sort();
        t
    }

    #[tokio::test]
    async fn work_done_offline_on_two_devices_meets_on_both() {
        let first = Board::new(1).unwrap();
        format::stamp(&first).unwrap();
        numbers::start(&first, "laptop").unwrap();
        let second = Board::load(&first.snapshot().unwrap(), 2).unwrap();
        let mut laptop = Engine::new(first, Trace::new(1).unwrap(), 1, "laptop", None);
        let mut phone = Engine::new(second, Trace::new(2).unwrap(), 2, "phone", None);
        made(&mut laptop, &mut Count("01L", 0), "Written on the laptop");
        made(&mut phone, &mut Count("01P", 0), "Written on the phone");

        let a = bind([1; 32], Relays::Off).await.unwrap();
        let b = bind([2; 32], Relays::Off).await.unwrap();
        let a_id = a.id().to_string();
        let answered = tokio::spawn({
            let b = b.clone();
            async move {
                let c = b.accept().await.unwrap().await.unwrap();
                let p = Person::new(2).unwrap();
                p.devices().insert(&a_id, "laptop").unwrap();
                sync_with(
                    &c,
                    &p,
                    &[(&phone.board, &phone.trace)],
                    false,
                    &DeviceKey::from_secret([2; 32]),
                    &[7; 32],
                )
                .await
                .unwrap();
                c.close(0u32.into(), b"done");
                phone
            }
        });
        let c = a.connect(b.addr(), ALPN).await.unwrap();
        let p = Person::new(1).unwrap();
        p.devices().insert(&b.id().to_string(), "phone").unwrap();
        sync_with(
            &c,
            &p,
            &[(&laptop.board, &laptop.trace)],
            true,
            &DeviceKey::from_secret([1; 32]),
            &[7; 32],
        )
        .await
        .unwrap();
        let phone = answered.await.unwrap();

        assert_eq!(
            titles(&laptop),
            ["Written on the laptop", "Written on the phone"]
        );
        assert_eq!(titles(&phone), titles(&laptop));
        assert_eq!(laptop.trace.entries(), phone.trace.entries());
        a.close().await;
        b.close().await;
    }

    #[tokio::test]
    async fn the_person_document_goes_only_to_a_device_of_the_person() {
        let a = bind([1; 32], Relays::Off).await.unwrap();
        let b = bind([2; 32], Relays::Off).await.unwrap();
        let mine = Person::new(1).unwrap();
        mine.hold_workspace("01B", "work", "teal").unwrap();
        mine.devices().insert(&b.id().to_string(), "phone").unwrap();
        let theirs = Person::new(2).unwrap();
        theirs
            .devices()
            .insert(&a.id().to_string(), "laptop")
            .unwrap();
        let answered = tokio::spawn({
            let b = b.clone();
            async move {
                let c = b.accept().await.unwrap().await.unwrap();
                sync_with(
                    &c,
                    &theirs,
                    &[],
                    false,
                    &DeviceKey::from_secret([2; 32]),
                    &[7; 32],
                )
                .await
                .unwrap();
                c.close(0u32.into(), b"done");
                theirs
            }
        });
        let c = a.connect(b.addr(), ALPN).await.unwrap();
        sync_with(
            &c,
            &mine,
            &[],
            true,
            &DeviceKey::from_secret([1; 32]),
            &[7; 32],
        )
        .await
        .unwrap();
        assert_eq!(answered.await.unwrap().workspace_ids(), ["01B"]);

        let stranger = bind([3; 32], Relays::Off).await.unwrap();
        let (c, met) = tokio::join!(stranger.connect(a.addr(), ALPN), async {
            a.accept().await.unwrap().await.unwrap()
        });
        let refused = sync_with(
            &met,
            &mine,
            &[],
            false,
            &DeviceKey::from_secret([1; 32]),
            &[7; 32],
        )
        .await
        .unwrap_err();
        assert_eq!(refused.reason, Reason::NotYourDevice);
        drop(c);
        for e in [a, b, stranger] {
            e.close().await;
        }
    }

    #[tokio::test]
    async fn updates_signed_by_another_key_than_the_device_are_refused() {
        let a = bind([1; 32], Relays::Off).await.unwrap();
        let b = bind([2; 32], Relays::Off).await.unwrap();
        let mine = Person::new(1).unwrap();
        mine.devices().insert(&b.id().to_string(), "phone").unwrap();
        let theirs = Person::new(2).unwrap();
        theirs
            .devices()
            .insert(&a.id().to_string(), "laptop")
            .unwrap();
        theirs.hold_workspace("01B", "forged", "teal").unwrap();
        let sealed = Doc {
            doc: &theirs,
            key: &DeviceKey::from_secret([2; 32]),
            them: [0; 32],
            group: &[7; 32],
        }
        .missing(&Person::new(9).unwrap().version())
        .unwrap();
        assert!(!sealed.windows(6).any(|w| w == b"forged"));
        let answered = tokio::spawn({
            let b = b.clone();
            async move {
                let c = b.accept().await.unwrap().await.unwrap();
                let forger = DeviceKey::from_secret([9; 32]);
                let _ = sync_with(&c, &theirs, &[], false, &forger, &[7; 32]).await;
                let c = b.accept().await.unwrap().await.unwrap();
                let own = DeviceKey::from_secret([2; 32]);
                let _ = sync_with(&c, &theirs, &[], false, &own, &[8; 32]).await;
                c.close(0u32.into(), b"done");
            }
        });
        let c = a.connect(b.addr(), ALPN).await.unwrap();
        let refused = sync_with(
            &c,
            &mine,
            &[],
            true,
            &DeviceKey::from_secret([1; 32]),
            &[7; 32],
        )
        .await;
        assert_eq!(refused.unwrap_err().reason, Reason::BadSignature);
        assert!(mine.workspace_ids().is_empty());
        let c = a.connect(b.addr(), ALPN).await.unwrap();
        let refused = sync_with(
            &c,
            &mine,
            &[],
            true,
            &DeviceKey::from_secret([1; 32]),
            &[7; 32],
        )
        .await;
        assert_eq!(refused.unwrap_err().reason, Reason::BadSignature);
        assert!(mine.workspace_ids().is_empty());
        answered.await.unwrap();
        a.close().await;
        b.close().await;
    }
}
