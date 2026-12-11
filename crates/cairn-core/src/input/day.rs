//! Days and durations, as a person writes them.

use std::fmt;

/// An hour said "HH:MM", in minutes from midnight.
pub fn hour(said: &str) -> Option<u16> {
    let (h, m) = said.trim().split_once(':')?;
    let (h, m): (u16, u16) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60 && said.trim().len() == 5).then_some(h * 60 + m)
}

/// Minutes from midnight said "HH:MM".
pub fn write_hour(minutes: u16) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// The time zone days are counted in, summer time included.
pub type Zone = jiff::tz::TimeZone;

/// A calendar day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Day(i64);

/// Why a day was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayError {
    /// Not a day written YYYY-MM-DD.
    NotADay,
    /// Counted from today, and not written +3d, -1d or +2w.
    NotFromToday,
}

fn from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn to_civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        if m <= 2 {
            yoe + era * 400 + 1
        } else {
            yoe + era * 400
        },
        m,
        d,
    )
}

impl Day {
    /// The day written YYYY-MM-DD.
    pub fn parse(s: &str) -> Option<Day> {
        let b = s.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let y: i64 = s.get(0..4)?.parse().ok()?;
        let m: i64 = s.get(5..7)?.parse().ok()?;
        let d: i64 = s.get(8..10)?.parse().ok()?;
        let day = Day(from_civil(y, m, d));
        (to_civil(day.0) == (y, m, d)).then_some(day)
    }

    /// The day a person wrote: a day, or one counted from today.
    pub fn read(said: &str, today: Day) -> Result<Day, DayError> {
        let counted = said.starts_with(['+', '-']) || said.ends_with(['d', 'w']);
        if !counted {
            return Day::parse(said).ok_or(DayError::NotADay);
        }
        let b = said.as_bytes();
        let ok = b.len() >= 3
            && matches!(b[0], b'+' | b'-')
            && matches!(b[b.len() - 1], b'd' | b'w')
            && b[1..b.len() - 1].iter().all(u8::is_ascii_digit);
        if !ok {
            return Err(DayError::NotFromToday);
        }
        let mut n: i64 = said[1..said.len() - 1]
            .parse()
            .map_err(|_| DayError::NotFromToday)?;
        if b[b.len() - 1] == b'w' {
            n *= 7;
        }
        if b[0] == b'-' {
            n = -n;
        }
        Ok(today.plus(n))
    }

    /// The day `n` days later.
    pub fn plus(self, n: i64) -> Day {
        Day(self.0 + n)
    }

    /// The days from this day to another.
    pub fn days_until(self, other: Day) -> i64 {
        other.0 - self.0
    }

    /// Days since Monday: 0 on a Monday, 6 on a Sunday.
    pub fn since_monday(self) -> i64 {
        (self.0 + 3).rem_euclid(7)
    }

    /// The day of the month, the month and the year.
    pub fn ymd(self) -> (i64, i64, i64) {
        let (y, m, d) = to_civil(self.0);
        (y, m, d)
    }

    /// The day `day` of the month `months` after this one, or its last day when shorter.
    pub fn in_month(self, day: i64, months: i64) -> Day {
        let (y, m, _) = to_civil(self.0);
        let total = y * 12 + (m - 1) + months;
        let (y, m) = (total.div_euclid(12), total.rem_euclid(12) + 1);
        let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
        let last = Day(from_civil(ny, nm, 1) - 1).ymd().2;
        Day(from_civil(y, m, day.min(last)))
    }

    /// The day written `Mon 2 Jan 2006`.
    pub fn long(self) -> String {
        const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        let (y, m, d) = to_civil(self.0);
        format!(
            "{} {d} {} {y}",
            DAYS[self.since_monday() as usize],
            MONTHS[m as usize - 1]
        )
    }

    /// The moment the day begins in a time zone, in ms.
    pub fn start_ms(self, zone: &Zone) -> u64 {
        jiff::Timestamp::from_second(self.0 * 86_400)
            .map(|t| t.to_zoned_datetime(Zone::UTC).datetime())
            .and_then(|d| zone.to_ambiguous_timestamp(d).compatible())
            .map_or(0, |t| t.as_millisecond().max(0) as u64)
    }

    /// The day a moment falls on in a time zone.
    pub fn of_ms(ms: u64, zone: &Zone) -> Day {
        let offset = jiff::Timestamp::from_millisecond(ms as i64)
            .map_or(0, |t| i64::from(zone.to_offset(t).seconds()));
        Day((ms as i64 / 1000 + offset).div_euclid(86_400))
    }
}

impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (y, m, d) = to_civil(self.0);
        write!(f, "{y:04}-{m:02}-{d:02}")
    }
}

/// A moment written as RFC 3339, in UTC: `2026-11-18T11:06:40Z`.
pub fn moment(ms: u64) -> String {
    let s = ms / 1000;
    let t = s % 86_400;
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        Day::of_ms(ms, &Zone::UTC),
        t / 3600,
        t % 3600 / 60,
        t % 60
    )
}

/// The ms of a moment written as [`moment`] writes it.
pub fn moment_ms(said: &str) -> Option<u64> {
    let (d, t) = said.strip_suffix('Z')?.split_once('T')?;
    let hms: Vec<u64> = t
        .split(':')
        .map(|x| x.parse().ok())
        .collect::<Option<_>>()?;
    let [h, m, sec] = hms[..] else { return None };
    let ok = h < 24 && m < 60 && sec < 60;
    ok.then(|| Day::parse(d).map(|d| d.start_ms(&Zone::UTC) + (h * 3600 + m * 60 + sec) * 1000))?
}

