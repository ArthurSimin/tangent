//! The random characters that dash across the main menu. Pressing one blows
//! it up.

use crate::{
    assets::Assets,
    icons,
    particles::{Emitter, Wave, draw_ribbon},
    physics::HALF,
    profile::{COLORS, KINDS, Kind, Palette},
    render::{Canvas, Look, PLAIN},
    ui::rgb,
};

/// The four speeds a character may have.
const SPEEDS: [f32; 4] = [251.16, 311.58, 387.42, 468.0];
/// Flying characters turn back once they are this far past the top of the
/// screen, which is at 230.
const TURN_BACK: f32 = 280.0;
/// The lowest anyone's middle gets.
const BOTTOM: f32 = HALF as f32;

const JUMP: f32 = 603.7;
const GRAVITY: f32 = 2794.0;
/// A robot rises at one speed for as long as it pushes.
const ROBOT_RISE: f32 = 300.0;
const ROBOT_GRAVITY: f32 = 2400.0;
const FLAP: f32 = 350.0;
/// Pull on a ufo while it rises and while it falls.
const UFO_GRAVITY: (f32, f32) = (1400.0, 950.0);
/// It stays nearly level in the air.
const UFO_LEAN: f32 = 5.0;
const SWING_PULL: f32 = 1300.0;
const FASTEST_RISE: f32 = 432.0;
const FASTEST_FALL: f32 = -345.0;

const RIBBON_TIME: f32 = 0.3;
/// Half the height of the wave's line and of its white core. It always runs
/// at the same slope, so moving it straight up and down keeps corners sharp.
const LINE: (f32, f32) = (5.5, 2.3);
/// The line outlives the wave this long, and then fades.
const LINE_STAYS: f32 = 0.3;
const LINE_FADES: f32 = 0.55;
/// How near a press has to be.
const REACH: f32 = 26.0;

/// Small xorshift generator; the menu needs variety, not quality.
pub struct Random(u32);

impl Random {
    pub fn new(seed: u32) -> Self {
        Self(seed | 1)
    }
    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 4) as usize % n.max(1)
    }
    pub fn unit(&mut self) -> f32 {
        self.below(10_000) as f32 / 10_000.0
    }
}

struct Effects {
    drag: Emitter,
    sparks: Emitter,
    thrust: Emitter,
    explode: Emitter,
    /// What a ufo leaves behind, wherever it is.
    fumes: Emitter,
}

pub struct Runner {
    kind: Kind,
    number: u32,
    /// The cube sitting on a ship or ufo.
    rider: u32,
    palette: Palette,
    /// Which of `SPEEDS`.
    gait: usize,
    speed: f32,
    x: f32,
    /// Height of the middle above the ground.
    y: f32,
    vy: f32,
    angle: f32,
    /// Seconds until this character enters the screen.
    wait: f32,
    /// Seconds until the next change of mind.
    next_move: f32,
    /// Holding the button; for the swing, falling upwards.
    rising: bool,
    time: f32,
    /// The ribbon behind anything that flies: points and their ages.
    ribbon: Vec<(f32, f32, f32)>,
    /// Corners of the wave's line, its colour, and seconds since it ended.
    line: Vec<(f32, f32)>,
    line_color: [f32; 3],
    line_age: Option<f32>,
    blast: Vec<Wave>,
    effects: Effects,
    counts: [u32; 9],
    random: Random,
}

impl Runner {
    pub fn new(assets: &Assets, seed: u32) -> Result<Self, String> {
        let load = |name, color| Emitter::load(assets.dir(), name, color);
        let mut this = Self {
            kind: Kind::Cube,
            number: 1,
            rider: 1,
            palette: Palette { primary: [1.0; 3], secondary: [1.0; 3], glow: None, details: true },
            gait: 1,
            speed: SPEEDS[1],
            x: 0.0,
            y: 0.0,
            vy: 0.0,
            angle: 0.0,
            wait: 0.0,
            next_move: 0.0,
            rising: false,
            time: 0.0,
            ribbon: Vec::new(),
            line: Vec::new(),
            line_color: [1.0; 3],
            line_age: None,
            blast: Vec::new(),
            effects: Effects {
                drag: load("dragEffect", [1.0; 3])?,
                sparks: load("dragEffect", rgb(255, 120, 0))?.cool(rgb(255, 0, 0)),
                thrust: load("dragEffect", rgb(255, 190, 0))?.cool(rgb(255, 0, 0)),
                explode: load("explodeEffect", [1.0; 3])?,
                fumes: load("dragEffect", [1.0; 3])?,
            },
            counts: KINDS.map(|kind| icons::count(assets, kind)),
            random: Random::new(seed),
        };
        this.respawn();
        Ok(this)
    }

