//! A document read from the disk: it opens or is refused, and never panics.
#![no_main]

use cairn_core::doc::{Board, Person, Trace};
use cairn_core::model::task::Task;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if let Ok(board) = Board::load(bytes, 1) {
        let _ = Task::all(&board);
    }
    let _ = Trace::load(bytes, 1);
    let _ = Person::load(bytes, 1);
});