/// The time of day of a moment in a zone, as `14:02`.
pub fn clock(ms: u64, zone: &Zone) -> String {
    let m = ms.saturating_sub(Day::of_ms(ms, zone).start_ms(zone)) / 60_000;
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// Why a duration was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DurationError {
    /// Not an amount and a unit.
    NotADuration,
    /// Below zero.
    Negative,
    /// Finer than a second.
    FinerThanASecond,
}

/// A duration as Go writes it, `1h30m`, in seconds.
pub fn seconds(said: &str) -> Result<u64, DurationError> {
    let (neg, mut rest) = match said.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, said.strip_prefix('+').unwrap_or(said)),
    };
    if rest == "0" {
        return Ok(0);
    }
    if rest.is_empty() {
        return Err(DurationError::NotADuration);
    }
    let mut nanos: f64 = 0.0;
    while !rest.is_empty() {
        let num_len = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(rest.len());
        if num_len == 0 {
            return Err(DurationError::NotADuration);
        }
        let n: f64 = rest[..num_len]
            .parse()
            .map_err(|_| DurationError::NotADuration)?;
        rest = &rest[num_len..];
        let unit_len = rest
            .find(|c: char| c.is_ascii_digit() || c == '.')
            .unwrap_or(rest.len());
        let unit = match &rest[..unit_len] {
            "ns" => 1.0,
            "us" | "µs" | "μs" => 1e3,
            "ms" => 1e6,
            "s" => 1e9,
            "m" => 60e9,
            "h" => 3600e9,
            _ => return Err(DurationError::NotADuration),
        };
        rest = &rest[unit_len..];
        nanos += n * unit;
    }
    if neg && nanos > 0.0 {
        return Err(DurationError::Negative);
    }
    let rounded = nanos.round();
    if rounded % 1e9 != 0.0 {
        return Err(DurationError::FinerThanASecond);
    }
    Ok((rounded / 1e9) as u64)
}

/// A duration as a person writes it: `1h30m`, nothing for none.
pub fn write_seconds(s: u64) -> String {
    let (h, m, sec) = (s / 3600, s % 3600 / 60, s % 60);
    let mut out = String::new();
    if h > 0 {
        out += &format!("{h}h");
    }
    if m > 0 {
        out += &format!("{m}m");
    }
    if sec > 0 {
        out += &format!("{sec}s");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_read_as_v1_reads_it() {
        let today = Day::parse("2026-11-18").unwrap();
        let cases = [
            ("2026-09-01", Some("2026-09-01")),
            ("+3d", Some("2026-11-21")),
            ("-1d", Some("2026-11-17")),
            ("+2w", Some("2026-12-02")),
            ("+30d", Some("2026-12-18")),
            ("2026-02-30", None),
            ("+3x", None),
            ("tomorrow", None),
        ];
        for (said, want) in cases {
            let got = Day::read(said, today).ok().map(|d| d.to_string());
            assert_eq!(got.as_deref(), want, "{said}");
        }
        assert_eq!(Day::read("+3", today).unwrap_err(), DayError::NotFromToday);
        assert_eq!(Day::read("x", today).unwrap_err(), DayError::NotADay);
        assert_eq!(today.days_until(Day::parse("2026-12-18").unwrap()), 30);
        assert_eq!(
            Day::parse("2024-02-29").unwrap().plus(365).to_string(),
            "2025-02-28"
        );
    }

    #[test]
    fn a_duration_is_read_and_written_as_v1s() {
        let cases = [
            ("2h", Ok(7200)),
            ("1h30m", Ok(5400)),
            ("90s", Ok(90)),
            ("0", Ok(0)),
            ("1.5h", Ok(5400)),
            ("-1h", Err(DurationError::Negative)),
            ("1ms", Err(DurationError::FinerThanASecond)),
            ("2", Err(DurationError::NotADuration)),
            ("h", Err(DurationError::NotADuration)),
        ];
        for (said, want) in cases {
            assert_eq!(seconds(said), want, "{said}");
        }
        let written = [(0, ""), (5400, "1h30m"), (3601, "1h1s"), (59, "59s")];
        for (s, want) in written {
            assert_eq!(write_seconds(s), want);
        }
    }
}

#[cfg(test)]
mod calendar {
    use super::*;

    #[test]
    fn a_moment_reads_as_its_time_of_day() {
        let at = moment_ms("2026-12-09T14:02:59Z").unwrap();
        assert_eq!(clock(at, &Zone::UTC), "14:02");
        assert_eq!(
            clock(moment_ms("2026-12-09T00:00:00Z").unwrap(), &Zone::UTC),
            "00:00"
        );
    }

    #[test]
    fn a_month_later_keeps_the_day_or_takes_the_last() {
        let d = |s| Day::parse(s).unwrap();
        let cases = [
            ("2026-01-31", 1, "2026-02-28"),
            ("2026-01-15", 12, "2027-01-15"),
            ("2026-12-31", 2, "2027-02-28"),
            ("2028-01-31", 1, "2028-02-29"),
            ("2026-05-31", -1, "2026-04-30"),
        ];
        for (from, n, want) in cases {
            let f = d(from);
            assert_eq!(f.in_month(f.ymd().2, n).to_string(), want, "{from} {n}");
        }
        assert_eq!(d("2026-11-18").since_monday(), 2);
        assert_eq!(d("2026-11-18").long(), "Wed 18 Nov 2026");
    }
}