    fn flies(&self) -> bool {
        matches!(self.kind, Kind::Ship | Kind::Jetpack | Kind::Ufo | Kind::Wave | Kind::Swing)
    }

    fn respawn(&mut self) {
        let kind = self.random.below(KINDS.len());
        self.kind = KINDS[kind];
        self.number = self.random.below(self.counts[kind] as usize) as u32 + 1;
        self.rider = self.random.below(self.counts[0] as usize) as u32 + 1;
        let mut color = || COLORS[self.random.below(COLORS.len())];
        let (primary, secondary, glow) = (color(), color(), color());
        let glow = (self.random.below(3) == 0).then_some(glow);
        self.palette = Palette { primary, secondary, glow, details: true };
        self.gait = self.random.below(SPEEDS.len());
        self.speed = SPEEDS[self.gait];
        self.x = -50.0;
        self.y = if self.flies() { 40.0 + 150.0 * self.random.unit() } else { BOTTOM };
        self.vy = 0.0;
        self.angle = 0.0;
        self.rising = self.random.below(2) == 0;
        self.wait = 0.9 + self.random.unit();
        self.next_move = 0.2 + 0.5 * self.random.unit();
        self.time = 0.0;
    }

    /// Clears the screen and sends in someone new.
    pub fn restart(&mut self) {
        self.ribbon.clear();
        self.line.clear();
        self.line_age = None;
        self.blast.clear();
        let e = &mut self.effects;
        [&mut e.drag, &mut e.sparks, &mut e.thrust, &mut e.explode, &mut e.fumes].into_iter().for_each(Emitter::clear);
        self.respawn();
    }

    /// Brings one kind onto the screen, for test pictures.
    pub fn show(&mut self, kind: usize) {
        while self.kind != KINDS[kind % KINDS.len()] {
            self.respawn();
        }
        (self.wait, self.y) = (0.0, if self.flies() { 100.0 } else { BOTTOM });
    }

    /// Lets go of the wave's line, which then fades on its own.
    fn end_line(&mut self) {
        if self.kind == Kind::Wave {
            self.line.push((self.x, self.y));
            self.line_age = Some(0.0);
        }
    }

    pub fn update(&mut self, dt: f32, width: f32) {
        for (_, _, age) in &mut self.ribbon {
            *age += dt;
        }
        self.ribbon.retain(|p| p.2 < RIBBON_TIME);
        if let Some(age) = &mut self.line_age {
            *age += dt;
            if *age > LINE_STAYS + LINE_FADES {
                self.line.clear();
                self.line_age = None;
            }
        }
        self.blast.retain_mut(|w| w.update(dt));
        let moving = self.wait <= 0.0;
        if moving {
            self.travel(dt);
            if self.x > width + 60.0 {
                self.end_line();
                self.respawn();
            }
        } else {
            self.wait -= dt;
            if self.wait <= 0.0 && self.kind == Kind::Wave {
                self.line = vec![(self.x, self.y)];
                self.line_color = self.palette.primary;
                self.line_age = None;
            }
        }
        let (x, y) = (self.x, self.y);
        let ship = moving && matches!(self.kind, Kind::Ship | Kind::Jetpack);
        let ufo = moving && self.kind == Kind::Ufo;
        let flapping = ufo && self.vy > FLAP * 0.7;
        let (e, r) = (&mut self.effects, &mut self.random);
        e.drag.run(moving && y <= BOTTOM && !ship || flapping);
        e.fumes.run(ufo);
        e.sparks.run(ship);
        e.thrust.run(ship && self.rising);
        e.drag.update(dt, if ufo { x } else { x - 10.0 }, y - 13.0, r);
        e.fumes.update(dt, x - 12.0, y - 7.0, r);
        e.sparks.update(dt, x - 12.0, y - 9.0, r);
        e.thrust.update(dt, x - 12.0, y - 9.0, r);
        e.explode.update(dt, x, y, r);
    }

