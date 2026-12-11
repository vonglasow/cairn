//! What a screen holds between two drawings: its page, the card chosen, the cards gathered, the task open.

use crate::card::{COLUMNS, STALLED};
use cairn_core::input::day::Day;

/// The state of one screen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Screen {
    /// The page shown: tasks, objectives, time or series.
    pub page: String,
    /// The card chosen.
    pub chosen: Option<u64>,
    /// The cards gathered, in the order they were gathered.
    pub gathered: Vec<u64>,
    /// The task open in its form.
    pub open: Option<u64>,
    /// The card carried with the keys, and where it would land.
    pub carry: Option<Carry>,
}

/// A card carried with ⇧ and the arrows: the column it is over, and its place there, the card left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carry {
    /// The card.
    pub card: u64,
    /// The column, as an index of the runs.
    pub run: usize,
    /// Its place in that column.
    pub at: usize,
}

/// A way an arrow points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// ←
    Left,
    /// →
    Right,
    /// ↑
    Up,
    /// ↓
    Down,
}

impl Way {
    /// The way of an arrow's chord, with ⇧ or not.
    pub fn of(chord: &str) -> Option<Way> {
        match chord.trim_start_matches("shift+") {
            "left" => Some(Way::Left),
            "right" => Some(Way::Right),
            "up" => Some(Way::Up),
            "down" => Some(Way::Down),
            _ => None,
        }
    }
}

/// How a card was clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    /// A plain click.
    Choose,
    /// With ⌘, or Ctrl on Linux: gathers it.
    Gather,
    /// With ⇧: gathers every card between.
    Stretch,
    /// With the right button, for its menu: keeps the cards taken when it is one of them.
    Menu,
}

impl Screen {
    /// Clicks the card `n`; `runs` are the columns, each its cards in order.
    pub fn click(&mut self, n: u64, how: Click, runs: &[Vec<u64>]) {
        match how {
            Click::Menu if self.taken().contains(&n) => return,
            Click::Choose | Click::Menu => self.gathered.clear(),
            Click::Gather => return self.gather(n),
            Click::Stretch => {
                let span = self.chosen.and_then(|c| {
                    runs.iter().find_map(|r| {
                        let (a, b) = (
                            r.iter().position(|x| *x == c)?,
                            r.iter().position(|x| *x == n)?,
                        );
                        Some(r[a.min(b)..=a.max(b)].to_vec())
                    })
                });
                match span {
                    Some(span) => self.gathered = span,
                    None => return self.gather(n),
                }
            }
        }
        self.chosen = Some(n);
    }

    fn gather(&mut self, n: u64) {
        if let (true, Some(c)) = (self.gathered.is_empty(), self.chosen) {
            self.gathered.push(c);
        }
        match self.gathered.iter().position(|x| *x == n) {
            Some(at) => {
                self.gathered.remove(at);
            }
            None => {
                self.gathered.push(n);
                self.chosen = Some(n);
            }
        }
    }

    /// The cards an action applies to: the gathered ones, else the chosen one.
    pub fn taken(&self) -> Vec<u64> {
        match self.gathered.is_empty() {
            true => self.chosen.into_iter().collect(),
            false => self.gathered.clone(),
        }
    }

    /// Lets go of what was taken last: the card carried, the open task, else the cards.
    pub fn let_go(&mut self) {
        if self.carry.take().is_none() && self.open.take().is_none() {
            self.chosen = None;
            self.gathered.clear();
        }
    }

    /// Walks to the next card the arrow points to, letting go of the cards gathered; from none, to the first card. The runs are the four columns, then the band's lanes, each under the column after backlog.
    pub fn walk(&mut self, way: Way, runs: &[Vec<u64>]) {
        self.gathered.clear();
        let Some((r, i)) = self.chosen.and_then(|c| spot(runs, c)) else {
            self.chosen = runs.iter().flatten().next().copied();
            return;
        };
        let lane = r.checked_sub(COLUMNS.len());
        let to = match way {
            Way::Up if i == 0 => lane
                .map(|l| l + COLUMNS.len() - STALLED.len())
                .filter(|c| !runs[*c].is_empty())
                .map(|c| (c, runs[c].len() - 1)),
            Way::Up => Some((r, i - 1)),
            Way::Down if i + 1 == runs[r].len() => (1..COLUMNS.len())
                .contains(&r)
                .then(|| r + STALLED.len())
                .filter(|l| runs.get(*l).is_some_and(|l| !l.is_empty()))
                .map(|l| (l, 0)),
            Way::Down => Some((r, i + 1)),
            Way::Left => (0..r).rev().find(|x| !runs[*x].is_empty()).map(|x| (x, i)),
            Way::Right => (r + 1..runs.len())
                .find(|x| !runs[*x].is_empty())
                .map(|x| (x, i)),
        };
        if let Some((r, i)) = to {
            self.chosen = runs[r].get(i.min(runs[r].len() - 1)).copied();
        }
    }

