//! Buttons, easing curves and colours shared by the screens.

use crate::render::{Canvas, Look};

const PRESS_SCALE: f32 = 0.26;
const PRESS_TIME: f32 = 0.3;

/// What pressing a button does. Buttons for parts that aren't built yet
/// animate but do nothing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Nothing,
    Quit,
    OpenLevels,
    OpenMenu,
    PreviousPage,
    NextPage,
    PlayLevel,
    Resume,
    Retry,
}

pub struct Button {
    sprite: &'static str,
    x: f32,
    y: f32,
    scale: f32,
    flip: bool,
    pub action: Action,
    held: bool,
    /// Seconds since the press or release began.
    since: f32,
    from: f32,
}

impl Button {
    pub fn new(sprite: &'static str, x: f32, y: f32, scale: f32, action: Action) -> Self {
        Self { sprite, x, y, scale, flip: false, action, held: false, since: PRESS_TIME, from: 0.0 }
    }

    pub fn flipped(mut self) -> Self {
        self.flip = true;
        self
    }

    /// 0 at rest, 1 fully pressed.
    fn pressed(&self) -> f32 {
        let target = if self.held { 1.0 } else { 0.0 };
        self.from + (target - self.from) * bounce_out(self.since / PRESS_TIME)
    }

    fn set_held(&mut self, held: bool) {
        if held != self.held {
            self.from = self.pressed();
            self.held = held;
            self.since = 0.0;
        }
    }

    pub fn draw(&self, canvas: &mut Canvas) {
        let mut look = Look::scaled(self.scale * (1.0 + PRESS_SCALE * self.pressed()));
        if self.flip {
            look = look.flip_x();
        }
        canvas.sprite(self.sprite, self.x, self.y, look);
    }

    fn contains(&self, canvas_assets: &crate::assets::Assets, x: f32, y: f32) -> bool {
        canvas_assets.frame(self.sprite).is_some_and(|f| {
            let half = self.scale / crate::assets::PIXELS_PER_UNIT / 2.0;
            (x - self.x).abs() <= f.w * half && (y - self.y).abs() <= f.h * half
        })
    }
}

/// A screen's buttons, plus which one the pointer went down on.
#[derive(Default)]
pub struct Buttons {
    pub list: Vec<Button>,
    active: Option<usize>,
}

impl Buttons {
    pub fn update(&mut self, dt: f32) {
        for b in &mut self.list {
            b.since += dt;
        }
    }

    fn at(&self, assets: &crate::assets::Assets, x: f32, y: f32) -> Option<usize> {
        self.list.iter().rposition(|b| b.contains(assets, x, y))
    }

    /// Returns whether a button was hit.
    pub fn press(&mut self, assets: &crate::assets::Assets, x: f32, y: f32) -> bool {
        self.active = self.at(assets, x, y);
        if let Some(i) = self.active {
            self.list[i].set_held(true);
        }
        self.active.is_some()
    }

    pub fn drag(&mut self, assets: &crate::assets::Assets, x: f32, y: f32) {
        if let Some(i) = self.active {
            let over = self.at(assets, x, y) == Some(i);
            self.list[i].set_held(over);
        }
    }

    pub fn release(&mut self) -> Action {
        let Some(i) = self.active.take() else { return Action::Nothing };
        let fire = self.list[i].held;
        self.list[i].set_held(false);
        if fire { self.list[i].action } else { Action::Nothing }
    }

    pub fn draw(&self, canvas: &mut Canvas) {
        for b in &self.list {
            b.draw(canvas);
        }
    }
}

pub fn bounce_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    const N: f32 = 7.5625;
    if t < 1.0 / 2.75 {
        N * t * t
    } else if t < 2.0 / 2.75 {
        let t = t - 1.5 / 2.75;
        N * t * t + 0.75
    } else if t < 2.5 / 2.75 {
        let t = t - 2.25 / 2.75;
        N * t * t + 0.9375
    } else {
        let t = t - 2.625 / 2.75;
        N * t * t + 0.984375
    }
}

pub fn elastic_out(t: f32, period: f32) -> f32 {
    if t <= 0.0 {
        0.0
    } else if t >= 1.0 {
        1.0
    } else {
        let angle = (t - period / 4.0) * std::f32::consts::TAU / period;
        2f32.powf(-10.0 * t) * angle.sin() + 1.0
    }
}

pub fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0))
}

pub const fn rgb(r: u8, g: u8, b: u8) -> [f32; 3] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

/// How much darker the floor is than the background.
const GROUND_SHADE: f32 = 0.8;
/// The edge shadows are drawn narrower than their sprite.
const SHADOW_WIDTH: f32 = 0.7;

/// The scrolling floor: tiles below `top`, dark edges and a bright line.
pub fn draw_ground(canvas: &mut Canvas, top: f32, scroll: f32, color: [f32; 3]) {
    ground(canvas, top, scroll, color.map(|c| c * GROUND_SHADE), false);
}

/// The floor in a level, or with `flip` the same thing as a ceiling.
pub fn ground(canvas: &mut Canvas, top: f32, scroll: f32, color: [f32; 3], flip: bool) {
    const TILE: f32 = 128.0;
    let down = if flip { 1.0 } else { -1.0 };
    let mut x = -scroll.rem_euclid(TILE);
    while x < canvas.width {
        canvas.stretch("groundSquare_01_001", x, top + down * TILE, TILE, -down * TILE, Look::tinted(color));
        x += TILE;
    }
    let shadow = Look { scale: (SHADOW_WIDTH, -down), ..Look::scaled(1.0) }.opacity(100.0 / 255.0);
    let left = 126.0 * SHADOW_WIDTH / 2.0 - 1.0;
    canvas.sprite("groundSquareShadow_001", left, top + down * 64.0, shadow);
    let right = canvas.width - left;
    canvas.sprite("groundSquareShadow_001", right, top + down * 64.0, shadow.flip_x());
    let line = Look { additive: true, ..Look::scaled(1.0) };
    canvas.sprite("floorLine_01_001", canvas.width / 2.0, top, line);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_starts_and_ends_in_place() {
        for f in [bounce_out, |t| elastic_out(t, 0.48)] {
            assert!(f(0.0).abs() < 1e-3);
            assert!((f(1.0) - 1.0).abs() < 1e-3);
        }
    }

    #[test]
    fn page_turn_overshoots_like_the_original() {
        // Measured: about 114 of 569 units past the target.
        let peak = (0..100).map(|i| elastic_out(i as f32 / 100.0, 0.48)).fold(0.0, f32::max);
        assert!((peak - 1.2).abs() < 0.02, "{peak}");
    }
}
