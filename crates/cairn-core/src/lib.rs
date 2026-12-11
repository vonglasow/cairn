//! The rules of cairn: every decision, no I/O.

pub mod catalog;
pub mod clock;
pub mod doc;
pub mod engine;
pub mod hlc;
pub mod input;
pub mod model;
pub mod numbers;
pub mod refusal;
pub mod sync;

/// The version of the engine.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_the_package_version() {
        assert_eq!(super::VERSION, "0.0.0");
    }
}
