//! What a finished level hands out on the results screen: secret coins drop
//! onto their places, then stars and orbs burst out and fly to the counters.

use crate::{
    particles::Wave,
    render::{Canvas, HEIGHT, Look, PLAIN},
    rewards::drop_in,
    runner::Random,
    ui::rgb,
};

const COIN_TIME: f32 = 0.42;
/// When a dropping thing first touches its place, as part of the whole drop.
const TOUCH: f32 = 1.0 / 2.75;
const COIN_EVERY: f32 = 0.355;
const PRIZE_TIME: f32 = 0.4;
/// From the stars and orbs coming in until they burst.
const BURST: f32 = 0.24;
const GRAVITY: f32 = 1584.0;
/// Where things bounce.
const FLOOR: f32 = 14.0;
/// Seconds a flying thing takes from turning toward its counter to reaching it.
const RETURN: f32 = 0.6;
/// About 70 to 85 can be seen at once for both 87 and 144 orbs.
const MOST_ORBS: u32 = 90;

const ORB_BLUE: [f32; 3] = rgb(100, 255, 255);
const STAR_YELLOW: [f32; 3] = rgb(255, 255, 0);

struct Flying {
    star: bool,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    /// When it turns toward its counter.
    turns: f32,
    worth: u32,
    turn: f32,
}

struct Speck {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
    size: f32,
    color: [f32; 3],
}

/// All places are measured from the middle of the screen across, and from
/// the bottom of a usual screen up.
pub struct Prize {
    /// Coins from this run, which drop in, and those from before.
    new: [bool; 3],
    old: [bool; 3],
    /// Stars and orbs for this run, and what was there before it.
    won: [u32; 2],
    counts: [u32; 2],
    time: f32,
    /// How far each counter has come in, and how much it swells.
    shown: [f32; 2],
    swell: [f32; 2],
    /// Seconds since the last thing reached its counter.
    rest: f32,
    flying: Vec<Flying>,
    specks: Vec<Speck>,
    waves: Vec<Wave>,
    /// These spread out behind the coins.
    rings: Vec<Wave>,
}

impl Prize {
    /// `before` and `after` are all stars and orbs earned.
    pub fn new(old: [bool; 3], coins: [bool; 3], before: [u32; 2], after: [u32; 2]) -> Self {
        Self {
            new: std::array::from_fn(|i| coins[i] && !old[i]),
            old,
            won: std::array::from_fn(|i| after[i].saturating_sub(before[i])),
            counts: before,
            time: 0.0,
            shown: [0.0; 2],
            swell: [0.0; 2],
            rest: 0.0,
            flying: Vec::new(),
            specks: Vec::new(),
            waves: Vec::new(),
            rings: Vec::new(),
        }
    }

    /// When a new coin starts to drop.
    fn coin_at(&self, coin: usize) -> f32 {
        self.new[..coin].iter().filter(|n| **n).count() as f32 * COIN_EVERY
    }

    fn prize_at(&self) -> f32 {
        self.coin_at(3)
    }

    fn coin_place(coin: usize) -> (f32, f32) {
        ((coin as f32 - 1.0) * 60.0, 101.5)
    }

    fn counter(&self, star: bool, half: f32) -> (f32, f32) {
        // The stars make room for the orbs.
        let row = if star { 304.0 - 30.0 * self.shown[1] } else { 304.0 };
        let shown = self.shown[if star { 0 } else { 1 }];
        (half - 25.0, row + 40.0 * (1.0 - shown))
    }

    fn sparkle(&mut self, (x, y): (f32, f32), many: usize, speed: f32, color: [f32; 3], r: &mut Random) {
        for _ in 0..many {
            let angle = r.unit() * std::f32::consts::TAU;
            let speed = speed * (0.4 + 0.6 * r.unit());
            self.specks.push(Speck {
                x, y, vx: angle.cos() * speed, vy: angle.sin() * speed, age: 0.0,
                life: 0.25 + 0.35 * r.unit(), size: 2.0 + 3.0 * r.unit(), color,
            });
        }
    }

