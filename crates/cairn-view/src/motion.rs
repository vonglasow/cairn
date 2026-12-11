//! How the board arrives: the intros, a pure function of the time since the window first drew.

use std::f64::consts::PI;

/// A box on the stage, in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slot {
    /// The left edge.
    pub x: f64,
    /// The top edge.
    pub y: f64,
    /// The width.
    pub w: f64,
    /// The height.
    pub h: f64,
}

impl Slot {
    fn centre(&self) -> (f64, f64) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

/// A thing being drawn as a plan before it is inked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draft {
    /// How much of its fill is in.
    pub fill: f64,
    /// How far its stripe is drawn down.
    pub stripe: f64,
    /// How much of its facts is seen.
    pub facts: f64,
    /// How many letters of its title are typed; -1 for all.
    pub typed: i64,
}

/// How far one thing of the board has come at an instant of its intro.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// How much of it is seen.
    pub seen: f64,
    /// How far it is moved across.
    pub dx: f64,
    /// How far it is moved down.
    pub dy: f64,
    /// How far it is grown.
    pub grow: f64,
    /// How far it is stretched across.
    pub wide: f64,
    /// How far it is stretched down.
    pub high: f64,
    /// How far it is turned, in degrees.
    pub turn: f64,
    /// Its pivot across, a share of its box.
    pub pivot_x: f64,
    /// Its pivot down, a share of its box.
    pub pivot_y: f64,
    /// The light over it.
    pub glare: f64,
    /// The shadow over it.
    pub shade: f64,
    /// How far it is lifted.
    pub lift: f64,
    /// How far it is blurred.
    pub soft: f64,
    /// Whether it flies free of its column.
    pub free: bool,
    /// The draft it is still drawn as.
    pub draft: Option<Draft>,
}

impl Pose {
    /// A thing at rest, as the still board draws it.
    pub const REST: Pose = Pose {
        seen: 1.0,
        dx: 0.0,
        dy: 0.0,
        grow: 1.0,
        wide: 1.0,
        high: 1.0,
        turn: 0.0,
        pivot_x: 0.5,
        pivot_y: 0.5,
        glare: 0.0,
        shade: 0.0,
        lift: 0.0,
        soft: 0.0,
        free: false,
        draft: None,
    };
}

/// A card on the stage.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Staged {
    /// Where it is drawn.
    pub slot: Slot,
    /// The ground it stands on.
    pub ground: usize,
    /// Its row there.
    pub row: usize,
    /// Its priority.
    pub priority: String,
    /// Whether it is in focus.
    pub focus: bool,
    /// How many letters its title has.
    pub letters: usize,
}

/// What an intro is played on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stage {
    /// The window's width.
    pub wide: f64,
    /// The window's height.
    pub high: f64,
    /// The grounds the cards stand on.
    pub grounds: Vec<Slot>,
    /// The cards seen, in the order the board draws them.
    pub cards: Vec<Staged>,
    /// The card the intro starts from.
    pub lead: Option<usize>,
    /// Where its focus mark is.
    pub mark: Option<Slot>,
}

/// The ring a ripple sends out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wave {
    /// Its centre across.
    pub x: f64,
    /// Its centre down.
    pub y: f64,
    /// Its radius.
    pub radius: f64,
    /// How much of it is seen.
    pub seen: f64,
}

/// The band of light crossing the board.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    /// Where its middle is.
    pub x: f64,
    /// How wide it is.
    pub wide: f64,
    /// How far it leans, in degrees.
    pub tilt: f64,
    /// How much of it is seen.
    pub seen: f64,
}

/// The part of a card a grain is painted as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The stripe, in its priority.
    Stripe,
    /// The title, in ink.
    Title,
    /// The edge.
    Edge,
}

/// One speck of the dust a card condenses out of.
#[derive(Clone, Debug, PartialEq)]
pub struct Grain {
    /// Where it is across.
    pub x: f64,
    /// Where it is down.
    pub y: f64,
    /// How big it is.
    pub side: f64,
    /// How much of it is seen.
    pub seen: f64,
    /// What it is painted as.
    pub part: Part,
    /// The card it lands on.
    pub card: usize,
}

/// The focus mark speaking.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pulse {
    /// The mark.
    pub mark: Slot,
    /// How big its dot is.
    pub dot: f64,
    /// How much of its dot is seen.
    pub dot_seen: f64,
    /// How big the ring it sends out is.
    pub ring: f64,
    /// How much of the ring is seen.
    pub ring_seen: f64,
}

/// The board at an instant of its intro.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    /// The camera over it all.
    pub camera: Pose,
    /// The top.
    pub top: Pose,
    /// The bar.
    pub bar: Pose,
    /// Each ground.
    pub grounds: Vec<Pose>,
    /// Each card.
    pub cards: Vec<Pose>,
    /// The order the cards flying free are drawn in.
    pub order: Vec<usize>,
    /// The ring a ripple sends out.
    pub wave: Option<Wave>,
    /// The band of light.
    pub sweep: Option<Sweep>,
    /// The dust.
    pub grains: Vec<Grain>,
    /// The focus mark speaking.
    pub beat: Option<Pulse>,
    /// Whether the cards are built of stones.
    pub stones: bool,
    /// How far the intro has come, from 0 to 1.
    pub progress: f64,
    ends: f64,
}

