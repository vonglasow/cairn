//! The calendar a day is chosen on: the day it is on, and whether it shows days, months or years.

use cairn_core::input::day::Day;

/// What the calendar shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum View {
    /// The days of a month.
    #[default]
    Days,
    /// The twelve months of a year.
    Months,
    /// Twelve years around the one shown.
    Years,
}

/// A calendar: the day it is on, and what it shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Calendar {
    /// The day the calendar is on.
    pub day: Day,
    /// What it shows.
    pub view: View,
}

impl Calendar {
    /// A calendar on its days, open on the day held, or on today.
    pub fn on(held: &str, today: Day) -> Calendar {
        Calendar {
            day: Day::parse(held).unwrap_or(today),
            view: View::Days,
        }
    }

    fn moved(&mut self, months: i64) {
        self.day = self.day.in_month(self.day.ymd().2, months);
    }

    /// Walks a page, as the arrows of its head do: a month, a year, or twelve years.
    pub fn page(&mut self, by: i64) {
        let months = match self.view {
            View::Days => 1,
            View::Months => 12,
            View::Years => 144,
        };
        self.moved(by * months);
    }

    /// Does what a key does on the calendar; false for a key it does not take.
    pub fn key(&mut self, key: &str, today: Day) -> bool {
        let cell = match self.view {
            View::Days => 0,
            View::Months => 1,
            View::Years => 12,
        };
        let by = match key {
            "left" => -1,
            "right" => 1,
            "up" => -3,
            "down" => 3,
            _ => 0,
        };
        if by != 0 && cell != 0 {
            self.moved(by * cell);
            return true;
        }
        match key {
            "m" => self.view = View::Months,
            "y" => self.view = View::Years,
            "left" => self.day = self.day.plus(-1),
            "right" => self.day = self.day.plus(1),
            "up" => self.day = self.day.plus(-7),
            "down" => self.day = self.day.plus(7),
            "shift+left" => self.moved(-1),
            "shift+right" => self.moved(1),
            "t" => self.day = today,
            _ => return false,
        }
        true
    }

    /// Goes back from a grid, years to months to days; false when it shows days.
    pub fn back(&mut self) -> bool {
        self.view = match self.view {
            View::Years => View::Months,
            View::Months => View::Days,
            View::Days => return false,
        };
        true
    }

    fn first_year(self) -> i64 {
        self.day.ymd().0 - 4
    }

    /// What a grid offers: the months 1 to 12, or twelve years; nothing on the days.
    pub fn cells(self) -> Vec<i64> {
        match self.view {
            View::Days => vec![],
            View::Months => (1..=12).collect(),
            View::Years => (self.first_year()..self.first_year() + 12).collect(),
        }
    }

    /// The cell that holds the day the calendar is on.
    pub fn marked(self) -> i64 {
        let (y, m, _) = self.day.ymd();
        match self.view {
            View::Years => y,
            _ => m,
        }
    }

    /// Takes a cell: a year opens its months, a month its days.
    pub fn pick(&mut self, cell: i64) {
        let (y, m, _) = self.day.ymd();
        match self.view {
            View::Years => {
                self.moved((cell - y) * 12);
                self.view = View::Months;
            }
            View::Months => {
                self.moved(cell - m);
                self.view = View::Days;
            }
            View::Days => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(s: &str) -> Day {
        Day::parse(s).unwrap_or_else(|| unreachable!("{s}"))
    }

    #[test]
    fn keys_walk_the_calendar_as_v1() {
        let today = day("2026-10-12");
        let cases: [(&str, View, &[&str], &str, View); 12] = [
            (
                "2026-10-12",
                View::Days,
                &["right", "right", "right"],
                "2026-10-15",
                View::Days,
            ),
            (
                "2026-10-15",
                View::Days,
                &["down", "shift+right"],
                "2026-11-22",
                View::Days,
            ),
            (
                "2026-10-12",
                View::Days,
                &["left", "up"],
                "2026-10-04",
                View::Days,
            ),
            (
                "2026-03-31",
                View::Days,
                &["shift+left"],
                "2026-02-28",
                View::Days,
            ),
            ("2026-12-25", View::Days, &["t"], "2026-10-12", View::Days),
            ("2026-10-12", View::Days, &["m"], "2026-10-12", View::Months),
            ("2026-10-12", View::Days, &["y"], "2026-10-12", View::Years),
            (
                "2026-10-12",
                View::Months,
                &["right", "down"],
                "2027-02-12",
                View::Months,
            ),
            (
                "2026-10-12",
                View::Years,
                &["left", "up"],
                "2022-10-12",
                View::Years,
            ),
            (
                "2026-10-12",
                View::Months,
                &["shift+right"],
                "2026-11-12",
                View::Months,
            ),
            (
                "2026-10-12",
                View::Months,
                &["t"],
                "2026-10-12",
                View::Months,
            ),
            ("2026-10-12", View::Days, &["q"], "2026-10-12", View::Days),
        ];
        for (from, view, keys, want, seen) in cases {
            let mut c = Calendar {
                day: day(from),
                view,
            };
            for k in keys {
                c.key(k, today);
            }
            assert_eq!((c.day, c.view), (day(want), seen), "{from} {keys:?}");
        }
        assert!(!Calendar::on("", today).key("q", today));
    }

    #[test]
    fn a_calendar_opens_on_the_day_held_or_on_today() {
        let today = day("2026-10-12");
        assert_eq!(Calendar::on("2026-12-25", today).day, day("2026-12-25"));
        assert_eq!(Calendar::on("", today).day, today);
        assert_eq!(Calendar::on("+3d", today).day, today);
    }

    #[test]
    fn a_page_walks_a_month_a_year_or_twelve_years() {
        let cases = [
            (View::Days, 1, "2026-11-12"),
            (View::Months, -1, "2025-10-12"),
            (View::Years, 1, "2038-10-12"),
        ];
        for (view, by, want) in cases {
            let mut c = Calendar {
                day: day("2026-10-12"),
                view,
            };
            c.page(by);
            assert_eq!(c.day, day(want), "{view:?}");
        }
    }

    #[test]
    fn grids_offer_twelve_cells_and_a_pick_opens_the_next() {
        let mut c = Calendar {
            day: day("2026-10-12"),
            view: View::Years,
        };
        assert_eq!(c.cells(), (2022..2034).collect::<Vec<_>>());
        assert_eq!(c.marked(), 2026);
        c.pick(2028);
        assert_eq!((c.day, c.view), (day("2028-10-12"), View::Months));
        assert_eq!(c.cells(), (1..=12).collect::<Vec<_>>());
        assert_eq!(c.marked(), 10);
        c.pick(3);
        assert_eq!((c.day, c.view), (day("2028-03-12"), View::Days));
        assert!(c.cells().is_empty());
        c.pick(5);
        assert_eq!(c.view, View::Days);
    }

    #[test]
    fn back_goes_years_to_months_to_days() {
        let mut c = Calendar {
            day: day("2026-10-12"),
            view: View::Years,
        };
        assert!(c.back());
        assert_eq!(c.view, View::Months);
        assert!(c.back());
        assert_eq!(c.view, View::Days);
        assert!(!c.back());
    }
}
