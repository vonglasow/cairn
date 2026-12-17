//! The person document: what follows a person to each of their devices.

use crate::refusal::Refusal;
use loro::{ExportMode, LoroDoc, LoroMap};

/// The document of one person: their settings, devices and workspaces.
#[derive(Clone, Default)]
pub struct Person {
    doc: LoroDoc,
}

type Result<T> = std::result::Result<T, Refusal>;

/// A device of the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// The public key, in hex.
    pub key: String,
    /// The name the device gave itself.
    pub name: String,
    /// Where it listened last, as a link with no code.
    pub at: String,
}

super::replica!(Person);

impl Person {
    /// An empty person document, written by this peer.
    pub fn new(peer: u64) -> Result<Person> {
        let doc = LoroDoc::new();
        doc.set_peer_id(peer)?;
        Ok(Person { doc })
    }

    /// The document as bytes, to keep.
    pub fn snapshot(&self) -> Result<Vec<u8>> {
        Ok(self.doc.export(ExportMode::Snapshot)?)
    }

    /// A person document kept as bytes, written on by this peer.
    pub fn load(bytes: &[u8], peer: u64) -> Result<Person> {
        let person = Person::new(peer)?;
        person.doc.import(bytes)?;
        Ok(person)
    }

    /// A copy to try changes on, apart from this document.
    pub fn fork(&self) -> Person {
        Person {
            doc: self.doc.fork(),
        }
    }

    /// The settings of the person's level.
    pub fn settings(&self) -> LoroMap {
        self.doc.get_map("settings")
    }

    /// The person's devices: each device key, and its name.
    pub fn devices(&self) -> LoroMap {
        self.doc.get_map("devices")
    }

    /// The person's workspaces: each board id, and its name and colour.
    pub fn workspaces(&self) -> LoroMap {
        self.doc.get_map("workspaces")
    }

    /// The board ids of the person's workspaces.
    pub fn workspace_ids(&self) -> Vec<String> {
        self.workspaces().keys().map(|k| k.to_string()).collect()
    }

    /// Holds a device of the person under its key, with its name and where it listens.
    pub fn hold_device(&self, key: &str, name: &str, at: &str) -> Result<()> {
        let d = self.devices().ensure_mergeable_map(key)?;
        for (k, v) in [("name", name), ("at", at)] {
            if super::Board::str(&d, k).as_deref() != Some(v) {
                d.insert(k, v)?;
            }
        }
        Ok(())
    }

    /// Takes a device out of the person's devices.
    pub fn drop_device(&self, key: &str) -> Result<()> {
        self.devices().delete(key)?;
        Ok(())
    }

    /// The person's devices, by key.
    pub fn device_list(&self) -> Vec<Device> {
        let mut all = Vec::new();
        self.devices().for_each(|key, v| {
            if let loro::ValueOrContainer::Container(loro::Container::Map(m)) = v {
                let s = |k| super::Board::str(&m, k).unwrap_or_default();
                all.push(Device {
                    key: key.to_string(),
                    name: s("name"),
                    at: s("at"),
                });
            }
        });
        all.sort_by(|a, b| a.key.cmp(&b.key));
        all
    }

    /// Holds a workspace of the person under its board id, with its name and colour.
    pub fn hold_workspace(&self, board: &str, name: &str, colour: &str) -> Result<()> {
        let w = self.workspaces().ensure_mergeable_map(board)?;
        for (k, v) in [("name", name), ("colour", colour)] {
            if super::Board::str(&w, k).as_deref() != Some(v) {
                w.insert(k, v)?;
            }
        }
        Ok(())
    }

    /// The person's workspaces: board id, name and colour, by board id.
    pub fn workspace_list(&self) -> Vec<(String, String, String)> {
        let mut all = Vec::new();
        self.workspaces().for_each(|id, v| {
            if let loro::ValueOrContainer::Container(loro::Container::Map(m)) = v {
                let s = |k| super::Board::str(&m, k).unwrap_or_default();
                all.push((id.to_string(), s("name"), s("colour")));
            }
        });
        all.sort();
        all
    }

    /// Keeps a workspace on the device of this key, so no other syncs it; an empty key shares it again.
    pub fn keep_workspace(&self, board: &str, device: &str) -> Result<()> {
        self.workspaces()
            .ensure_mergeable_map(board)?
            .insert("kept", device)?;
        Ok(())
    }

    /// The key of the device a workspace is kept on; none when it syncs.
    pub fn kept(&self, board: &str) -> Option<String> {
        match self.workspaces().get(board) {
            Some(loro::ValueOrContainer::Container(loro::Container::Map(m))) => {
                super::Board::str(&m, "kept").filter(|k| !k.is_empty())
            }
            _ => None,
        }
    }

    /// Keeps the public key the recovery words give back, and when they were made.
    pub fn hold_recovery(&self, public: &str, sealing: &str, at: u64) -> Result<()> {
        let r = self.doc.get_map("recovery");
        r.insert("public", public)?;
        r.insert("sealing", sealing)?;
        r.insert("at", at as i64)?;
        Ok(())
    }

    /// The public key workspace keys are sealed for, so the recovery words open them.
    pub fn sealing(&self) -> Option<String> {
        super::Board::str(&self.doc.get_map("recovery"), "sealing")
    }

    /// The public key the recovery words give back, and when they were made.
    pub fn recovery(&self) -> Option<(String, u64)> {
        let r = self.doc.get_map("recovery");
        let public = super::Board::str(&r, "public")?;
        Some((public, super::Board::int(&r, "at") as u64))
    }

    /// Takes a workspace out of the person's: forgotten on every device.
    pub fn drop_workspace(&self, board: &str) -> Result<()> {
        self.workspaces().delete(board)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_is_held_with_its_name_and_where_it_listens() {
        let p = Person::new(1).unwrap();
        p.hold_device("k1", "laptop", "cairn://join/k1?c=0")
            .unwrap();
        p.hold_device("k2", "phone", "").unwrap();
        p.hold_device("k1", "work laptop", "cairn://join/k1?a=1")
            .unwrap();
        let listed = p.device_list();
        p.hold_workspace("01B", "work", "teal").unwrap();
        p.hold_workspace("01A", "home", "green").unwrap();
        p.drop_workspace("01A").unwrap();
        p.keep_workspace("01B", "k1").unwrap();
        assert_eq!(p.kept("01B").as_deref(), Some("k1"));
        p.keep_workspace("01B", "").unwrap();
        assert_eq!(p.kept("01B"), None);
        assert_eq!(
            p.workspace_list(),
            [("01B".into(), "work".into(), "teal".into())]
        );
        assert_eq!(
            listed,
            [
                Device {
                    key: "k1".into(),
                    name: "work laptop".into(),
                    at: "cairn://join/k1?a=1".into()
                },
                Device {
                    key: "k2".into(),
                    name: "phone".into(),
                    at: String::new()
                },
            ]
        );
    }
}