/// Every intro the board may arrive by, in the order they are offered.
pub const INTROS: [&str; 11] = [
    "ripple",
    "deck",
    "spring",
    "accordion",
    "sweep",
    "flap",
    "pull",
    "particles",
    "dolly",
    "blueprint",
    "stones",
];

/// The intro the board arrives by when the settings name none.
pub const DEFAULT: &str = "ripple";

type Staging = fn(&mut Scene, &Stage, f64);

fn intro(name: &str) -> (f64, Staging) {
    match name {
        "spring" => (1100.0, springing),
        "deck" => (1400.0, dealing),
        "accordion" => (950.0, unfolding),
        "sweep" => (1250.0, sweeping),
        "flap" => (1200.0, flapping),
        "pull" => (1000.0, pulling),
        "particles" => (1400.0, assembling),
        "dolly" => (1400.0, craning),
        "blueprint" => (1450.0, drafting),
        "stones" => (1800.0, stoning),
        _ => (1100.0, rippling),
    }
}

/// How long the intro takes on that stage, in ms: as long as its last thing takes to land, and never more than a fifth over its limit.
pub fn lasts(name: &str, s: &Stage) -> f64 {
    natural(name, s).min(intro(name).0 * 1.2)
}

fn natural(name: &str, s: &Stage) -> f64 {
    let mut sc = blank(s);
    (intro(name).1)(&mut sc, s, 0.0);
    sc.ends.max(1.0)
}

/// The scene before anything has arrived: every part at rest.
pub fn blank(s: &Stage) -> Scene {
    Scene {
        camera: Pose::REST,
        top: Pose::REST,
        bar: Pose::REST,
        grounds: vec![Pose::REST; s.grounds.len()],
        cards: vec![Pose::REST; s.cards.len()],
        order: vec![],
        wave: None,
        sweep: None,
        grains: vec![],
        beat: None,
        stones: false,
        progress: 0.0,
        ends: 0.0,
    }
}

/// The board `at` ms into an intro; at or past its length, the still board and `None`.
pub fn staging(name: &str, at: f64, s: &Stage) -> Option<Scene> {
    let (nat, long) = (natural(name, s), lasts(name, s));
    if at >= long {
        return None;
    }
    let mut sc = blank(s);
    (intro(name).1)(&mut sc, s, at.max(0.0) * nat / long);
    sc.progress = at.max(0.0) / long;
    Some(sc)
}

impl Scene {
    fn reach(&mut self, at: f64) {
        self.ends = self.ends.max(at);
    }

    fn phase(&mut self, at: f64, delay: f64, long: f64) -> f64 {
        self.reach(delay + long);
        clamp01((at - delay) / long)
    }

    fn chrome(&mut self, at: f64, delay: f64, long: f64) {
        let e = ease_out(self.phase(at, delay, long));
        (self.top.seen, self.top.dy) = (e, -8.0 * (1.0 - e));
        (self.bar.seen, self.bar.dy) = (e, 8.0 * (1.0 - e));
    }

    fn chrome_fades(&mut self, at: f64, delay: f64, long: f64) {
        let e = self.phase(at, delay, long);
        (self.top.seen, self.bar.seen) = (e, e);
    }

    fn grounds_fade(&mut self, at: f64, from: f64, step: f64, long: f64) {
        for i in 0..self.grounds.len() {
            self.grounds[i].seen = self.phase(at, from + i as f64 * step, long);
        }
    }

    fn beat(&mut self, s: &Stage, at: f64, from: f64) {
        let Some(mark) = s.mark else { return };
        let p = self.phase(at, from, 520.0);
        let q = self.phase(at, from + 160.0, 760.0);
        if p >= 1.0 && q >= 1.0 {
            return;
        }
        let e = ease_out(p);
        let mut b = Pulse {
            mark,
            dot: keyed(e, &[0.0, 0.45, 1.0], &[0.0, 1.9, 1.0]),
            dot_seen: keyed(e, &[0.0, 0.45, 1.0], &[0.0, 1.0, 1.0]),
            ring: 0.0,
            ring_seen: 0.0,
        };
        if q > 0.0 && q < 1.0 {
            let r = bezier(0.2, 0.7, 0.3, 1.0, q);
            (b.ring, b.ring_seen) = (1.0 + 4.0 * r, 0.9 * (1.0 - r));
        }
        self.beat = Some(b);
    }
}