    fn travel(&mut self, dt: f32) {
        self.time += dt;
        self.x += self.speed * dt;
        self.next_move -= dt;
        let due = self.next_move <= 0.0;
        if due {
            self.next_move = 0.2 + 0.7 * self.random.unit();
        }
        let grounded = self.y <= BOTTOM;
        let held = self.rising;
        if due && (self.flies() || self.kind == Kind::Robot) {
            self.rising = !self.rising;
        }
        if self.y > TURN_BACK {
            self.rising = false;
        }
        match self.kind {
            Kind::Ball => self.angle += 600.0 * self.speed / SPEEDS[1] * dt,
            // Spiders only run; jumping would put them on the ceiling.
            Kind::Spider => {}
            Kind::Cube => {
                if due && grounded {
                    self.vy = JUMP;
                }
                self.vy -= GRAVITY * dt;
                if grounded && self.vy <= 0.0 {
                    let flat = (self.angle / 90.0).round() * 90.0;
                    self.angle += (flat - self.angle) * (dt * 30.0).min(1.0);
                } else {
                    self.angle += 415.4 * dt;
                }
            }
            Kind::Robot => {
                if self.rising && !held && grounded {
                    // Pushes for a moment, however long the button is held.
                    self.next_move = 0.05 + 0.25 * self.random.unit();
                    self.vy = ROBOT_RISE;
                } else if !(self.rising && self.vy == ROBOT_RISE) {
                    self.vy -= ROBOT_GRAVITY * dt;
                }
            }
            Kind::Ufo => {
                if (due || self.y < 30.0 && self.random.unit() < dt * 2.0) && self.y < 230.0 {
                    self.vy = FLAP;
                }
                let pull = if self.vy > 0.0 { UFO_GRAVITY.0 } else { UFO_GRAVITY.1 };
                self.vy = (self.vy - pull * dt).max(FASTEST_FALL);
                let lean = if grounded { 0.0 } else { UFO_LEAN };
                self.angle += (lean - self.angle) * (dt * 12.0).min(1.0);
            }
            Kind::Ship | Kind::Jetpack => {
                let slow = self.vy < 103.0;
                let pull = match (self.rising, slow) {
                    (true, true) => 1400.0,
                    (true, false) => 1115.0,
                    (false, true) => -894.0,
                    (false, false) => -1335.0,
                };
                self.vy = (self.vy + pull * dt).clamp(FASTEST_FALL, FASTEST_RISE);
            }
            Kind::Swing => {
                let pull = if self.rising { SWING_PULL } else { -SWING_PULL };
                self.vy = (self.vy + pull * dt).clamp(-FASTEST_RISE, FASTEST_RISE);
            }
            Kind::Wave => {
                self.rising |= grounded;
                self.vy = if self.rising { self.speed } else { -self.speed };
                if self.rising != held {
                    self.line.push((self.x - self.speed * dt, self.y));
                }
            }
        }
        self.y += self.vy * dt;
        if self.y <= BOTTOM {
            self.y = BOTTOM;
            if self.kind != Kind::Wave {
                self.vy = 0.0;
            }
        }
        if matches!(self.kind, Kind::Ship | Kind::Jetpack | Kind::Swing | Kind::Wave) {
            let goal = -self.vy.atan2(self.speed).to_degrees();
            let quick = if self.kind == Kind::Wave { 30.0 } else { 9.0 };
            self.angle += (goal - self.angle) * (dt * quick).min(1.0);
        }
        if self.flies() {
            let (sin, cos) = (-self.angle.to_radians()).sin_cos();
            let (dx, dy) = match self.kind {
                Kind::Ship | Kind::Jetpack => (-12.0, -9.0),
                Kind::Ufo => (0.0, -9.0),
                _ => (-3.3, 0.0),
            };
            let at = (self.x + dx * cos - dy * sin, self.y + dx * sin + dy * cos);
            self.ribbon.push((at.0, at.1, 0.0));
        }
    }

    /// Blows the character up if the press hit it.
    pub fn press(&mut self, x: f32, y: f32, ground: f32) -> bool {
        let hit = self.wait <= 0.0 && (x - self.x).hypot(y - ground - self.y) < REACH;
        if hit {
            let (x, y, color) = (self.x, self.y, self.palette.primary);
            self.blast.push(Wave {
                x, y, from: 10.0, to: 70.0, time: 0.5, opacity: 0.6, color, ..Wave::default()
            });
            self.effects.explode.paint(color);
            self.effects.explode.burst();
            // All its sparks have to leave from here, not from the next one.
            self.effects.explode.update(0.05, x, y, &mut self.random);
            self.end_line();
            self.respawn();
        }
        hit
    }

    /// Loads the current character's sheets the first time they're needed.
    pub fn load(&mut self, assets: &mut Assets) {
        icons::load(assets, self.kind, self.number);
        if self.rides() {
            icons::load(assets, Kind::Cube, self.rider);
        }
        let ufo = self.kind == Kind::Ufo;
        self.effects.drag.paint(if ufo { [1.0; 3] } else { self.palette.primary });
    }

    fn rides(&self) -> bool {
        matches!(self.kind, Kind::Ship | Kind::Jetpack | Kind::Ufo)
    }

    pub fn draw(&self, canvas: &mut Canvas, ground: f32) {
        let e = &self.effects;
        for emitter in [&e.drag, &e.sparks, &e.thrust, &e.fumes] {
            emitter.draw(canvas, 0.0, ground, true);
        }
        self.draw_line(canvas, ground);
        draw_ribbon(canvas, &self.ribbon, RIBBON_TIME, 1, self.palette.secondary, (0.0, ground));
        if self.wait <= 0.0 {
            self.draw_character(canvas, ground);
        }
        for wave in &self.blast {
            wave.draw(canvas, 0.0, ground);
        }
        e.explode.draw(canvas, 0.0, ground, true);
    }

