//! Fluent lookup.

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

const EN: &[&str] = &[
    include_str!("../locales/en/catalog.ftl"),
    include_str!("../locales/en/render.ftl"),
    include_str!("../locales/en/refusal.ftl"),
    include_str!("../locales/en/desktop.ftl"),
];
const FR: &[&str] = &[
    include_str!("../locales/fr/catalog.ftl"),
    include_str!("../locales/fr/render.ftl"),
    include_str!("../locales/fr/refusal.ftl"),
    include_str!("../locales/fr/desktop.ftl"),
];

/// A language cairn speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    /// English, and what any other language falls back to.
    #[default]
    En,
    /// French.
    Fr,
}

impl Lang {
    /// The language a locale such as `fr_FR.UTF-8` names; English for any other.
    pub fn of(locale: &str) -> Lang {
        match locale.get(..2) {
            Some("fr") => Lang::Fr,
            _ => Lang::En,
        }
    }

    /// The language the setting `language` names; `system` follows the locale.
    pub fn chosen(setting: &str, locale: &str) -> Lang {
        match setting {
            "en" => Lang::En,
            "fr" => Lang::Fr,
            _ => Lang::of(locale),
        }
    }

    /// The locale of this process: `LC_ALL`, `LC_MESSAGES`, then `LANG`.
    pub fn locale() -> String {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
            .unwrap_or_default()
    }
}

fn made(
    lang: unic_langid::LanguageIdentifier,
    sources: &[&[&str]],
) -> FluentBundle<FluentResource> {
    let mut b = FluentBundle::new_concurrent(vec![lang]);
    b.set_use_isolating(false);
    for src in sources.iter().flat_map(|s| s.iter()) {
        if let Ok(r) = FluentResource::try_new((*src).to_string()) {
            b.add_resource_overriding(r);
        }
    }
    b
}

fn bundle(lang: Lang) -> &'static FluentBundle<FluentResource> {
    static B: OnceLock<[FluentBundle<FluentResource>; 2]> = OnceLock::new();
    let both = B.get_or_init(|| {
        [
            made(unic_langid::langid!("en"), &[EN]),
            made(unic_langid::langid!("fr"), &[EN, FR]),
        ]
    });
    &both[lang as usize]
}

static SPOKEN: AtomicU8 = AtomicU8::new(0);

/// Makes `message` speak a language, in the whole process.
pub fn speak(lang: Lang) {
    SPOKEN.store(lang as u8, Ordering::Relaxed);
}

/// The language `message` speaks.
pub fn spoken() -> Lang {
    match SPOKEN.load(Ordering::Relaxed) {
        1 => Lang::Fr,
        _ => Lang::En,
    }
}

/// The text a Fluent id names in the language spoken, with its arguments; none for an unknown id.
pub fn message(id: &str, args: &[(&str, &str)]) -> Option<String> {
    message_in(spoken(), id, args)
}

/// The text a Fluent id names in a language, with its arguments; none for an unknown id.
pub fn message_in(lang: Lang, id: &str, args: &[(&str, &str)]) -> Option<String> {
    let b = bundle(lang);
    let pattern = b.get_message(id)?.value()?;
    let mut fa = FluentArgs::new();
    for (k, v) in args {
        match v.parse::<i64>() {
            Ok(n) if n.to_string() == *v => fa.set(*k, FluentValue::from(n)),
            _ => fa.set(*k, FluentValue::from(*v)),
        }
    }
    let mut errors = vec![];
    Some(keys(&b.format_pattern(pattern, Some(&fa), &mut errors)))
}

/// The text with the command key ⌘ drawn as this system draws it.
pub fn keys(s: &str) -> String {
    keys_in(s, cfg!(target_os = "macos"))
}

fn keys_in(s: &str, mac: bool) -> String {
    match mac {
        true => s.to_string(),
        false => s.replace('⌘', "⌃"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_read_as_the_system_draws_them() {
        let cases = [
            ("⌘K", true, "⌘K"),
            ("⌘K", false, "⌃K"),
            (
                "⌘⇧D to pair · ⌘Z brings back",
                false,
                "⌃⇧D to pair · ⌃Z brings back",
            ),
            ("⇧X", false, "⇧X"),
        ];
        for (s, mac, want) in cases {
            assert_eq!(keys_in(s, mac), want, "{s}");
        }
    }

    fn ids(sources: &[&str]) -> std::collections::BTreeSet<String> {
        sources
            .iter()
            .flat_map(|s| s.lines())
            .filter_map(|l| l.split_once(" =").map(|(id, _)| id))
            .filter(|id| !id.is_empty() && !id.starts_with([' ', '#', '.']))
            .map(String::from)
            .collect()
    }

    #[test]
    fn a_count_takes_the_plural_of_its_language() {
        let tasks = |n| message_in(Lang::Fr, "desktop-labels-tasks", &[("tasks", n)]);
        assert_eq!(tasks("1").as_deref(), Some("1 tâche"));
        assert_eq!(tasks("0").as_deref(), Some("0 tâche"));
        assert_eq!(tasks("2").as_deref(), Some("2 tâches"));
    }

    #[test]
    fn every_english_word_is_in_french() {
        let missing: Vec<String> = ids(EN).difference(&ids(FR)).cloned().collect();
        assert!(missing.is_empty(), "{} missing: {missing:?}", missing.len());
        assert!(ids(FR).is_subset(&ids(EN)));
    }
}