/// `x` held between 0 and 1.
pub fn clamp01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn keyed(t: f64, at: &[f64], values: &[f64]) -> f64 {
    if t <= at[0] {
        return values[0];
    }
    for i in 1..at.len() {
        if t <= at[i] {
            return mix(
                values[i - 1],
                values[i],
                (t - at[i - 1]) / (at[i] - at[i - 1]),
            );
        }
    }
    values[values.len() - 1]
}

fn bezier(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    if x <= 0.0 || x >= 1.0 {
        return clamp01(x);
    }
    let curve = |a: f64, b: f64, t: f64| {
        3.0 * a * t * (1.0 - t) * (1.0 - t) + 3.0 * b * t * t * (1.0 - t) + t * t * t
    };
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        if curve(x1, x2, mid) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    curve(y1, y2, (lo + hi) / 2.0)
}

fn spring(zeta: f64, t: f64) -> f64 {
    if t >= 1.0 {
        return 1.0;
    }
    if t <= 0.0 {
        return 0.0;
    }
    let w = 4.6 / zeta;
    let wd = w * (1.0 - zeta * zeta).sqrt();
    1.0 - (-zeta * w * t).exp() * ((wd * t).cos() + zeta * w / wd * (wd * t).sin())
}

fn ease_out(t: f64) -> f64 {
    bezier(0.22, 0.8, 0.3, 1.0, t)
}

fn expo_out(t: f64) -> f64 {
    bezier(0.16, 1.0, 0.3, 1.0, t)
}

fn spring_mid(t: f64) -> f64 {
    spring(0.55, t)
}

impl Stage {
    fn lead_at(&self) -> (f64, f64) {
        match self.lead.and_then(|l| self.cards.get(l)) {
            Some(c) => c.slot.centre(),
            None => (self.wide / 2.0, self.high / 2.0),
        }
    }

    fn distances(&self) -> Vec<f64> {
        let (cx, cy) = self.lead_at();
        let out: Vec<f64> = self
            .cards
            .iter()
            .map(|c| {
                let (x, y) = c.slot.centre();
                (x - cx).hypot(y - cy)
            })
            .collect();
        let far = out.iter().fold(1.0_f64, |a, b| a.max(*b));
        out.into_iter().map(|d| d / far).collect()
    }

    fn dealt(&self) -> Vec<usize> {
        let rows = self.cards.iter().map(|c| c.row + 1).max().unwrap_or(0);
        let mut order = vec![];
        for r in 0..rows {
            for g in 0..self.grounds.len() {
                for (i, c) in self.cards.iter().enumerate() {
                    if c.ground == g && c.row == r {
                        order.push(i);
                    }
                }
            }
        }
        order
    }

    fn in_frame(&self, x: f64, y: f64) -> (f64, f64) {
        (
            x * 1200.0 / self.wide.max(1.0),
            y * 800.0 / self.high.max(1.0),
        )
    }

    fn is_lead(&self, i: usize) -> bool {
        self.lead == Some(i)
    }
}

fn springing(sc: &mut Scene, s: &Stage, at: f64) {
    sc.chrome(at, 0.0, 380.0);
    sc.grounds_fade(at, 0.0, 50.0, 300.0);
    for (i, c) in s.cards.iter().enumerate() {
        let p = sc.phase(
            at,
            90.0 + c.ground as f64 * 70.0 + c.row as f64 * 48.0,
            680.0,
        );
        if p >= 1.0 {
            continue;
        }
        let e = spring_mid(p);
        let pose = &mut sc.cards[i];
        pose.seen = clamp01(p / 0.3);
        pose.dy = 26.0 * (1.0 - e);
        pose.grow = 0.965 + 0.035 * e;
    }
    sc.beat(s, at, 560.0);
}

fn dealing(sc: &mut Scene, s: &Stage, at: f64) {
    sc.chrome(at, 0.0, 300.0);
    let order = s.dealt();
    let mut gap = 50.0_f64;
    if order.len() > 1 {
        gap = gap.min((1400.0 - 120.0 - 430.0) / (order.len() - 1) as f64);
    }
    let (deck_x, deck_y) = (s.wide / 2.0, s.high * 0.8625);
    let mut lead = 0.0;
    let at3 = [0.0, 0.45, 1.0];
    for (n, &i) in order.iter().enumerate() {
        let (cx, cy) = s.cards[i].slot.centre();
        let (dx, dy) = (deck_x - cx, deck_y - cy);
        let turn = ((n * 37) % 13) as f64 - 6.0;
        let p = sc.phase(at, 120.0 + n as f64 * gap, 430.0);
        if s.is_lead(i) {
            lead = n as f64;
        }
        if p >= 1.0 {
            continue;
        }
        let e = bezier(0.3, 0.7, 0.25, 1.0, p);
        let pose = &mut sc.cards[i];
        pose.dx = keyed(e, &at3, &[dx, dx * 0.45, 0.0]);
        pose.dy = keyed(e, &at3, &[dy - n as f64 * 0.8, dy * 0.5 - 40.0, 0.0]);
        pose.turn = keyed(e, &at3, &[turn * 0.3, turn, 0.0]);
        pose.grow = keyed(e, &at3, &[0.92, 1.04, 1.0]);
        pose.lift = keyed(e, &at3, &[0.1, 1.0, 0.0]);
        pose.free = true;
    }
    sc.order = order
        .iter()
        .rev()
        .copied()
        .filter(|i| sc.cards[*i].free)
        .collect();
    sc.grounds_fade(at, 0.0, 40.0, 260.0);
    sc.beat(s, at, 120.0 + lead * gap + 380.0);
}

