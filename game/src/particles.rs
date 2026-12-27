//! Plays the game's own particle settings (`*.plist` in the Resources folder).

use crate::{
    render::{Canvas, Look},
    runner::Random,
};
use std::{f32::consts::TAU, path::Path};

/// A value and how far it may stray.
type Spread = (f32, f32);

#[derive(Clone)]
struct Settings {
    count: f32,
    life: Spread,
    /// Seconds of emission; negative means forever.
    duration: f32,
    angle: Spread,
    speed: Spread,
    area: (f32, f32),
    gravity: (f32, f32),
    size: Spread,
    end_size: f32,
    opacity: Spread,
    end_opacity: f32,
    /// Particles that fall inward from a circle instead of flying out.
    ring: Option<(Spread, f32)>,
}

struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    /// For ring particles: angle and starting radius around (x, y).
    ring: Option<(f32, f32)>,
    age: f32,
    life: f32,
    size: f32,
    opacity: f32,
}

pub struct Emitter {
    settings: Settings,
    color: [f32; 3],
    running: bool,
    elapsed: f32,
    owed: f32,
    particles: Vec<Particle>,
}

impl Emitter {
    pub fn load(resources: &Path, name: &str, color: [f32; 3]) -> Result<Self, String> {
        let path = resources.join(format!("{name}.plist"));
        let bad = |e: String| format!("Couldn't read {}: {e}", path.display());
        let value = plist::Value::from_file(&path).map_err(|e| bad(e.to_string()))?;
        let fields = value.as_dictionary().ok_or_else(|| bad("no settings".into()))?;
        let get = |key: &str| {
            fields
                .get(key)
                .and_then(|v| v.as_real().or_else(|| v.as_signed_integer().map(|i| i as f64)))
                .unwrap_or(0.0) as f32
        };
        let spread = |a: &str, b: &str| (get(a), get(b));
        let settings = Settings {
            count: get("maxParticles"),
            life: spread("particleLifespan", "particleLifespanVariance"),
            duration: get("duration"),
            angle: spread("angle", "angleVariance"),
            speed: spread("speed", "speedVariance"),
            area: (get("sourcePositionVariancex"), get("sourcePositionVariancey")),
            gravity: (get("gravityx"), get("gravityy")),
            size: spread("startParticleSize", "startParticleSizeVariance"),
            end_size: get("finishParticleSize"),
            opacity: spread("startColorAlpha", "startColorVarianceAlpha"),
            end_opacity: get("finishColorAlpha"),
            ring: (get("emitterType") == 1.0)
                .then(|| (spread("maxRadius", "maxRadiusVariance"), get("minRadius"))),
        };
        Ok(Self {
            settings,
            color,
            running: false,
            elapsed: 0.0,
            owed: 0.0,
            particles: Vec::new(),
        })
    }

    pub fn area(mut self, x: f32, y: f32) -> Self {
        self.settings.area = (x, y);
        self
    }

    /// Reaches further, with more particles.
    pub fn enlarge(mut self, by: f32) -> Self {
        self.settings.count *= by;
        if let Some(((radius, vary), end)) = &mut self.settings.ring {
            (*radius, *vary, *end) = (*radius * by, *vary * by, *end * by);
        }
        self
    }

    pub fn opacity(mut self, usual: f32, by: f32) -> Self {
        self.settings.opacity = (usual, by);
        self
    }

    pub fn run(&mut self, on: bool) {
        self.running = on;
    }

    /// Starts a short burst from the beginning.
    pub fn burst(&mut self) {
        self.running = true;
        self.elapsed = 0.0;
        self.owed = 0.0;
    }

    pub fn clear(&mut self) {
        self.particles.clear();
        self.running = false;
    }