    fn draw_line(&self, canvas: &mut Canvas, ground: f32) {
        let left = self.line_age.map_or(1.0, |age| 1.0 - (age - LINE_STAYS) / LINE_FADES).min(1.0);
        let mut points = self.line.clone();
        if self.line_age.is_none() && !points.is_empty() {
            points.push((self.x, self.y));
        }
        for (half, color, opacity) in [(LINE.0, self.line_color, 1.0), (LINE.1, [1.0; 3], 0.66)] {
            let look = Look { additive: true, ..Look::tinted(color) }.opacity(opacity * left);
            for pair in points.windows(2) {
                let [(x1, y1), (x2, y2)] = [pair[0], pair[1]];
                let (y1, y2) = (y1 + ground, y2 + ground);
                let corners = [(x1, y1 - half), (x2, y2 - half), (x2, y2 + half), (x1, y1 + half)];
                canvas.shape(corners, look);
            }
        }
    }

    fn draw_character(&self, canvas: &mut Canvas, ground: f32) {
        let (sin, cos) = (-self.angle.to_radians()).sin_cos();
        let place = |kind, number, dx: f32, dy: f32, size: f32, canvas: &mut Canvas| {
            let x = self.x + dx * cos - dy * sin;
            let y = ground + self.y + dx * sin + dy * cos;
            let look = Look { scale: (size, size), rotation: self.angle, ..PLAIN };
            let time = (self.y <= BOTTOM).then_some((self.gait, self.time));
            icons::draw_moving(canvas, kind, number, (x, y), look, &self.palette, time);
        };
        match self.kind {
            Kind::Ship | Kind::Ufo => {
                place(Kind::Cube, self.rider, 0.0, 5.0, 0.55, canvas);
                place(self.kind, self.number, 0.0, -5.0, 1.0, canvas);
            }
            Kind::Jetpack => {
                place(self.kind, self.number, -7.0, 0.0, 0.8, canvas);
                place(Kind::Cube, self.rider, 0.0, 0.0, 0.75, canvas);
            }
            kind => place(kind, self.number, 0.0, 0.0, 1.0, canvas),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runner(kind: Kind) -> Runner {
        // Settings that make no sparks; the art isn't needed to move. Tests
        // run side by side, so the files are written only once.
        static DIR: std::sync::LazyLock<std::path::PathBuf> = std::sync::LazyLock::new(|| {
            let dir = std::env::temp_dir().join("tangent-runner-test");
            std::fs::create_dir_all(&dir).unwrap();
            for name in ["dragEffect", "explodeEffect"] {
                let plist = "<plist version=\"1.0\"><dict/></plist>";
                std::fs::write(dir.join(format!("{name}.plist")), plist).unwrap();
            }
            dir
        });
        let mut runner = Runner::new(&Assets::new(DIR.clone(), 2), 7).unwrap();
        runner.kind = kind;
        runner.y = if runner.flies() { 100.0 } else { BOTTOM };
        runner.wait = 0.0;
        runner
    }

    #[test]
    fn only_some_characters_leave_the_ground() {
        for kind in KINDS {
            let mut runner = runner(kind);
            let (mut low, mut high) = (f32::MAX, f32::MIN);
            for _ in 0..2000 {
                runner.travel(1.0 / 120.0);
                (low, high) = (low.min(runner.y), high.max(runner.y));
            }
            assert!(low >= BOTTOM && high < 400.0, "{kind:?} {low} {high}");
            let walks = matches!(kind, Kind::Ball | Kind::Spider);
            assert_eq!(high <= BOTTOM, walks, "{kind:?} {high}");
            // Whatever flies may leave through the top.
            let leaves = matches!(kind, Kind::Ship | Kind::Swing | Kind::Wave);
            assert!(!leaves || high > 230.0, "{kind:?} {high}");
        }
    }

    #[test]
    fn every_kind_shows_up() {
        let mut runner = runner(Kind::Cube);
        let mut seen = [0; KINDS.len()];
        for _ in 0..9000 {
            runner.respawn();
            seen[runner.kind as usize] += 1;
        }
        assert!(seen.iter().all(|&n| (800..1200).contains(&n)), "{seen:?}");
    }

    #[test]
    fn blows_up_only_where_pressed() {
        let mut runner = runner(Kind::Cube);
        runner.x = 200.0;
        assert!(!runner.press(300.0, 105.0, 90.0));
        assert!(runner.press(205.0, 100.0, 90.0));
        // The next one hasn't come in yet.
        assert!(!runner.press(205.0, 100.0, 90.0));
    }
}
