//! The sizes a person gives the board by hand: how wide each column is, how tall the band.

/// The share of the width each column takes, and the height of the band.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sizes {
    /// Backlog, then todo, current, done, then blocked, watching, paused.
    pub widths: [f32; 7],
    /// The band's height, in logical pixels.
    pub band: f32,
}

/// What the columns right of the backlog take together, against its share.
pub const RIGHT: f32 = 3.0;

const BAND: f32 = 140.0;

impl Default for Sizes {
    fn default() -> Sizes {
        Sizes {
            widths: [1.0; 7],
            band: BAND,
        }
    }
}

impl Sizes {
    /// The sizes as `window.sizes` keeps them; what does not read gives the default.
    pub fn read(said: &str) -> Sizes {
        let n: Vec<f32> = said
            .split(',')
            .filter_map(|x| x.trim().parse().ok())
            .filter(|x: &f32| x.is_finite() && *x > 0.0)
            .collect();
        match n.as_slice() {
            [w @ .., band] if w.len() == 7 => Sizes {
                widths: w.try_into().unwrap_or([1.0; 7]),
                band: *band,
            },
            _ => Sizes::default(),
        }
    }

    /// The sizes as `window.sizes` keeps them.
    pub fn write(&self) -> String {
        let all: Vec<String> = self
            .widths
            .iter()
            .chain(std::iter::once(&self.band))
            .map(|x| format!("{}", (x * 100.0).round() / 100.0))
            .collect();
        all.join(",")
    }

    /// The gutter right of column `at` dragged by `dx`, its row `row` wide; each side keeps a tenth.
    pub fn drag(&mut self, at: usize, row: f32, dx: f32) {
        let group = match at {
            0 => 0..0,
            1..=2 => 1..4,
            4..=5 => 4..7,
            _ => return,
        };
        let (left, right) = match at {
            0 => {
                let l = row * self.widths[0] / (self.widths[0] + RIGHT);
                (l, row - l)
            }
            _ => {
                let g: f32 = self.widths[group].iter().sum();
                (row * self.widths[at] / g, row * self.widths[at + 1] / g)
            }
        };
        let whole = left + right;
        if whole <= 0.0 {
            return;
        }
        let l = (left + dx).clamp(whole / 10.0, whole * 9.0 / 10.0);
        if at == 0 {
            self.widths[0] = RIGHT * l / (whole - l);
        } else {
            let sum = self.widths[at] + self.widths[at + 1];
            self.widths[at] = sum * l / whole;
            self.widths[at + 1] = sum - self.widths[at];
        }
    }

    /// The edge above the band dragged by `dy`.
    pub fn lift(&mut self, dy: f32) {
        self.band = (self.band - dy).clamp(60.0, 600.0);
    }

    /// The edge above the band back to the band's first height.
    pub fn level(&mut self) {
        self.band = BAND;
    }

    /// Every column beside the gutter right of column `at` back to as wide as the others.
    pub fn even(&mut self, at: usize) {
        let group = match at {
            0 => 0..1,
            1..=2 => 1..4,
            4..=5 => 4..7,
            _ => return,
        };
        self.widths[group].fill(1.0);
    }

    /// Every width and the band's height back to the first.
    pub fn reset(&mut self) {
        *self = Sizes::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gutter_dragged_widens_one_side_and_the_sizes_are_kept_as_text() {
        let mut s = Sizes::default();
        s.drag(1, 300.0, 50.0);
        assert_eq!(s.write(), "1,1.5,0.5,1,1,1,1,140");
        s.drag(1, 300.0, 500.0);
        assert_eq!(s.write(), "1,1.8,0.2,1,1,1,1,140");
        s.drag(0, 400.0, 100.0);
        s.drag(3, 400.0, 100.0);
        s.lift(40.0);
        assert_eq!(s.write(), "3,1.8,0.2,1,1,1,1,100");
        s.lift(1000.0);
        let kept = s.write();
        assert_eq!(kept, "3,1.8,0.2,1,1,1,1,60");
        assert_eq!(Sizes::read(&kept).write(), kept);
        s.even(1);
        s.even(0);
        assert_eq!(s.write(), "1,1,1,1,1,1,1,60");
        s.drag(1, 300.0, 50.0);
        s.drag(2, 300.0, 30.0);
        s.drag(4, 300.0, 40.0);
        s.even(2);
        assert_eq!(s.write(), "1,1,1,1,1.4,0.6,1,60");
        s.even(4);
        assert_eq!(s.write(), "1,1,1,1,1,1,1,60");
        s.level();
        assert_eq!(s, Sizes::default());
        assert_eq!(Sizes::read("1,2,x"), Sizes::default());
        assert_eq!(Sizes::read(""), Sizes::default());
    }
}
