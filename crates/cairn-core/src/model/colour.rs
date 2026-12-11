//! The fourteen colours a label or a workspace wears.

/// The colours, by name.
pub const COLOURS: [&str; 14] = [
    "rosewater",
    "flamingo",
    "pink",
    "mauve",
    "red",
    "maroon",
    "peach",
    "yellow",
    "green",
    "teal",
    "sky",
    "sapphire",
    "blue",
    "lavender",
];

/// The colour a name says, written the one way.
pub fn parse(given: &str) -> Option<&'static str> {
    let name = given.trim().to_lowercase();
    COLOURS.iter().copied().find(|c| *c == name)
}

/// The colour read off a name when none was chosen: the same name, the same
/// colour, everywhere.
pub fn of(name: &str) -> &'static str {
    let mut sum: u32 = 2_166_136_261;
    for b in name.bytes() {
        sum = (sum ^ u32::from(b)).wrapping_mul(16_777_619);
    }
    COLOURS[(sum % 14) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_read_off_a_name_is_v1s() {
        let cases = [
            ("spec", "blue"),
            ("home", "pink"),
            ("work", "green"),
            ("", "teal"),
        ];
        for (name, want) in cases {
            assert_eq!(of(name), want, "{name}");
        }
        assert_eq!(parse(" Green "), Some("green"));
        assert_eq!(parse("grey"), None);
    }
}
