//! The rule's picker: a rule built by its parts, a part a line.

use cairn_core::input::day::Day;
use cairn_core::model::rule::{Parts, Rule};
use cairn_text::{Lang, message_in};

const EVERY: usize = 0;
const UNIT: usize = 1;
const ON: usize = 2;
const AT: usize = 3;
const FROM: usize = 4;
const ENDS: usize = 5;
const END: usize = 6;
const COMES: usize = 7;
const MOST: u32 = 99;
const TIMES_FIRST: u32 = 10;
const UNTIL_FIRST: i64 = 4;
const WEEKS_AHEAD: i64 = 104;
const DAYS_AHEAD: i64 = 366;
const CAPTIONS: [&str; 8] = ["every", "", "on", "at", "from", "ends", "", "comes"];

/// How a line of the picker is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// One choice shown, walked back and on.
    Walked,
    /// Every choice shown, one taken.
    Picked,
    /// Every choice shown, each ticked or not.
    Ticked,
}

/// A line of the picker as the window draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn {
    /// What the line is, empty for a line drawn beside the one above.
    pub said: String,
    /// How it is drawn.
    pub look: Look,
    /// What it offers.
    pub choices: Vec<String>,
    /// The choice taken, -1 for none.
    pub on: i32,
    /// For a ticked line, each choice ticked or not.
    pub ticked: Vec<bool>,
}

/// What a choice writes in the form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Writes {
    /// Nothing changes.
    Nothing,
    /// The rule field reads these words.
    Rule(String),
    /// The day the series counts from.
    From(String),
}

/// The picker open under the rule field.
#[derive(Debug, Clone)]
pub struct Picker {
    parts: Parts,
    /// The line the keyboard is on.
    pub line: usize,
    /// The day of the week the keyboard is on.
    pub day: usize,
    was: String,
    since: String,
    from: String,
    today: Day,
}

fn counted(to: u32) -> Vec<String> {
    (1..=to).map(|n| n.to_string()).collect()
}

fn times_of_day(held: &str) -> Vec<String> {
    let mut out: Vec<String> = (0..48)
        .map(|h| format!("{:02}:{:02}", h / 2, h % 2 * 30))
        .collect();
    if !held.is_empty() && !out.iter().any(|t| t == held) {
        out.push(held.to_string());
        out.sort();
    }
    out.insert(0, String::new());
    out
}

fn days_from(first: Day, step: i64, n: i64, held: Option<String>) -> Vec<String> {
    let mut out: Vec<String> = (0..n).map(|i| first.plus(i * step).to_string()).collect();
    if let Some(h) = held.filter(|h| !h.is_empty() && !out.contains(h)) {
        out.push(h);
        out.sort();
    }
    out
}

impl Picker {
    /// The picker opened on what the field holds, and the day the series counts from.
    pub fn open(typed: &str, from: &str, today: Day) -> Picker {
        let parts = Rule::parse(typed).map(|r| r.parts()).unwrap_or(Parts {
            every: 1,
            unit: 0,
            days: vec![],
            at: String::new(),
            after_done: false,
            times: 0,
            until: None,
        });
        Picker {
            parts,
            line: 0,
            day: 0,
            was: typed.to_string(),
            since: from.to_string(),
            from: from.to_string(),
            today,
        }
    }

    /// What the field and the day it counts from held before the picker opened.
    pub fn was(&self) -> (&str, &str) {
        (&self.was, &self.since)
    }

    fn choices(&self, line: usize) -> Vec<String> {
        let p = &self.parts;
        match line {
            EVERY => counted(MOST),
            UNIT => ["days", "weeks", "months"].map(String::from).to_vec(),
            ON => (0..7).map(|d| d.to_string()).collect(),
            AT => times_of_day(&p.at),
            FROM => days_from(self.today, 1, DAYS_AHEAD, Some(self.from.clone())),
            ENDS => ["never", "after", "until"].map(String::from).to_vec(),
            END if p.times > 0 => counted(MOST),
            END => match p.until {
                Some(u) => days_from(self.today.plus(7), 7, WEEKS_AHEAD, Some(u.to_string())),
                None => vec![String::new()],
            },
            _ => ["calendar", "done"].map(String::from).to_vec(),
        }
    }

