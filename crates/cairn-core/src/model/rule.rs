//! The rule a series comes back by, read and written in plain words.

use crate::input::day::Day;

/// What a rule counts in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unit {
    Days,
    Weeks,
    Months,
}

impl Unit {
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Unit::Days => ("day", "days"),
            Unit::Weeks => ("week", "weeks"),
            Unit::Months => ("month", "months"),
        }
    }
}

const MOST: u32 = 999;
const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
const WORKING: [u8; 5] = [0, 1, 2, 3, 4];

/// How often a series comes back, and until when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    every: u32,
    unit: Unit,
    days: Vec<u8>,
    at: String,
    after_done: bool,
    times: u32,
    until: Option<Day>,
}

pub(crate) fn weekday(word: &str) -> Option<u8> {
    let d = match word {
        "mon" | "monday" | "mondays" => 0,
        "tue" | "tues" | "tuesday" | "tuesdays" => 1,
        "wed" | "weds" | "wednesday" | "wednesdays" => 2,
        "thu" | "thur" | "thurs" | "thursday" | "thursdays" => 3,
        "fri" | "friday" | "fridays" => 4,
        "sat" | "saturday" | "saturdays" => 5,
        "sun" | "sunday" | "sundays" => 6,
        _ => return None,
    };
    Some(d)
}

fn whole(word: &str) -> Option<u32> {
    if word.is_empty() || !word.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(
        word.bytes()
            .fold(0u32, |n, b| (n * 10 + u32::from(b - b'0')).min(MOST + 1)),
    )
}

/// A rule taken apart the way a picker builds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parts {
    /// How many units apart it comes.
    pub every: u32,
    /// What it counts in: 0 days, 1 weeks, 2 months.
    pub unit: usize,
    /// The days of the week, 0 for Monday.
    pub days: Vec<u8>,
    /// The time of day, empty for none.
    pub at: String,
    /// Whether it counts from the day the last is done.
    pub after_done: bool,
    /// How many times it comes, 0 for no number.
    pub times: u32,
    /// The last day it may come.
    pub until: Option<Day>,
}

const UNITS: [Unit; 3] = [Unit::Days, Unit::Weeks, Unit::Months];

impl Parts {
    /// The rule the parts make, in cairn's words: days of the week only in weeks on the calendar, a number of times rather than a day.
    pub fn words(&self) -> String {
        let unit = UNITS.get(self.unit).copied().unwrap_or(Unit::Days);
        let dated = unit == Unit::Weeks && !self.after_done;
        Rule {
            every: self.every.clamp(1, MOST),
            unit,
            days: if dated { self.days.clone() } else { vec![] },
            at: self.at.clone(),
            after_done: self.after_done,
            times: self.times,
            until: self.until.filter(|_| self.times == 0),
        }
        .sorted()
        .words()
    }
}

/// Why a rule was refused: the word, or what is wrong with it.
pub type NotARule = String;

