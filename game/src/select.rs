//! The level selector.

use crate::{
    assets::Assets,
    play::{LEVELS, Progress},
    render::{Canvas, HEIGHT, Look, PLAIN, View},
    ui::{Action, Button, Buttons, draw_ground, draw_lock, elastic_out, mix, rgb},
};

const GROUND: f32 = 50.0;
const TURN_TIME: f32 = 1.0;
const TURN_PERIOD: f32 = 0.48;
const FONT: &str = "bigFont";

const COLORS: [[f32; 3]; 9] = [
    rgb(0, 0, 255),
    rgb(255, 0, 255),
    rgb(255, 0, 125),
    rgb(255, 0, 0),
    rgb(255, 125, 0),
    rgb(255, 255, 0),
    rgb(0, 255, 0),
    rgb(0, 255, 255),
    rgb(0, 125, 255),
];

enum Page {
    /// Name, stars, orbs, difficulty face.
    Level(&'static str, u32, u32, u32),
    /// Secret coins needed.
    Locked(u32),
    Tower,
    ComingSoon,
}
use Page::*;

/// As shown by a new save file.
const PAGES: [Page; 24] = [
    Level("Stereo Madness", 1, 50, 1),
    Level("Back On Track", 2, 75, 1),
    Level("Polargeist", 3, 100, 2),
    Level("Dry Out", 4, 125, 2),
    Level("Base After Base", 5, 150, 3),
    Level("Cant Let Go", 6, 175, 3),
    Level("Jumper", 7, 200, 4),
    Level("Time Machine", 8, 225, 4),
    Level("Cycles", 9, 250, 4),
    Level("xStep", 10, 275, 5),
    Level("Clutterfunk", 11, 300, 5),
    Level("Theory of Everything", 12, 325, 5),
    Level("Electroman Adventures", 10, 275, 5),
    Locked(10),
    Level("Electrodynamix", 12, 325, 5),
    Level("Hexagon Force", 12, 325, 5),
    Level("Blast Processing", 10, 275, 4),
    Locked(20),
    Level("Geometrical Dominator", 10, 275, 4),
    Locked(30),
    Level("Fingerdash", 12, 325, 5),
    Level("Dash", 12, 325, 5),
    Tower,
    ComingSoon,
];

/// Where a level is among all of them, playable or not.
pub fn place(name: &str) -> Option<usize> {
    PAGES.iter().position(|p| matches!(p, Level(level, ..) if level.eq_ignore_ascii_case(name)))
}

/// What finishing the level with this position is worth.
pub fn stars_and_orbs(page: usize) -> (u32, u32) {
    match PAGES[page] {
        Level(_, stars, orbs, _) => (stars, orbs),
        _ => (0, 0),
    }
}

pub struct Select {
    pub buttons: Buttons,
    /// Position in pages. Keeps counting past the ends, so wrapping is seamless.
    position: f32,
    from: f32,
    target: i32,
    since: f32,
    drag: Option<(f32, f32)>,
    /// Whether the pointer went down on the level's card.
    card: bool,
    time: f32,
    width: f32,
    /// How far the middle is above its usual height.
    up: f32,
    progress: [Progress; LEVELS.len()],
}

impl Select {
    pub fn new(view: View, page: i32) -> Self {
        let mut this = Self {
            buttons: Buttons::default(),
            position: page as f32,
            from: page as f32,
            target: page,
            since: TURN_TIME,
            drag: None,
            card: false,
            time: 0.0,
            width: 0.0,
            up: 0.0,
            progress: std::array::from_fn(|i| Progress::load(i as u32 + 1)),
        };
        this.resize(view);
        this
    }

    pub fn resize(&mut self, (width, height): View) {
        let up = (height - HEIGHT) / 2.0;
        (self.width, self.up) = (width, up);
        use Action::*;
        self.buttons = Buttons::default();
        self.buttons.list = vec![
            Button::new("GJ_arrow_01_001", 25.0, 298.0 + up * 2.0, 1.0, OpenMenu),
            Button::new("navArrowBtn_001", 25.0, 160.0 + up, 1.0, PreviousPage).flipped(),
            Button::new("navArrowBtn_001", width - 25.0, 160.0 + up, 1.0, NextPage),
            Button::new("GJ_infoIcon_001", width - 20.0, 300.0 + up * 2.0, 1.0, Locked),
            Button::new("sideBtn_death_001", width - 20.0, 260.0 + up * 2.0, 1.0, Locked),
        ];
    }

    pub fn page(&self) -> usize {
        self.target.rem_euclid(PAGES.len() as i32) as usize
    }