fn unfolding(sc: &mut Scene, s: &Stage, at: f64) {
    sc.chrome(at, 0.0, 360.0);
    for i in 0..sc.grounds.len() {
        let p = sc.phase(at, 60.0 + i as f64 * 105.0, 560.0);
        if p >= 1.0 {
            continue;
        }
        let e = expo_out(p);
        let g = &mut sc.grounds[i];
        (g.pivot_x, g.wide) = (0.0, 0.04 + 0.96 * e);
        g.seen = clamp01(e / 0.2);
        g.shade = 0.55 * (1.0 - e);
    }
    for (i, c) in s.cards.iter().enumerate() {
        let delay = 60.0 + c.ground as f64 * 105.0 + 200.0 + c.row as f64 * 30.0;
        let e = ease_out(sc.phase(at, delay, 340.0));
        if e < 1.0 {
            (sc.cards[i].seen, sc.cards[i].dx) = (e, -18.0 * (1.0 - e));
        }
    }
    sc.beat(s, at, 570.0);
}

fn sweeping(sc: &mut Scene, s: &Stage, at: f64) {
    const CROSSING: f64 = 1000.0;
    let tan = (12.0 * PI / 180.0).tan();
    let when = |x: f64, y: f64| {
        let (fx, fy) = s.in_frame(x, y);
        ((fx - (fy - 400.0) * tan + 250.0) / 1920.0 * CROSSING * 0.95).max(0.0)
    };
    let scale = s.wide / 1200.0;
    let p = sc.phase(at, 0.0, CROSSING);
    if p < 1.0 {
        let e = bezier(0.45, 0.05, 0.4, 1.0, p);
        sc.sweep = Some(Sweep {
            x: (mix(-420.0, 1500.0, e) + 170.0) * scale,
            wide: 340.0 * scale,
            tilt: 12.0,
            seen: 1.0,
        });
    }
    sc.chrome_fades(at, 60.0, 300.0);
    for (i, g) in s.grounds.iter().enumerate() {
        sc.grounds[i].seen = sc.phase(at, when(g.x + 30.0, s.high / 2.0), 300.0);
    }
    let mut lead = 0.0;
    let at3 = [0.0, 0.25, 1.0];
    for (i, c) in s.cards.iter().enumerate() {
        let (_, cy) = c.slot.centre();
        if s.is_lead(i) {
            let (cx, cy) = c.slot.centre();
            lead = when(cx, cy);
        }
        let e = ease_out(sc.phase(at, when(c.slot.x + 20.0, cy), 420.0));
        if e >= 1.0 {
            continue;
        }
        let pose = &mut sc.cards[i];
        pose.seen = keyed(e, &at3, &[0.0, 1.0, 1.0]);
        pose.glare = (keyed(e, &at3, &[2.2, 1.7, 1.0]) - 1.0) / 1.2 * 0.3;
        pose.dx = -6.0 * (1.0 - e);
    }
    sc.beat(s, at, lead + 220.0);
}

fn flapping(sc: &mut Scene, s: &Stage, at: f64) {
    sc.chrome(at, 0.0, 300.0);
    sc.grounds_fade(at, 0.0, 30.0, 260.0);
    for (i, c) in s.cards.iter().enumerate() {
        let p = sc.phase(
            at,
            80.0 + c.row as f64 * 105.0 + c.ground as f64 * 45.0,
            540.0,
        );
        if p >= 1.0 {
            continue;
        }
        let (angle, light) = if p <= 0.55 {
            let e = bezier(0.55, 0.0, 0.9, 0.55, p / 0.55);
            (mix(-92.0, 14.0, e), mix(0.35, 1.18, e))
        } else if p <= 0.8 {
            let e = bezier(0.3, 0.0, 0.5, 1.0, (p - 0.55) / 0.25);
            (mix(14.0, -4.0, e), mix(1.18, 0.96, e))
        } else {
            let e = (p - 0.8) / 0.2;
            (mix(-4.0, 0.0, e), mix(0.96, 1.0, e))
        };
        let pose = &mut sc.cards[i];
        pose.seen = clamp01(p / 0.08);
        (pose.pivot_y, pose.high) = (0.0, (angle * PI / 180.0).cos().abs());
        (pose.shade, pose.glare) = ((1.0 - light).max(0.0), (light - 1.0).max(0.0) * 0.35);
    }
    sc.beat(s, at, 590.0);
}

