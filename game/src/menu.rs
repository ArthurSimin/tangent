//! The main menu.

use crate::{
    render::{Canvas, HEIGHT, Look, PLAIN, View},
    runner::Runner,
    settings::Window,
    ui::{Action, Button, Buttons, draw_ground, mix, rgb},
};

/// Where the original's buttons lead.
const FACEBOOK: &str = "https://www.facebook.com/geometrydash";
const TWITTER: &str = "https://twitter.com/robtopgames";
const YOUTUBE: &str = "https://www.youtube.com/@RobTopGames";
const TWITCH: &str = "https://www.twitch.tv/directory/category/geometry-dash";
const DISCORD: &str = "https://discord.com/invite/geometrydash";
const ROBTOP: &str = "https://www.robtopgames.com";

const GROUND: f32 = 90.0;
/// The background moves at a tenth of the player's speed.
const GROUND_SPEED: f32 = 311.58;
const BACKGROUND_SPEED: f32 = GROUND_SPEED / 10.0;

const COLORS: [[f32; 3]; 8] = [
    rgb(0, 125, 255),
    rgb(255, 0, 255),
    rgb(255, 0, 125),
    rgb(255, 0, 0),
    rgb(255, 125, 0),
    rgb(255, 255, 0),
    rgb(0, 255, 0),
    rgb(0, 255, 255),
];

pub struct Menu {
    pub time: f32,
    pub buttons: Buttons,
    pub runner: Option<Runner>,
    /// Points at the Icon Kit.
    pub hint: bool,
    /// Fixed colour and background offset, for comparing screenshots.
    pub pinned: Option<([f32; 3], f32, f32)>,
}

impl Menu {
    pub fn new(view: View, runner: Option<Runner>) -> Self {
        let mut this = Self { time: 0.0, buttons: Buttons::default(), runner, hint: true, pinned: None };
        this.resize(view);
        this
    }

    pub fn resize(&mut self, (width, height): View) {
        use Action::*;
        let up = (height - HEIGHT) / 2.0;
        let mid = width / 2.0;
        self.buttons = Buttons::default();
        self.buttons.list = vec![
            Button::new("GJ_closeBtn_001", 18.0, 302.0 + up * 2.0, 0.7, AskQuit),
            Button::new("GJ_garageBtn_001", mid - 110.0, 170.0 + up, 1.0, OpenKit),
            Button::new("GJ_playBtn_001", mid, 170.0 + up, 1.0, OpenLevels),
            Button::new("GJ_creatorBtn_001", mid + 110.0, 170.0 + up, 1.0, Locked),
            Button::new("GJ_dailyRewardBtn_001", width - 40.0, 180.0 + up, 1.0, Locked),
            Button::new("gj_fbIcon_001", 22.0, 55.0, 0.8, Link(FACEBOOK)),
            Button::new("gj_twIcon_001", 51.0, 55.0, 0.8, Link(TWITTER)),
            Button::new("gj_ytIcon_001", 80.0, 55.0, 0.8, Link(YOUTUBE)),
            Button::new("gj_twitchIcon_001", 109.0, 55.0, 0.8, Link(TWITCH)),
            Button::new("gj_discordIcon_001", 109.0, 26.0, 0.8, Link(DISCORD)),
            Button::new("robtoplogo_small", 50.0, 25.0, 0.8, Link(ROBTOP)),
            Button::new("GJ_achBtn_001", mid - 83.4, 45.0, 1.0, OpenPanel(Window::Achievements)),
            Button::new("GJ_optionsBtn_001", mid - 27.8, 45.0, 1.0, OpenPanel(Window::Settings)),
            Button::new("GJ_statsBtn_001", mid + 27.8, 45.0, 1.0, OpenPanel(Window::Stats)),
            Button::new("GJ_ngBtn_001", mid + 83.4, 45.0, 1.0, Locked),
            Button::new("GJ_newsBtn_001", width - 43.0, 45.0, 0.85, Locked),
        ];
    }

    /// The background and the characters begin anew each time it opens.
    pub fn restart(&mut self) {
        self.time = 0.0;
        if let Some(runner) = &mut self.runner {
            runner.restart();
        }
    }

    pub fn update(&mut self, dt: f32, width: f32) {
        self.time += dt;
        self.buttons.update(dt);
        if let Some(runner) = &mut self.runner {
            runner.update(dt, width);
        }
    }

    /// Blows up the character running past, if it was pressed.
    pub fn press_runner(&mut self, x: f32, y: f32) -> bool {
        self.runner.as_mut().is_some_and(|r| r.press(x, y, GROUND))
    }

    /// Four seconds of blending, then one second of rest.
    fn color(&self) -> [f32; 3] {
        let step = (self.time / 5.0) as usize;
        let t = (self.time % 5.0) / 4.0;
        mix(COLORS[step % COLORS.len()], COLORS[(step + 1) % COLORS.len()], t)
    }

    pub fn draw(&self, canvas: &mut Canvas) {
        let (color, background, ground) = self.pinned.unwrap_or((
            self.color(),
            self.time * BACKGROUND_SPEED,
            self.time * GROUND_SPEED,
        ));
        let width = canvas.width;
        let tile = (width + 40.0).max(canvas.height);
        let mut x = -background.rem_euclid(tile);
        while x < width {
            canvas.stretch("game_bg_01_001", x, 0.0, tile, tile, Look::tinted(color));
            x += tile;
        }
        // The ground hides whatever reaches below its line.
        if let Some(runner) = &self.runner {
            runner.draw(canvas, GROUND);
        }
        draw_ground(canvas, GROUND, ground, color);

        let mid = width / 2.0;
        canvas.stick(2.0);
        canvas.sprite("GJ_logo_001", mid, 270.0, Look::scaled(1.0));
        canvas.stick(1.0);
        if self.hint {
            canvas.sprite("GJ_chrSel_001", mid - 160.0, 120.0, Look::scaled(1.0));
        }
        canvas.sprite("GJ_lvlEdit_001", mid + 160.0, 120.0, Look::scaled(1.0));
        canvas.stick(0.0);
        self.buttons.draw(canvas);
        canvas.sprite("exMark_001", width - 28.0, 69.0, Look::scaled(0.7));
    }
}

/// Shown while the pictures are read again; `part` of them are there.
pub fn draw_loading(canvas: &mut Canvas, part: f32) {
    let (width, mid) = (canvas.width, canvas.width / 2.0);
    let tile = (width + 40.0).max(canvas.height);
    let blue = Look::tinted(rgb(0, 102, 255));
    canvas.stretch("game_bg_01_001", (width - tile) / 2.0, (canvas.height - tile) / 2.0, tile, tile, blue);
    canvas.stick(1.0);
    canvas.sprite("RobTopLogoBig_001", mid, 240.0, PLAIN);
    canvas.sprite("GJ_logo_001", mid, 160.0, PLAIN);
    canvas.tile("sliderBar", mid - 102.0, 96.0, 204.0 * part, 8.0, PLAIN);
    canvas.sprite("slidergroove", mid, 100.0, PLAIN);
    canvas.text("goldFont", "Loading resources", mid - 1.0, 59.8, 0.7, PLAIN);
    canvas.stick(0.0);
    canvas.sprite("fmodLogo", width - 33.1, 33.0, Look { color: [0.0; 3], ..Look::scaled(0.6) });
    canvas.sprite("cocos2DxLogo", width - 33.1, 12.1, Look::scaled(0.6));
}
