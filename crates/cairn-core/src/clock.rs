//! What the engine reads of time: injected, never read from the system.

/// The wall clock of the device.
pub trait Clock {
    /// Milliseconds since 1970.
    fn now_ms(&self) -> u64;
}
