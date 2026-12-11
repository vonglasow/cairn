//! The Loro layout of a board: which container holds what.

mod board;
pub mod format;
mod person;
mod rank;
mod trace;

pub use board::Board;
pub use person::{Device, Person};

use crate::refusal::Refusal;
use loro::{ExportMode, LoroDoc, VersionVector};

fn version(doc: &LoroDoc) -> Vec<u8> {
    doc.oplog_vv().encode()
}

fn missing(doc: &LoroDoc, theirs: &[u8]) -> Result<Vec<u8>, Refusal> {
    Ok(doc.export(ExportMode::updates(&VersionVector::decode(theirs)?))?)
}

fn apply(doc: &LoroDoc, updates: &[u8]) -> Result<(), Refusal> {
    doc.import(updates)?;
    Ok(())
}

macro_rules! replica {
    ($t:ty) => {
        impl $t {
            /// What this document holds, as another device reads it.
            pub fn version(&self) -> Vec<u8> {
                super::version(&self.doc)
            }

            /// The version after every change made so far.
            pub fn mark(&self) -> Vec<u8> {
                self.doc.commit();
                super::version(&self.doc)
            }

            /// What a document at this version does not hold.
            pub fn missing(&self, theirs: &[u8]) -> Result<Vec<u8>> {
                super::missing(&self.doc, theirs)
            }

            /// Takes in what another device sent.
            pub fn apply(&self, updates: &[u8]) -> Result<()> {
                super::apply(&self.doc, updates)
            }

            /// Takes in every change the other document has and this one has not.
            pub fn merge(&self, other: &$t) -> Result<()> {
                self.apply(&other.missing(&self.version())?)
            }
        }
    };
}
pub use rank::between;
use replica;
pub use trace::{Entry, Trace};