fn pulling(sc: &mut Scene, s: &Stage, at: f64) {
    let e = ease_out(sc.phase(at, 150.0, 600.0));
    if e < 1.0 {
        (sc.top.seen, sc.top.soft) = (e, 6.0 * (1.0 - e));
        (sc.bar.seen, sc.bar.soft) = (e, 6.0 * (1.0 - e));
    }
    let (cx, cy) = s.lead_at();
    let z = expo_out(sc.phase(at, 0.0, 1000.0));
    if z < 1.0 {
        sc.camera.grow = mix(1.035, 1.0, z);
        sc.camera.pivot_x = cx / s.wide.max(1.0);
        sc.camera.pivot_y = cy / s.high.max(1.0);
    }
    let g = ease_out(sc.phase(at, 0.0, 650.0));
    if g < 1.0 {
        for p in &mut sc.grounds {
            (p.seen, p.soft) = (mix(0.2, 1.0, g), 8.0 * (1.0 - g));
        }
    }
    let far = s.distances();
    for i in 0..s.cards.len() {
        let (delay, long) = match s.is_lead(i) {
            true => (0.0, 420.0),
            false => (120.0 + far[i] * 280.0, 600.0),
        };
        let g = ease_out(sc.phase(at, delay, long));
        if g < 1.0 {
            (sc.cards[i].seen, sc.cards[i].soft) = (mix(0.25, 1.0, g), 12.0 * (1.0 - g));
        }
    }
    sc.beat(s, at, 260.0);
}

fn rippling(sc: &mut Scene, s: &Stage, at: f64) {
    let (mut cx, mut cy) = s.lead_at();
    let far = s.distances();
    for i in 0..s.cards.len() {
        if s.is_lead(i) {
            let p = sc.phase(at, 0.0, 520.0);
            if p < 1.0 {
                let e = spring(0.42, p);
                (sc.cards[i].seen, sc.cards[i].grow) = (clamp01(e), 0.9 + 0.1 * e);
            }
            continue;
        }
        let p = sc.phase(at, 170.0 + far[i] * 380.0, 560.0);
        if p >= 1.0 {
            continue;
        }
        let (x, y) = s.cards[i].slot.centre();
        let angle = (y - cy).atan2(x - cx);
        let e = spring_mid(p);
        let pose = &mut sc.cards[i];
        pose.seen = clamp01(e / 0.35);
        pose.dx = -angle.cos() * 14.0 * (1.0 - e);
        pose.dy = -angle.sin() * 14.0 * (1.0 - e);
        pose.grow = 0.88 + 0.12 * e;
    }
    if let Some(m) = s.mark {
        (cx, cy) = m.centre();
    }
    let p = sc.phase(at, 140.0, 950.0);
    if p > 0.0 && p < 1.0 {
        let e = bezier(0.25, 0.6, 0.35, 1.0, p);
        sc.wave = Some(Wave {
            x: cx,
            y: cy,
            radius: 1300.0 * s.wide / 1200.0 * mix(0.004, 1.0, e),
            seen: keyed(e, &[0.0, 0.4, 1.0], &[0.9, 0.55, 0.0]),
        });
    }
    for (i, g) in s.grounds.iter().enumerate() {
        let (gx, _) = g.centre();
        let d = ((gx - cx).abs() / 900.0).min(1.0);
        sc.grounds[i].seen = sc.phase(at, 120.0 + d * 260.0, 380.0);
    }
    sc.chrome(at, 380.0, 380.0);
    sc.beat(s, at, 80.0);
}

struct Rand(u64);

impl Rand {
    fn next(&mut self) -> f64 {
        self.0 = (self.0 * 16807) % 2147483647;
        self.0 as f64 / 2147483647.0
    }
}

