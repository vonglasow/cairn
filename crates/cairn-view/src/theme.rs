//! A base16 colour scheme turned into every colour a screen draws with, and the contrasts it is held to.

use cairn_core::model::colour::COLOURS;
use std::collections::{BTreeMap, HashMap};

/// The schemes every device carries, by name.
pub const SHIPPED: [(&str, &str); 9] = [
    (
        "default",
        include_str!("../../../assets/schemes/default.yaml"),
    ),
    (
        "catppuccin-latte",
        include_str!("../../../assets/schemes/catppuccin-latte.yaml"),
    ),
    (
        "catppuccin-mocha",
        include_str!("../../../assets/schemes/catppuccin-mocha.yaml"),
    ),
    (
        "dracula",
        include_str!("../../../assets/schemes/dracula.yaml"),
    ),
    (
        "gruvbox-dark",
        include_str!("../../../assets/schemes/gruvbox-dark.yaml"),
    ),
    (
        "gruvbox-light",
        include_str!("../../../assets/schemes/gruvbox-light.yaml"),
    ),
    ("nord", include_str!("../../../assets/schemes/nord.yaml")),
    (
        "solarized-dark",
        include_str!("../../../assets/schemes/solarized-dark.yaml"),
    ),
    (
        "solarized-light",
        include_str!("../../../assets/schemes/solarized-light.yaml"),
    ),
];

/// How many colour roles there are, labels left out.
pub const TOKENS: usize = 54;

/// Why a scheme cannot be read.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SchemeError {
    /// The file is no base16 scheme.
    #[error("{0}: not a base16 scheme cairn can make sense of: {1}")]
    NotAScheme(String, String),
    /// A slot of the palette is missing.
    #[error("{0}: palette.{1} is not said, and a base16 palette says all sixteen")]
    SlotMissing(String, String),
    /// A value is no colour.
    #[error("{0}: {1} {2:?} is not a colour, written #rrggbb")]
    NotAColour(String, String, String),
    /// A token or label no screen knows.
    #[error("{0}: {1} is not a token cairn knows")]
    NoSuchToken(String, String),
}

/// A colour and its opacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Opacity.
    pub a: u8,
}

impl Rgba {
    /// Black.
    pub const BLACK: Rgba = Rgba {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };
    /// White.
    pub const WHITE: Rgba = Rgba {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };

    fn read(said: &str) -> Option<Rgba> {
        let hex = said.strip_prefix('#').unwrap_or(said);
        let v = u32::from_str_radix(hex, 16).ok()?;
        let v = match hex.len() {
            6 => v << 8 | 0xff,
            8 => v,
            _ => return None,
        };
        let [r, g, b, a] = v.to_be_bytes();
        Some(Rgba { r, g, b, a })
    }

