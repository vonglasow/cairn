//! Hybrid logical clock: an order of changes that holds when device clocks differ.

use std::fmt;

/// One moment of the hybrid clock: wall time, a count, the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hlc {
    /// Milliseconds since 1970, as far as this clock knows.
    pub ms: u64,
    /// Changes made in the same millisecond.
    pub count: u32,
    /// The device that made it.
    pub peer: u64,
}

impl Hlc {
    /// The moment its text names.
    pub fn parse(s: &str) -> Option<Hlc> {
        let mut parts = s.split('-');
        let ms = parts.next()?.parse().ok()?;
        let count = parts.next()?.parse().ok()?;
        let peer = u64::from_str_radix(parts.next()?, 16).ok()?;
        parts.next().is_none().then_some(Hlc { ms, count, peer })
    }
}

impl fmt::Display for Hlc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:015}-{:06}-{:016x}", self.ms, self.count, self.peer)
    }
}

/// The hybrid clock of one device.
#[derive(Debug, Clone)]
pub struct HlcClock {
    last: Hlc,
}

impl HlcClock {
    /// A clock for this device that has seen nothing.
    pub fn new(peer: u64) -> HlcClock {
        HlcClock {
            last: Hlc {
                ms: 0,
                count: 0,
                peer,
            },
        }
    }

    /// The moment of a new change, the wall clock reading `now_ms`.
    pub fn tick(&mut self, now_ms: u64) -> Hlc {
        if now_ms > self.last.ms {
            self.last.ms = now_ms;
            self.last.count = 0;
        } else {
            self.last.count += 1;
        }
        self.last
    }

    /// Takes in a moment seen from another device.
    pub fn observe(&mut self, seen: Hlc) {
        if (seen.ms, seen.count) > (self.last.ms, self.last.count) {
            self.last.ms = seen.ms;
            self.last.count = seen.count;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_later_change_is_after_even_on_a_slow_clock() {
        let hour = 3_600_000;
        let mut a = HlcClock::new(1);
        let mut b = HlcClock::new(2);
        let first = a.tick(10 * hour);
        b.observe(first);
        let second = b.tick(7 * hour);
        assert!(second > first, "{second} after {first}");
        let third = b.tick(7 * hour);
        assert!(third > second);
    }

    #[test]
    fn it_reads_back_and_sorts_as_text() {
        let mut c = HlcClock::new(0xab);
        let one = c.tick(5);
        let two = c.tick(5);
        let three = c.tick(4);
        let mut words = vec![three.to_string(), one.to_string(), two.to_string()];
        words.sort();
        assert_eq!(words, [one.to_string(), two.to_string(), three.to_string()]);
        assert_eq!(Hlc::parse(&two.to_string()), Some(two));
        assert_eq!(Hlc::parse("nonsense"), None);
    }
}
