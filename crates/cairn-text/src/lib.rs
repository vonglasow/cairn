//! The words a person reads, in every language cairn speaks.

mod message;
mod render;

pub use message::{Lang, message, message_in, speak, spoken};
pub use render::{Style, refusal, render, tree};

#[cfg(test)]
mod tests {
    use super::*;
    use cairn_core::catalog::ACTIONS;

    #[test]
    fn every_action_has_its_help() {
        for a in ACTIONS {
            let id = a.name.replace('.', "-");
            for part in ["short", "does", "example"] {
                assert!(
                    message(&format!("{id}-{part}"), &[]).is_some(),
                    "{id}-{part}"
                );
            }
            for arg in a.args {
                assert!(
                    message(&format!("{id}--{}", arg.name), &[]).is_some(),
                    "{id}--{}",
                    arg.name
                );
            }
        }
    }

    #[test]
    fn every_command_outside_the_catalogue_has_an_example() {
        for id in ["mcp-serve", "fixtures", "completion"] {
            let e = message(&format!("{id}-example"), &[]).unwrap_or_default();
            assert!(e.starts_with("cairn "), "{id}: {e}");
        }
    }

    #[test]
    fn the_binary_is_named_in_the_examples() {
        let e = message("task-new-example", &[]).unwrap();
        assert!(e.starts_with("cairn task new"), "{e}");
        assert_eq!(message("no-such-id", &[]), None);
    }
}
