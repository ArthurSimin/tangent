//! The random icons that dash across the main menu.

use crate::{
    assets::Assets,
    render::{Canvas, Look},
    ui::rgb,
};
use std::path::Path;

const SPEED: f32 = 311.58;
const GRAVITY: f32 = 2794.0;
const JUMP: f32 = 603.7;

const COLORS: [[f32; 3]; 14] = [
    rgb(125, 255, 0),
    rgb(0, 255, 0),
    rgb(0, 255, 125),
    rgb(0, 255, 255),
    rgb(0, 125, 255),
    rgb(0, 0, 255),
    rgb(125, 0, 255),
    rgb(255, 0, 255),
    rgb(255, 0, 125),
    rgb(255, 0, 0),
    rgb(255, 125, 0),
    rgb(255, 255, 0),
    rgb(255, 255, 255),
    rgb(40, 40, 40),
];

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

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Cube,
    Ball,
    Ship,
    Ufo,
    Wave,
}

struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    size: f32,
}

pub struct Runner {
    mode: Mode,
    icon: String,
    rider: String,
    x: f32,
    y: f32,
    vy: f32,
    angle: f32,
    /// Seconds until this icon enters the screen.
    wait: f32,
    /// Seconds until the next jump, or until flight changes direction.
    next_move: f32,
    rising: bool,
    colors: [[f32; 3]; 2],
    particles: Vec<Particle>,
    random: Random,
    counts: [usize; 5],
}

const PREFIXES: [&str; 5] = ["player", "player_ball", "ship", "bird", "dart"];

impl Runner {
    pub fn new(resources: &Path, seed: u32) -> Self {
        // Icons are numbered from 01 with no gaps.
        let counts = PREFIXES.map(|prefix| {
            (1..1000)
                .take_while(|i| {
                    resources.join(format!("icons/{prefix}_{i:02}-uhd.plist")).is_file()
                })
                .count()
        });
        let mut this = Self {
            mode: Mode::Cube,
            icon: String::new(),
            rider: String::new(),
            x: 0.0,
            y: 0.0,
            vy: 0.0,
            angle: 0.0,
            wait: 0.0,
            next_move: 0.0,
            rising: false,
            colors: [[1.0; 3]; 2],
            particles: Vec::new(),
            random: Random::new(seed),
            counts,
        };
        this.respawn();
        this
    }

    fn pick(&mut self, kind: usize) -> String {
        format!("{}_{:02}", PREFIXES[kind], self.random.below(self.counts[kind]) + 1)
    }

    fn respawn(&mut self) {
        let modes = [Mode::Cube, Mode::Cube, Mode::Ball, Mode::Ship, Mode::Ufo, Mode::Wave];
        self.mode = modes[self.random.below(modes.len())];
        self.icon = self.pick(match self.mode {
            Mode::Cube => 0,
            Mode::Ball => 1,
            Mode::Ship => 2,
            Mode::Ufo => 3,
            Mode::Wave => 4,
        });
        self.rider = match self.mode {
            Mode::Ship | Mode::Ufo => self.pick(0),
            _ => String::new(),
        };
        self.x = -50.0;
        self.y = 0.0;
        self.vy = 0.0;
        self.angle = 0.0;
        self.rising = false;
        self.wait = 0.4 + self.random.unit() * 1.6;
        self.next_move = 0.3 + self.random.unit();
        self.colors = [(); 2].map(|_| COLORS[self.random.below(COLORS.len())]);
    }

