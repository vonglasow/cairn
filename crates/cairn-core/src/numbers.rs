//! Short numbers, unique in a board: each device takes from its own ranges.

use crate::doc::Board;
use crate::refusal::Refusal;

/// The short number of a task, an objective or a series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Number {
    /// Given, and never given again.
    Given(u64),
    /// The device has no number left until it syncs.
    Pending,
}

type Result<T> = std::result::Result<T, Refusal>;

const ALL: (u64, u64) = (1, 1 << 40);

fn ranges(board: &Board, device: &str) -> Vec<(u64, u64)> {
    Board::str(&board.numbers(), device)
        .unwrap_or_default()
        .split(',')
        .filter_map(|r| {
            let (a, b) = r.split_once('-')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        })
        .filter(|(a, b)| a < b)
        .collect()
}

fn keep(board: &Board, device: &str, ranges: &[(u64, u64)]) -> Result<()> {
    let text: Vec<String> = ranges.iter().map(|(a, b)| format!("{a}-{b}")).collect();
    board.numbers().insert(device, text.join(","))?;
    Ok(())
}

/// Gives every number to the device that makes the board.
pub fn start(board: &Board, device: &str) -> Result<()> {
    keep(board, device, &[ALL])
}

/// Gives a device `len` numbers from `from`, as the anchor does.
pub fn grant(board: &Board, device: &str, from: u64, len: u64) -> Result<()> {
    let mut r = ranges(board, device);
    r.push((from, from + len));
    keep(board, device, &r)
}

/// How many numbers a block holds.
pub const BLOCK: u64 = 20;

/// Gives a block from one device's numbers to another, when the other has
/// half a block left or less: what the device holding the board does at
/// pairing and at each sync, when no anchor gives blocks.
pub fn refill(board: &Board, from: &str, to: &str) -> Result<()> {
    if left(board, to) > BLOCK / 2 {
        return Ok(());
    }
    let mut mine = ranges(board, from);
    let Some(first) = mine.first_mut().filter(|r| r.1 - r.0 > BLOCK) else {
        return Ok(());
    };
    let given = (first.0, first.0 + BLOCK);
    first.0 += BLOCK;
    keep(board, from, &mine)?;
    let mut theirs = ranges(board, to);
    theirs.push(given);
    keep(board, to, &theirs)
}

/// Drops the numbers up to `n` from a device's ranges: they were given before.
pub fn after(board: &Board, device: &str, n: u64) -> Result<()> {
    let r: Vec<(u64, u64)> = ranges(board, device)
        .into_iter()
        .map(|(a, b)| (a.max(n + 1), b))
        .filter(|(a, b)| a < b)
        .collect();
    keep(board, device, &r)
}

/// The name a device had before it was named by its host: its numbers pass to the new name.
pub const OLD_NAME: &str = "device";

/// Gives `to` the numbers of `from` when `to` has none.
pub fn adopt(board: &Board, from: &str, to: &str) -> Result<()> {
    let theirs = ranges(board, from);
    if from == to || theirs.is_empty() || !ranges(board, to).is_empty() {
        return Ok(());
    }
    keep(board, to, &theirs)?;
    keep(board, from, &[])
}

/// How many numbers a device has left.
pub fn left(board: &Board, device: &str) -> u64 {
    ranges(board, device).iter().map(|(a, b)| b - a).sum()
}

/// Takes the next number of a device.
pub fn take(board: &Board, device: &str) -> Result<Number> {
    let mut r = ranges(board, device);
    let Some(first) = r.first_mut() else {
        return Ok(Number::Pending);
    };
    let n = first.0;
    first.0 += 1;
    keep(board, device, &r)?;
    Ok(Number::Given(n))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Board;
    use proptest::prelude::*;
    use std::collections::HashSet;

    #[test]
    fn numbers_given_before_are_never_given_again() {
        let b = Board::new(1).unwrap();
        start(&b, "laptop").unwrap();
        after(&b, "laptop", 72).unwrap();
        assert_eq!(take(&b, "laptop").unwrap(), Number::Given(73));
    }

    #[test]
    fn the_first_device_holds_every_number() {
        let b = Board::new(1).unwrap();
        start(&b, "laptop").unwrap();
        assert_eq!(take(&b, "laptop").unwrap(), Number::Given(1));
        assert_eq!(take(&b, "laptop").unwrap(), Number::Given(2));
        assert_eq!(take(&b, "phone").unwrap(), Number::Pending);
    }

    #[test]
    fn a_block_goes_only_to_a_device_short_of_numbers() {
        let b = Board::new(1).unwrap();
        start(&b, "laptop").unwrap();
        refill(&b, "laptop", "phone").unwrap();
        assert_eq!(left(&b, "phone"), BLOCK);
        refill(&b, "laptop", "phone").unwrap();
        assert_eq!(left(&b, "phone"), BLOCK);
        assert_eq!(take(&b, "laptop").unwrap(), Number::Given(BLOCK + 1));
        assert_eq!(take(&b, "phone").unwrap(), Number::Given(1));
        refill(&b, "watch", "phone").unwrap();
        assert_eq!(left(&b, "phone"), BLOCK - 1);
    }

    #[test]
    fn a_device_out_of_numbers_has_a_number_pending() {
        let b = Board::new(1).unwrap();
        grant(&b, "phone", 10, 2).unwrap();
        assert_eq!(take(&b, "phone").unwrap(), Number::Given(10));
        assert_eq!(take(&b, "phone").unwrap(), Number::Given(11));
        assert_eq!(take(&b, "phone").unwrap(), Number::Pending);
        assert_eq!(left(&b, "phone"), 0);
    }

    proptest! {
        #[test]
        fn two_devices_offline_never_give_the_same_number(
            before in 0usize..30, a in 0usize..60, b in 0usize..60, again in 0usize..30,
        ) {
            let one = Board::new(1).unwrap();
            start(&one, "laptop").unwrap();
            let mut seen = HashSet::new();
            for _ in 0..before {
                prop_assert!(seen.insert(take(&one, "laptop").unwrap()));
            }
            refill(&one, "laptop", "phone").unwrap();
            let two = Board::new(2).unwrap();
            two.merge(&one).unwrap();
            for _ in 0..a {
                prop_assert!(seen.insert(take(&one, "laptop").unwrap()));
            }
            for _ in 0..b {
                let n = take(&two, "phone").unwrap();
                prop_assert!(n == Number::Pending || seen.insert(n));
            }
            one.merge(&two).unwrap();
            two.merge(&one).unwrap();
            refill(&one, "laptop", "phone").unwrap();
            two.merge(&one).unwrap();
            for _ in 0..again {
                prop_assert!(seen.insert(take(&one, "laptop").unwrap()));
                let n = take(&two, "phone").unwrap();
                prop_assert!(n == Number::Pending || seen.insert(n));
            }
            seen.remove(&Number::Pending);
            prop_assert!(seen.iter().all(|n| matches!(n, Number::Given(x) if *x < 1000)));
        }
    }
}
