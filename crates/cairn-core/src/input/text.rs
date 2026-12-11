//! A title is one line; a description is text.

/// Why a text was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextError {
    /// The title is empty.
    TitleRequired,
    /// The title breaks a line or hides a character.
    NotOneLine,
    /// The text holds a character that is not text.
    NotText,
}

fn hides(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}' | '\u{6dd}' | '\u{70f}'
        | '\u{8e2}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}'
        | '\u{110bd}' | '\u{110cd}' | '\u{13430}'..='\u{1343f}' | '\u{1bca0}'..='\u{1bca3}'
        | '\u{1d173}'..='\u{1d17a}' | '\u{e0001}' | '\u{e0020}'..='\u{e007f}')
}

/// Whether a character breaks a line or hides in it.
pub fn breaks_a_line(c: char) -> bool {
    c.is_control() || c == '\u{2028}' || c == '\u{2029}' || hides(c)
}

/// A title: trimmed, one line, nothing hidden.
pub fn title(raw: &str) -> Result<String, TextError> {
    let t = raw.trim();
    if t.is_empty() {
        return Err(TextError::TitleRequired);
    }
    if t.chars().any(breaks_a_line) {
        return Err(TextError::NotOneLine);
    }
    Ok(t.to_string())
}

/// A description: text, line breaks and tabs.
pub fn prose(raw: &str) -> Result<String, TextError> {
    let said = raw.replace("\r\n", "\n");
    if said
        .chars()
        .any(|c| (c.is_control() && c != '\n' && c != '\t') || hides(c))
    {
        return Err(TextError::NotText);
    }
    Ok(said)
}

/// Whether every thing named sits somewhere in what was said, case aside.
pub fn reaches(said: &[String], named: &[String]) -> bool {
    let said: Vec<String> = said.iter().map(|s| s.to_lowercase()).collect();
    let named: Vec<String> = named
        .iter()
        .map(|n| n.to_lowercase())
        .filter(|n| !n.is_empty())
        .collect();
    !named.is_empty() && named.iter().all(|n| said.iter().any(|s| s.contains(n)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_one_line_of_text() {
        let cases = [
            ("Write the spec", Ok("Write the spec")),
            ("  Write  ", Ok("Write")),
            ("", Err(TextError::TitleRequired)),
            ("   ", Err(TextError::TitleRequired)),
            ("a\nb", Err(TextError::NotOneLine)),
            ("a\u{2028}b", Err(TextError::NotOneLine)),
            ("a\u{200b}b", Err(TextError::NotOneLine)),
        ];
        for (raw, want) in cases {
            assert_eq!(title(raw), want.map(String::from), "{raw:?}");
        }
    }

    #[test]
    fn a_description_keeps_lines_and_tabs_only() {
        assert_eq!(prose("a\r\nb\tc"), Ok("a\nb\tc".into()));
        assert_eq!(prose("a\u{7}"), Err(TextError::NotText));
        assert_eq!(prose("a\u{202e}"), Err(TextError::NotText));
    }
}