impl Rule {
    /// Reads a rule written in words: `every weekday 10:30`, `every 3 days after done`.
    pub fn parse(typed: &str) -> Result<Rule, NotARule> {
        let lower = typed.to_lowercase().replace(',', " ");
        let words: Vec<&str> = lower.split_whitespace().collect();
        let mut r = Rule {
            every: 1,
            unit: Unit::Days,
            days: vec![],
            at: String::new(),
            after_done: false,
            times: 0,
            until: None,
        };
        let mut unit = None;
        let mut i = 0;
        while i < words.len() {
            let word = words[i];
            if let Some(d) = weekday(word) {
                r.days.push(d);
            } else if let Some(n) = whole(word) {
                if matches!(words.get(i + 1), Some(&"times" | &"time")) {
                    i += 1;
                    if !(1..=MOST).contains(&n) {
                        return Err(format!("{word:?}: a rule ends after 1 to 999 times"));
                    }
                    r.times = n;
                } else {
                    if !(1..=MOST).contains(&n) {
                        return Err(format!("{word:?}: a rule comes back every 1 to 999"));
                    }
                    r.every = n;
                }
            } else if let Some((h, m)) = word.split_once(':') {
                match (whole(h), whole(m)) {
                    (Some(hh), Some(mm))
                        if h.len() <= 2 && m.len() == 2 && hh <= 23 && mm <= 59 =>
                    {
                        r.at = format!("{hh:02}:{mm:02}");
                    }
                    _ => return Err(format!("{word:?}: a time is written 10:30")),
                }
            } else {
                match word {
                    "every" | "on" | "at" | "and" | "for" => {}
                    "other" => r.every = 2,
                    "day" | "days" => unit = Some(Unit::Days),
                    "week" | "weeks" => unit = Some(Unit::Weeks),
                    "month" | "months" => unit = Some(Unit::Months),
                    "weekday" | "weekdays" => r.days.extend(WORKING),
                    "weekend" | "weekends" => r.days.extend([5, 6]),
                    "after" => {
                        let mut found = false;
                        while i + 1 < words.len() {
                            i += 1;
                            if words[i] == "done" {
                                found = true;
                                break;
                            }
                            if !["the", "last", "one", "is"].contains(&words[i]) {
                                break;
                            }
                        }
                        if !found {
                            return Err("after: after done is how it is said".into());
                        }
                        r.after_done = true;
                    }
                    "until" => {
                        let day = words.get(i + 1).and_then(|w| Day::parse(w));
                        let Some(day) = day else {
                            return Err("until: until a day written 2026-12-31".into());
                        };
                        i += 1;
                        r.until = Some(day);
                    }
                    _ => return Err(format!("{word:?}")),
                }
            }
            i += 1;
        }
        if !r.days.is_empty() {
            if let Some(u @ (Unit::Days | Unit::Months)) = unit {
                return Err(format!(
                    "{}: a day of the week goes with weeks",
                    u.names().1
                ));
            }
            unit = Some(Unit::Weeks);
            r.days.sort_unstable();
            r.days.dedup();
        }
        let Some(unit) = unit else {
            return Err(
                "it says how often: every N days, weeks or months, or a day of the week".into(),
            );
        };
        r.unit = unit;
        if r.times > 0 && r.until.is_some() {
            return Err("an end is a number of times or a day, never both".into());
        }
        if r.after_done && !r.days.is_empty() {
            return Err("after done names no day of the week".into());
        }
        Ok(r)
    }

    /// The rule taken apart.
    pub fn parts(&self) -> Parts {
        Parts {
            every: self.every,
            unit: UNITS.iter().position(|u| *u == self.unit).unwrap_or(0),
            days: self.days.clone(),
            at: self.at.clone(),
            after_done: self.after_done,
            times: self.times,
            until: self.until,
        }
    }

    fn sorted(mut self) -> Rule {
        self.days.sort_unstable();
        self.days.dedup();
        self
    }

    fn weekdays_only(&self) -> bool {
        self.every == 1 && self.days == WORKING
    }

    fn how_often(&self) -> String {
        match self.every {
            1 => self.unit.names().0.to_string(),
            n => format!("{n} {}", self.unit.names().1),
        }
    }

    /// The rule in the words cairn reads back: `every 2 weeks on mon thu 10:30`.
    pub fn words(&self) -> String {
        let mut said = vec!["every".to_string()];
        if self.weekdays_only() {
            said.push("weekday".into());
        } else {
            said.push(self.how_often());
            if !self.days.is_empty() {
                said.push("on".into());
                said.extend(
                    self.days
                        .iter()
                        .map(|d| DAYS[*d as usize][..3].to_lowercase()),
                );
            }
        }
        if !self.at.is_empty() {
            said.push(self.at.clone());
        }
        if self.after_done {
            said.push("after done".into());
        }
        if self.times > 0 {
            said.push(format!("{} times", self.times));
        }
        if let Some(u) = self.until {
            said.push(format!("until {u}"));
        }
        said.join(" ")
    }

    /// How often, as a person reads it: `every week on Monday and Thursday at 10:30`.
    pub fn often(&self) -> String {
        let mut said = format!("every {}", self.how_often());
        if self.weekdays_only() {
            said = "every weekday".into();
        } else if !self.days.is_empty() {
            let names: Vec<&str> = self.days.iter().map(|d| DAYS[*d as usize]).collect();
            said += &format!(" on {}", and_joined(&names));
        }
        if !self.at.is_empty() {
            said += &format!(" at {}", self.at);
        }
        said
    }

    /// How often, and what it counts from when not the calendar.
    pub fn short(&self) -> String {
        match self.after_done {
            true => format!("{}, after the last is done", self.often()),
            false => self.often(),
        }
    }

    /// The whole rule as a person reads it, from its first day.
    pub fn sentence(&self, from: Day) -> String {
        let end = self.end();
        let end = if end.is_empty() {
            "never ending".to_string()
        } else {
            end
        };
        format!(
            "{}, {}, from {}, {end}",
            self.often(),
            self.anchor(),
            from.long()
        )
    }

