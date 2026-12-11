//! A task's title written with its fields: `#label`, `!priority`, `^deadline`.

use crate::input::day::Day;
use crate::model::label;
use crate::model::rule::weekday;
use crate::model::words::Priority;

/// A title, and the fields its signs gave.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Signed {
    /// The title, the signs read taken out.
    pub title: String,
    /// The labels `#` gave.
    pub labels: Vec<String>,
    /// The priority `!` gave.
    pub priority: Option<Priority>,
    /// The deadline `^` gave.
    pub deadline: Option<Day>,
}

/// Reads the signs of a title, on a day: a word not understood stays in the title, and `\` keeps a sign as text.
pub fn signs(title: &str, today: Day) -> Signed {
    let mut signed = Signed::default();
    let mut kept = vec![];
    let mut read = false;
    for word in title.split_whitespace() {
        let (sign, rest) = word.split_at(word.chars().next().map_or(0, char::len_utf8));
        let label = || {
            let digits = rest.bytes().all(|b| b.is_ascii_digit());
            (!digits).then(|| label::named(rest).ok()).flatten()
        };
        let deadline = || {
            Day::read(rest, today).ok().or_else(|| {
                let d = i64::from(weekday(&rest.to_lowercase())?);
                Some(today.plus((d - today.since_monday()).rem_euclid(7)))
            })
        };
        match sign {
            "#" if let Some(l) = label() => signed.labels.push(l),
            "!" if let Some(p) = Priority::from_word(&rest.to_lowercase()) => {
                signed.priority = Some(p)
            }
            "^" if let Some(d) = deadline() => signed.deadline = Some(d),
            "\\" if rest.starts_with(['#', '!', '^']) => kept.push(rest),
            _ => {
                kept.push(word);
                continue;
            }
        }
        read = true;
    }
    signed.title = match read {
        true => kept.join(" "),
        false => title.to_string(),
    };
    signed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_signs_of_a_title_give_its_fields_and_nothing_is_guessed() {
        let today = Day::parse("2026-12-08").unwrap();
        let day = |s: &str| Day::parse(s);
        type Case<'a> = (
            &'a str,
            &'a str,
            &'a [&'a str],
            Option<Priority>,
            Option<Day>,
        );
        let cases: [Case; 12] = [
            ("Review PR", "Review PR", &[], None, None),
            (
                "Review PR #review !high ^friday",
                "Review PR",
                &["review"],
                Some(Priority::High),
                day("2026-12-11"),
            ),
            ("Pay #Bills #home", "Pay", &["bills", "home"], None, None),
            ("Ship ^2026-12-24", "Ship", &[], None, day("2026-12-24")),
            ("Ship ^+3d", "Ship", &[], None, day("2026-12-11")),
            ("Ship ^tuesday", "Ship", &[], None, day("2026-12-08")),
            ("Fix #12 now", "Fix #12 now", &[], None, None),
            ("Say hi !loud", "Say hi !loud", &[], None, None),
            ("Meet ^someday", "Meet ^someday", &[], None, None),
            (
                "Use \\#tag and \\!high",
                "Use #tag and !high",
                &[],
                None,
                None,
            ),
            ("C# !low", "C#", &[], Some(Priority::Low), None),
            ("Wow ! # ^", "Wow ! # ^", &[], None, None),
        ];
        for (said, title, labels, priority, deadline) in cases {
            let want = Signed {
                title: title.into(),
                labels: labels.iter().map(|l| l.to_string()).collect(),
                priority,
                deadline,
            };
            assert_eq!(signs(said, today), want, "{said}");
        }
    }
}