    /// Carries the chosen card one step the arrow points to; the first step takes it up where it is.
    pub fn carry(&mut self, way: Way, runs: &[Vec<u64>]) {
        let c = match self.carry {
            Some(c) => c,
            None => {
                let Some((run, at)) = self.chosen.and_then(|c| spot(runs, c)) else {
                    return;
                };
                Carry {
                    card: runs[run][at],
                    run,
                    at,
                }
            }
        };
        let room = |r: usize| runs[r].iter().filter(|x| **x != c.card).count();
        let (run, at) = match way {
            Way::Up => (c.run, c.at.saturating_sub(1)),
            Way::Down => (c.run, (c.at + 1).min(room(c.run))),
            Way::Left => (c.run.saturating_sub(1), c.at),
            Way::Right => ((c.run + 1).min(runs.len() - 1), c.at),
        };
        self.carry = Some(Carry {
            at: at.min(room(run)),
            run,
            ..c
        });
    }

    /// The runs as they show while a card is carried: it is where it would land.
    pub fn carried(&self, runs: &[Vec<u64>]) -> Vec<Vec<u64>> {
        let Some(c) = self.carry else {
            return runs.to_vec();
        };
        let mut out: Vec<Vec<u64>> = runs
            .iter()
            .map(|r| r.iter().copied().filter(|x| *x != c.card).collect())
            .collect();
        if let Some(r) = out.get_mut(c.run) {
            r.insert(c.at.min(r.len()), c.card);
        }
        out
    }

    /// Drops the carried card: the run it lands in, and where.
    pub fn dropped(&mut self, runs: &[Vec<u64>]) -> Option<(usize, Place)> {
        let c = self.carry.take()?;
        let run: Vec<u64> = runs
            .get(c.run)?
            .iter()
            .copied()
            .filter(|x| *x != c.card)
            .collect();
        Some((c.run, landing(&run, run.get(c.at).copied(), &[c.card])))
    }

    /// Turns to a page, letting go of the cards.
    pub fn turn(&mut self, page: &str) {
        self.page = page.to_string();
        self.chosen = None;
        self.gathered.clear();
    }
}

fn spot(runs: &[Vec<u64>], n: u64) -> Option<(usize, usize)> {
    runs.iter()
        .enumerate()
        .find_map(|(r, run)| Some((r, run.iter().position(|x| *x == n)?)))
}

/// Where dropped cards land in a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// At its head.
    First,
    /// Behind this card.
    After(u64),
    /// At its end.
    Last,
}

/// Where cards dropped before `before` in `run` land; with no card, at the end. The cards moved are left out.
pub fn landing(run: &[u64], before: Option<u64>, moving: &[u64]) -> Place {
    let Some(at) = before.and_then(|b| run.iter().position(|n| *n == b)) else {
        return Place::Last;
    };
    match run[..at].iter().rev().find(|n| !moving.contains(n)) {
        Some(n) => Place::After(*n),
        None => Place::First,
    }
}

