//! Buttons, easing curves and colours shared by the screens.

use crate::{
    assets::{Assets, PIXELS_PER_UNIT},
    render::{Canvas, HEIGHT, Look, PLAIN, View},
    rewards::{Item, Unlock, Words},
    settings::{Opt, Window, wrap},
    shop::Spot,
};

pub const PRESS_SCALE: f32 = 0.26;
pub const PRESS_TIME: f32 = 0.3;

/// What pressing a button does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Nothing,
    /// A part of the original that isn't in Tangent yet.
    Locked,
    AskQuit,
    Quit,
    OpenLevels,
    OpenMenu,
    OpenKit,
    OpenShop,
    /// Something in the shop.
    Shop(Spot),
    /// Something was bought or given.
    SaveRewards,
    /// Out of the shop, by its keeper.
    ThrowOut,
    PreviousPage,
    NextPage,
    PlayLevel,
    Resume,
    Retry,
    /// From the very beginning, forgetting any checkpoints.
    RetryAll,
    Practice,
    PlaceCheckpoint,
    RemoveCheckpoint,
    /// Shows or hides the pause menu.
    Peek,
    /// Tells how to get something that is locked.
    Explain(Item),
    /// Opens a page in the browser.
    Link(&'static str),
    /// Something was chosen in the Icon Kit.
    SaveProfile,
    ClosePopup,
    AcceptNotice,
    /// Out of the level, without asking again.
    LeaveLevel,
    OpenPanel(Window),
    /// Goes back from a window of the settings, or closes the panel.
    ClosePanel,
    /// Turns an option on or off.
    Toggle(Opt),
    /// Tells what an option does.
    About(&'static str, &'static str),
    /// Other pages of options or achievements.
    Tab(usize),
    Turn(i32),
    /// Video options, which wait for the last of these.
    Pick(Opt),
    Size(i32),
    Quality(i32),
    ApplyVideo,
    EditFps,
    ApplyFps,
}