    fn anchor(&self) -> &'static str {
        match self.after_done {
            true => "after the last is done",
            false => "on the calendar",
        }
    }

    fn end(&self) -> String {
        match (self.times, self.until) {
            (1, _) => "once".into(),
            (n, _) if n > 0 => format!("{n} times"),
            (_, Some(u)) => format!("until {}", u.long()),
            _ => String::new(),
        }
    }

    /// What comes after an occurrence done, for a rule counted from done.
    pub fn then(&self) -> String {
        let n = match self.every {
            1 => format!("1 {}", self.unit.names().0),
            n => format!("{n} {}", self.unit.names().1),
        };
        format!("{n} after it is done")
    }

    /// Whether it counts from the day the last is done.
    pub fn after_done(&self) -> bool {
        self.after_done
    }

    /// How many times it comes, 0 for no end.
    pub fn times(&self) -> u32 {
        self.times
    }

    /// The time of day it names, empty for none.
    pub fn at(&self) -> &str {
        &self.at
    }

    /// Its first day, counting from `from`.
    pub fn first(&self, from: Day) -> Option<Day> {
        match self.after_done {
            true => self.within(from),
            false => self.next(from.plus(-1), from),
        }
    }

    /// The day after `after`, counting from `from`.
    pub fn next(&self, after: Day, from: Day) -> Option<Day> {
        if self.after_done {
            return self.within(self.add(after));
        }
        let start = after.plus(1).max(from);
        self.within(self.on_or_after(start, from))
    }

    /// The next `n` days after `after`, on the calendar.
    pub fn dates(&self, mut after: Day, from: Day, n: usize) -> Vec<Day> {
        let mut out = vec![];
        if self.after_done {
            return out;
        }
        while out.len() < n {
            let Some(next) = self.next(after, from) else {
                break;
            };
            out.push(next);
            after = next;
        }
        out
    }

    fn within(&self, d: Day) -> Option<Day> {
        self.until.is_none_or(|u| d <= u).then_some(d)
    }

    fn add(&self, d: Day) -> Day {
        let every = i64::from(self.every);
        match self.unit {
            Unit::Weeks => d.plus(7 * every),
            Unit::Months => d.in_month(d.ymd().2, every),
            Unit::Days => d.plus(every),
        }
    }

    fn on_or_after(&self, start: Day, from: Day) -> Day {
        let every = i64::from(self.every);
        let up_to = |n: i64, e: i64| (n + e - 1).div_euclid(e) * e;
        match self.unit {
            Unit::Months => {
                let (fy, fm, fd) = from.ymd();
                let (sy, sm, _) = start.ymd();
                let months = up_to((sy - fy) * 12 + sm - fm, every);
                let d = from.in_month(fd, months);
                if d >= start {
                    d
                } else {
                    from.in_month(fd, months + every)
                }
            }
            Unit::Weeks if !self.days.is_empty() => {
                let base = from.plus(-from.since_monday());
                let week = up_to(
                    base.days_until(start.plus(-start.since_monday())) / 7,
                    every,
                );
                for d in &self.days {
                    let day = base.plus(7 * week + i64::from(*d));
                    if day >= start {
                        return day;
                    }
                }
                base.plus(7 * (week + every) + i64::from(self.days[0]))
            }
            unit => {
                let period = if unit == Unit::Weeks {
                    7 * every
                } else {
                    every
                };
                from.plus(up_to(from.days_until(start), period))
            }
        }
    }
}

