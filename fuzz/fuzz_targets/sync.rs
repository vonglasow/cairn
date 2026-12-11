//! What a device sends over sync: a document takes it in or refuses it, and never panics.
#![no_main]

use cairn_core::doc::{Board, Person, Trace};
use cairn_core::model::task::Task;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if let Ok(board) = Board::new(1) {
        let _ = board.apply(bytes);
        let _ = board.missing(bytes);
        let _ = Task::all(&board);
    }
    if let Ok(trace) = Trace::new(1) {
        let _ = trace.apply(bytes);
    }
    let person = Person::default();
    let _ = person.apply(bytes);
    let _ = person.device_list();
});