fn assembling(sc: &mut Scene, s: &Stage, at: f64) {
    let n = s.cards.len();
    let (mut step, mut per) = (28.0_f64, 70_usize);
    if n > 1 {
        step = step.min((1400.0 - 40.0 - 940.0) / (n - 1) as f64);
    }
    if let Some(each) = 1500_usize.checked_div(n) {
        per = each.clamp(8, 70);
    }
    let mut r = Rand(7);
    let (ox, oy, scale) = (s.wide / 2.0, s.high / 2.0, s.wide / 1200.0);
    let mut lead = 0.0;
    for (i, c) in s.cards.iter().enumerate() {
        let start = 40.0 + i as f64 * step;
        if s.is_lead(i) {
            lead = start;
        }
        let Slot { x, y, w, h } = c.slot;
        for j in 0..per {
            let part = match j {
                j if j < per / 7 => Part::Stripe,
                j if j < per * 4 / 7 => Part::Title,
                _ => Part::Edge,
            };
            let (mut tx, mut ty) = (
                x + 16.0 + r.next() * (w - 28.0),
                y + 12.0 + r.next() * (h - 20.0),
            );
            match part {
                Part::Stripe => (tx, ty) = (x + 2.0, y + 8.0 + r.next() * (h - 16.0)),
                Part::Title => ty = y + 10.0 + r.next() * 14.0,
                Part::Edge => {}
            }
            let (angle, reach) = (r.next() * PI * 2.0, (500.0 + r.next() * 500.0) * scale);
            let (sx, sy) = (ox + angle.cos() * reach, oy + angle.sin() * reach * 0.7);
            let delay = start + r.next() * 120.0;
            let side = 1.2 + r.next() * 1.6;
            let swirl = (r.next() - 0.5) * 160.0;
            sc.reach(delay + 860.0);
            let u = clamp01((at - delay) / 680.0);
            if u <= 0.0 {
                continue;
            }
            let e = 1.0 - (1.0 - u).powi(3);
            let fade = clamp01((at - delay - 600.0) / 260.0);
            let seen = (u * 3.0).min(1.0) * (1.0 - fade) * 0.9;
            if seen <= 0.0 {
                continue;
            }
            sc.grains.push(Grain {
                x: mix(sx, tx, e) + (e * PI).sin() * swirl * 0.3,
                y: mix(sy, ty, e) + (e * PI).sin() * swirl,
                side,
                seen,
                part,
                card: i,
            });
        }
        let e = ease_out(sc.phase(at, start + 640.0, 300.0));
        if e < 1.0 {
            (sc.cards[i].seen, sc.cards[i].glare) = (e, 0.33 * (1.0 - e));
        }
    }
    sc.grounds_fade(at, 60.0, 40.0, 500.0);
    sc.chrome(at, 80.0, 400.0);
    sc.beat(s, at, lead + 760.0);
}

fn craning(sc: &mut Scene, s: &Stage, at: f64) {
    let (cx, cy) = s.lead_at();
    const CLOSE: f64 = 1.85;
    let (tx, ty) = (s.wide / 2.0 - CLOSE * cx, s.high * 0.45 - CLOSE * cy);
    let p = sc.phase(at, 0.0, 1400.0);
    if p < 1.0 {
        let e = bezier(0.6, 0.0, 0.2, 1.0, p);
        let at3 = [0.0, 0.7, 1.0];
        let c = &mut sc.camera;
        (c.pivot_x, c.pivot_y) = (0.0, 0.0);
        c.dx = keyed(e, &at3, &[tx, tx * 0.12, 0.0]);
        c.dy = keyed(e, &at3, &[ty, ty * 0.12, 0.0]);
        c.grow = keyed(e, &at3, &[CLOSE, 1.06, 1.0]);
        c.turn = keyed(e, &at3, &[-1.2, -0.15, 0.0]);
    }
    let far = s.distances();
    for i in 0..s.cards.len() {
        if s.is_lead(i) {
            continue;
        }
        let e = ease_out(sc.phase(at, 250.0 + far[i] * 600.0, 420.0));
        if e < 1.0 {
            sc.cards[i].seen = e;
        }
    }
    let g = sc.phase(at, 200.0, 700.0);
    if g < 1.0 {
        for p in &mut sc.grounds {
            p.seen = mix(0.3, 1.0, g);
        }
    }
    sc.chrome_fades(at, 800.0, 400.0);
    sc.beat(s, at, 60.0);
}

fn drafting(sc: &mut Scene, s: &Stage, at: f64) {
    sc.chrome(at, 0.0, 300.0);
    for i in 0..sc.grounds.len() {
        let p = sc.phase(at, i as f64 * 40.0, 600.0);
        if p >= 1.0 {
            continue;
        }
        sc.grounds[i].seen = clamp01(p / 0.2);
        sc.grounds[i].draft = Some(Draft {
            fill: keyed(p, &[0.0, 0.55, 1.0], &[0.0, 0.0, 1.0]),
            stripe: 1.0,
            facts: 1.0,
            typed: -1,
        });
    }
    let mut lead = 0.0;
    for (i, c) in s.cards.iter().enumerate() {
        let base = 80.0 + i as f64 * 26.0;
        if s.is_lead(i) {
            lead = base;
        }
        let p = sc.phase(at, base, 560.0);
        let per = (520.0 / c.letters.max(1) as f64).min(16.0);
        let typing = base + 340.0;
        let typed = match at >= typing {
            true => (((at - typing) / per).floor() as usize + 1).min(c.letters),
            false => 0,
        };
        let facts = ease_out(sc.phase(at, typing + c.letters as f64 * per, 260.0));
        let stripe = ease_out(sc.phase(at, base + 300.0, 280.0));
        if p >= 1.0 && typed >= c.letters && facts >= 1.0 && stripe >= 1.0 {
            continue;
        }
        sc.cards[i].seen = keyed(p, &[0.0, 0.15], &[0.0, 1.0]);
        sc.cards[i].draft = Some(Draft {
            fill: keyed(
                bezier(0.0, 0.0, 0.58, 1.0, p),
                &[0.0, 0.45, 1.0],
                &[0.0, 0.0, 1.0],
            ),
            stripe,
            facts,
            typed: typed as i64,
        });
    }
    sc.beat(s, at, lead + 340.0 + 33.0 * 16.0);
}