/// What a button looks like.
enum Face {
    Sprite(&'static str),
    /// Words on a stretched picture, with the size of the whole button.
    Text { text: &'static str, font: &'static str, scale: f32, back: &'static str, size: (f32, f32) },
    /// A box with or without a tick.
    Check(bool),
    /// Only a place to press; what's there is drawn elsewhere.
    Area(f32, f32),
}

pub struct Button {
    face: Face,
    x: f32,
    pub y: f32,
    scale: f32,
    flip: bool,
    lock: bool,
    pub action: Action,
    held: bool,
    /// Greyed out; pressing it does nothing.
    dim: bool,
    /// Seconds since the press or release began.
    since: f32,
    from: f32,
}

impl Button {
    pub fn new(sprite: &'static str, x: f32, y: f32, scale: f32, action: Action) -> Self {
        Self::with(Face::Sprite(sprite), x, y, scale, action)
    }

    fn with(face: Face, x: f32, y: f32, scale: f32, action: Action) -> Self {
        Self {
            face, x, y, scale, flip: false, lock: action == Action::Locked, action, held: false,
            dim: false, since: PRESS_TIME, from: 0.0,
        }
    }

    /// Golden words on a green button, as in the original's messages.
    pub fn text(text: &'static str, x: f32, y: f32, width: f32, action: Action) -> Self {
        let size = (width, 32.0);
        let face = Face::Text { text, font: "goldFont", scale: 1.0, back: "GJ_button_01", size };
        Self::with(face, x, y, 1.0, action)
    }

    /// A small tab with white words.
    pub fn tab(text: &'static str, x: f32, y: f32, width: f32, on: bool, action: Action) -> Self {
        let back = if on { "GJ_button_01" } else { "GJ_button_04" };
        let face = Face::Text { text, font: "bigFont", scale: 0.45, back, size: (width, 17.0) };
        Self::with(face, x, y, 1.0, action)
    }

    /// Words as wide as `long` on a button of any size.
    pub fn plate(
        text: &'static str, font: &'static str, scale: f32, back: &'static str, x: f32, y: f32,
        size: (f32, f32), action: Action,
    ) -> Self {
        Self::with(Face::Text { text, font, scale, back, size }, x, y, 1.0, action)
    }

    pub fn check(on: bool, x: f32, y: f32, scale: f32, action: Action) -> Self {
        Self::with(Face::Check(on), x, y, scale, action)
    }

    pub fn area(x: f32, y: f32, size: (f32, f32), action: Action) -> Self {
        Self::with(Face::Area(size.0, size.1), x, y, 1.0, action)
    }

    pub fn flipped(mut self) -> Self {
        self.flip = true;
        self
    }

    pub fn dimmed(mut self, dim: bool) -> Self {
        self.dim = dim;
        self
    }

    /// 0 at rest, 1 fully pressed.
    fn pressed(&self) -> f32 {
        let target = if self.held { 1.0 } else { 0.0 };
        self.from + (target - self.from) * bounce_out(self.since / PRESS_TIME)
    }

    /// How much larger than at rest it is right now.
    pub fn swell(&self) -> f32 {
        1.0 + PRESS_SCALE * self.pressed()
    }

    fn set_held(&mut self, held: bool) {
        if held != self.held {
            self.from = self.pressed();
            self.held = held;
            self.since = 0.0;
        }
    }

    /// Back to its usual size at once, as when it does what it's for. Only
    /// when the pointer slides off does it shrink back slowly.
    fn rest(&mut self) {
        (self.held, self.since, self.from) = (false, PRESS_TIME, 0.0);
    }

    pub fn draw(&self, canvas: &mut Canvas, lift: f32) {
        let y = self.y + lift;
        let size = self.scale * self.swell();
        let mut look = Look::scaled(size);
        if self.flip {
            look = look.flip_x();
        }
        if self.dim {
            look.color = GREY;
        }
        match &self.face {
            Face::Sprite(sprite) => canvas.sprite(sprite, self.x, y, look),
            Face::Text { text, font, scale, back, size: (w, h) } => {
                let corner = (h * 0.45).min(13.0) * size;
                canvas.panel(back, self.x, y, (w * size, h * size), corner, PLAIN);
                let left = if *font == "goldFont" { 0.8 * scale } else { 0.0 };
                canvas.text(font, text, self.x - left * size, y + 1.4 + 0.6 * scale, scale * size, PLAIN);
            }
            Face::Check(on) => {
                let name = if *on { "GJ_checkOn_001" } else { "GJ_checkOff_001" };
                canvas.sprite(name, self.x, y, look);
            }
            Face::Area(..) => {}
        }
        if self.lock {
            let (w, h) = self.half(canvas.assets);
            // On round buttons this puts it on the rim.
            let out = 0.72 * self.swell();
            draw_lock(canvas, self.x + w * out, y - h * out, 1.0);
        }
    }

    /// Half its width and height at rest.
    fn half(&self, assets: &Assets) -> (f32, f32) {
        let (w, h) = match &self.face {
            Face::Sprite(sprite) => assets
                .frame(sprite)
                .map_or((0.0, 0.0), |f| (f.w / PIXELS_PER_UNIT, f.h / PIXELS_PER_UNIT)),
            Face::Text { size, .. } => *size,
            Face::Check(_) => (31.0, 31.0),
            Face::Area(w, h) => (*w, *h),
        };
        (w * self.scale / 2.0, h * self.scale / 2.0)
    }

    fn contains(&self, assets: &Assets, x: f32, y: f32) -> bool {
        let (w, h) = self.half(assets);
        !self.dim && (x - self.x).abs() <= w && (y - self.y).abs() <= h
    }
}

/// The small lock on everything that isn't in Tangent yet.
pub fn draw_lock(canvas: &mut Canvas, x: f32, y: f32, opacity: f32) {
    canvas.sprite("GJ_lock_001", x, y, Look::scaled(0.5).opacity(opacity));
}

/// A volume slider like the ones in the original's pause menu.
pub struct Slider {
    pub x: f32,
    pub y: f32,
    pub value: f32,
    held: bool,
    /// How much larger than in the pause menu.
    size: f32,
}

impl Slider {
    const SCALE: f32 = 0.72;
    /// How far the knob travels, how far left of the middle the filled part
    /// starts, and half the size of the knob.
    const WIDTH: f32 = 134.0;
    const START: f32 = 74.0;
    const KNOB: f32 = 8.5;

    pub fn new(x: f32, y: f32, value: f32) -> Self {
        Self { x, y, value, held: false, size: 1.0 }
    }

    pub fn sized(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    fn set(&mut self, x: f32) {
        self.value = ((x - self.x) / (Self::WIDTH * self.size) + 0.5).clamp(0.0, 1.0);
    }

    pub fn press(&mut self, x: f32, y: f32) -> bool {
        self.held = (x - self.x).abs() <= (Self::WIDTH / 2.0 + Self::KNOB) * self.size
            && (y - self.y).abs() <= Self::KNOB * 1.3 * self.size;
        if self.held {
            self.set(x);
        }
        self.held
    }

    /// Returns whether the value may have changed.
    pub fn drag(&mut self, x: f32) -> bool {
        if self.held {
            self.set(x);
        }
        self.held
    }

    pub fn release(&mut self) -> bool {
        std::mem::take(&mut self.held)
    }

    pub fn draw(&self, canvas: &mut Canvas) {
        let size = self.size;
        let left = self.x - Self::START * size;
        let knob_x = self.x + Self::WIDTH * size * (self.value - 0.5);
        canvas.tile("sliderBar", left, self.y - 2.9 * size, knob_x - left, 5.8 * size, PLAIN);
        canvas.sprite("slidergroove", self.x, self.y, Look::scaled(Self::SCALE * size));
        let knob = if self.held { "sliderthumbsel" } else { "sliderthumb" };
        canvas.sprite(knob, knob_x, self.y, Look::scaled(Self::SCALE * 0.92 * size));
    }
}

enum Style {
    Message,
    /// Brown, shown on the first start.
    Notice,
    /// About something locked, with the name of what unlocks it.
    Unlock(Item, String),
}

/// A message in the middle of the screen, over everything else.
pub struct Popup {
    title: String,
    /// Lines made of coloured parts; for unlocks, single words.
    lines: Vec<Words>,
    pub buttons: Buttons,
    style: Style,
    since: f32,
}

const WHITE: [f32; 3] = [1.0; 3];
/// What can't be used at the moment.
pub const GREY: [f32; 3] = [0.59; 3];
const LINK: [f32; 3] = rgb(96, 171, 239);
const RED: [f32; 3] = rgb(255, 90, 90);

pub const TERMS: &str = "https://www.robtopgames.com/tos";
pub const PRIVACY: &str = "https://www.robtopgames.com/privacy";
pub const LICENSE: &str = "https://github.com/ArthurSimin/tangent/blob/main/LICENSE";

impl Popup {
    /// How long it takes to grow to full size.
    const OPEN: f32 = 0.5;

    fn new(
        view: View, title: &str, lines: Vec<Vec<(&str, [f32; 3])>>, style: Style, buttons: Vec<Button>,
    ) -> Self {
        let mut buttons = Buttons { list: buttons, ..Buttons::default() };
        for button in &mut buttons.list {
            button.y += (view.1 - HEIGHT) / 2.0;
        }
        let own = |line: Vec<(&str, _)>| line.into_iter().map(|(t, c)| (t.to_owned(), c)).collect();
        let lines = lines.into_iter().map(own).collect();
        Self { title: title.into(), lines, buttons, style, since: 0.0 }
    }

    /// How to get something that is still locked.
    pub fn unlock(view: View, item: Item, unlock: &Unlock) -> Self {
        let ok = Button::text("OK", view.0 / 2.0, 69.5, 56.0, Action::ClosePopup);
        let style = Style::Unlock(item, unlock.name.clone());
        Self { lines: unlock.explain(item), ..Self::new(view, &item.title(), vec![], style, vec![ok]) }
    }

    pub fn quit(view: View) -> Self {
        let mid = view.0 / 2.0;
        let line = vec![("Are you sure you want to ", WHITE), ("quit", RED), ("?", WHITE)];
        Self::new(view, "Quit Game", vec![line], Style::Message, vec![
            Button::text("Cancel", mid - 39.6, 120.0, 107.0, Action::ClosePopup),
            Button::text("Yes", mid + 60.4, 120.0, 65.0, Action::Quit),
        ])
    }

    pub fn locked(view: View) -> Self {
        let lines = vec![
            vec![("This part of ", WHITE), ("Geometry Dash", LINK), (" isn't", WHITE)],
            vec![("in Tangent yet.", WHITE)],
        ];
        let ok = Button::text("OK", view.0 / 2.0, 120.0, 56.0, Action::ClosePopup);
        Self::new(view, "Not Ready Yet", lines, Style::Message, vec![ok])
    }

    /// What an option does.
    pub fn about(assets: &Assets, view: View, name: &str, text: &str) -> Self {
        let lines = wrap(assets, "chatFont", text, 260.0);
        let lines = lines.iter().map(|l| vec![(l.as_str(), WHITE)]).collect();
        let ok = Button::text("OK", view.0 / 2.0, 120.0, 56.0, Action::ClosePopup);
        Self::new(view, &name.replace('\n', " "), lines, Style::Message, vec![ok])
    }

    /// With the confirmation for leaving a level switched on.
    pub fn leave(view: View) -> Self {
        let mid = view.0 / 2.0;
        let line = vec![("Are you sure you want to ", WHITE), ("exit", RED), ("?", WHITE)];
        Self::new(view, "Exit Level", vec![line], Style::Message, vec![
            Button::text("Cancel", mid - 39.6, 120.0, 107.0, Action::ClosePopup),
            Button::text("Exit", mid + 60.4, 120.0, 73.0, Action::LeaveLevel),
        ])
    }

    /// Shown once, on the first start.
    pub fn notice(view: View) -> Self {
        let mid = view.0 / 2.0;
        let lines = vec![
            vec![("By tapping \"OK\", you accept", WHITE)],
            vec![("Geometry Dash's ", WHITE), ("Terms of Use", LINK)],
            vec![("and confirm that you have", WHITE)],
            vec![("read its ", WHITE), ("Privacy Policy", LINK), (".", WHITE)],
            vec![("Tangent is under the ", WHITE), ("MIT License", LINK), (".", WHITE)],
        ];
        let row = |i: usize| Self::NOTICE_TOP - Self::NOTICE_LINE * i as f32;
        Self::new(view, "Notice", lines, Style::Notice, vec![
            Button::area(mid + 78.0, row(1), (130.0, 18.0), Action::Link(TERMS)),
            Button::area(mid + 40.0, row(3), (140.0, 18.0), Action::Link(PRIVACY)),
            Button::area(mid + 86.0, row(4), (118.0, 18.0), Action::Link(LICENSE)),
            Button::text("OK", mid, 69.5, 56.0, Action::AcceptNotice),
        ])
    }

    const NOTICE_TOP: f32 = 201.0;
    const NOTICE_LINE: f32 = 21.0;

    pub fn is_notice(&self) -> bool {
        matches!(self.style, Style::Notice)
    }

    pub fn update(&mut self, dt: f32) {
        self.since += dt;
        self.buttons.update(dt);
    }

    pub fn draw(&self, canvas: &mut Canvas) {
        let grown = elastic_out(self.since / Self::OPEN, 0.6);
        let opacity = (self.since / 0.14).min(1.0);
        canvas.fill([0.0; 3], opacity * if self.is_notice() { 0.55 } else { 0.5 });
        canvas.zoom = (grown, canvas.width / 2.0, canvas.height / 2.0);
        canvas.stick(1.0);
        let mid = canvas.width / 2.0;
        if let Style::Unlock(item, name) = &self.style {
            self.draw_unlock(canvas, *item, name);
            canvas.stick(0.0);
            self.buttons.draw(canvas);
            canvas.zoom = (1.0, 0.0, 0.0);
            return;
        }
        if self.is_notice() {
            canvas.panel("GJ_square01", mid, 158.0, (358.0, 236.0), 80.0 / 3.0, PLAIN);
            canvas.text("goldFont", &self.title, mid, 257.0, 0.85, PLAIN);
            let dark = Look::tinted([0.0; 3]).opacity(0.24);
            canvas.panel("square02b_001", mid, 159.0, (328.0, 120.0), 80.0 / 3.0, dark);
        } else {
            canvas.panel("square01_001", mid, 160.0, (300.0, 140.0), 80.0 / 3.0, PLAIN);
            canvas.text("goldFont", &self.title, mid, 201.0, 0.9, PLAIN);
        }
        let (font, scale, step) =
            if self.is_notice() { ("bigFont", 0.5, Self::NOTICE_LINE) } else { ("chatFont", 1.0, 19.0) };
        let middle = 164.0 + (self.lines.len() - 1) as f32 * step / 2.0;
        let top = if self.is_notice() { Self::NOTICE_TOP } else { middle };
        for (i, line) in self.lines.iter().enumerate() {
            let widths: Vec<f32> = line
                .iter()
                .map(|(text, _)| canvas.assets.text_width(font, text) * scale)
                .collect();
            let mut x = mid - widths.iter().sum::<f32>() / 2.0;
            for ((text, color), width) in line.iter().zip(widths) {
                let y = top - step * i as f32;
                canvas.text(font, text, x + width / 2.0, y, scale, Look::tinted(*color));
                x += width;
            }
        }
        canvas.stick(0.0);
        self.buttons.draw(canvas);
        canvas.zoom = (1.0, 0.0, 0.0);
    }
}

impl Popup {
    fn draw_unlock(&self, canvas: &mut Canvas, item: Item, name: &str) {
        let mid = canvas.width / 2.0;
        canvas.panel("GJ_square01", mid, 159.8, (300.0, 230.0), 80.0 / 3.0, PLAIN);
        canvas.text("goldFont", &self.title, mid, 258.7, 0.81, PLAIN);
        item.draw(canvas, mid, 216.0, Look::scaled(1.24));
        let dark = Look::tinted([0.0; 3]).opacity(0.24);
        canvas.panel("square02b_001", mid, 138.0, (260.0, 90.0), 80.0 / 3.0, dark);
        canvas.text("goldFont", name, mid, 167.7, 0.56, PLAIN);
        const SCALE: f32 = 0.395;
        const WIDEST: f32 = 242.0;
        const STEP: f32 = 17.0;
        let space = canvas.assets.text_width("bigFont", " ") * SCALE;
        let long = |canvas: &Canvas, word: &Words| -> f32 {
            word.iter().map(|(t, _)| canvas.assets.text_width("bigFont", t) * SCALE).sum()
        };
        let mut lines: Vec<(f32, Vec<&Words>)> = Vec::new();
        for word in &self.lines {
            let width = long(canvas, word);
            match lines.last_mut() {
                Some((so_far, words)) if *so_far + space + width <= WIDEST => {
                    *so_far += space + width;
                    words.push(word);
                }
                _ => lines.push((width, vec![word])),
            }
        }
        let top = 129.5 + (lines.len() as f32 - 1.0) * STEP / 2.0;
        for (i, (width, words)) in lines.iter().enumerate() {
            let mut x = mid - width / 2.0;
            for word in words {
                for (text, color) in *word {
                    let width = canvas.assets.text_width("bigFont", text) * SCALE;
                    let y = top - STEP * i as f32;
                    canvas.text("bigFont", text, x + width / 2.0, y, SCALE, Look::tinted(*color));
                    x += width;
                }
                x += space;
            }
        }
    }
}

/// A screen's buttons, plus which one the pointer went down on.
#[derive(Default)]
pub struct Buttons {
    pub list: Vec<Button>,
    active: Option<usize>,
    /// How far above their places they are drawn.
    pub lift: f32,
}

impl Buttons {
    pub fn update(&mut self, dt: f32) {
        for b in &mut self.list {
            b.since += dt;
        }
    }

    fn at(&self, assets: &Assets, x: f32, y: f32) -> Option<usize> {
        self.list.iter().rposition(|b| b.contains(assets, x, y))
    }

    /// Returns whether a button was hit.
    pub fn press(&mut self, assets: &Assets, x: f32, y: f32) -> bool {
        self.active = self.at(assets, x, y);
        if let Some(i) = self.active {
            self.list[i].set_held(true);
        }
        self.active.is_some()
    }

    pub fn drag(&mut self, assets: &Assets, x: f32, y: f32) {
        if let Some(i) = self.active {
            let over = self.at(assets, x, y) == Some(i);
            self.list[i].set_held(over);
        }
    }

    /// Lets go without doing anything.
    pub fn cancel(&mut self) {
        if let Some(i) = self.active.take() {
            self.list[i].set_held(false);
        }
    }

    pub fn release(&mut self) -> Action {
        let Some(i) = self.active.take() else { return Action::Nothing };
        let fire = self.list[i].held;
        if fire {
            self.list[i].rest();
            self.list[i].action
        } else {
            Action::Nothing
        }
    }

    pub fn draw(&self, canvas: &mut Canvas) {
        for b in &self.list {
            b.draw(canvas, self.lift);
        }
    }
}

/// The green board on chains that results, settings and lists are shown on.
/// `up` is how far above its place it hangs.
pub fn draw_board_back(canvas: &mut Canvas, up: f32, top: f32, bottom: f32, opacity: f32) {
    let mid = canvas.width / 2.0;
    let dark = Look::tinted([0.0; 3]).opacity(opacity);
    canvas.stretch("square02b_001", mid - BOARD, bottom + up, BOARD * 2.0, top - bottom, dark);
}

/// What the board hangs from.
pub fn draw_chains(canvas: &mut Canvas, up: f32, top: f32) {
    for side in [-1.0, 1.0] {
        let x = canvas.width / 2.0 + side * 156.0;
        canvas.sprite("chain_01_001", x, top + 43.5 + up, PLAIN.opacity(0.7));
    }
}

pub fn draw_board_front(canvas: &mut Canvas, up: f32, top: f32, bottom: f32) {
    let mid = canvas.width / 2.0;
    for side in [-1.0, 1.0] {
        let look = Look { scale: (-side, (top - bottom - 30.0) / 64.0), ..PLAIN };
        canvas.sprite("GJ_table_side_001", mid + side * BOARD, (top + bottom) / 2.0 + up, look);
    }
    canvas.sprite("GJ_table_top_001", mid, top + up, PLAIN);
    canvas.sprite("GJ_table_bottom_001", mid, bottom + up, PLAIN);
}

/// Half of its width.
const BOARD: f32 = 183.0;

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
    ground(canvas, top, scroll, color.map(|c| c * GROUND_SHADE), [1.0; 3], false);
}

/// The floor in a level, or with `flip` the same thing as a ceiling.
pub fn ground(
    canvas: &mut Canvas, top: f32, scroll: f32, color: [f32; 3], line: [f32; 3], flip: bool,
) {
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
    let line = Look { additive: true, ..Look::tinted(line) };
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
