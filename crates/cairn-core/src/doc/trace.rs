//! The trace document: every action on the board, in hybrid-clock order.

use crate::hlc::Hlc;
use crate::model::words::Surface;
use crate::refusal::Refusal;
use loro::{LoroDoc, LoroMap, LoroValue, ValueOrContainer};

/// One action in the trace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// When, on the hybrid clock.
    pub at: Hlc,
    /// Who did it.
    pub person: String,
    /// From which device.
    pub device: String,
    /// From which surface.
    pub surface: Surface,
    /// The action, as the catalogue names it.
    pub action: String,
    /// The id of what it was done to.
    pub target: String,
    /// The value before.
    pub before: String,
    /// The value after.
    pub after: String,
}

/// The document of a board's trace. A clone shares the document.
#[derive(Clone)]
pub struct Trace {
    doc: LoroDoc,
}

type Result<T> = std::result::Result<T, Refusal>;

super::replica!(Trace);

fn field(m: &LoroMap, key: &str) -> String {
    match m.get(key) {
        Some(ValueOrContainer::Value(LoroValue::String(s))) => s.to_string(),
        _ => String::new(),
    }
}

impl Trace {
    /// An empty trace, written by this peer.
    pub fn new(peer: u64) -> Result<Trace> {
        let doc = LoroDoc::new();
        doc.set_peer_id(peer)?;
        Ok(Trace { doc })
    }

    /// The trace as bytes, to keep.
    pub fn snapshot(&self) -> Result<Vec<u8>> {
        Ok(self.doc.export(loro::ExportMode::Snapshot)?)
    }

    /// A trace kept as bytes, written on by this peer.
    pub fn load(bytes: &[u8], peer: u64) -> Result<Trace> {
        let trace = Trace::new(peer)?;
        trace.doc.import(bytes)?;
        Ok(trace)
    }

    /// A copy to try changes on, apart from this trace.
    pub fn fork(&self) -> Trace {
        Trace {
            doc: self.doc.fork(),
        }
    }

    /// Writes an entry down.
    pub fn record(&self, e: &Entry) -> Result<()> {
        let list = self.doc.get_list("entries");
        let m = list.insert_container(list.len(), LoroMap::new())?;
        for (k, v) in [
            ("at", e.at.to_string()),
            ("person", e.person.clone()),
            ("device", e.device.clone()),
            ("surface", e.surface.as_str().to_string()),
            ("action", e.action.clone()),
            ("target", e.target.clone()),
            ("before", e.before.clone()),
            ("after", e.after.clone()),
        ] {
            m.insert(k, v)?;
        }
        Ok(())
    }

    /// Every entry, in hybrid-clock order.
    pub fn entries(&self) -> Vec<Entry> {
        let list = self.doc.get_list("entries");
        let mut out: Vec<Entry> = (0..list.len())
            .filter_map(|i| match list.get(i)? {
                ValueOrContainer::Container(loro::Container::Map(m)) => Some(Entry {
                    at: Hlc::parse(&field(&m, "at"))?,
                    person: field(&m, "person"),
                    device: field(&m, "device"),
                    surface: Surface::from_word(&field(&m, "surface"))?,
                    action: field(&m, "action"),
                    target: field(&m, "target"),
                    before: field(&m, "before"),
                    after: field(&m, "after"),
                }),
                _ => None,
            })
            .collect();
        out.sort_by_key(|e| e.at);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hlc::HlcClock;

    fn entry(at: Hlc, action: &str) -> Entry {
        Entry {
            at,
            person: "ana".into(),
            device: "laptop".into(),
            surface: Surface::CommandLine,
            action: action.into(),
            target: "01T".into(),
            before: String::new(),
            after: "todo".into(),
        }
    }

    #[test]
    fn a_trace_kept_as_bytes_comes_back() {
        let a = Trace::new(1).unwrap();
        a.record(&entry(HlcClock::new(1).tick(5), "task.new"))
            .unwrap();
        let b = Trace::load(&a.snapshot().unwrap(), 2).unwrap();
        assert_eq!(b.entries(), a.entries());
        assert!(Trace::load(b"not a trace", 3).is_err());
    }

    #[test]
    fn two_traces_meet_through_what_each_lacks() {
        let a = Trace::new(1).unwrap();
        let b = Trace::new(2).unwrap();
        a.record(&entry(HlcClock::new(1).tick(5), "task.new"))
            .unwrap();
        b.record(&entry(HlcClock::new(2).tick(6), "task.edit"))
            .unwrap();
        let (va, vb) = (a.version(), b.version());
        a.apply(&b.missing(&va).unwrap()).unwrap();
        b.apply(&a.missing(&vb).unwrap()).unwrap();
        assert_eq!(a.entries(), b.entries());
        assert_eq!(a.entries().len(), 2);
    }

    #[test]
    fn entries_read_in_clock_order_across_devices_hours_apart() {
        let hour = 3_600_000;
        let a = Trace::new(1).unwrap();
        let b = Trace::new(2).unwrap();
        let mut ca = HlcClock::new(1);
        let mut cb = HlcClock::new(2);
        a.record(&entry(ca.tick(10 * hour), "task.new")).unwrap();
        b.merge(&a).unwrap();
        for e in b.entries() {
            cb.observe(e.at);
        }
        b.record(&entry(cb.tick(7 * hour), "task.move")).unwrap();
        a.record(&entry(ca.tick(10 * hour + 1), "task.edit"))
            .unwrap();
        a.merge(&b).unwrap();
        b.merge(&a).unwrap();
        for t in [&a, &b] {
            let got: Vec<String> = t.entries().into_iter().map(|e| e.action).collect();
            assert_eq!(got, ["task.new", "task.move", "task.edit"]);
        }
        assert_eq!(
            a.entries()[0],
            entry(
                Hlc {
                    ms: 10 * hour,
                    count: 0,
                    peer: 1
                },
                "task.new"
            )
        );
    }
}