/// The days of the month a day falls in, as a calendar shows them from Monday: none before the first.
pub fn month(of: Day) -> Vec<Option<Day>> {
    let first = of.in_month(1, 0);
    let days = first.in_month(31, 0).ymd().2;
    let blanks = (0..first.since_monday()).map(|_| None);
    blanks
        .chain((0..days).map(|n| Some(first.plus(n))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_choose_gather_and_stretch_as_v1() {
        let runs = [vec![1, 2, 3, 4], vec![7, 8]];
        type Case<'a> = (&'a [(u64, Click)], &'a [u64], Option<u64>);
        let cases: [Case; 10] = [
            (&[(2, Click::Choose)], &[2], Some(2)),
            (&[(2, Click::Choose), (3, Click::Choose)], &[3], Some(3)),
            (&[(2, Click::Choose), (4, Click::Gather)], &[2, 4], Some(4)),
            (
                &[(2, Click::Gather), (4, Click::Gather), (2, Click::Gather)],
                &[4],
                Some(4),
            ),
            (
                &[(1, Click::Choose), (3, Click::Stretch)],
                &[1, 2, 3],
                Some(3),
            ),
            (
                &[(4, Click::Choose), (2, Click::Stretch)],
                &[2, 3, 4],
                Some(2),
            ),
            (&[(1, Click::Choose), (8, Click::Stretch)], &[1, 8], Some(8)),
            (&[(2, Click::Gather), (3, Click::Choose)], &[3], Some(3)),
            (
                &[(2, Click::Choose), (4, Click::Gather), (2, Click::Menu)],
                &[2, 4],
                Some(4),
            ),
            (
                &[(2, Click::Choose), (4, Click::Gather), (3, Click::Menu)],
                &[3],
                Some(3),
            ),
        ];
        for (clicks, taken, chosen) in cases {
            let mut s = Screen::default();
            for (n, how) in clicks {
                s.click(*n, *how, &runs);
            }
            assert_eq!(
                (s.taken().as_slice(), s.chosen),
                (taken, chosen),
                "{clicks:?}"
            );
        }
    }

    #[test]
    fn esc_lets_go_of_the_form_then_the_cards_and_a_page_lets_go_of_the_cards() {
        let mut s = Screen::default();
        s.click(2, Click::Choose, &[]);
        s.click(5, Click::Gather, &[]);
        s.open = Some(5);
        s.let_go();
        assert_eq!((s.open, s.taken()), (None, vec![2, 5]));
        s.let_go();
        assert_eq!((s.chosen, s.taken()), (None, vec![]));
        s.click(2, Click::Choose, &[]);
        s.turn("objectives");
        assert_eq!((s.page.as_str(), s.chosen), ("objectives", None));
    }

    #[test]
    fn a_drop_lands_before_the_card_under_it_the_cards_moved_left_out() {
        let run = [1, 2, 3, 4];
        let cases = [
            (None, vec![2], Place::Last),
            (Some(1), vec![3], Place::First),
            (Some(3), vec![1], Place::After(2)),
            (Some(3), vec![2], Place::After(1)),
            (Some(3), vec![1, 2], Place::First),
            (Some(9), vec![1], Place::Last),
        ];
        for (before, moving, want) in cases {
            assert_eq!(
                landing(&run, before, &moving),
                want,
                "{before:?} {moving:?}"
            );
        }
    }

    #[test]
    fn arrows_walk_the_cards_and_skip_empty_columns() {
        let runs = [vec![1, 2, 3], vec![], vec![7]];
        let mut s = Screen::default();
        let walk = |s: &mut Screen, w: Way| {
            s.walk(w, &runs);
            s.chosen
        };
        assert_eq!(walk(&mut s, Way::Down), Some(1));
        assert_eq!(walk(&mut s, Way::Down), Some(2));
        assert_eq!(walk(&mut s, Way::Right), Some(7));
        assert_eq!(walk(&mut s, Way::Right), Some(7));
        assert_eq!(walk(&mut s, Way::Down), Some(7));
        assert_eq!(walk(&mut s, Way::Left), Some(1));
        assert_eq!(walk(&mut s, Way::Up), Some(1));
        s.gathered = vec![1, 2];
        walk(&mut s, Way::Down);
        assert!(s.gathered.is_empty());
    }

    #[test]
    fn the_arrows_go_between_a_column_and_the_band_lane_under_it() {
        let runs = [
            vec![1],
            vec![2, 3],
            vec![],
            vec![],
            vec![8],
            vec![9],
            vec![],
        ];
        let mut s = Screen {
            chosen: Some(8),
            ..Screen::default()
        };
        s.walk(Way::Up, &runs);
        assert_eq!(s.chosen, Some(3));
        s.chosen = Some(9);
        s.walk(Way::Up, &runs);
        assert_eq!(s.chosen, Some(9));
        s.chosen = Some(3);
        s.walk(Way::Down, &runs);
        assert_eq!(s.chosen, Some(8));
        s.chosen = Some(1);
        s.walk(Way::Down, &runs);
        assert_eq!(s.chosen, Some(1));
    }

    #[test]
    fn a_carried_card_shows_where_it_lands_and_drops_or_goes_back() {
        let runs = [vec![1, 2, 3], vec![], vec![7, 8]];
        let mut s = Screen {
            chosen: Some(2),
            ..Screen::default()
        };
        s.carry(Way::Down, &runs);
        assert_eq!(s.carried(&runs), [vec![1, 3, 2], vec![], vec![7, 8]]);
        s.carry(Way::Down, &runs);
        assert_eq!(s.carried(&runs)[0], [1, 3, 2]);
        s.carry(Way::Right, &runs);
        assert_eq!(s.carried(&runs), [vec![1, 3], vec![2], vec![7, 8]]);
        s.carry(Way::Right, &runs);
        s.carry(Way::Up, &runs);
        assert_eq!(s.carried(&runs)[2], [2, 7, 8]);
        s.carry(Way::Down, &runs);
        assert_eq!(s.carried(&runs)[2], [7, 2, 8]);
        assert_eq!(s.dropped(&runs), Some((2, Place::After(7))));
        assert!(s.carry.is_none());
        s.carry(Way::Left, &runs);
        s.let_go();
        assert!(s.carry.is_none());
        assert_eq!(s.chosen, Some(2));
        assert_eq!(s.carried(&runs), runs);
    }

    #[test]
    fn a_month_starts_on_its_weekday_and_holds_each_of_its_days() {
        let cases = [
            ("2026-11-19", 6, 30),
            ("2026-02-10", 6, 28),
            ("2024-02-29", 3, 29),
            ("2026-06-01", 0, 30),
        ];
        for (of, blanks, days) in cases {
            let m = month(Day::parse(of).unwrap());
            assert_eq!(m.iter().take_while(|d| d.is_none()).count(), blanks, "{of}");
            assert_eq!(m.iter().flatten().count(), days, "{of}");
            assert_eq!(m[blanks].map(|d| d.ymd().2), Some(1), "{of}");
        }
    }
}