fn and_joined(names: &[&str]) -> String {
    match names {
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
        [] => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Day {
        Day::parse(s).unwrap()
    }

    #[test]
    fn a_rule_reads_back_in_cairns_words() {
        let cases = [
            ("every weekday 10:30", "every weekday 10:30"),
            (
                "Every other Thursday at 14:00",
                "every 2 weeks on thu 14:00",
            ),
            ("every 3 days after done", "every 3 days after done"),
            ("every monday 10 times", "every week on mon 10 times"),
            ("every day until 2026-12-31", "every day until 2026-12-31"),
            ("every mon, thu and mon", "every week on mon thu"),
            ("every weekend", "every week on sat sun"),
            ("every month", "every month"),
            (
                "every 2 weeks after the last one is done",
                "every 2 weeks after done",
            ),
        ];
        for (typed, want) in cases {
            assert_eq!(Rule::parse(typed).unwrap().words(), want, "{typed}");
        }
    }

    #[test]
    fn a_rule_taken_apart_is_written_again_as_a_picker_changes_it() {
        type Case = (&'static str, fn(&mut Parts), &'static str);
        let cases: [Case; 6] = [
            ("every day", |p| p.unit = 1, "every week"),
            ("every week", |p| p.days.push(3), "every week on thu"),
            ("every week on thu", |p| p.every = 2, "every 2 weeks on thu"),
            ("every monday", |p| p.unit = 2, "every month"),
            (
                "every week on mon",
                |p| p.after_done = true,
                "every week after done",
            ),
            (
                "every day until 2026-12-31",
                |p| p.times = 10,
                "every day 10 times",
            ),
        ];
        for (typed, change, want) in cases {
            let mut parts = Rule::parse(typed).unwrap().parts();
            change(&mut parts);
            assert_eq!(parts.words(), want, "{typed}");
        }
    }

    #[test]
    fn a_rule_is_refused_as_v1_refuses_it() {
        for typed in [
            "every fortnight",
            "every",
            "every 0 days",
            "every 1000 days",
            "every day 0 times",
            "every day 25:00",
            "every day 9:5",
            "every monday after done",
            "every 2 days on monday",
            "every day 3 times until 2026-12-31",
            "every day until soon",
            "every day after lunch",
        ] {
            assert!(Rule::parse(typed).is_err(), "{typed}");
        }
    }

    #[test]
    fn a_rule_says_itself_as_a_sentence() {
        let r = Rule::parse("every mon, thu 10:30 3 times").unwrap();
        assert_eq!(
            r.sentence(d("2026-11-16")),
            "every week on Monday and Thursday at 10:30, on the calendar, from Mon 16 Nov 2026, 3 times"
        );
        let r = Rule::parse("every 2 days after done until 2027-01-01").unwrap();
        assert_eq!(r.short(), "every 2 days, after the last is done");
        assert_eq!(r.then(), "2 days after it is done");
        assert_eq!(
            Rule::parse("every day 1 time")
                .unwrap()
                .sentence(d("2026-11-18")),
            "every day, on the calendar, from Wed 18 Nov 2026, once"
        );
    }

    #[test]
    fn the_next_days_follow_the_calendar() {
        let from = d("2026-11-18");
        let cases = [
            (
                "every weekday",
                vec!["2026-11-18", "2026-11-19", "2026-11-20", "2026-11-23"],
            ),
            (
                "every other monday",
                vec!["2026-11-30", "2026-12-14", "2026-12-28", "2027-01-11"],
            ),
            (
                "every 3 days",
                vec!["2026-11-18", "2026-11-21", "2026-11-24", "2026-11-27"],
            ),
            (
                "every 2 weeks",
                vec!["2026-11-18", "2026-12-02", "2026-12-16", "2026-12-30"],
            ),
            (
                "every month",
                vec!["2026-11-18", "2026-12-18", "2027-01-18", "2027-02-18"],
            ),
            (
                "every day until 2026-11-20",
                vec!["2026-11-18", "2026-11-19", "2026-11-20"],
            ),
        ];
        for (typed, want) in cases {
            let r = Rule::parse(typed).unwrap();
            let first = r.first(from).unwrap();
            let mut got = vec![first.to_string()];
            got.extend(r.dates(first, from, 3).iter().map(|x| x.to_string()));
            assert_eq!(got, want, "{typed}");
        }
        let r = Rule::parse("every month").unwrap();
        let from = d("2026-01-31");
        let got: Vec<String> = r
            .dates(from, from, 2)
            .iter()
            .map(|x| x.to_string())
            .collect();
        assert_eq!(got, ["2026-02-28", "2026-03-31"]);
        let r = Rule::parse("every 2 weeks after done").unwrap();
        assert_eq!(
            r.next(d("2026-11-18"), from).unwrap().to_string(),
            "2026-12-02"
        );
        assert!(r.dates(from, from, 3).is_empty());
        let r = Rule::parse("every month after done").unwrap();
        assert_eq!(
            r.next(d("2026-01-31"), from).unwrap().to_string(),
            "2026-02-28"
        );
        assert_eq!(
            Rule::parse("every day until 2026-11-01")
                .unwrap()
                .first(d("2026-11-18")),
            None
        );
    }
}