    /// What happens when the level on this page is chosen.
    pub fn play(&self) -> Action {
        match PAGES[self.page()] {
            _ if self.page() < LEVELS.len() => Action::PlayLevel,
            ComingSoon => Action::Nothing,
            _ => Action::Locked,
        }
    }

    /// Reads the results again after a level.
    pub fn refresh(&mut self) {
        self.progress = std::array::from_fn(|i| Progress::load(i as u32 + 1));
    }

    pub fn turn(&mut self, by: i32) {
        self.target += by;
        self.from = self.position;
        self.since = 0.0;
    }

    pub fn update(&mut self, dt: f32) {
        self.time += dt;
        self.buttons.update(dt);
        if self.drag.is_none() {
            self.since += dt;
            let t = elastic_out(self.since / TURN_TIME, TURN_PERIOD);
            self.position = self.from + (self.target as f32 - self.from) * t;
        }
    }

    pub fn press(&mut self, assets: &Assets, x: f32, y: f32) {
        if !self.buttons.press(assets, x, y) {
            self.drag = Some((x, self.position));
            let (dx, dy) = ((x - self.width / 2.0).abs(), (y - self.up - 220.0).abs());
            self.card = dx < 170.0 && dy < 47.5;
        }
    }

    pub fn pointer(&mut self, assets: &Assets, x: f32, y: f32) {
        self.buttons.drag(assets, x, y);
        if let Some((start, position)) = self.drag {
            self.position = position - (x - start) / self.width;
        }
    }

    pub fn release(&mut self) -> Action {
        if self.drag.take().is_some() {
            let moved = self.position - self.target as f32;
            // A tap on the card, rather than a drag, plays the level.
            if moved.abs() < 0.01 && self.card {
                self.turn(0);
                return self.play();
            }
            self.turn(if moved > 0.1 {
                1
            } else if moved < -0.1 {
                -1
            } else {
                0
            });
        }
        self.buttons.release()
    }

    fn color(page: i32) -> [f32; 3] {
        let page = page.rem_euclid(PAGES.len() as i32) as usize;
        if matches!(PAGES[page], Tower) { rgb(38, 44, 52) } else { COLORS[page % COLORS.len()] }
    }