fn stoning(sc: &mut Scene, s: &Stage, at: f64) {
    sc.reach(1800.0);
    let progress = clamp01(at / 1800.0);
    if progress >= 1.0 {
        return;
    }
    let n = s.cards.len();
    for (i, c) in sc.cards.iter_mut().enumerate() {
        c.seen = arriving(progress, i, n).1;
    }
    sc.stones = true;
}

/// How far the k-th of n cards has come at a share of the breath: how far its stones have fallen, and how far they have given way to the card.
pub fn arriving(progress: f64, k: usize, n: usize) -> (f64, f64) {
    let start = 0.45 * k as f64 / n.max(1) as f64;
    let share = clamp01((progress - start) / 0.35);
    (
        1.0 - (1.0 - share).powi(2),
        clamp01((progress - start - 0.35) / 0.2),
    )
}

struct StoneRand(u32);

impl StoneRand {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0 >> 8
    }

    fn below(&mut self, n: i64) -> i64 {
        (self.next() % n.max(1) as u32) as i64
    }

    fn between(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below(hi - lo + 1)
    }
}

const STONE_LEAST: i64 = 40;

/// A card built of stones: courses across it, each cut into stones of six corners, the same for the same seed.
pub fn stones_of(panel: Slot, seed: u32) -> Vec<[(f64, f64); 6]> {
    let (px, py, pw, ph) = (
        panel.x as i64,
        panel.y as i64,
        panel.w as i64,
        panel.h as i64,
    );
    let mut r = StoneRand(seed.wrapping_mul(2654435761).wrapping_add(1));
    let courses = 2 + r.below(2);
    let mut out = vec![];
    let mut top = py;
    for c in 0..courses {
        let mut bottom = py + ph * (c + 1) / courses;
        if c < courses - 1 {
            bottom += r.between(-ph / (4 * courses), ph / (4 * courses));
        }
        let mut left = px;
        while left < px + pw {
            let wanted = STONE_LEAST + r.below((pw / 2).max(1));
            let mut right = (px + pw).min(left + wanted);
            if px + pw - right < STONE_LEAST {
                right = px + pw;
            }
            out.push(stone(&mut r, (left, top, right - left, bottom - top)));
            left = right;
        }
        top = bottom;
    }
    out
}

fn stone(r: &mut StoneRand, (x, y, w, h): (i64, i64, i64, i64)) -> [(f64, f64); 6] {
    let mut inset = || r.below(2);
    let (x0, x1) = (x + inset(), x + w - 1 - inset());
    let (y0, y1) = (y + inset(), y + h - 1 - inset());
    let mid = x + w / 2 + r.between(-w / 6, w / 6);
    let p = |a: i64, b: i64| (a as f64, b as f64);
    [
        p(x0, y0),
        p(mid, y + r.below(2)),
        p(x1, y + r.below(2)),
        p(x + w - 1 - r.below(2), y1),
        p(mid + r.between(-w / 8, w / 8), y + h - 1 - r.below(2)),
        p(x + r.below(2), y + h - 1 - r.below(2)),
    ]
}

/// How far above its place a card's stones are, having fallen so far: from above the window at 0 to their place at 1.
pub fn dropped(panel: Slot, fall: f64) -> f64 {
    -((panel.y + panel.h) * (1.0 - fall)).trunc()
}

/// Whether what a GNOME desktop answers of its animations turns them off.
pub fn animations_off(said: &str) -> bool {
    said.trim() == "false"
}