    fn on(&self, line: usize) -> i32 {
        let p = &self.parts;
        let at = |want: &str| {
            self.choices(line)
                .iter()
                .position(|c| c == want)
                .map_or(0, |i| i as i32)
        };
        match line {
            EVERY => p.every as i32 - 1,
            UNIT => p.unit as i32,
            ON => -1,
            AT => at(&p.at),
            FROM => at(&self.from),
            ENDS => match (p.times, p.until) {
                (0, None) => 0,
                (0, Some(_)) => 2,
                _ => 1,
            },
            END if p.times > 0 => p.times as i32 - 1,
            END => p.until.map_or(0, |u| at(&u.to_string())),
            _ => i32::from(p.after_done),
        }
    }

    /// The lines of the picker, in the words of a language.
    pub fn drawn(&self, lang: Lang) -> Vec<Drawn> {
        let say = |id: &str, args: &[(&str, &str)]| {
            message_in(lang, &format!("desktop-rule-{id}"), args).unwrap_or_default()
        };
        let p = &self.parts;
        (0..CAPTIONS.len())
            .map(|line| {
                let choices = self.choices(line);
                let said: Vec<String> = match line {
                    UNIT | ENDS | COMES => choices.iter().map(|c| say(c, &[])).collect(),
                    ON => choices
                        .iter()
                        .map(|d| say(&format!("day-{d}"), &[]))
                        .collect(),
                    AT => choices
                        .iter()
                        .map(|c| {
                            if c.is_empty() {
                                say("any-time", &[])
                            } else {
                                c.clone()
                            }
                        })
                        .collect(),
                    END if p.times > 0 => {
                        choices.iter().map(|n| say("times", &[("n", n)])).collect()
                    }
                    END if p.until.is_none() => vec!["—".into()],
                    _ => choices,
                };
                let look = match line {
                    UNIT | ENDS | COMES => Look::Picked,
                    ON => Look::Ticked,
                    _ => Look::Walked,
                };
                let ticked = match line {
                    ON => (0..7u8)
                        .map(|d| p.unit == 1 && !p.after_done && p.days.contains(&d))
                        .collect(),
                    _ => vec![],
                };
                Drawn {
                    said: match CAPTIONS[line] {
                        "" => String::new(),
                        c => say(c, &[]),
                    },
                    look,
                    choices: said,
                    on: self.on(line),
                    ticked,
                }
            })
            .collect()
    }

    /// Takes a choice of a line.
    pub fn pick(&mut self, line: usize, at: i64) -> Writes {
        let choices = self.choices(line);
        let Some(chosen) = usize::try_from(at).ok().and_then(|i| choices.get(i)) else {
            return Writes::Nothing;
        };
        let p = &mut self.parts;
        let i = at as u32;
        match line {
            EVERY => p.every = i + 1,
            UNIT => p.unit = at as usize,
            ON => {
                if p.unit != 1 {
                    p.days.clear();
                }
                (p.unit, p.after_done) = (1, false);
                let d = at as u8;
                match p.days.iter().position(|x| *x == d) {
                    Some(k) => {
                        p.days.remove(k);
                    }
                    None => p.days.push(d),
                }
                self.day = at as usize;
            }
            AT => p.at = chosen.clone(),
            FROM => {
                self.from = chosen.clone();
                self.line = line;
                return Writes::From(chosen.clone());
            }
            ENDS => {
                (p.times, p.until) = (0, None);
                match at {
                    1 => p.times = TIMES_FIRST,
                    2 => p.until = Some(self.today.plus(7 * UNTIL_FIRST)),
                    _ => {}
                }
            }
            END if p.times > 0 => p.times = i + 1,
            END => p.until = Day::parse(chosen).or(p.until),
            _ => p.after_done = at == 1,
        }
        if p.unit != 1 || p.after_done {
            p.days.clear();
        }
        self.line = line;
        Writes::Rule(self.parts.words())
    }