    /// Moves on; `half` is half the screen's width. Calls `sound` with the
    /// names of sounds to play.
    pub fn update(&mut self, dt: f32, half: f32, r: &mut Random, sound: &mut dyn FnMut(&str)) {
        let before = self.time;
        self.time += dt;
        let now = self.time;
        let passed = |at: f32| before <= at && now > at;
        for coin in 0..3 {
            if self.new[coin] && passed(self.coin_at(coin) + COIN_TIME * TOUCH) {
                let (x, y) = Self::coin_place(coin);
                self.rings.push(Wave {
                    x, y, from: 25.0, to: 75.0, time: 0.5, opacity: 0.65, color: STAR_YELLOW,
                    ..Wave::default()
                });
                self.sparkle((x, y), 22, 190.0, [1.0, 1.0, 0.8], r);
                sound("highscoreGet02.ogg");
            }
        }
        let [stars, orbs] = self.won;
        if stars + orbs > 0 && passed(self.prize_at()) {
            sound("buyItem01.ogg");
        }
        if stars + orbs > 0 && passed(self.prize_at() + BURST) {
            self.burst(r);
            sound("gold02.ogg");
            sound("magicExplosion.ogg");
        }
        for speck in &mut self.specks {
            speck.age += dt;
            speck.x += speck.vx * dt;
            speck.y += speck.vy * dt;
        }
        self.specks.retain(|s| s.age < s.life);
        self.waves.retain_mut(|w| w.update(dt));
        self.rings.retain_mut(|w| w.update(dt));
        self.fly(dt, half, r);
        // The counters stay a little longer than the last arrival.
        self.rest = if self.flying.is_empty() { self.rest + dt } else { 0.0 };
        let since = now - self.prize_at() - BURST;
        for (i, wait) in [(0, 0.15), (1, 0.3)] {
            let wanted = self.won[i] > 0 && since > wait && self.rest < 0.6 + 0.25 * (1 - i) as f32;
            let step = dt / 0.2;
            self.shown[i] = (self.shown[i] + if wanted { step } else { -step }).clamp(0.0, 1.0);
            self.swell[i] = (self.swell[i] - dt * 3.0).max(0.0);
        }
    }

    fn burst(&mut self, r: &mut Random) {
        let [stars, orbs] = self.won;
        for (won, y, color, to) in [
            (stars, 195.0, STAR_YELLOW, 85.0), (stars, 157.0, STAR_YELLOW, 78.0), (orbs, 157.0, ORB_BLUE, 105.0),
        ] {
            if won > 0 {
                self.waves.push(Wave {
                    x: 120.0, y, from: 28.0, to, time: 0.34, opacity: 0.7, color, ..Wave::default()
                });
            }
        }
        if stars > 0 {
            self.sparkle((120.0, 192.0), 25, 260.0, [1.0, 1.0, 0.8], r);
        }
        if orbs > 0 {
            self.sparkle((120.0, 157.0), 25, 260.0, ORB_BLUE, r);
        }
        // Every star flies on its own; many orbs share the way.
        for (star, won, many, y) in [(true, stars, stars, 192.0), (false, orbs, orbs.min(MOST_ORBS), 157.0)] {
            for i in 0..many {
                self.flying.push(Flying {
                    star,
                    x: 120.0,
                    y,
                    vx: r.unit() * 520.0 - 260.0,
                    vy: r.unit() * 640.0 - 60.0,
                    age: 0.0,
                    turns: 0.95 + 0.5 * r.unit(),
                    // Shares that add up exactly.
                    worth: won * (i + 1) / many - won * i / many,
                    turn: 0.0,
                });
            }
        }
    }

    fn fly(&mut self, dt: f32, half: f32, r: &mut Random) {
        let targets = [self.counter(true, half), (half - 25.0, 304.0)];
        let mut arrived = Vec::new();
        let mut trail = Vec::new();
        self.flying.retain_mut(|f| {
            f.age += dt;
            f.turn += dt * 40.0;
            f.vy -= GRAVITY * dt;
            f.x += f.vx * dt;
            f.y += f.vy * dt;
            if f.y < FLOOR {
                f.y = FLOOR;
                f.vy = f.vy.abs() * if f.star { 0.65 } else { 0.45 + 0.2 * r.unit() };
            }
            let back = (f.age - f.turns) / RETURN;
            if back > 0.0 {
                // Pulled in harder and harder.
                let left = RETURN * (1.0 - back).max(0.0);
                let k = if left <= dt { 1.0 } else { (dt / left * (1.0 + back)).min(1.0) };
                let to = targets[if f.star { 0 } else { 1 }];
                f.x += (to.0 - f.x) * k;
                f.y += (to.1 - f.y) * k;
                f.vx *= 1.0 - k;
                f.vy = (f.vy + GRAVITY * dt) * (1.0 - k);
            }
            if r.unit() < dt * 45.0 {
                trail.push((f.x, f.y, if f.star { STAR_YELLOW } else { rgb(0, 150, 255) }));
            }
            if back >= 1.0 {
                arrived.push((f.star, f.worth));
            }
            back < 1.0
        });
        for (star, worth) in arrived {
            let i = if star { 0 } else { 1 };
            self.counts[i] += worth;
            self.swell[i] = 1.0;
            let color = if star { STAR_YELLOW } else { ORB_BLUE };
            self.sparkle(targets[i], 4, 90.0, color, r);
        }
        for (x, y, color) in trail {
            let mut drift = || r.unit() * 16.0 - 8.0;
            self.specks.push(Speck {
                x: x + drift() / 4.0, y: y + drift() / 4.0, vx: drift(), vy: drift(), age: 0.0,
                life: 0.5, size: 2.4, color,
            });
        }
    }