    /// Heights are measured from the ground.
    pub fn update(&mut self, dt: f32, width: f32) {
        for p in &mut self.particles {
            p.age += dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
        }
        self.particles.retain(|p| p.age < 0.5);
        if self.wait > 0.0 {
            self.wait -= dt;
            return;
        }
        self.x += SPEED * dt;
        if self.x > width + 60.0 {
            self.respawn();
            return;
        }
        self.next_move -= dt;
        let due = self.next_move <= 0.0;
        if due {
            self.next_move = 0.35 + self.random.unit() * 0.9;
        }
        match self.mode {
            Mode::Cube | Mode::Ball | Mode::Ufo => {
                let grounded = self.y <= 0.0;
                if due && (grounded || self.mode == Mode::Ufo) {
                    self.vy = if self.mode == Mode::Ufo { 330.0 } else { JUMP };
                }
                let gravity = if self.mode == Mode::Ufo { 1100.0 } else { GRAVITY };
                self.vy -= gravity * dt;
                self.y += self.vy * dt;
                if self.mode == Mode::Ball {
                    self.angle += 600.0 * dt;
                } else if self.mode == Mode::Cube && self.y > 0.0 {
                    self.angle += 415.8 * dt;
                }
                if self.y <= 0.0 {
                    self.y = 0.0;
                    self.vy = 0.0;
                    if self.mode == Mode::Cube {
                        // Settle onto the nearest side.
                        let flat = (self.angle / 90.0).round() * 90.0;
                        self.angle += (flat - self.angle) * (dt * 20.0).min(1.0);
                    }
                }
            }
            Mode::Ship | Mode::Wave => {
                if due {
                    self.rising = !self.rising;
                }
                let up = self.rising && self.y < 170.0;
                if self.mode == Mode::Wave {
                    self.vy = if up { SPEED } else { -SPEED };
                } else {
                    let push = if up { 700.0 } else { -700.0 };
                    self.vy = (self.vy + push * dt).clamp(-260.0, 260.0);
                }
                self.y += self.vy * dt;
                if self.y <= 0.0 {
                    self.y = 0.0;
                    self.vy = 0.0;
                }
                self.angle = -self.vy.atan2(SPEED).to_degrees();
            }
        }
        let trail = self.y <= 0.0 || matches!(self.mode, Mode::Ship | Mode::Ufo);
        if trail && self.random.unit() < dt * 45.0 {
            let (vx, vy) = (self.random.unit() * 60.0 - 40.0, self.random.unit() * 50.0);
            let size = 1.5 + self.random.unit() * 2.5;
            self.particles.push(Particle {
                x: self.x - 12.0,
                y: self.y + 2.0,
                vx,
                vy,
                age: 0.0,
                size,
            });
        }
    }

    /// Loads the current icon's sheet the first time it's needed.
    pub fn load(&mut self, assets: &mut Assets) {
        for name in [&self.icon, &self.rider] {
            if !name.is_empty()
                && !assets.has(&format!("{name}_001"))
                && let Err(e) = assets.load_sheet(&format!("icons/{name}"))
            {
                eprintln!("{e}");
            }
        }
    }

    pub fn draw(&self, canvas: &mut Canvas, ground: f32) {
        for p in &self.particles {
            let left = 1.0 - p.age / 0.5;
            let look = Look { additive: true, ..Look::tinted(self.colors[0]) }.opacity(left);
            let size = p.size * left;
            canvas.stretch("square02b_001", p.x, ground + p.y, size, size, look);
        }
        if self.wait > 0.0 {
            return;
        }
        let y = ground + self.y + if self.mode == Mode::Wave { 8.0 } else { 15.0 };
        let angle = self.angle;
        match self.mode {
            Mode::Ship | Mode::Ufo => {
                self.icon_at(canvas, &self.rider, self.x, y + 7.0, angle, 0.55);
                self.icon_at(canvas, &self.icon, self.x, y - 3.0, angle, 1.0);
            }
            _ => self.icon_at(canvas, &self.icon, self.x, y, angle, 1.0),
        }
    }

    fn icon_at(&self, canvas: &mut Canvas, icon: &str, x: f32, y: f32, angle: f32, scale: f32) {
        let layers = [
            ("_3_001", [1.0; 3]), // UFO dome
            ("_2_001", self.colors[1]),
            ("_001", self.colors[0]),
            ("_extra_001", [1.0; 3]),
        ];
        for (layer, color) in layers {
            let look = Look { rotation: angle, color, ..Look::scaled(scale) };
            canvas.sprite(&format!("{icon}{layer}"), x, y, look);
        }
    }
}