    pub fn update(&mut self, dt: f32, x: f32, y: f32, random: &mut Random) {
        let s = &self.settings;
        for p in &mut self.particles {
            p.age += dt;
            p.vx += s.gravity.0 * dt;
            p.vy += s.gravity.1 * dt;
            if p.ring.is_none() {
                p.x += p.vx * dt;
                p.y += p.vy * dt;
            }
        }
        self.particles.retain(|p| p.age < p.life);
        if !self.running {
            return;
        }
        // Lifetimes that vary around zero give the rate the game settles at.
        let mut vary = |(base, by): Spread| base + (random.unit() * 2.0 - 1.0) * by;
        let mut emit = s.count * dt / s.life.0.max(0.001);
        if s.duration >= 0.0 {
            emit = s.count * dt / s.duration.max(0.001);
            self.elapsed += dt;
            if self.elapsed > s.duration + dt {
                self.running = false;
                return;
            }
        }
        self.owed += emit;
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            if self.particles.len() as f32 >= s.count {
                self.owed = 0.0;
                break;
            }
            let life = vary(s.life);
            if life <= 0.0 {
                continue;
            }
            let angle = vary(s.angle).to_radians();
            let speed = vary(s.speed);
            self.particles.push(Particle {
                x: x + vary((0.0, s.area.0)),
                y: y + vary((0.0, s.area.1)),
                vx: angle.cos() * speed,
                vy: angle.sin() * speed,
                ring: s.ring.map(|(radius, _)| (vary(s.angle).to_radians(), vary(radius))),
                age: 0.0,
                life,
                size: vary(s.size).max(0.0),
                opacity: vary(s.opacity).clamp(0.0, 1.0),
            });
        }
    }

    /// Particles live in level coordinates; (`dx`, `dy`) moves them on screen.
    pub fn draw(&self, canvas: &mut Canvas, dx: f32, dy: f32, additive: bool) {
        let s = &self.settings;
        for p in &self.particles {
            let t = p.age / p.life;
            let (mut x, mut y) = (p.x + dx, p.y + dy);
            if let (Some((angle, radius)), Some((_, end))) = (p.ring, s.ring) {
                let r = radius + (end - radius) * t;
                x -= angle.cos() * r;
                y -= angle.sin() * r;
            }
            // Colours fade to black in the settings; drawn additively, that is
            // the same as fading out.
            let fade = if p.ring.is_some() {
                1.0 + (s.end_opacity / p.opacity.max(0.01) - 1.0) * t
            } else if s.end_opacity == 0.0 || additive {
                1.0 - t
            } else {
                1.0
            };
            let size = p.size + (s.end_size - p.size) * t;
            let look = Look { additive, ..Look::tinted(self.color) }
                .opacity(p.opacity * fade);
            canvas.stretch("square02b_001", x - size / 2.0, y - size / 2.0, size, size, look);
        }
    }
}

/// How a wave grows and fades over its life.
#[derive(Clone, Copy, PartialEq)]
pub enum Flow {
    /// Spreads fast, then slows down.
    Slowing,
    /// Moves at one speed.
    Steady,
    /// Moves at one speed and brightens on the way.
    Gathering,
    /// Moves at one speed, brightest around the middle.
    Flare,
}

/// A disc or ring of light that grows or closes in.
pub struct Wave {
    pub x: f32,
    pub y: f32,
    pub from: f32,
    pub to: f32,
    pub time: f32,
    /// Negative while it waits to start.
    pub age: f32,
    pub opacity: f32,
    pub color: [f32; 3],
    /// Only an outline.
    pub ring: bool,
    pub flow: Flow,
    /// Stays around the player.
    pub follows: bool,
    /// Drawn behind the level's objects.
    pub behind: bool,
}

impl Default for Wave {
    fn default() -> Self {
        Self {
            x: 0.0, y: 0.0, from: 0.0, to: 0.0, time: 1.0, age: 0.0, opacity: 1.0, color: [1.0; 3],
            ring: false, flow: Flow::Slowing, follows: false, behind: false,
        }
    }
}

impl Wave {
    pub fn update(&mut self, dt: f32) -> bool {
        self.age += dt;
        self.age < self.time
    }

    pub fn draw(&self, canvas: &mut Canvas, dx: f32, dy: f32) {
        if self.age < 0.0 {
            return;
        }
        let t = (self.age / self.time).clamp(0.0, 1.0);
        let (grown, visible) = match self.flow {
            Flow::Slowing => (1.0 - (1.0 - t).powi(2), 1.0 - t),
            Flow::Steady => (t, 1.0 - t),
            Flow::Gathering => (t, t.sqrt()),
            Flow::Flare => (t, (t / 0.33).min((1.0 - t) / 0.5).min(1.0)),
        };
        let radius = (self.from + (self.to - self.from) * grown).max(0.1);
        let look = Look { additive: true, ..Look::tinted(self.color) }
            .opacity(self.opacity * visible);
        const SIDES: usize = 64;
        let point = |i: usize| {
            let a = i as f32 / SIDES as f32 * TAU;
            (self.x + dx + a.cos() * radius, self.y + dy + a.sin() * radius)
        };
        if self.ring {
            let (inner, outer) = ((radius - 0.6).max(0.0) / radius, (radius + 0.6) / radius);
            let (cx, cy) = (self.x + dx, self.y + dy);
            let at = |(x, y): (f32, f32), k: f32| (cx + (x - cx) * k, cy + (y - cy) * k);
            for i in 0..SIDES {
                let (a, b) = (point(i), point(i + 1));
                canvas.shape([at(a, inner), at(b, inner), at(b, outer), at(a, outer)], look);
            }
            return;
        }
        let middle = (self.x + dx, self.y + dy);
        for i in (0..SIDES).step_by(2) {
            canvas.shape([middle, point(i), point(i + 1), point(i + 2)], look);
        }
    }
}