    pub fn draw(&self, canvas: &mut Canvas) {
        let width = canvas.width;
        let first = self.position.floor() as i32;
        let part = self.position - first as f32;
        let color = mix(Self::color(first), Self::color(first + 1), part);

        canvas.stretch("GJ_gradientBG", 0.0, 0.0, width, canvas.height, Look::tinted(color));
        canvas.stick(1.0);
        draw_ground(canvas, GROUND, 0.0, color);
        for page in [first, first + 1] {
            canvas.shift_x = (page as f32 - self.position) * width;
            if canvas.shift_x.abs() < width {
                let number = page.rem_euclid(PAGES.len() as i32) as usize;
                let progress = self.progress.get(number).copied();
                draw_page(canvas, &PAGES[number], self.time, progress);
            }
        }
        canvas.shift_x = 0.0;
        canvas.stick(0.0);

        let mid = width / 2.0;
        canvas.sprite("GJ_topBar_001", mid, canvas.height - 17.0, PLAIN);
        canvas.sprite("GJ_sideArt_001", 34.75, 34.25, PLAIN);
        canvas.sprite("GJ_sideArt_001", width - 34.75, 34.25, PLAIN.flip_x());
        canvas.text(FONT, "Download the soundtrack", mid, 35.0, 0.5, PLAIN);
        for i in 0..PAGES.len() {
            let x = mid + (i as f32 - (PAGES.len() - 1) as f32 / 2.0) * 16.0;
            let shade = if i == self.page() { 1.0 } else { 125.0 / 255.0 };
            canvas.sprite("smallDot", x, 15.0, Look::tinted([shade; 3]));
        }
        for (i, button) in self.buttons.list.iter().enumerate() {
            // Ordinary levels have a death-effect button; the special pages don't.
            if i != 4 || !matches!(PAGES[self.page()], Tower | ComingSoon) {
                button.draw(canvas, 0.0);
            }
        }
    }
}

/// The Tower's door bobs while skulls and sparks drift out of it.
fn draw_tower(canvas: &mut Canvas, mid: f32, time: f32) {
    let bob = (time * std::f32::consts::TAU / 4.0).sin() * 2.2;
    canvas.sprite("theTowerDoor_001", mid, 160.0 + bob, PLAIN);
    canvas.sprite("theTowerLabel_001", mid, 240.0 + bob, PLAIN);
    // Every particle loops through its life; its number decides the rest.
    let spread = |i: i32, k: f32| (i as f32 * k).fract();
    for i in 0..4 {
        let life = (time / 2.4 + i as f32 / 4.0).fract();
        let x = mid + (spread(i, 0.618) - 0.5) * 24.0;
        let look = Look { additive: true, color: rgb(0, 200, 255), ..Look::scaled(0.5) }
            .opacity((life * std::f32::consts::PI).sin() * 0.4);
        canvas.sprite("miniSkull_001", x, 142.0 + life * 38.0 + bob, look);
    }
    for i in 0..20 {
        let life = (time / 1.6 + spread(i, 0.381)).fract();
        let angle = spread(i, 0.618) * std::f32::consts::TAU;
        let distance = 12.0 + life * (30.0 + 22.0 * spread(i, 0.271));
        let look = Look {
            rotation: angle.to_degrees() + life * 120.0,
            color: mix(rgb(0, 240, 255), rgb(40, 60, 255), life),
            ..Look::scaled((2.0 + 3.0 * life) / 80.0)
        }
        .opacity((1.0 - life).min(0.5) * 2.0);
        let (sin, cos) = angle.sin_cos();
        canvas.sprite("square02b_001", mid + cos * distance, 157.0 + sin * distance + bob, look);
    }
}

fn draw_page(canvas: &mut Canvas, page: &Page, time: f32, progress: Option<Progress>) {
    let ready = progress.is_some();
    let progress = progress.unwrap_or_default();
    let mid = canvas.width / 2.0;
    let dark = Look::tinted([0.0; 3]).opacity(125.0 / 255.0);
    match *page {
        Tower => {
            draw_tower(canvas, mid, time);
            draw_lock(canvas, mid + 60.0, 120.0, 1.0);
            return;
        }
        ComingSoon => {
            canvas.text(FONT, "Coming Soon!", mid, 210.0, 1.0, PLAIN);
            return;
        }
        Level(..) | Locked(_) => {}
    }

    canvas.panel("square02b_001", mid, 220.0, (340.0, 95.0), 80.0 / 3.0, dark);
    match *page {
        Level(name, stars, orbs, face) => {
            let natural = canvas.assets.text_width(FONT, name);
            let scale = (246.0 / natural).min(1.0);
            let name_x = mid + 20.7;
            canvas.text(FONT, name, name_x, 223.0, scale, PLAIN);
            let face_x = name_x - natural * scale / 2.0 - 31.9;
            canvas.sprite(&format!("diffIcon_{face:02}_btn_001"), face_x, 223.0, Look::scaled(1.1));

            let star = mid + 155.0;
            canvas.sprite("GJ_starsIcon_001", star, 254.5, Look::scaled(0.7));
            let stars = stars.to_string();
            let half = canvas.assets.text_width(FONT, &stars) / 4.0;
            canvas.text(FONT, &stars, star - 13.0 - half, 255.0, 0.5, PLAIN);

            let orbs = format!("{}/{orbs}", progress.orbs(orbs));
            let half = canvas.assets.text_width(FONT, &orbs) * 0.2;
            canvas.text(FONT, &orbs, mid - 161.2 + half, 184.5, 0.4, PLAIN);
            let icon = mid - 161.2 + half * 2.0 + 9.6;
            canvas.sprite("currencyOrbIcon_001", icon, 184.0, Look::scaled(0.7));

            for i in 0..3 {
                let x = mid + 102.0 + 26.0 * i as f32;
                let icon = if progress.coins[i] { "GJ_coinsIcon_001" } else { "GJ_coinsIcon_gray_001" };
                canvas.sprite(icon, x, 188.5, PLAIN);
            }
        }
        Locked(coins) => {
            canvas.sprite("GJLargeLock_001", mid, 220.0, PLAIN);
            canvas.sprite("GJ_coinsIcon_001", mid + 155.0, 187.7, PLAIN);
            let text = format!("0/{coins}");
            let half = canvas.assets.text_width(FONT, &text) * 0.35;
            canvas.text(FONT, &text, mid + 138.8 - half, 188.0, 0.7, PLAIN);
        }
        Tower | ComingSoon => {}
    }
    if !ready && matches!(page, Level(..)) {
        draw_lock(canvas, mid - 158.0, 254.0, 1.0);
    }
    let bars = [
        ("Normal Mode", 130.0, progress.best, rgb(0, 255, 0)),
        ("Practice Mode", 80.0, progress.practice, rgb(0, 255, 255)),
    ];
    for (label, y, done, color) in bars {
        canvas.sprite("GJ_progressBar_001", mid, y, dark);
        canvas.text(FONT, label, mid, y + 20.0, 0.5, PLAIN);
        if done > 0 {
            canvas.progress("GJ_progressBar_001", mid, y, done as f32 / 100.0, color);
        }
        canvas.text(FONT, &format!("{done}%"), mid, y, 0.5, PLAIN);
    }
}