    /// Everything that hangs on the results board; `up` is how far the board
    /// still is from its place.
    pub fn draw_board(&self, canvas: &mut Canvas, up: f32) {
        let mid = canvas.width / 2.0;
        for ring in &self.rings {
            ring.draw(canvas, mid, up);
        }
        for coin in 0..3 {
            let (x, y) = Self::coin_place(coin);
            let (x, y) = (mid + x, y + up);
            let name = if self.old[coin] { "secretCoinUI_001" } else { "secretCoin_b_01_001" };
            canvas.sprite(name, x, y, PLAIN);
            let since = self.time - self.coin_at(coin);
            if self.new[coin] && since > 0.0 {
                let look = Look::scaled(drop_in(since, COIN_TIME, 2.6));
                canvas.sprite("secretCoinUI_001", x, y, look.opacity((since / 0.13).min(1.0)));
            }
        }
        let since = self.time - self.prize_at();
        if since <= 0.0 {
            return;
        }
        let size = drop_in(since, PRIZE_TIME, 2.7);
        let seen = (since / PRIZE_TIME).min(1.0);
        for (won, icon, scale, y) in [
            (self.won[0], "GJ_bigStar_001", 0.78, 188.6),
            (self.won[1], "currencyOrbIcon_001", 1.2, 150.0),
        ] {
            if won > 0 {
                canvas.sprite(icon, mid + 134.6, y + up, Look::scaled(scale * size).opacity(seen));
                let text = format!("+{won}");
                let scale = 0.64 * size;
                let width = canvas.assets.text_width("bigFont", &text) * scale;
                let x = mid + 134.6 - 21.5 * size - width / 2.0;
                canvas.text("bigFont", &text, x, y + up, scale, PLAIN.opacity(seen));
            }
        }
    }

    /// Lights and flying things, over the board.
    pub fn draw_over(&self, canvas: &mut Canvas, lift: f32) {
        let mid = canvas.width / 2.0;
        for wave in &self.waves {
            wave.draw(canvas, mid, lift);
        }
        for s in &self.specks {
            let left = 1.0 - s.age / s.life;
            let size = s.size * (0.4 + 0.6 * left);
            let look = Look { additive: true, ..Look::tinted(s.color) }.opacity(left);
            let (x, y) = (mid + s.x - size / 2.0, lift + s.y - size / 2.0);
            canvas.stretch("square", x, y, size, size, look);
        }
        for i in [0, 1] {
            if self.shown[i] == 0.0 {
                continue;
            }
            let (x, y) = self.counter(i == 0, mid);
            // Stays in the corner where a level shows more above.
            let y = y + canvas.height - HEIGHT;
            let (icon, scale, color) = if i == 0 {
                ("GJ_bigStar_001", 0.6, STAR_YELLOW)
            } else {
                ("currencyOrbIcon_001", 1.15, ORB_BLUE)
            };
            let swell = 1.0 + 0.2 * self.swell[i];
            canvas.sprite(icon, mid + x, y, Look::scaled(scale * swell));
            let text = self.counts[i].to_string();
            let width = canvas.assets.text_width("bigFont", &text) * 0.58;
            canvas.text("bigFont", &text, mid + x - 17.0 - width / 2.0, y, 0.58, Look::tinted(color));
        }
        for f in &self.flying {
            let (x, y) = (mid + f.x, f.y + lift);
            if f.star {
                let look = Look { rotation: f.turn, ..Look::scaled(0.74) };
                let glow = Look { additive: true, color: rgb(255, 150, 0), ..look };
                canvas.sprite("GJ_bigStar_glow_001", x, y, glow);
                canvas.sprite("GJ_bigStar_001", x, y, look);
            } else {
                let look = Look { additive: true, ..Look::scaled(0.72) };
                canvas.sprite("currencyOrb_001", x, y, look);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_star_and_orb_reaches_its_counter() {
        let mut random = Random::new(3);
        for orbs in [1, 7, 30, 125] {
            let mut prize = Prize::new([true, false, false], [true, true, true], [2, 121], [9, 121 + orbs]);
            let mut sounds = 0;
            for _ in 0..600 {
                prize.update(1.0 / 60.0, 284.4, &mut random, &mut |_| sounds += 1);
            }
            assert_eq!(prize.counts, [9, 121 + orbs]);
            // Two new coins, the prize and the two of its burst.
            assert_eq!(sounds, 5);
            assert!(prize.shown == [0.0; 2] && prize.flying.is_empty());
        }
    }

    #[test]
    fn nothing_new_stays_quiet() {
        let mut prize = Prize::new([true; 3], [true; 3], [1, 50], [1, 50]);
        for _ in 0..300 {
            prize.update(1.0 / 60.0, 284.4, &mut Random::new(1), &mut |s| panic!("{s}"));
        }
        assert!(prize.waves.is_empty() && prize.shown == [0.0; 2]);
    }
}
