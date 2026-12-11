//! A file given to task import: its tasks come in or it is refused, and nothing panics.
#![no_main]

use cairn_core::doc::{Board, Trace};
use cairn_core::engine::{Context, Engine, IdSource, Request};
use cairn_core::input::day::Zone;
use cairn_core::model::words::Surface;
use libfuzzer_sys::fuzz_target;

struct Counter(u32);

impl IdSource for Counter {
    fn next_id(&mut self) -> String {
        self.0 += 1;
        format!("01F{:06}", self.0)
    }
}

fuzz_target!(|text: &str| {
    let (Ok(board), Ok(trace)) = (Board::new(1), Trace::new(1)) else {
        return;
    };
    if cairn_core::numbers::start(&board, "fuzz").is_err() {
        return;
    }
    let mut e = Engine::new(board, trace, 1, "fuzz", None);
    let mut ids = Counter(0);
    let mut cx = Context {
        person: "ana".into(),
        surface: Surface::CommandLine,
        now_ms: 1_795_000_000_000,
        zone: Zone::UTC,
        ids: &mut ids,
        device: Default::default(),
        given: Some(text.to_string()),
    };
    let _ = e.ask(&Request::new("task.import").text("from", "fuzz.json"), &mut cx);
});
