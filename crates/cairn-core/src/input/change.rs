//! Changes to a set: `x` or `+x` adds, `-x` takes off, `=x` replaces them all.

/// The pieces given, each split on commas.
pub fn listed(given: &[String]) -> Vec<String> {
    let mut out = vec![];
    for one in given {
        for piece in one.split(',') {
            if piece.trim().is_empty() && piece != one {
                continue;
            }
            out.push(piece.to_string());
        }
    }
    out
}

/// A change to a set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetChange<T> {
    becomes: Vec<T>,
    added: Vec<T>,
    removed: Vec<T>,
    replaces: bool,
    signed: bool,
}

impl<T: Clone + PartialEq> SetChange<T> {
    /// Reads a change; `read` gets the piece as typed and its value.
    pub fn parse<E>(
        given: &[String],
        read: impl Fn(&str, &str) -> Result<T, E>,
        both_ways: E,
    ) -> Result<SetChange<T>, E> {
        let mut c = SetChange {
            becomes: vec![],
            added: vec![],
            removed: vec![],
            replaces: false,
            signed: false,
        };
        let mut plain = vec![];
        let mut named = false;
        for piece in listed(given) {
            if piece.is_empty() {
                continue;
            }
            named = true;
            let raw = piece.trim();
            let (value, replacing) = match raw.strip_prefix('=') {
                Some(v) => (v, true),
                None => (raw, false),
            };
            if replacing {
                c.replaces = true;
                if value.trim().is_empty() {
                    continue;
                }
            }
            let (sign, rest) = match value.chars().next() {
                Some(s @ ('+' | '-')) => (Some(s), &value[1..]),
                _ => (None, if replacing { value } else { piece.as_str() }),
            };
            let member = read(raw, rest)?;
            match sign {
                Some('+') => {
                    c.signed = true;
                    c.added.push(member);
                }
                Some(_) => {
                    c.signed = true;
                    c.removed.push(member);
                }
                None => plain.push(member),
            }
        }
        if c.replaces && c.signed {
            return Err(both_ways);
        }
        if c.replaces || !named {
            c.replaces = true;
            c.becomes = plain;
            return Ok(c);
        }
        c.added.extend(plain);
        Ok(c)
    }

    /// Whether a piece carried a sign.
    pub fn signed(&self) -> bool {
        self.signed
    }

    /// The set after the change.
    pub fn apply(&self, current: &[T]) -> Vec<T> {
        if self.replaces {
            return self.becomes.clone();
        }
        let mut kept: Vec<T> = current
            .iter()
            .filter(|x| !self.removed.contains(x))
            .cloned()
            .collect();
        kept.extend(self.added.iter().cloned());
        kept
    }
}

/// Why a change to a set of numbers was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NumberChange {
    /// A piece is not a number above zero.
    NotANumber(String),
    /// `=` and a sign together.
    BothWays,
    /// A sign on something being made.
    SignAtCreation,
}

/// A set of numbers after a change, sorted, each once.
pub fn numbers(
    given: &[String],
    current: &[u64],
    at_creation: bool,
) -> Result<Vec<u64>, NumberChange> {
    let c = SetChange::parse(
        given,
        |raw, v| match v.trim().parse::<u64>() {
            Ok(n) if n > 0 => Ok(n),
            _ => Err(NumberChange::NotANumber(raw.to_string())),
        },
        NumberChange::BothWays,
    )?;
    if c.signed() && at_creation {
        return Err(NumberChange::SignAtCreation);
    }
    let mut out = c.apply(current);
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

/// Why a passage could not be replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Replace {
    /// It is not there.
    Nowhere,
    /// It is there this many times.
    MoreThanOnce(usize),
}

/// The text with one passage replaced; it must be there once.
pub fn replace_once(text: &str, old: &str, by: &str) -> Result<String, Replace> {
    let found = if old.is_empty() {
        0
    } else {
        text.matches(old).count()
    };
    match found {
        0 => Err(Replace::Nowhere),
        1 => Ok(text.replacen(old, by, 1)),
        n => Err(Replace::MoreThanOnce(n)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn a_change_applies_as_v1s() {
        let cases: [(&[&str], &[&str], &[&str]); 8] = [
            (&["a"], &["x"], &["x", "a"]),
            (&["+a"], &["x"], &["x", "a"]),
            (&["-x"], &["x", "y"], &["y"]),
            (&["=a,b"], &["x"], &["a", "b"]),
            (&["="], &["x"], &[]),
            (&[], &["x"], &[]),
            (&["a, b"], &[], &["a", " b"]),
            (&["+a", "-x"], &["x"], &["a"]),
        ];
        for (given, current, want) in cases {
            let c = SetChange::parse(&s(given), |_, v| Ok::<_, ()>(v.to_string()), ()).unwrap();
            assert_eq!(c.apply(&s(current)), s(want), "{given:?} on {current:?}");
        }
    }

    #[test]
    fn a_replace_and_a_sign_together_are_refused() {
        let c = SetChange::parse(
            &s(&["=a", "+b"]),
            |_, v| Ok::<_, &str>(v.to_string()),
            "both",
        );
        assert_eq!(c.unwrap_err(), "both");
        assert!(
            SetChange::parse(&s(&["+a"]), |_, v| Ok::<_, ()>(v.to_string()), ())
                .unwrap()
                .signed()
        );
    }

    #[test]
    fn numbers_are_sorted_once_each() {
        let got = numbers(&s(&["3,1", "+3"]), &[2], false).unwrap();
        assert_eq!(got, [1, 2, 3]);
        assert_eq!(
            numbers(&s(&["x"]), &[], false).unwrap_err(),
            NumberChange::NotANumber("x".into())
        );
        assert_eq!(
            numbers(&s(&["0"]), &[], false).unwrap_err(),
            NumberChange::NotANumber("0".into())
        );
        assert_eq!(
            numbers(&s(&["+1"]), &[], true).unwrap_err(),
            NumberChange::SignAtCreation
        );
        assert_eq!(
            numbers(&s(&["=1", "-2"]), &[], false).unwrap_err(),
            NumberChange::BothWays
        );
    }

    #[test]
    fn a_passage_is_replaced_once() {
        assert_eq!(replace_once("a b a", "b", "c"), Ok("a c a".into()));
        assert_eq!(
            replace_once("a b a", "a", "c"),
            Err(Replace::MoreThanOnce(2))
        );
        assert_eq!(replace_once("a", "z", "c"), Err(Replace::Nowhere));
        assert_eq!(replace_once("a", "", "c"), Err(Replace::Nowhere));
    }
}
