//! The name of a label.

use crate::input::text::breaks_a_line;
use crate::refusal::Reason;

fn unaccented(c: char) -> char {
    match c {
        'à'..='å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ì'..='ï' => 'i',
        'ñ' => 'n',
        'ò'..='ö' => 'o',
        'ù'..='ü' => 'u',
        'ý' | 'ÿ' => 'y',
        _ => c,
    }
}

/// A name read as a label is written: lower case, no accent, words joined by a dash.
pub fn folded(raw: &str) -> String {
    let lower: String = raw.trim().to_lowercase().chars().map(unaccented).collect();
    lower
        .split(|c: char| c == '-' || c == '_' || c == '/' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// The label a name gives, or why it gives none.
pub fn named(raw: &str) -> Result<String, Reason> {
    if raw.trim().chars().any(breaks_a_line) {
        return Err(Reason::LabelNotOneLine);
    }
    let name = folded(raw);
    if name.is_empty() {
        return Err(Reason::LabelRequired);
    }
    if name.contains(':') {
        return Err(Reason::LabelHasNoFamily);
    }
    if name
        .chars()
        .any(|c| !c.is_ascii_lowercase() && !c.is_ascii_digit() && c != '-' && c != '.')
    {
        return Err(Reason::LabelHolds);
    }
    Ok(name)
}

/// A filter on labels: a task keeps it with one of its labels, or with none of them when it says not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pill {
    /// The labels, any of which keeps a task.
    pub any: Vec<String>,
    /// Whether it keeps the tasks with none of them instead.
    pub not: bool,
}

impl Pill {
    /// The pill a word says: `a|b` for one or the other, `-a` for not.
    pub fn read(said: &str) -> Result<Pill, Reason> {
        let said = said.trim();
        let (not, rest) = match said.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, said),
        };
        let any = rest.split('|').map(named).collect::<Result<Vec<_>, _>>()?;
        Ok(Pill { any, not })
    }

    /// The word that says it.
    pub fn word(&self) -> String {
        let any = self.any.join("|");
        match self.not {
            true => format!("-{any}"),
            false => any,
        }
    }

    /// Whether a task with these labels is kept.
    pub fn keeps(&self, labels: &[String]) -> bool {
        self.any.iter().any(|l| labels.contains(l)) != self.not
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pill_keeps_one_label_or_another_or_none_of_them() {
        let has = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        type Case<'a> = (&'a str, Result<&'a str, Reason>, &'a [&'a str], bool);
        let cases: [Case; 7] = [
            ("core", Ok("core"), &["core", "docs"], true),
            ("Core|Sync", Ok("core|sync"), &["sync"], true),
            ("core|sync", Ok("core|sync"), &["docs"], false),
            ("-wip", Ok("-wip"), &["docs"], true),
            ("-wip|draft", Ok("-wip|draft"), &["draft"], false),
            ("core|", Err(Reason::LabelRequired), &[], false),
            ("-", Err(Reason::LabelRequired), &[], false),
        ];
        for (said, word, labels, kept) in cases {
            let pill = Pill::read(said);
            assert_eq!(
                pill.as_ref().map(Pill::word).map_err(|r| *r),
                word.map(String::from),
                "{said}"
            );
            if let Ok(p) = pill {
                assert_eq!(p.keeps(&has(labels)), kept, "{said} {labels:?}");
            }
        }
    }

    #[test]
    fn a_label_is_named_as_v1_names_it() {
        let cases = [
            ("Spec", Ok("spec")),
            ("  Café au lait ", Ok("cafe-au-lait")),
            ("a_b/c", Ok("a-b-c")),
            ("v1.2", Ok("v1.2")),
            ("", Err(Reason::LabelRequired)),
            ("a\nb", Err(Reason::LabelNotOneLine)),
            ("area:home", Err(Reason::LabelHasNoFamily)),
            ("x!", Err(Reason::LabelHolds)),
        ];
        for (raw, want) in cases {
            assert_eq!(named(raw), want.map(String::from), "{raw:?}");
        }
    }
}