    /// Walks a line's choice back or on.
    pub fn step(&mut self, line: usize, by: i64) -> Writes {
        self.pick(line, i64::from(self.on(line)) + by)
    }

    /// A key pressed while the picker is open, and whether it took it.
    pub fn key(&mut self, key: &str) -> Option<Writes> {
        let by = match key {
            "down" => {
                self.line = (self.line + 1).min(COMES);
                return Some(Writes::Nothing);
            }
            "up" => {
                self.line = self.line.saturating_sub(1);
                return Some(Writes::Nothing);
            }
            "space" if self.line == ON => return Some(self.pick(ON, self.day as i64)),
            "left" => -1,
            "right" => 1,
            _ => return None,
        };
        if self.line == ON {
            self.day = (self.day as i64 + by).rem_euclid(7) as usize;
            return Some(Writes::Nothing);
        }
        Some(self.step(self.line, by))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> Day {
        Day::parse("2026-11-09").unwrap()
    }

    fn rule(w: Writes) -> String {
        match w {
            Writes::Rule(r) => r,
            other => unreachable!("{other:?}"),
        }
    }

    #[test]
    fn the_picker_offers_a_part_a_line_in_the_words_of_the_field() {
        let p = Picker::open("", "", today());
        let said: Vec<String> = p.drawn(Lang::En).into_iter().map(|d| d.said).collect();
        assert_eq!(
            said,
            [
                "every",
                "",
                "on",
                "at",
                "from",
                "ends",
                "",
                "the next one comes"
            ]
        );
        let unit = &p.drawn(Lang::En)[UNIT];
        assert_eq!(
            (unit.choices.clone(), unit.on),
            (vec!["days".into(), "weeks".into(), "months".into()], 0)
        );
    }

    #[test]
    fn each_choice_writes_the_rule_it_makes() {
        type Case = (&'static str, &'static [(usize, i64)], &'static str);
        let cases: [Case; 4] = [
            ("", &[(UNIT, 1), (ON, 3)], "every week on thu"),
            ("every week on thu", &[(EVERY, 1)], "every 2 weeks on thu"),
            (
                "",
                &[(COMES, 1), (ENDS, 1)],
                "every day after done 10 times",
            ),
            ("every monday", &[(UNIT, 2)], "every month"),
        ];
        for (typed, picks, want) in cases {
            let mut p = Picker::open(typed, "", today());
            let mut said = String::new();
            for (line, at) in picks {
                said = rule(p.pick(*line, *at));
            }
            assert_eq!(said, want, "{typed}");
            assert_eq!(p.was().0, typed);
        }
    }

    #[test]
    fn the_next_of_from_is_the_day_after_the_one_held() {
        let mut p = Picker::open("", "", today());
        assert_eq!(p.step(FROM, 1), Writes::From("2026-11-10".into()));
        assert_eq!(p.step(FROM, 1), Writes::From("2026-11-11".into()));
    }

    #[test]
    fn the_keyboard_walks_a_part_a_line() {
        let mut p = Picker::open("", "", today());
        let keys = [
            ("right", Some(Writes::Rule("every 2 days".into()))),
            ("down", Some(Writes::Nothing)),
            ("right", Some(Writes::Rule("every 2 weeks".into()))),
            ("down", Some(Writes::Nothing)),
            ("right", Some(Writes::Nothing)),
            ("space", Some(Writes::Rule("every 2 weeks on tue".into()))),
            ("x", None),
        ];
        for (key, want) in keys {
            assert_eq!(p.key(key), want, "{key}");
        }
    }
}