/// Whether what macOS answers of its reduce-motion setting asks for less motion.
pub fn reduce_motion(said: &str) -> bool {
    said.trim() == "1"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(n: usize) -> Stage {
        let grounds: Vec<Slot> = (0..3)
            .map(|g| Slot {
                x: 20.0 + g as f64 * 400.0,
                y: 60.0,
                w: 380.0,
                h: 700.0,
            })
            .collect();
        let cards = (0..n)
            .map(|i| Staged {
                slot: Slot {
                    x: 28.0 + (i % 3) as f64 * 400.0,
                    y: 100.0 + (i / 3) as f64 * 90.0,
                    w: 364.0,
                    h: 88.0,
                },
                ground: i % 3,
                row: i / 3,
                priority: "normal".into(),
                focus: i == 1,
                letters: 14,
            })
            .collect();
        Stage {
            wide: 1200.0,
            high: 800.0,
            grounds,
            cards,
            lead: Some(1),
            mark: Some(Slot {
                x: 380.0,
                y: 108.0,
                w: 8.0,
                h: 8.0,
            }),
        }
    }

    #[test]
    fn each_intro_lasts_as_v1_and_ends_on_the_still_board() {
        let (few, many) = (stage(6), stage(60));
        let cases: [(&str, f64, f64, f64); 11] = [
            ("ripple", 1110.0, 1110.0, 1110.0),
            ("deck", 1470.0, 1434.407, 1470.0),
            ("spring", 1480.0, 1822.0, 1320.0),
            ("accordion", 1490.0, 1490.0, 1140.0),
            ("sweep", 1592.445, 1592.445, 1500.0),
            ("flap", 1510.0, 2705.0, 1440.0),
            ("pull", 1180.0, 1180.0, 1180.0),
            ("particles", 1748.0, 1727.119, 1680.0),
            ("dolly", 1400.0, 1400.0, 1400.0),
            ("blueprint", 1894.0, 2438.0, 1740.0),
            ("stones", 1800.0, 1800.0, 1800.0),
        ];
        for (name, on_few, on_many, long) in cases {
            assert!((natural(name, &few) - on_few).abs() < 0.01, "{name} on few");
            assert!(
                (natural(name, &many) - on_many).abs() < 0.01,
                "{name} on many"
            );
            assert!((lasts(name, &few) - long).abs() < 0.01, "{name} lasts");
            assert!(staging(name, 0.0, &few).is_some(), "{name} plays");
            assert_eq!(staging(name, long, &few), None, "{name} ends");
        }
        assert_eq!(lasts("nothing", &few), lasts("ripple", &few));
    }

    #[test]
    fn each_intro_poses_the_board_its_own_way_on_its_way_in() {
        let s = stage(6);
        let at = |name: &str, ms: f64| staging(name, ms, &s).unwrap();
        type Case = (&'static str, f64, fn(&Scene) -> bool);
        let cases: [Case; 14] = [
            ("ripple", 300.0, |sc| {
                sc.wave.is_some_and(|w| w.radius > 0.0)
            }),
            ("ripple", 0.0, |sc| {
                sc.cards[1].grow < 1.0 && sc.cards[0].seen == 0.0
            }),
            ("deck", 200.0, |sc| {
                sc.cards[0].free && sc.cards[0].dy > 0.0 && !sc.order.is_empty()
            }),
            ("spring", 100.0, |sc| {
                sc.cards[0].dy > 20.0 && sc.top.dy < 0.0
            }),
            ("accordion", 100.0, |sc| {
                sc.grounds[0].wide < 1.0 && sc.grounds[0].pivot_x == 0.0
            }),
            ("sweep", 300.0, |sc| {
                sc.sweep.is_some() && sc.cards.iter().any(|c| c.glare > 0.0)
            }),
            ("flap", 150.0, |sc| {
                sc.cards[0].high < 1.0 && sc.cards[0].pivot_y == 0.0
            }),
            ("pull", 100.0, |sc| {
                sc.camera.grow > 1.0 && sc.cards[0].soft > 0.0
            }),
            ("particles", 300.0, |sc| {
                sc.grains.iter().any(|g| g.part == Part::Stripe) && sc.cards[0].seen == 0.0
            }),
            ("dolly", 100.0, |sc| {
                sc.camera.grow > 1.5 && sc.camera.pivot_x == 0.0
            }),
            ("blueprint", 500.0, |sc| {
                sc.cards[0]
                    .draft
                    .is_some_and(|d| d.typed > 0 && d.typed < 14)
            }),
            ("stones", 100.0, |sc| sc.stones && sc.cards[5].seen == 0.0),
            ("spring", 700.0, |sc| sc.beat.is_some_and(|b| b.dot > 0.0)),
            ("flap", 0.0, |sc| sc.progress == 0.0),
        ];
        for (i, (name, ms, holds)) in cases.into_iter().enumerate() {
            assert!(holds(&at(name, ms)), "case {i}: {name} at {ms} ms");
        }
    }

    #[test]
    fn the_stones_of_a_card_fill_it_and_fall_from_above_the_window() {
        let panel = Slot {
            x: 10.0,
            y: 50.0,
            w: 300.0,
            h: 80.0,
        };
        let stones = stones_of(panel, 3);
        assert_eq!(stones, stones_of(panel, 3));
        assert_ne!(stones, stones_of(panel, 4));
        assert!(
            stones
                .iter()
                .flatten()
                .all(|(x, y)| { (10.0..310.0).contains(x) && (50.0..130.0).contains(y) })
        );
        assert_eq!(dropped(panel, 0.0), -130.0);
        assert_eq!(dropped(panel, 1.0), 0.0);
        assert_eq!(arriving(0.0, 0, 2), (0.0, 0.0));
        assert_eq!(arriving(1.0, 1, 2), (1.0, 1.0));
    }

    #[test]
    fn the_system_asks_for_less_motion() {
        let cases = [
            (animations_off("false\n"), true),
            (animations_off("true\n"), false),
            (animations_off(""), false),
            (reduce_motion("1\n"), true),
            (reduce_motion("0\n"), false),
            (reduce_motion(""), false),
        ];
        for (i, (got, want)) in cases.into_iter().enumerate() {
            assert_eq!(got, want, "case {i}");
        }
    }
}
