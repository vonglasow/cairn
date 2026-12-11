//! The format of a board: which version of the layout wrote it.

use crate::doc::Board;
use crate::refusal::{Reason, Refusal};
use loro::{LoroValue, ValueOrContainer};

/// The format this build writes.
pub const FORMAT: i64 = 1;

/// What a device may do with a board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Open {
    /// Read and write.
    Write,
    /// Read only: a newer cairn wrote it.
    ReadOnly,
}

/// The format a board says it is in.
pub fn format(board: &Board) -> Option<i64> {
    match board.meta().get("format")? {
        ValueOrContainer::Value(LoroValue::I64(f)) => Some(f),
        _ => None,
    }
}

/// Writes this build's format into a new board.
pub fn stamp(board: &Board) -> Result<(), Refusal> {
    board.meta().insert("format", FORMAT)?;
    Ok(())
}

/// What this device may do with the board, or why it must migrate first.
pub fn open(board: &Board) -> Result<Open, Refusal> {
    match format(board) {
        None => Ok(Open::Write),
        Some(f) if f == FORMAT => Ok(Open::Write),
        Some(f) if f > FORMAT => Ok(Open::ReadOnly),
        Some(f) => Err(Refusal::new(
            Reason::StoreBehind,
            format!("format {f}, this cairn writes {FORMAT}"),
        )),
    }
}

/// Refuses a change to a board this device may only read.
pub fn writable(board: &Board) -> Result<(), Refusal> {
    match open(board)? {
        Open::Write => Ok(()),
        Open::ReadOnly => Err(Refusal::new(
            Reason::ReadOnlyFormat,
            format!(
                "format {}, this cairn writes {FORMAT}",
                format(board).unwrap_or_default()
            ),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refusal::Reason;

    #[test]
    fn the_format_decides_what_a_device_may_do() {
        let cases = [
            (None, Ok(Open::Write)),
            (Some(FORMAT), Ok(Open::Write)),
            (Some(FORMAT + 1), Ok(Open::ReadOnly)),
            (Some(FORMAT - 1), Err(Reason::StoreBehind)),
        ];
        for (format, want) in cases {
            let b = Board::new(1).unwrap();
            if let Some(f) = format {
                b.meta().insert("format", f).unwrap();
            }
            assert_eq!(open(&b).map_err(|r| r.reason), want, "{format:?}");
        }
    }

    #[test]
    fn a_new_board_says_its_format_and_an_older_device_only_reads_it() {
        let new = Board::new(1).unwrap();
        stamp(&new).unwrap();
        assert_eq!(format(&new), Some(FORMAT));
        new.meta().insert("format", FORMAT + 1).unwrap();
        let old = Board::new(2).unwrap();
        old.merge(&new).unwrap();
        assert_eq!(open(&old).unwrap(), Open::ReadOnly);
        let refused = writable(&old).unwrap_err();
        assert_eq!(refused.reason, Reason::ReadOnlyFormat);
        assert!(writable(&new).is_err());
        let current = Board::new(3).unwrap();
        stamp(&current).unwrap();
        assert!(writable(&current).is_ok());
    }
}
