//! What the player can switch on and off, and the windows that open over the
//! main menu: settings, options, video, achievements and stats.

use crate::{
    assets::Assets,
    profile::Profile,
    render::{Canvas, HEIGHT, Look, PLAIN, View},
    rewards::{Feat, Rewards, STORE},
    ui::{Action, Button, Buttons, GREY, Slider, draw_board_back, draw_board_front, draw_chains, rgb},
};

/// Every option that does something.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Opt {
    MenuMusic,
    AutoRetry,
    FasterReset,
    LockCursor,
    ProgressBar,
    Percentage,
    ShowCursor,
    HideAttempts,
    NoOrbScale,
    NoGravityEffect,
    NoPlayerTrail,
    DeathBoxes,
    HidePracticeButtons,
    HidePracticeAttempts,
    PracticeDeathEffect,
    ShowBoxes,
    NoPlayerBox,
    Decimals,
    ConfirmExit,
    Fullscreen,
    VSync,
    ShowFps,
    UnlockFps,
    Borderless,
    BorderlessFix,
    SmoothFix,
}

/// Their names in the save file, in the same order, and whether they are on
/// until the player changes them. The same ones are on in the original.
const SAVED: [(&str, bool); 26] = [
    ("menu-music", true),
    ("auto-retry", true),
    ("faster-reset", false),
    ("lock-cursor", false),
    ("progress-bar", false),
    ("percentage", true),
    ("show-cursor", false),
    ("hide-attempts", false),
    ("no-orb-scale", false),
    ("no-gravity-effect", false),
    ("no-player-trail", false),
    ("death-boxes", false),
    ("hide-practice-buttons", false),
    ("hide-practice-attempts", false),
    ("practice-death-effect", false),
    ("show-boxes", false),
    ("no-player-box", false),
    ("decimals", false),
    ("confirm-exit", false),
    ("fullscreen", false),
    ("vsync", true),
    ("show-fps", false),
    ("unlock-fps", false),
    ("borderless", false),
    ("borderless-fix", false),
    ("smooth-fix", false),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Options([bool; SAVED.len()]);

impl Default for Options {
    fn default() -> Self {
        Self(SAVED.map(|s| s.1))
    }
}

impl Options {
    pub fn on(&self, option: Opt) -> bool {
        self.0[option as usize]
    }

    pub fn flip(&mut self, option: Opt) {
        self.0[option as usize] ^= true;
    }

    pub fn write(&self) -> String {
        SAVED.iter().zip(self.0).map(|((name, _), on)| format!("set {name} {}\n", on as u8)).collect()
    }

    /// Reads "name 1" or "name 0"; anything else changes nothing.
    pub fn read(&mut self, line: &str) {
        let Some((name, value)) = line.trim().split_once(' ') else { return };
        if let Some(i) = SAVED.iter().position(|s| s.0 == name) {
            self.0[i] = match value.trim() {
                "0" => false,
                "1" => true,
                _ => return,
            };
        }
    }
}

/// Window sizes to choose from, as far as they fit the screen. The original
/// lists what the screen itself offers.
const SIZES: [(u32, u32); 21] = [
    (640, 480), (720, 480), (720, 576), (800, 600), (1024, 768), (1152, 864), (1176, 664), (1280, 720),
    (1280, 768), (1280, 800), (1280, 960), (1280, 1024), (1360, 768), (1366, 768), (1440, 900), (1600, 900),
    (1680, 1050), (1920, 1080), (1920, 1200), (2560, 1440), (3840, 2160),
];

/// Names of the qualities the pictures can be loaded in.
const QUALITIES: [&str; 4] = ["Auto", "Low", "Medium", "High"];

/// What is chosen in the video options. Nothing changes until it's applied.
#[derive(Clone, Copy, PartialEq)]
struct Video {
    fullscreen: bool,
    borderless: bool,
    fix: bool,
    size: (u32, u32),
    quality: usize,
}

impl Video {
    fn of(profile: &Profile) -> Self {
        let on = |option| profile.options.on(option);
        Self {
            fullscreen: on(Opt::Fullscreen),
            borderless: on(Opt::Borderless),
            fix: on(Opt::BorderlessFix),
            size: profile.window,
            quality: profile.quality,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Window {
    Settings,
    Options,
    Video,
    Advanced,
    Achievements,
    Stats,
}

/// A line of the options: its name (with `\n` between two lines), what it
/// says about itself, and what it switches. Without an option, it isn't in
/// Tangent yet.
type Line = (&'static str, &'static str, Option<Opt>);

const TABS: [(&str, f32, f32); 6] = [
    ("Gameplay", -152.4, 58.2),
    ("Visual", -96.0, 45.6),
    ("Practice", -40.3, 56.8),
    ("Editor", 15.0, 45.6),
    ("Audio", 62.9, 41.2),
    ("Other", 109.9, 43.9),
];

/// Every page: its tab and its lines, left and right by turns.
const PAGES: [(usize, &[Line]); 8] = [
    (0, &[
        ("Auto-Retry", "Restarts level upon death automatically.", Some(Opt::AutoRetry)),
        ("Faster Reset", "Restarts in 0.5s instead of 1.0s upon death.", Some(Opt::FasterReset)),
        ("Click Between Steps", "", None),
        ("Click On Steps", "", None),
        ("Lock Cursor In-Game", "Locks and hides cursor during gameplay.", Some(Opt::LockCursor)),
        ("Flip 2-Player\nControls", "", None),
        ("Always Limit\nControls", "", None),
        ("Disable Thumbstick", "", None),
        ("Disable Auto\nCreator Controls", "", None),
        ("Progress Bar", "", Some(Opt::ProgressBar)),
        ("Percentage", "", Some(Opt::Percentage)),
        ("Show Time", "", None),
    ]),
    (1, &[
        ("Show Cursor In-Game", "Shows cursor during gameplay.", Some(Opt::ShowCursor)),
        ("Hide Attempts", "Hides the attempt counter when playing levels.", Some(Opt::HideAttempts)),
        ("Flip Pause Button", "", None),
        ("Disable Portal Guide", "", None),
        ("Orb Guide", "", None),
        ("Disable Orb Scale", "Disables the scaling effect on all orbs.", Some(Opt::NoOrbScale)),
        ("Disable Trigger\nOrb Scale", "", None),
        ("Disable Shake", "", None),
        ("Disable Explosion\nShake", "", None),
        (
            "Disable Gravity\nEffect", "Disables the effect that happens upon changing gravity.",
            Some(Opt::NoGravityEffect),
        ),
        ("Default Mini Icon", "", None),
        ("Switch Spider\nTeleport Color", "", None),
    ]),
    (1, &[
        ("Switch Dash\nFire Color", "", None),
        ("Switch Wave\nTrail Color", "", None),
        (
            "Disable Player\nTrail", "Disables the player trail, including the trail from orbs and pads.",
            Some(Opt::NoPlayerTrail),
        ),
        ("Disable Wave\nTrail", "", None),
        ("Hide Playtest Text", "", None),
        (
            "Hitbox On Death", "Shows hitboxes upon death in both normal and practice mode.",
            Some(Opt::DeathBoxes),
        ),
        ("Hitbox Trail\nOn Death", "", None),
        ("Hitbox Trail\nHighlight", "", None),
        ("Legacy Pause\nProgress", "", None),
    ]),
    (2, &[
        (
            "Hide Practice Buttons", "Hides the checkpoint buttons shown in practice mode.",
            Some(Opt::HidePracticeButtons),
        ),
        (
            "Hide Attempts", "Hides the attempt counter when playing levels in practice mode.",
            Some(Opt::HidePracticeAttempts),
        ),
        ("Auto-Checkpoints", "", None),
        ("No Auto-Checkpoints\nFor Start Pos", "", None),
        ("Quick-Checkpoints", "", None),
        ("Death Effect", "Shows death effects in practice mode.", Some(Opt::PracticeDeathEffect)),
        ("Skip Death Triggers", "", None),
        ("Normal Music\nIn Editor", "", None),
        ("Show Hitboxes", "Shows hitboxes while in practice mode.", Some(Opt::ShowBoxes)),
        (
            "Disable Player Hitbox", "Disables the player's hitbox in practice mode (if hitboxes are shown).",
            Some(Opt::NoPlayerBox),
        ),
        ("Show Hitbox Trail", "", None),
        ("Disable Checkpoints", "", None),
    ]),
    // The level editor isn't in Tangent, so neither are its options.
    (3, &[]),
    (4, &[
        ("Practice Music Sync", "", None),
        ("Audio Visualizer", "", None),
        ("Change Custom Songs\nLocation", "", None),
        ("Disable Song Alert", "", None),
        ("No Song Limit", "", None),
        ("Reduce Quality\n(Read Info)", "", None),
        ("Audio Fix 01", "", None),
    ]),
    (5, &[
        ("Increase Draw Capacity", "", None),
        ("Low Detail", "", None),
        ("Disable High Object\nAlert", "", None),
        ("Extra LDM", "", None),
        ("Increase Maximum\nLevels", "", None),
        ("Disable Level Saving", "", None),
        ("Save Gauntlets", "", None),
        ("Disable Shader\nAnti-Aliasing", "", None),
        ("Show Info Label", "", None),
        ("More Comments", "", None),
        ("Load Comments", "", None),
        ("New Completed Filter", "", None),
    ]),
    (5, &[
        ("Increase Local Levels\nPer Page", "", None),
        ("Manual Level Order", "", None),
        ("Percentage Decimals", "Shows decimals in level progress.", Some(Opt::Decimals)),
        ("Show Leaderboard\nPercentage", "", None),
        ("Do Not...", "", None),
        ("Confirm Exit", "Adds an extra confirmation window when exiting levels.", Some(Opt::ConfirmExit)),
        ("Fast\nMenu", "", None),
        ("Disable Auto-Save\nPlatformer", "", None),
    ]),
];

/// The colour of the options window.
const DARK: [f32; 3] = rgb(63, 68, 82);
/// The board drops in and leaves at an even pace, eased at both ends.
const DROP: f32 = 0.5;
const TOP: f32 = 280.0;
const BOTTOM: f32 = 35.0;
/// The most room a window size takes.
const SIZE_WIDTH: f32 = 97.0;
/// Where rows of a list show, and how high they are.
const LIST: (f32, f32) = (50.0, 268.5);
/// The statistics start a little higher, partly behind the bar.
const STATS_UP: f32 = 3.4;
const HALF_LIST: f32 = 175.0;
const FEAT_ROW: f32 = 80.0;
const STAT_ROW: f32 = 40.0;
const FEATS_PER_PAGE: usize = 10;

/// A window over the main menu, or over a paused level.
pub struct Panel {
    pub window: Window,
    /// The options were opened from a paused level, without the board.
    alone: bool,
    pub buttons: Buttons,
    /// The arrow in the corner, which doesn't drop with the board.
    corner: Buttons,
    music: Slider,
    sound: Slider,
    view: View,
    since: f32,
    /// Seconds since it was told to leave.
    leaving: Option<f32>,
    page: usize,
    video: Video,
    /// How large the screen is; no window size on offer is larger.
    screen: (u32, u32),
    fps: u32,
    unlocked: bool,
    feats: Vec<Feat>,
    stats: Vec<(&'static str, u32)>,
    /// The number in the FPS box while it's being typed.
    typed: Option<String>,
    /// How far the list has been moved up, and where it is held.
    scroll: f32,
    held: Option<f32>,
}

impl Panel {
    pub fn new(window: Window, view: View, profile: &Profile, rewards: &Rewards) -> Self {
        let mut this = Self {
            window, alone: window == Window::Options, buttons: Buttons::default(), corner: Buttons::default(),
            music: Slider::new(0.0, 0.0, profile.music).sized(1.45),
            sound: Slider::new(0.0, 0.0, profile.sound).sized(1.45),
            view, since: 0.0, leaving: None, page: 0, video: Video::of(profile), screen: SIZES[SIZES.len() - 1], fps: profile.fps, unlocked: false,
            feats: if window == Window::Achievements { rewards.feats() } else { vec![] },
            stats: if window == Window::Stats { rewards.numbers() } else { vec![] },
            typed: None, scroll: 0.0, held: None,
        };
        this.lay_out(profile);
        this
    }

    pub fn resize(&mut self, view: View, profile: &Profile) {
        self.view = view;
        self.lay_out(profile);
    }

    pub fn fit(&mut self, screen: (u32, u32)) {
        self.screen = screen;
    }

    pub fn open(&mut self, window: Window, profile: &Profile) {
        // Choices are kept while looking at the advanced options.
        if window == Window::Video && self.window != Window::Advanced {
            self.video = Video::of(profile);
        }
        self.window = window;
        self.typed = None;
        self.lay_out(profile);
    }

    /// Goes back to the settings from one of their windows, otherwise leaves.
    pub fn back(&mut self, profile: &Profile) {
        match self.window {
            _ if self.alone => self.leaving = Some(DROP),
            Window::Advanced => self.open(Window::Video, profile),
            Window::Options | Window::Video => self.open(Window::Settings, profile),
            _ => self.leaving = self.leaving.or(Some(0.0)),
        }
    }

    pub fn gone(&self) -> bool {
        self.leaving.is_some_and(|t| t >= DROP)
    }

    /// The items the rows on show need pictures of.
    pub fn load(&self, assets: &mut Assets) {
        for feat in self.shown() {
            if let (true, Some(item)) = (feat.done, feat.item) {
                item.load(assets);
            }
        }
    }

    fn shown(&self) -> &[Feat] {
        let from = (self.page * FEATS_PER_PAGE).min(self.feats.len());
        &self.feats[from..(from + FEATS_PER_PAGE).min(self.feats.len())]
    }

    pub fn tab(&mut self, tab: usize, profile: &Profile) {
        self.page = PAGES.iter().position(|p| p.0 == tab).unwrap_or(0);
        self.lay_out(profile);
    }

    /// To another page of achievements, or of the tab that is open.
    pub fn turn(&mut self, by: i32, profile: &Profile) {
        let (first, count) = if self.window == Window::Achievements {
            (0, self.feats.len().div_ceil(FEATS_PER_PAGE))
        } else {
            let tab = PAGES[self.page].0;
            let first = PAGES.iter().position(|p| p.0 == tab).unwrap_or(0);
            (first, PAGES.iter().filter(|p| p.0 == tab).count())
        };
        self.page = first + (self.page - first).wrapping_add_signed(by as isize).min(count.saturating_sub(1));
        self.scroll = 0.0;
        self.lay_out(profile);
    }

    pub fn typing(&self) -> bool {
        self.typed.is_some()
    }

    pub fn edit_fps(&mut self) {
        self.typed = Some(String::new());
    }

    /// Adds a digit, or takes the last one away.
    pub fn type_fps(&mut self, text: Option<&str>) {
        let Some(typed) = &mut self.typed else { return };
        match text {
            Some(text) => typed.extend(text.chars().filter(char::is_ascii_digit)),
            None => _ = typed.pop(),
        }
        typed.truncate(4);
    }

    /// The number that was typed, within reason.
    pub fn fps(&mut self) -> u32 {
        let typed = self.typed.take().and_then(|t| t.parse().ok());
        self.fps = typed.unwrap_or(self.fps).clamp(30, 1000);
        self.fps
    }

    pub fn choose_size(&mut self, by: i32) {
        let fits = |s: &(u32, u32)| s.0 <= self.screen.0 && s.1 <= self.screen.1;
        let sizes: Vec<_> = SIZES.into_iter().filter(fits).collect();
        let now = sizes.iter().rposition(|s| *s <= self.video.size).unwrap_or(0) as i32;
        if !sizes.is_empty() {
            self.video.size = sizes[(now + by).rem_euclid(sizes.len() as i32) as usize];
        }
    }

    pub fn choose_quality(&mut self, by: i32) {
        self.video.quality = (self.video.quality as i32 + by).rem_euclid(QUALITIES.len() as i32) as usize;
    }

    /// Ticks one of the video options, which waits to be applied.
    pub fn pick(&mut self, option: Opt, profile: &Profile) {
        match option {
            Opt::Fullscreen => self.video.fullscreen ^= true,
            Opt::Borderless => self.video.borderless ^= true,
            _ => self.video.fix ^= true,
        }
        self.lay_out(profile);
    }

    /// Forgets the choices that weren't applied.
    pub fn follow(&mut self, profile: &Profile) {
        self.video = Video::of(profile);
        self.lay_out(profile);
    }

    /// Puts the choices into the profile. Returns whether any was new.
    pub fn apply(&self, profile: &mut Profile) -> bool {
        let (new, old) = (self.video, Video::of(profile));
        for (option, on, was) in [
            (Opt::Fullscreen, new.fullscreen, old.fullscreen),
            (Opt::Borderless, new.borderless, old.borderless),
            (Opt::BorderlessFix, new.fix, old.fix),
        ] {
            if on != was {
                profile.options.flip(option);
            }
        }
        (profile.window, profile.quality) = (new.size, new.quality);
        new != old
    }

    pub fn lay_out(&mut self, profile: &Profile) {
        use Action::*;
        let mid = self.view.0 / 2.0;
        let up = (self.view.1 - HEIGHT) / 2.0;
        let on = |option| profile.options.on(option);
        let check = |option, x, y, scale| Button::check(on(option), x, y, scale, Toggle(option));
        let mut list = Vec::new();
        self.unlocked = on(Opt::UnlockFps);
        match self.window {
            Window::Settings => {
                let plate = |text, scale, dx, y, w, action| {
                    Button::plate(text, "goldFont", scale, "GJ_button_01", mid + dx, y, (w, 32.0), action)
                };
                list = vec![
                    plate("Account", 1.0, -78.5, 240.0, 145.9, Locked),
                    plate("How To Play", 0.8, 79.5, 240.0, 145.9, Locked),
                    plate("Options", 1.0, -78.5, 200.0, 145.9, OpenPanel(Window::Options)),
                    plate("Graphics", 1.0, 79.5, 200.0, 145.9, OpenPanel(Window::Video)),
                    plate("Rate", 1.0, -104.5, 160.0, 94.0, Link(STORE)),
                    plate("Parent", 0.85, 0.5, 160.0, 94.0, Locked),
                    plate("Help", 1.0, 105.5, 160.0, 94.0, Locked),
                    check(Opt::MenuMusic, mid + 145.5, 91.3, 0.6),
                ];
                (self.music.x, self.music.y) = (mid + 4.5, 106.0 + up);
                (self.sound.x, self.sound.y) = (mid + 4.5, 66.2 + up);
            }
            Window::Options => {
                list.push(Button::new("GJ_closeBtn_001", mid - 199.8, 300.0, 0.7, ClosePanel));
                let (tab, lines) = PAGES[self.page];
                for (i, &(text, dx, w)) in TABS.iter().enumerate() {
                    let back = if i == tab { "GJ_button_02" } else { "GJ_button_05" };
                    let action = if i == 3 { Locked } else { Tab(i) };
                    list.push(Button::plate(text, "bigFont", 0.3, back, mid + dx, 280.2, (w, 24.5), action));
                }
                list.push(Button::plate(
                    "Keys", "goldFont", 0.48, "GJ_button_05", mid + 159.3, 280.2, (46.1, 24.5), Locked,
                ));
                for (i, &(name, about, option)) in lines.iter().enumerate() {
                    let (x, y) = Self::cell(mid, i);
                    list.push(match option {
                        Some(option) => check(option, x, y, 0.7),
                        None => Button::check(false, x, y, 0.7, Locked),
                    });
                    if !about.is_empty() {
                        let (x, y) = (x - 17.0, y + 16.1);
                        list.push(Button::new("GJ_infoIcon_001", x, y, 0.5, About(name, about)));
                    }
                }
                if PAGES.iter().filter(|p| p.0 == tab).count() > 1 {
                    let first = self.page == 0 || PAGES[self.page - 1].0 != tab;
                    let by = if first { 1 } else { -1 };
                    list.push(Button::new("GJ_arrow_01_001", mid - 223.0, 160.0, 1.0, Turn(by)));
                    list.push(Button::new("GJ_arrow_01_001", mid + 224.0, 160.0, 1.0, Turn(by)).flipped());
                }
            }
            Window::Video => {
                let Video { fullscreen, borderless, fix, .. } = self.video;
                let arrow = |name, dx, y, action| Button::new(name, mid + dx, y, 1.0, action);
                let plate = |text, dx, action| {
                    Button::plate(text, "goldFont", 1.0, "GJ_button_01", mid + dx, 53.0, (95.0, 31.0), action)
                };
                list = vec![
                    Button::new("GJ_closeBtn_001", mid - 174.8, 285.0, 1.0, ClosePanel),
                    Button::plate(
                        "Advanced", "goldFont", 0.5, "GJ_button_04", mid + 132.3, 270.3, (75.5, 24.0),
                        OpenPanel(Window::Advanced),
                    ),
                    Button::check(fullscreen, mid - 64.7, 245.0, 0.7, Pick(Opt::Fullscreen)),
                    Button::check(borderless, mid - 88.7, 207.7, 0.7, Pick(Opt::Borderless)).dimmed(!fullscreen),
                    Button::check(fix, mid + 51.4, 207.7, 0.7, Pick(Opt::BorderlessFix))
                        .dimmed(!fullscreen || !borderless),
                    arrow("edit_leftBtn_001", -69.8, 152.0, Size(-1)).dimmed(fullscreen),
                    arrow("edit_rightBtn_001", 70.8, 152.0, Size(1)).dimmed(fullscreen),
                    arrow("edit_leftBtn_001", -69.8, 94.0, Quality(-1)),
                    arrow("edit_rightBtn_001", 70.8, 94.0, Quality(1)),
                    plate("Back", -54.5, ClosePanel),
                    plate("Apply", 55.3, ApplyVideo),
                ];
            }
            Window::Advanced => {
                list.push(Button::new("GJ_closeBtn_001", mid - 174.8, 285.0, 1.0, ClosePanel));
                for (i, (name, option, about)) in ADVANCED.into_iter().enumerate() {
                    let (x, y) = (mid - 134.5 + 169.5 * (i % 2) as f32, 220.0 - 47.7 * (i / 2) as f32);
                    list.push(match option {
                        Some(option) => check(option, x + 1.0, y, 0.78),
                        None => Button::check(false, x + 1.0, y, 0.78, Locked),
                    });
                    if !about.is_empty() {
                        let place = (x - 18.4, y + 16.5);
                        list.push(Button::new("GJ_infoIcon_001", place.0, place.1, 0.5, About(name, about)));
                    }
                }
                if self.unlocked {
                    list.push(Button::area(mid - 104.0, 66.0, (100.0, 30.0), EditFps));
                    list.push(Button::plate(
                        "Apply", "bigFont", 0.35, "GJ_button_04", mid - 14.5, 66.0, (55.0, 24.0), ApplyFps,
                    ));
                }
            }
            Window::Achievements => {
                let last = self.feats.len().div_ceil(FEATS_PER_PAGE).saturating_sub(1);
                if self.page > 0 {
                    list.push(Button::new("GJ_arrow_01_001", 23.3, 160.0, 1.0, Turn(-1)));
                }
                if self.page < last {
                    let x = self.view.0 - 23.3;
                    list.push(Button::new("GJ_arrow_01_001", x, 160.0, 1.0, Turn(1)).flipped());
                }
            }
            Window::Stats => {}
        }
        for button in &mut list {
            button.y += up;
        }
        self.buttons = Buttons::default();
        self.buttons.list = list;
        self.corner = Buttons::default();
        if !self.alone && self.boarded() {
            if self.window == Window::Settings {
                // The vault, which takes ten coins to open.
                let (x, y) = (self.view.0 - 19.3, 301.6 + up * 2.0);
                self.corner.list.push(Button::new("GJ_lockGray_001", x, y, 0.9, Locked));
            }
            self.corner.list.push(Button::new("GJ_arrow_03_001", 24.0, 297.2 + up * 2.0, 1.0, ClosePanel));
        }
    }

    /// Whether the board itself is on top, and not one of the settings' windows.
    fn boarded(&self) -> bool {
        matches!(self.window, Window::Settings | Window::Achievements | Window::Stats)
    }

    /// Where the box of an option goes.
    fn cell(mid: f32, i: usize) -> (f32, f32) {
        (mid - 159.6 + 192.0 * (i % 2) as f32, 234.5 - 37.06 * (i / 2) as f32)
    }

    fn longest(&self) -> f32 {
        let rows = match self.window {
            Window::Achievements => self.shown().len() as f32 * FEAT_ROW,
            Window::Stats => self.stats.len() as f32 * STAT_ROW,
            _ => 0.0,
        };
        (rows - (LIST.1 - LIST.0)).max(0.0)
    }

    /// Moves the list, by the wheel or while it's held.
    pub fn scroll(&mut self, by: f32) {
        self.scroll = (self.scroll + by).clamp(0.0, self.longest());
    }

    pub fn update(&mut self, dt: f32) {
        self.since += dt;
        if let Some(t) = &mut self.leaving {
            *t += dt;
        }
        self.buttons.update(dt);
        self.corner.update(dt);
    }

    /// Returns whether a volume may have changed.
    pub fn press(&mut self, assets: &Assets, x: f32, y: f32) -> bool {
        if self.leaving.is_some() || self.corner.press(assets, x, y) || self.buttons.press(assets, x, y) {
            return false;
        }
        if self.window == Window::Settings {
            return self.music.press(x, y) || self.sound.press(x, y);
        }
        self.held = Some(y);
        false
    }

    /// Returns whether a volume may have changed.
    pub fn drag(&mut self, assets: &Assets, x: f32, y: f32) -> bool {
        self.buttons.drag(assets, x, y);
        self.corner.drag(assets, x, y);
        if let Some(from) = self.held {
            self.scroll(y - from);
            self.held = Some(y);
        }
        self.music.drag(x) | self.sound.drag(x)
    }

    pub fn volumes(&self) -> (f32, f32) {
        (self.music.value, self.sound.value)
    }

    pub fn release(&mut self) -> Action {
        self.held = None;
        self.music.release();
        self.sound.release();
        let corner = self.corner.release();
        let other = self.buttons.release();
        if corner == Action::Nothing { other } else { corner }
    }

    /// 0 while out of sight, 1 in place.
    fn place(&self) -> f32 {
        let t = match self.leaving {
            Some(t) => 1.0 - t / DROP,
            None => self.since / DROP,
        }
        .clamp(0.0, 1.0);
        if t < 0.5 { 2.0 * t * t } else { 1.0 - 2.0 * (1.0 - t).powi(2) }
    }

    pub fn draw(&self, canvas: &mut Canvas) {
        if self.gone() {
            return;
        }
        let place = self.place();
        if !self.alone {
            canvas.fill([0.0; 3], 0.4 * place);
            self.draw_board(canvas, (1.0 - place) * self.view.1);
        }
        if self.boarded() {
            if place == 1.0 || self.leaving.is_none() {
                self.corner.draw(canvas);
                if self.window == Window::Settings {
                    let right = canvas.width;
                    canvas.stick(2.0);
                    canvas.text("bigFont", "10", right - 27.0, 281.0, 0.4, PLAIN);
                    canvas.sprite("secretCoinUI2_001", right - 11.5, 281.0, Look::scaled(0.25));
                    canvas.stick(0.0);
                }
            }
            return;
        }
        canvas.fill([0.0; 3], 0.59);
        canvas.stick(1.0);
        match self.window {
            Window::Options => self.draw_options(canvas),
            Window::Video => self.draw_video(canvas),
            _ => self.draw_advanced(canvas),
        }
        canvas.stick(0.0);
        self.buttons.draw(canvas);
    }

    fn draw_board(&self, canvas: &mut Canvas, up: f32) {
        let mid = canvas.width / 2.0;
        canvas.stick(1.0);
        draw_board_back(canvas, up, TOP, BOTTOM, if self.lists() { 1.0 } else { 0.7 });
        draw_chains(canvas, up, TOP);
        let title = match self.window {
            Window::Achievements => "Achievements",
            Window::Stats => "Stats",
            _ => "Settings",
        };
        if self.lists() {
            canvas.clip = Some((BOTTOM + up + canvas.lift, TOP + up + canvas.lift));
            if self.window == Window::Stats {
                self.draw_stats(canvas, up);
            } else {
                self.draw_feats(canvas, up);
            }
            canvas.clip = None;
        }
        draw_board_front(canvas, up, TOP, BOTTOM);
        canvas.text("bigFont", title, mid + 0.3, 283.8 + up, 0.8, PLAIN);
        if title == "Settings" {
            canvas.text("bigFont", "Music", mid + 0.4, 126.5 + up, 0.6, PLAIN);
            canvas.text("bigFont", "SFX", mid + 0.4, 86.5 + up, 0.6, PLAIN);
            canvas.text("bigFont", "Menu", mid + 143.4, 120.6 + up, 0.35, PLAIN);
            canvas.text("bigFont", "Music", mid + 145.2, 108.8 + up, 0.35, PLAIN);
            canvas.stick(0.0);
            let lift = canvas.lift;
            canvas.lift = up;
            self.music.draw(canvas);
            self.sound.draw(canvas);
            canvas.lift = lift;
            if self.window == Window::Settings {
                self.buttons.list.iter().for_each(|b| b.draw(canvas, up));
            }
        }
        canvas.stick(0.0);
        if self.window == Window::Achievements {
            self.buttons.draw(canvas);
            let from = self.page * FEATS_PER_PAGE;
            let text = format!("{} to {} of {}", from + 1, from + self.shown().len(), self.feats.len());
            let width = canvas.assets.text_width("goldFont", &text) * 0.6;
            canvas.stick(2.0);
            canvas.text("goldFont", &text, canvas.width - 9.0 - width / 2.0, 307.6, 0.6, PLAIN);
            canvas.stick(0.0);
        }
    }

    fn lists(&self) -> bool {
        matches!(self.window, Window::Achievements | Window::Stats)
    }

    /// The brown stripe behind a row, and the thin line below it.
    fn draw_row(canvas: &mut Canvas, i: usize, top: f32, high: f32) {
        let mid = canvas.width / 2.0;
        let color = if i.is_multiple_of(2) { [161.0, 88.0, 44.0] } else { [194.0, 114.0, 62.0] };
        let look = Look::tinted(color.map(|c| c / 255.0));
        let mut bar = |top: f32, bottom: f32, look: Look| {
            let (l, r) = (mid - HALF_LIST, mid + HALF_LIST);
            canvas.shape([(l, top), (r, top), (r, bottom), (l, bottom)], look);
        };
        bar(top - 1.0, top - high - 1.0, look);
        let dark = Look::tinted([0.0; 3]).opacity(0.5);
        bar(top - high - 0.75, top - high - 1.25, dark);
    }

    fn draw_stats(&self, canvas: &mut Canvas, up: f32) {
        let mid = canvas.width / 2.0;
        for (i, (name, number)) in self.stats.iter().enumerate() {
            let top = LIST.1 + STATS_UP + up + self.scroll - STAT_ROW * i as f32;
            Self::draw_row(canvas, i, top, STAT_ROW);
            let (name, number) = (format!("{name}:"), number.to_string());
            let natural = canvas.assets.text_width("goldFont", &name);
            let scale = (196.5 / natural).min(0.7);
            let y = top - STAT_ROW / 2.0 + 1.0;
            canvas.text("goldFont", &name, mid - 156.2 + natural * scale / 2.0, y, scale, PLAIN);
            let half = canvas.assets.text_width("goldFont", &number) * scale / 2.0;
            canvas.text("goldFont", &number, mid + 149.8 - half, y, scale, PLAIN);
        }
    }

    fn draw_feats(&self, canvas: &mut Canvas, up: f32) {
        const LEFT: f32 = -109.6;
        const WIDEST: f32 = 208.0;
        let mid = canvas.width / 2.0;
        for (i, feat) in self.shown().iter().enumerate() {
            let top = LIST.1 + up + self.scroll - FEAT_ROW * i as f32;
            let y = top - FEAT_ROW / 2.0;
            Self::draw_row(canvas, i, top, FEAT_ROW);
            match feat.item {
                Some(item) if feat.done => item.draw(canvas, mid - 142.3, y, PLAIN),
                _ => canvas.sprite("GJ_lock_001", mid - 142.3, y, PLAIN),
            }
            let natural = canvas.assets.text_width("goldFont", &feat.name);
            let scale = (240.0 / natural).min(0.7);
            canvas.text("goldFont", &feat.name, mid + LEFT + natural * scale / 2.0, y + 20.0, scale, PLAIN);
            let lines = wrap(canvas.assets, "chatFont", &feat.text, WIDEST);
            for (n, line) in lines.iter().enumerate() {
                let half = canvas.assets.text_width("chatFont", line) / 2.0;
                canvas.text("chatFont", line, mid + LEFT + half, y - 2.2 - 16.0 * n as f32, 1.0, PLAIN);
            }
            if feat.done {
                canvas.sprite("GJ_completesIcon_001", mid + 146.0, y, Look::scaled(0.8));
            }
        }
    }

    fn draw_options(&self, canvas: &mut Canvas) {
        let mid = canvas.width / 2.0;
        // Tinted only inside, so the outline stays white.
        canvas.panel("GJ_square05", mid + 0.5, 160.2, (400.0, 280.0), 80.0 / 3.0, PLAIN);
        canvas.panel("square02b_001", mid + 0.5, 160.2, (393.0, 273.0), 22.0, Look::tinted(DARK));
        for (i, &(name, ..)) in PAGES[self.page].1.iter().enumerate() {
            let (x, y) = Self::cell(mid, i);
            let lines: Vec<_> = name.split('\n').collect();
            for (n, line) in lines.iter().enumerate() {
                let half = canvas.assets.text_width("bigFont", line) * 0.35 / 2.0;
                let y = y + 5.8 * (lines.len() as f32 - 1.0) - 11.6 * n as f32;
                canvas.text("bigFont", line, x + 21.1 + half, y, 0.35, PLAIN);
            }
        }
    }

    fn draw_video(&self, canvas: &mut Canvas) {
        let mid = canvas.width / 2.0;
        canvas.panel("GJ_square01", mid + 0.5, 160.0, (360.0, 260.0), 80.0 / 3.0, PLAIN);
        canvas.text("goldFont", "Video Options", mid, 276.1, 0.7, PLAIN);
        let mut left = |text: &str, dx: f32, y: f32, look: Look| {
            let half = canvas.assets.text_width("bigFont", text) * 0.25;
            canvas.text("bigFont", text, mid + dx + half, y, 0.5, look);
        };
        let Video { fullscreen, borderless, size: (w, h), quality, .. } = self.video;
        let look = |usable: bool| if usable { PLAIN } else { Look::tinted(GREY) };
        left("Fullscreen", -43.2, 245.5, PLAIN);
        left("Borderless", -67.1, 208.5, look(fullscreen));
        left("Fix", 72.6, 208.5, look(fullscreen && borderless));
        canvas.text("goldFont", "Windowed Resolution", mid, 177.0, 0.8, look(!fullscreen));
        let size = format!("{w}x{h}");
        // Longer ones are squeezed in between the arrows.
        let scale = (SIZE_WIDTH / canvas.assets.text_width("bigFont", &size)).min(0.6);
        canvas.text("bigFont", &size, mid + 0.3, 152.5, scale, look(!fullscreen));
        canvas.text("goldFont", "Texture Quality", mid - 0.3, 119.1, 0.8, PLAIN);
        canvas.text("bigFont", QUALITIES[quality], mid + 0.3, 95.2, 0.75, PLAIN);
    }

    fn draw_advanced(&self, canvas: &mut Canvas) {
        let mid = canvas.width / 2.0;
        canvas.panel("GJ_square01", mid + 0.5, 160.0, (360.0, 260.0), 80.0 / 3.0, PLAIN);
        canvas.text("bigFont", "Advanced Video Options", mid, 274.2, 0.6, PLAIN);
        for (i, (name, ..)) in ADVANCED.into_iter().enumerate() {
            let (x, y) = (mid - 112.0 + 170.4 * (i % 2) as f32, 220.0 - 47.7 * (i / 2) as f32);
            let natural = canvas.assets.text_width("bigFont", name);
            let scale = (107.4 / natural).min(0.5);
            canvas.text("bigFont", name, x + natural * scale / 2.0, y, scale, PLAIN);
        }
        if self.unlocked {
            canvas.text("bigFont", "FPS", mid - 104.0, 90.5, 0.4, PLAIN);
            let dark = Look::tinted([0.0; 3]).opacity(0.39);
            canvas.panel("square02b_001", mid - 104.0, 66.0, (100.0, 30.0), 10.0, dark);
            let text = self.typed.clone().map_or(self.fps.to_string(), |t| t + "_");
            canvas.text("bigFont", &text, mid - 104.0, 66.0, 0.7, PLAIN);
        }
    }
}

const ADVANCED: [(&str, Option<Opt>, &str); 4] = [
    ("Vertical Sync", Some(Opt::VSync), "Draws in step with the screen, so the picture never tears."),
    ("Smooth Fix", Some(Opt::SmoothFix), "Evens out small hiccups. Turn it off if the speed isn't steady."),
    ("Show FPS", Some(Opt::ShowFps), "Shows how many pictures are drawn every second."),
    ("Unlock FPS", Some(Opt::UnlockFps), "Draws as fast as possible. Needs Vertical Sync to be off."),
];

/// Breaks a text into lines no wider than `widest`.
pub fn wrap(assets: &Assets, font: &str, text: &str, widest: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split(' ') {
        if let Some(line) = lines.last_mut()
            && assets.text_width(font, &format!("{line} {word}")) <= widest
        {
            line.push(' ');
            line.push_str(word);
        } else {
            lines.push(word.into());
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_survive_saving_and_odd_files() {
        let mut options = Options::default();
        assert!(options.on(Opt::Percentage) && options.on(Opt::VSync) && !options.on(Opt::UnlockFps));
        options.flip(Opt::UnlockFps);
        options.flip(Opt::Percentage);
        let mut read = Options::default();
        for line in options.write().lines() {
            read.read(line.strip_prefix("set ").unwrap());
        }
        assert_eq!(read, options);
        for odd in ["", "percentage", "percentage 7", "what 1"] {
            read.read(odd);
        }
        assert_eq!(read, options);
    }

    #[test]
    fn every_page_can_be_reached_and_closed() {
        let (profile, rewards) = (Profile::default(), Rewards::new());
        let mut panel = Panel::new(Window::Settings, (569.0, 320.0), &profile, &rewards);
        panel.open(Window::Options, &profile);
        panel.tab(1, &profile);
        let first = panel.page;
        panel.turn(1, &profile);
        assert_eq!(panel.page, first + 1);
        panel.turn(-1, &profile);
        assert_eq!(panel.page, first);
        panel.back(&profile);
        assert_eq!(panel.window, Window::Settings);
        panel.back(&profile);
        panel.update(DROP);
        assert!(panel.gone());
        let list = Panel::new(Window::Achievements, (569.0, 320.0), &profile, &rewards);
        assert_eq!(list.shown().len(), FEATS_PER_PAGE);
        assert!(list.feats.iter().all(|f| !f.done && !f.name.is_empty()));
        assert!(list.feats[0].text.contains("Stereo Madness"));
        assert!(list.feats[2].text.contains("Back On Track"));
    }
}
