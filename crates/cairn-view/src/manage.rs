//! The settings as the window lists them: one level at a time, found by a word.

use cairn_text::Lang;
use serde_json::Value as J;

/// One setting of a level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    /// Its key, dotted: `window.theme`.
    pub key: String,
    /// What it is called.
    pub name: String,
    /// What it does.
    pub says: String,
    /// The value in force.
    pub value: String,
    /// Where the value comes from: a level, or `default`.
    pub from: String,
    /// Whether this level sets it, so it can go back to what is under it.
    pub here: bool,
    /// The kind of value it takes: `bool`, `words`, `percent`, `colour`, …
    pub kind: String,
    /// The values it may take, each with what it is called.
    pub choices: Vec<(String, String)>,
    /// The section it stands under: `look`, `tabs`, `time`, `archive`, `backup`, `agent` or `sync`.
    pub section: String,
}

const SECTIONS: [&str; 8] = [
    "look", "tabs", "time", "archive", "backup", "agent", "sync", "columns",
];

fn section(key: &str) -> &'static str {
    match key.split('.').next().unwrap_or_default() {
        "columns" => "columns",
        "pages" | "series" => "tabs",
        "time" | "focus" => "time",
        "archive" => "archive",
        "backup" => "backup",
        "agents" | "approach" | "git" => "agent",
        "sync" => "sync",
        _ => "look",
    }
}

fn say(lang: Lang, id: &str) -> String {
    cairn_text::message_in(lang, id, &[]).unwrap_or_default()
}

/// The settings a level can hold, as `config.show` gives them, whose key, name or words hold what is typed.
pub fn settings(shown: &J, level: &str, typed: &str, lang: Lang) -> Vec<Setting> {
    let typed = typed.trim().to_lowercase();
    let text = |j: &J, k: &str| j[k].as_str().unwrap_or_default().to_string();
    let mut rows: Vec<Setting> = shown["settings"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter(|s| {
            s["kind"] != "kept"
                && s["levels"]
                    .as_array()
                    .is_some_and(|l| l.iter().any(|l| l == level))
        })
        .map(|s| {
            let key = text(s, "key");
            let id = format!("desktop-setting-{}", key.replace(['.', '_'], "-"));
            let from = text(s, "from");
            let choices = s["choices"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter()
                .filter_map(J::as_str)
                .map(|w| {
                    let said = cairn_text::message_in(lang, &format!("{id}-{w}"), &[])
                        .unwrap_or_else(|| w.to_string());
                    (w.to_string(), said)
                })
                .collect();
            Setting {
                kind: text(s, "kind"),
                choices,
                name: say(lang, &id),
                says: say(lang, &format!("{id}-says")),
                value: text(s, "value"),
                here: from == level,
                from,
                section: section(&key).to_string(),
                key,
            }
        })
        .filter(|s| {
            typed.is_empty()
                || [&s.key, &s.name, &s.says]
                    .iter()
                    .any(|w| w.to_lowercase().contains(&typed))
        })
        .collect();
    rows.sort_by_key(|s| SECTIONS.iter().position(|x| *x == s.section));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_level_lists_its_settings_and_a_word_finds_one() {
        let shown = json!({"settings": [
            {"key": "window.theme", "value": "dusk", "from": "person", "levels": ["device", "person"]},
            {"key": "series.on", "value": "false", "from": "default", "levels": ["board"]},
            {"key": "window.keep_sizes", "value": "true", "from": "default", "levels": ["device", "person"]},
            {"key": "window.sizes", "value": "1,1", "from": "device", "levels": ["device"], "kind": "kept"},
        ]});
        let keys = |level, typed| -> Vec<(String, bool)> {
            settings(&shown, level, typed, Lang::En)
                .into_iter()
                .map(|s| (s.key, s.here))
                .collect()
        };
        assert_eq!(
            keys("person", ""),
            [
                ("window.theme".to_string(), true),
                ("window.keep_sizes".to_string(), false)
            ]
        );
        assert_eq!(
            keys("device", "THEME"),
            [("window.theme".to_string(), false)]
        );
        assert_eq!(keys("board", "colours"), []);
        assert!(keys("device", "").iter().all(|(k, _)| k != "window.sizes"));
        let all = settings(&shown, "device", "", Lang::En);
        assert!(all.iter().all(|s| !s.name.is_empty() && !s.says.is_empty()));
    }

    #[test]
    fn each_setting_stands_under_its_section_in_their_order() {
        let keys = [
            "agents.notify",
            "time.weekends",
            "window.theme",
            "series.on",
            "archive.days",
            "approach.label",
            "git.on",
            "workspace.colour",
            "pages.tasks",
            "focus.session",
            "sync.server",
            "backup.every",
        ];
        let shown = json!({"settings": keys.map(|k| json!({"key": k, "levels": ["board"]}))});
        let got: Vec<(String, String)> = settings(&shown, "board", "", Lang::En)
            .into_iter()
            .map(|s| (s.section, s.key))
            .collect();
        let want = [
            ("look", "window.theme"),
            ("look", "workspace.colour"),
            ("tabs", "series.on"),
            ("tabs", "pages.tasks"),
            ("time", "time.weekends"),
            ("time", "focus.session"),
            ("archive", "archive.days"),
            ("backup", "backup.every"),
            ("agent", "agents.notify"),
            ("agent", "approach.label"),
            ("agent", "git.on"),
            ("sync", "sync.server"),
        ]
        .map(|(a, b)| (a.to_string(), b.to_string()));
        assert_eq!(got, want);
    }

    #[test]
    fn a_setting_of_words_says_each_word_in_the_language() {
        let shown = json!({"settings": [
            {"key": "pages.time", "value": "on", "from": "default", "levels": ["board"],
             "kind": "words", "choices": ["on", "hidden", "off"]},
            {"key": "workspace.colour", "value": "", "from": "default", "levels": ["board"],
             "kind": "colour", "choices": ["teal"]},
        ]});
        let got = settings(&shown, "board", "", Lang::Fr);
        assert_eq!(got[1].kind, "words");
        assert_eq!(
            got[1].choices,
            [("on", "Affichée"), ("hidden", "Cachée"), ("off", "Éteinte")]
                .map(|(w, s)| (w.to_string(), s.to_string()))
        );
        assert_eq!(got[0].choices, [("teal".to_string(), "teal".to_string())]);
    }
}