    /// The colour written `#rrggbbaa`.
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
    }

    fn mix(self, o: Rgba, t: f64) -> Rgba {
        let to =
            |x: u8, y: u8| (f64::from(x) + (f64::from(y) - f64::from(x)) * t + 0.5).floor() as u8;
        Rgba {
            r: to(self.r, o.r),
            g: to(self.g, o.g),
            b: to(self.b, o.b),
            a: 255,
        }
    }

    fn alpha(self, a: u8) -> Rgba {
        Rgba { a, ..self }
    }

    fn lit(self) -> f64 {
        let straight = |v: u8| {
            let f = f64::from(v) / 255.0;
            if v <= 10 {
                f / 12.92
            } else {
                ((f + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * straight(self.r) + 0.7152 * straight(self.g) + 0.0722 * straight(self.b)
    }
}

/// Every colour of a scheme, by role: `surface.back`, `label.red`.
pub type Colours = BTreeMap<String, Rgba>;

/// A scheme: its palette, and the roles and labels it sets itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scheme {
    /// Its name.
    pub name: String,
    variant: String,
    palette: [Rgba; 16],
    tokens: BTreeMap<String, Rgba>,
    labels: BTreeMap<String, Rgba>,
}

#[derive(serde::Deserialize, Default)]
struct File {
    #[serde(default)]
    name: String,
    #[serde(default)]
    variant: String,
    #[serde(default)]
    palette: HashMap<String, String>,
    #[serde(default)]
    cairn: Own,
}

#[derive(serde::Deserialize, Default)]
struct Own {
    #[serde(default)]
    tokens: BTreeMap<String, String>,
    #[serde(default)]
    labels: BTreeMap<String, String>,
}

fn colours(
    slug: &str,
    under: &str,
    said: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, Rgba>, SchemeError> {
    said.iter()
        .map(|(k, v)| {
            Rgba::read(v).map(|c| (k.clone(), c)).ok_or_else(|| {
                SchemeError::NotAColour(slug.into(), format!("{under}{k}"), v.clone())
            })
        })
        .collect()
}

impl Scheme {
    /// A scheme from its YAML file.
    pub fn parse(slug: &str, text: &str) -> Result<Scheme, SchemeError> {
        let f: File = serde_saphyr::from_str(text)
            .map_err(|e| SchemeError::NotAScheme(slug.into(), e.to_string()))?;
        let mut palette = [Rgba::BLACK; 16];
        for (i, at) in palette.iter_mut().enumerate() {
            let slot = format!("base{i:02X}");
            let said = f
                .palette
                .get(&slot)
                .ok_or_else(|| SchemeError::SlotMissing(slug.into(), slot.clone()))?;
            *at = Rgba::read(said).ok_or_else(|| {
                SchemeError::NotAColour(slug.into(), format!("palette.{slot}"), said.clone())
            })?;
        }
        let s = Scheme {
            name: f.name,
            variant: f.variant,
            palette,
            tokens: colours(slug, "cairn.tokens.", &f.cairn.tokens)?,
            labels: colours(slug, "cairn.labels.", &f.cairn.labels)?,
        };
        let known = s.derived();
        let unknown = s
            .tokens
            .keys()
            .find(|k| !known.contains_key(*k) || k.starts_with("label."))
            .map(|k| format!("cairn.tokens.{k}"))
            .or_else(|| {
                s.labels
                    .keys()
                    .find(|k| !COLOURS.contains(&k.as_str()))
                    .map(|k| format!("cairn.labels.{k}"))
            });
        match unknown {
            Some(k) => Err(SchemeError::NoSuchToken(slug.into(), k)),
            None => Ok(s),
        }
    }

    /// A scheme every device carries.
    pub fn shipped(slug: &str) -> Option<Scheme> {
        let (_, text) = SHIPPED.iter().find(|(s, _)| *s == slug)?;
        Scheme::parse(slug, text).ok()
    }

    /// Whether it is light: dark ink on a light ground.
    pub fn light(&self) -> bool {
        match self.variant.as_str() {
            "light" => true,
            "dark" => false,
            _ => self.palette[0].lit() > self.palette[5].lit(),
        }
    }

    /// Every colour, the scheme's own tokens over what its palette gives.
    pub fn colours(&self) -> Colours {
        let mut c = self.derived();
        for (k, v) in &self.tokens {
            c.insert(k.clone(), *v);
        }
        c
    }

    fn derived(&self) -> Colours {
        let p = self.palette;
        let (bg, fg, accent) = (p[0x0], p[0x5], p[0xD]);
        let ramp = |t: f64| bg.mix(fg, t);
        let (faint, low) = if self.light() {
            (0.86, 0.70)
        } else {
            (0.78, 0.58)
        };
        let (control, danger) = (ramp(0.19), bg.mix(p[0x8], 0.18));
        let (danger_lit, accent_lit) = (danger.mix(fg, 0.08), accent.mix(fg, 0.15));
        let veil = bg.mix(Rgba::BLACK, 0.5);
        let mut c: Colours = [
            ("surface.back", bg),
            ("surface.ground", ramp(0.04)),
            ("surface.card", ramp(0.08)),
            ("surface.hover", ramp(0.11)),
            ("surface.tint", bg.mix(accent, 0.15)),
            ("surface.raised", ramp(0.16)),
            ("surface.field", ramp(0.02)),
            ("surface.control", control),
            ("surface.control_lit", ramp(0.27)),
            ("surface.chip_on_control", ramp(0.06)),
            ("surface.chip_on_control_lit", ramp(0.14)),
            ("surface.ghost", bg.mix(accent, 0.28)),
            ("surface.veil", veil.alpha(158)),
            ("surface.veil_light", veil.alpha(79)),
            ("line.rule", ramp(0.09)),
            ("line.raised", ramp(0.25)),
            ("line.edge", ramp(0.45)),
            ("line.selected", ramp(0.55)),
            ("ink.text", fg),
            ("ink.faint", ramp(faint)),
            ("ink.low", ramp(low)),
            ("ink.on_tint", fg.mix(accent, 0.40)),
            ("ink.on_accent", bg),
            ("accent.base", accent),
            ("accent.lit", accent_lit),
            ("accent.halo", accent.alpha(38)),
            ("accent.glow", accent.alpha(76)),
            ("accent.chip", accent.mix(bg, 0.15)),
            ("accent.lit_chip", accent_lit.mix(bg, 0.15)),
            ("state.late", p[0x9]),
            ("state.done", p[0xB]),
            ("state.wrong", p[0x8].mix(fg, 0.5)),
            ("state.danger", danger),
            ("state.danger_lit", danger_lit),
            ("state.danger_chip", danger.mix(bg, 0.5)),
            ("state.danger_lit_chip", danger_lit.mix(bg, 0.5)),
            ("priority.critical", p[0x8]),
            ("priority.high", p[0xA]),
            ("priority.normal", p[0xC]),
            ("priority.low", ramp(0.5)),
            ("standing.dropped.back", control),
            ("standing.dropped.ink", ramp(faint)),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        for (state, slot) in [("active", p[0xB]), ("on-hold", p[0xA]), ("reached", p[0xD])] {
            c.insert(format!("standing.{state}.back"), bg.mix(slot, 0.18));
            c.insert(format!("standing.{state}.ink"), slot);
        }
        for (i, t) in [0.30, 0.38, 0.46].into_iter().enumerate() {
            c.insert(format!("stones.{i}.light"), ramp(t));
            c.insert(format!("stones.{i}.dark"), ramp(t).mix(bg, 0.4));
        }
        let labels = [
            ("red", p[0x8]),
            ("peach", p[0x9]),
            ("yellow", p[0xA]),
            ("green", p[0xB]),
            ("teal", p[0xC]),
            ("blue", p[0xD]),
            ("mauve", p[0xE]),
            ("flamingo", p[0xF]),
            ("maroon", p[0x8].mix(p[0x9], 0.4)),
            ("pink", p[0x8].mix(p[0xE], 0.5)),
            ("rosewater", p[0x8].mix(fg, 0.55)),
            ("sky", p[0xC].mix(p[0xD], 0.5)),
            ("sapphire", p[0xC].mix(p[0xD], 0.75)),
            ("lavender", p[0xD].mix(p[0xE], 0.4).mix(fg, 0.3)),
        ];
        for (name, said) in labels {
            let said = self.labels.get(name).copied().unwrap_or(said);
            let said = if self.light() {
                said.mix(fg, 0.45)
            } else {
                said
            };
            c.insert(format!("label.{name}"), said);
        }
        c
    }
}

/// The ground a label of that colour is drawn on, a fifth of it over a card, and its ink.
pub fn label_pill(c: &Colours, colour: &str) -> (Rgba, Rgba) {
    let card = c.get("surface.card").copied().unwrap_or(Rgba::BLACK);
    match c.get(&format!("label.{colour}")) {
        Some(ink) => {
            let fifth = |a: u8, b: u8| ((u16::from(a) + 4 * u16::from(b)) / 5) as u8;
            let ground = Rgba {
                r: fifth(ink.r, card.r),
                g: fifth(ink.g, card.g),
                b: fifth(ink.b, card.b),
                a: 255,
            };
            (ground, *ink)
        }
        None => (
            c.get("surface.control").copied().unwrap_or(card),
            c.get("ink.faint").copied().unwrap_or(card),
        ),
    }
}

/// How far apart two colours read, from 1 to 21.
pub fn contrast(a: Rgba, b: Rgba) -> f64 {
    let (x, y) = (a.lit(), b.lit());
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

const HELD: [(&str, &str, f64); 22] = [
    ("ink.text", "surface.back", 4.5),
    ("ink.text", "surface.raised", 4.5),
    ("ink.text", "surface.ground", 4.5),
    ("ink.faint", "surface.card", 4.5),
    ("ink.faint", "surface.raised", 4.5),
    ("ink.faint", "surface.back", 4.5),
    ("ink.faint", "surface.ground", 4.5),
    ("ink.low", "surface.card", 3.0),
    ("ink.on_tint", "surface.tint", 4.5),
    ("accent.base", "surface.back", 4.5),
    ("accent.base", "surface.card", 3.0),
    ("state.wrong", "surface.back", 4.5),
    ("state.late", "surface.back", 4.5),
    ("state.late", "surface.raised", 4.5),
    ("state.late", "surface.card", 3.0),
    ("line.edge", "surface.back", 3.0),
    ("line.edge", "surface.raised", 2.0),
    ("surface.raised", "surface.back", 1.3),
    ("surface.ground", "surface.back", 1.08),
    ("surface.raised", "surface.ground", 1.15),
    ("line.rule", "surface.ground", 1.2),
    ("line.raised", "surface.raised", 1.2),
];

/// Every pair of colours that reads too close.
pub fn shortfalls(c: &Colours) -> Vec<String> {
    let at = |k: &str| c.get(k).copied().unwrap_or(Rgba::BLACK);
    let pairs = HELD.iter().map(|&(said, on, needs)| {
        (
            said.to_string(),
            on.to_string(),
            contrast(at(said), at(on)),
            needs,
        )
    });
    let pills = COLOURS.iter().map(|name| {
        let (ground, ink) = label_pill(c, name);
        (
            format!("label.{name}"),
            "its pill".to_string(),
            contrast(ink, ground),
            3.0,
        )
    });
    pairs
        .chain(pills)
        .filter(|(_, _, ratio, needs)| ratio < needs)
        .map(|(said, on, ratio, needs)| {
            format!("{said} on {on} reads at {ratio:.2}, and needs {needs}")
        })
        .collect()
}

/// The scheme a `window.theme` value names: a shipped one, or a file read through `read`, held to every contrast.
pub fn chosen(value: &str, read: impl Fn(&str) -> Option<String>) -> Result<Scheme, String> {
    let name = match value.trim() {
        "" => "default",
        v => v,
    };
    if let Some(s) = Scheme::shipped(name) {
        return Ok(s);
    }
    let text = read(name).ok_or_else(|| format!("{name}: no shipped scheme, and no file"))?;
    let s = Scheme::parse(name, &text).map_err(|e| e.to_string())?;
    match shortfalls(&s.colours()).as_slice() {
        [] => Ok(s),
        short => Err(format!("{name}: {}", short.join("; "))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shipped_scheme_reads_and_meets_every_contrast() {
        assert_eq!(SHIPPED.len(), 9);
        for (slug, text) in SHIPPED {
            let s = Scheme::parse(slug, text).unwrap();
            let c = s.colours();
            assert_eq!(shortfalls(&c), Vec::<String>::new(), "{slug}");
            assert_eq!(c.len(), TOKENS + 14, "{slug}");
        }
    }

    #[test]
    fn roles_come_from_the_palette_and_the_scheme_s_own_tokens() {
        let s = Scheme::shipped("catppuccin-latte").unwrap();
        assert!(s.light());
        let c = s.colours();
        assert_eq!(c["surface.back"].hex(), "#eff1f5ff");
        assert_eq!(c["accent.base"].hex(), "#1c62ebff");
        assert_eq!(c["state.done"].hex(), "#40a02bff");
        assert_eq!(c["accent.halo"].a, 38);
        assert_eq!(Scheme::shipped("nothing"), None);
        let dark = Scheme::shipped("default").unwrap();
        assert!(!dark.light());
    }

    #[test]
    fn a_wrong_scheme_says_what_is_wrong() {
        let palette: String = (0..16)
            .map(|i| format!("  base{i:02X}: \"#000000\"\n"))
            .collect();
        let ok = format!("palette:\n{palette}");
        assert!(Scheme::parse("ok", &ok).is_ok());
        let cases = [
            ("- [", "not a base16 scheme"),
            (
                "palette:\n  base00: \"#000000\"\n",
                "palette.base01 is not said",
            ),
            (
                &ok.replace("base03: \"#000000\"", "base03: \"black\""),
                "palette.base03 \"black\" is not a colour",
            ),
            (
                &format!("{ok}cairn:\n  tokens:\n    ink.blue: \"#000000\"\n"),
                "cairn.tokens.ink.blue is not a token",
            ),
            (
                &format!("{ok}cairn:\n  labels:\n    grey: \"#000000\"\n"),
                "cairn.labels.grey is not a token",
            ),
        ];
        for (text, said) in cases {
            let e = Scheme::parse("x", text).unwrap_err().to_string();
            assert!(e.contains(said), "{e}");
        }
        assert!(contrast(Rgba::BLACK, Rgba::WHITE) > 20.9);
    }

    #[test]
    fn a_theme_is_a_shipped_scheme_or_a_file_that_meets_every_contrast() {
        let none = |_: &str| None;
        assert_eq!(chosen("", none), Ok(Scheme::shipped("default").unwrap()));
        assert!(chosen("nord", none).is_ok());
        assert!(chosen("~/mine.yaml", none).unwrap_err().contains("no file"));
        let palette: String = (0..16)
            .map(|i| format!("  base{i:02X}: \"#000000\"\n"))
            .collect();
        let flat = format!("palette:\n{palette}");
        let own = |_: &str| Some(flat.clone());
        assert!(chosen("mine.yaml", own).unwrap_err().contains("reads at"));
        let nord = |_: &str| Some(SHIPPED[6].1.to_string());
        assert!(chosen("mine.yaml", nord).is_ok());
    }
}
