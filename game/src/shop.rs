//! The shop: things to buy with the orbs earned in levels, and its keeper,
//! who doesn't like to be poked.

use crate::{
    assets::Assets,
    particles::{Emitter, Wave},
    profile::{Kind::*, Palette},
    render::{Canvas, HEIGHT, Look, PLAIN, View},
    rewards::{Item, Item::*, Rewards},
    runner::Random,
    ui::{Action, Button, Buttons, bounce_out, elastic_out, rgb},
};
use std::collections::VecDeque;

/// What is for sale, a page at a time, and for how many orbs.
pub const GOODS: [(Item, u32); 42] = [
    (Icon(Cube, 79), 500), (Icon(Cube, 77), 1000), (Icon(Cube, 86), 1000), (Icon(Cube, 73), 1000),
    (Icon(Cube, 102), 1000), (Icon(Cube, 107), 1000), (Icon(Ship, 27), 2000), (Icon(Ufo, 25), 2000),
    (Icon(Ufo, 23), 2500), (Icon(Ball, 20), 1000), (Icon(Ball, 19), 1500), (Icon(Wave, 21), 500),
    (Icon(Spider, 2), 2000), (Icon(Robot, 12), 3000), (Death(8), 7000), (Death(11), 7000),
    (Main(75), 1000), (Main(86), 1000), (Second(65), 1000), (Trail(5), 4000),
    (Trail(6), 4000), (Icon(Cube, 140), 3000), (Icon(Cube, 109), 4000), (Icon(Cube, 113), 4000),
    (Icon(Ball, 40), 4000), (Icon(Wave, 35), 4000), (Main(56), 1000), (Second(41), 1000),
    (Icon(Cube, 162), 3000), (Icon(Ufo, 40), 3500), (Main(66), 1500), (Second(91), 2000),
    (Icon(Swing, 7), 5000), (Main(83), 2500), (Icon(Robot, 33), 3500), (Icon(Spider, 18), 4000),
    (Icon(Ball, 57), 3000), (Second(80), 2500), (Icon(Wave, 38), 5000), (Icon(Cube, 191), 3000),
    (Main(93), 1500), (Second(97), 2000),
];
const PER_PAGE: usize = 8;
const PAGES: i32 = GOODS.len().div_ceil(PER_PAGE) as i32;

/// What the keeper was asked to pass on.
pub const GIFT: Item = Icon(Cube, 154);

pub fn price(item: Item) -> u32 {
    GOODS.iter().find(|g| g.0 == item).map_or(0, |g| g.1)
}

/// How long the shop takes to drop in front of the Icon Kit, and to lift off it.
const ARRIVE: f32 = 0.5;
const LEAVE: f32 = 0.3;
/// A page turned with an arrow, and one let go after a swipe.
const TURN_TIME: f32 = 0.576;
const SWIPE_TIME: f32 = 0.288;
const TURN_PERIOD: f32 = 0.5;
/// How far a press moves before it swipes, and a swipe before it turns the page.
const SWIPE_START: f32 = 40.0;
const SWIPE_FAR: f32 = 25.0;
/// The dots look at the page this often.
const DOT_TIME: f32 = 0.1;
/// Windows grow like this.
const OPEN: f32 = 0.5;
/// The orbs go down a tenth at a time, this many times a second.
const COUNT_RATE: f32 = 30.0;
const COUNT_WAIT: f32 = 1.0 / 60.0;

const WHITE: [f32; 3] = [1.0; 3];
const GREEN: [f32; 3] = rgb(64, 227, 72);
const BLUE: [f32; 3] = rgb(96, 171, 239);
const LIGHT_BLUE: [f32; 3] = rgb(50, 200, 255);
const ORANGE: [f32; 3] = rgb(255, 165, 75);
const YELLOW: [f32; 3] = rgb(255, 255, 0);
const RED: [f32; 3] = rgb(255, 90, 90);
/// The gift window's own colour, which hides parts of the light in the chest.
const WINDOW: [f32; 3] = rgb(51, 68, 153);

const FOR_SALE: Palette =
    Palette { primary: WHITE, secondary: rgb(0, 255, 255), glow: None, details: true };
const SOLD: Palette = Palette { primary: [0.0; 3], secondary: [0.0; 3], glow: None, details: false };

/// The parts of the shop that can be pressed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    Page(i32),
    Keeper,
    Good(usize),
    Cancel,
    Buy,
    Claim,
}

/// Something to be heard; the shop itself makes no noise.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    Sound(&'static str, f32),
    Music(Option<&'static str>),
}

/// The keeper's movements: their names in the game's file, seconds per
/// picture, how long they last, and how often he does them out of a hundred.
/// The last one is for when he is poked.
pub const MOVES: [(&str, f32, f32, usize); 5] = [
    ("idle00", 0.08, 83.0 / 60.0, 58),
    ("idle01", 0.08, 83.0 / 60.0, 6),
    ("idle02", 0.08, 83.0 / 60.0, 27),
    ("idle03", 0.1, 182.0 / 60.0, 9),
    ("react01", 0.0778, 62.0 / 60.0, 0),
];
const REACT: usize = 4;
const GRUNTS: [&str; 3] = ["grunt01.ogg", "grunt02.ogg", "grunt03.ogg"];

/// One message. In the text, `[letter...]` colours what is inside.
struct Line {
    /// Number of the picture next to it.
    face: u32,
    purple: bool,
    text: &'static str,
}

const fn says(face: u32, text: &'static str) -> Line {
    Line { face, purple: false, text }
}

const fn warns(face: u32, text: &'static str) -> Line {
    Line { face, purple: true, text }
}

/// Who speaks for the last time before the shop closes.
const STRANGER: u32 = 33;

/// What poking him leads to, one after the other.
const PATIENCE: [&[Line]; 10] = [
    &[says(29, "What do you want?")],
    &[says(6, "Can you stop?")],
    &[says(30, "Stop with the poking!")],
    &[says(31, "You are getting on my nerves.")],
    &[says(30, "I'm warning you!")],
    &[
        warns(32, "[gSome things are better left alone]."),
        warns(34, "Oh no... Not again."),
        warns(36, "Just... just [rSTOP] tapping and it will be fine!"),
    ],
    &[says(34, "It's best if you stop doing that.")],
    &[says(35, "...")],
    &[warns(32, "[gI feel, strange...]")],
    &[
        warns(STRANGER, "[rYou dare touch a god?]"),
        warns(STRANGER, "[rYou will regret your actions here today.]"),
        warns(STRANGER, "[rI have big things planned\nfor you ][b{}]."),
        warns(STRANGER, "[rNow... BEGONE!]"),
    ],
];
/// The first message with the other music.
const DANGER: usize = 5;
/// After this one he takes a little longer again.
const PAUSE: usize = 8;

const WELCOME: [Line; 5] = [
    says(5, "Hey, Welcome back!"),
    says(29, "Sorry, I think I fell asleep earlier. Did I\nmiss something?"),
    says(5, "[bOh yea!] Someone left this [gpackage]\nhere for you."),
    says(29, "Who is [rZolguroth]?"),
    says(34, "[bI really need to get that thing\nchecked...]"),
];
const HELP: [Line; 1] = [says(29, "Can I help you?")];

/// What he says when there aren't enough orbs, in turn.
const REFUSALS: [[Line; 1]; 3] = [
    [says(5, "You cannot [gafford] that [bitem].")],
    [says(5, "[gCollect] more [bMana Orbs].")],
    [says(5, "You [odo not] have enough [bMana Orbs].")],
];

/// Letters with their colours, line by line.
fn letters(text: &str) -> Vec<Vec<(char, [f32; 3])>> {
    let (mut lines, mut color) = (vec![Vec::new()], WHITE);
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '[' => {
                color = match chars.next() {
                    Some('g') => GREEN,
                    Some('b') => BLUE,
                    Some('o') => ORANGE,
                    Some('r') => RED,
                    _ => WHITE,
                }
            }
            ']' => color = WHITE,
            '\n' => lines.push(Vec::new()),
            _ => lines.last_mut().into_iter().for_each(|l| l.push((c, color))),
        }
    }
    lines
}

/// What happens after the last message.
#[derive(Clone, Copy, PartialEq)]
enum After {
    Nothing,
    Gift,
    Out,
}

/// The box with messages, over everything else.
struct Talk {
    lines: VecDeque<(&'static Line, String)>,
    after: After,
    /// Seconds since the box appeared, and since this message did.
    open: f32,
    since: f32,
}

impl Talk {
    /// Seconds between letters, how long each takes to appear, and the same
    /// for the mark at the bottom.
    const LETTER: f32 = 0.0197;
    const APPEAR: f32 = 0.2;
    const MARK: f32 = 0.5;

    fn new(lines: &'static [Line], player: &str, after: After) -> Self {
        let player = if player.is_empty() { "Player" } else { player };
        let lines = lines.iter().map(|l| (l, l.text.replace("{}", player))).collect();
        Self { lines, after, open: 0.0, since: 0.0 }
    }

    /// When the whole message can be read.
    fn written(&self) -> f32 {
        let count = self.lines.front().map_or(0, |l| letters(&l.1).iter().map(Vec::len).sum());
        count.saturating_sub(1) as f32 * Self::LETTER + Self::APPEAR
    }

    /// Shows the rest of the message, or the next. Returns whether that was all.
    fn tap(&mut self) -> bool {
        if self.since < self.written() {
            self.since = self.written();
            return false;
        }
        self.lines.pop_front();
        self.since = 0.0;
        self.lines.is_empty()
    }

    fn draw(&self, canvas: &mut Canvas) {
        let Some((line, text)) = self.lines.front() else { return };
        canvas.fill([0.0; 3], (self.open / 0.14).min(1.0) * 150.0 / 255.0);
        let grown = 0.1 + 0.9 * elastic_out(self.open / OPEN, 0.6);
        canvas.zoom = (grown, canvas.width / 2.0, canvas.height / 2.0);
        canvas.stick(1.0);
        let (mid, y) = (canvas.width / 2.0, HEIGHT / 2.0);
        let back = if line.purple { "GJ_square04" } else { "GJ_square02" };
        canvas.panel(back, mid, y, (380.0, 100.0), 80.0 / 3.0, PLAIN);
        let dark = Look::tinted([0.0; 3]).opacity(50.0 / 255.0);
        canvas.panel("square02b_001", mid + 40.0, y, (280.0, 80.0), 80.0 / 3.0, dark);
        canvas.sprite(&format!("dialogIcon_{:03}", line.face), mid - 143.0, y, PLAIN);
        let name = if line.face == STRANGER { "Zolguroth" } else { "The Shopkeeper" };
        let half = canvas.assets.text_width("bigFont", name) / 4.0;
        canvas.text("bigFont", name, mid - 92.0 + half, y + 27.0, 0.5, PLAIN);
        let lines = letters(text);
        let (mut at, top) = (0, y - 8.3 + 10.0 * (lines.len() - 1) as f32);
        for (i, line) in lines.iter().enumerate() {
            let text: String = line.iter().map(|l| l.0).collect();
            let (glyphs, width) = canvas.assets.layout("chatFont", &text);
            let mut glyphs = glyphs.into_iter();
            for (c, color) in line {
                let shown = (self.since - at as f32 * Self::LETTER) / Self::APPEAR;
                at += 1;
                // Spaces have no picture.
                if *c == ' ' && canvas.assets.layout("chatFont", " ").0.is_empty() {
                    continue;
                }
                let Some((frame, x, dy)) = glyphs.next() else { break };
                let look = Look::tinted(*color).opacity(shown.clamp(0.0, 1.0));
                canvas.frame(frame, mid - 92.0 + width / 2.0 + x, top - 20.0 * i as f32 + dy, look);
            }
        }
        let mark = if self.lines.len() > 1 { "GJ_chatBtn_01_001" } else { "GJ_chatBtn_02_001" };
        let shown = ((self.since - self.written()) / Self::MARK).clamp(0.0, 1.0);
        canvas.sprite(mark, mid, y - 50.0, PLAIN.opacity(shown));
        canvas.stick(0.0);
        canvas.zoom = (1.0, 0.0, 0.0);
    }
}

/// How much poking the keeper has had.
#[derive(Default)]
struct Mood {
    pokes: u32,
    said: usize,
    grunts: usize,
}

#[derive(Debug, PartialEq)]
enum Reply {
    Grunt(&'static str),
    Say(usize),
}

impl Mood {
    /// Pokes he puts up with before he says something.
    const LIMIT: u32 = 5;

    fn poke(&mut self) -> Reply {
        if self.pokes < Self::LIMIT {
            self.pokes += 1;
            self.grunts += 1;
            return Reply::Grunt(GRUNTS[(self.grunts - 1) % GRUNTS.len()]);
        }
        self.said += 1;
        self.pokes = if self.said == PAUSE + 1 { 0 } else { 2 };
        Reply::Say(self.said - 1)
    }
}

/// The question before buying something.
struct Offer {
    good: usize,
    since: f32,
    buttons: Buttons,
}

/// The chest with the gift. Its times are in steps of a sixtieth of a second,
/// as they were measured.
struct Gift {
    since: f32,
    /// Units per step the icon flies out with.
    speed: (f32, f32),
    at: (f32, f32),
    tilt: f32,
    /// Where it was when it turned toward the corner.
    left: Option<(f32, f32)>,
    burst: Emitter,
    glow: Emitter,
    waves: Vec<Wave>,
    buttons: Buttons,
}

impl Gift {
    const LAND: f32 = 22.0;
    const CRACK: f32 = 103.0;
    const SPRING: f32 = 122.0;
    const HOME: f32 = 212.0;
    const GONE: f32 = 257.0;
    const CLAIM: f32 = 214.0;
    const CHEST: f32 = 140.0;

    fn new(assets: &Assets, (width, height): View, random: &mut Random) -> Result<Self, String> {
        let mid = width / 2.0;
        let light = rgb(0, 255, 255);
        let side = if random.below(2) == 0 { -1.0 } else { 1.0 };
        let y = 50.0 + (height - HEIGHT) / 2.0;
        let mut buttons = Buttons::default();
        buttons.list = vec![Button::area(mid, y, (53.5, 53.0), Action::Shop(Spot::Claim))];
        Ok(Self {
            since: 0.0,
            speed: (side * (1.4 + random.unit() * 3.6), 10.2),
            at: (mid, Self::CHEST),
            tilt: (random.unit() * 2.0 - 1.0) * 15.0,
            left: None,
            burst: Emitter::load(assets.dir(), "chestOpen", WHITE)?,
            glow: Emitter::load(assets.dir(), "chestOpened", light)?,
            waves: Vec::new(),
            buttons,
        })
    }

    fn update(&mut self, dt: f32, width: f32, random: &mut Random, cues: &mut Vec<Cue>) {
        let (before, now) = (self.since, self.since + dt * 60.0);
        self.since = now;
        self.buttons.update(dt);
        let passed = |time: f32| before < time && now >= time;
        for (time, sound) in [
            (Self::LAND, "chestLand.ogg"),
            (Self::CRACK, "chestOpen01.ogg"),
            (Self::SPRING, "reward01.ogg"),
        ] {
            if passed(time) {
                cues.push(Cue::Sound(sound, 1.0));
            }
        }
        let mid = width / 2.0;
        if passed(Self::CRACK) {
            self.glow.run(true);
        }
        if passed(Self::SPRING) {
            self.burst.burst();
            self.waves.push(Wave { x: mid, y: Self::CHEST, to: 105.0, time: 0.3, ..Wave::default() });
        }
        self.glow.update(dt, mid, Self::CHEST + 8.0, random);
        self.burst.update(dt, mid, Self::CHEST, random);
        self.waves.retain_mut(|w| w.update(dt));
        if now < Self::SPRING {
            return;
        }
        if now >= Self::HOME {
            let from = *self.left.get_or_insert(self.at);
            let t = ((now - Self::HOME) / (Self::GONE - Self::HOME)).min(1.0).powf(1.75);
            let to = (width + 34.0, 347.0);
            self.at = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            return;
        }
        // Falls, and bounces off the edges of the screen.
        let steps = dt * 60.0;
        self.speed.1 -= 0.4 * steps;
        self.at = (self.at.0 + self.speed.0 * steps, self.at.1 + self.speed.1 * steps);
        if self.at.1 < 15.0 && self.speed.1 < 0.0 {
            self.speed.1 *= -0.7;
        }
        if (self.at.0 < 15.0 && self.speed.0 < 0.0) || (self.at.0 > width - 15.0 && self.speed.0 > 0.0) {
            self.speed.0 *= -0.9;
        }
    }

    /// How far above the ground the chest is.
    fn height(&self) -> f32 {
        320.0 * (1.0 - bounce_out((self.since - 1.0) / 60.0))
    }

    fn draw(&self, canvas: &mut Canvas) {
        let t = self.since;
        let mid = canvas.width / 2.0;
        let shown = (t / 15.0).min(1.0);
        canvas.fill([0.0; 3], shown * 0.63);
        canvas.stick(1.0);
        canvas.panel("GJ_square02", mid, 160.0, (340.0, 220.0), 80.0 / 3.0, PLAIN.opacity(shown));
        let light = |scale: f32, rotation: f32, color| {
            Look { scale: (scale, scale), rotation, color, additive: true, ..PLAIN }
        };
        let up = self.height();
        let near = 1.0 - (up / 320.0).min(1.0);
        let shadow = Look::scaled(0.95 + up * 0.00328).opacity(near.min(0.8) / 0.8 * 90.0 / 255.0);
        canvas.sprite("chest_shadow_001", mid, 92.0, shadow);
        // Trembles a little before it opens.
        let shaking = (75.0..Self::CRACK - 5.0).contains(&t) && (t / 4.0) as i32 % 2 == 0;
        let (x, y) = (mid - if shaking { 1.33 } else { 0.0 }, Self::CHEST + up);
        if t < Self::CRACK {
            canvas.sprite("chest_02_02_001", x, y, PLAIN);
        } else if t < Self::SPRING - 1.0 {
            canvas.sprite("chest_02_03_back_001", x, y, PLAIN);
            canvas.sprite("chest_03_03_glow_001", x, y, light(1.0, 0.0, WHITE));
            let narrow = Look { scale: (0.8, 1.0), ..light(1.0, 0.0, WHITE) };
            canvas.sprite("chest_03_03_glow_001", x, y, narrow);
            self.glow.draw(canvas, 0.0, 0.0, true);
            canvas.sprite("chest_02_03_001", x, y, PLAIN);
        } else {
            let open = t - Self::SPRING;
            canvas.sprite("chest_02_04_back_001", x, y, PLAIN);
            let pulse = 0.85 + 0.15 * (open * std::f32::consts::TAU / 130.0).cos();
            canvas.sprite("chest_03_04_glow_001", x, y, light(1.0, 0.0, WHITE).opacity(pulse));
            canvas.sprite("shineBurst_001", x, y - 5.0, light(4.0, -2.703 * open, rgb(0, 200, 255)));
            canvas.sprite("shineBurst_001", x, y - 5.0, light(3.5, 2.645 * open, rgb(0, 100, 255)));
            self.glow.draw(canvas, 0.0, 0.0, true);
            // The light only shows above the chest.
            canvas.sprite("chest_glow_bg_001", x, y, Look::tinted(WINDOW));
            canvas.sprite("chest_glow_bg_001", x, y, Look::tinted(WINDOW));
            let cover = Look { scale: (5.2, 2.2), ..Look::tinted(WINDOW) };
            canvas.sprite("whiteSquare60_001", x, y - 52.0, cover);
            canvas.sprite("chest_shadow_001", x, 92.0, Look::scaled(0.95).opacity(90.0 / 255.0));
            canvas.sprite("chest_02_04_001", x, y, PLAIN);
        }
        for (side, flip) in [(-1.0, 1.0), (1.0, -1.0)] {
            for (y, over) in [(75.0, 1.0), (245.0, -1.0)] {
                let look = Look { scale: (flip, over), ..PLAIN }.opacity(shown);
                canvas.sprite("rewardCorner_001", mid + side * 145.0, y, look);
            }
        }
        for wave in &self.waves {
            wave.draw(canvas, 0.0, 0.0);
        }
        self.burst.draw(canvas, 0.0, 0.0, true);
        if (Self::SPRING..Self::GONE).contains(&t) {
            let turned = (t - Self::SPRING) * 1.5;
            canvas.sprite("shineBurst_001", self.at.0, self.at.1, light(2.0, turned, WHITE));
            canvas.sprite("shineBurst_001", self.at.0, self.at.1, light(1.6, -turned, WHITE));
            let look = Look { rotation: self.tilt, ..Look::scaled(1.2) };
            GIFT.draw(canvas, self.at.0, self.at.1, look);
        }
        let landed = ((t - Self::GONE + 2.0) / 18.0).clamp(0.0, 1.0);
        if landed > 0.0 {
            let size = 1.2 * (1.0 + 2.0 * (1.0 - landed.sqrt()));
            GIFT.draw(canvas, mid, 228.0, Look::scaled(size).opacity(landed));
        }
        let look = Look::scaled(self.buttons.list[0].swell());
        let claim = ((t - Self::CLAIM) / 60.0).clamp(0.0, 1.0);
        canvas.sprite("GJ_rewardBtn_001", mid, 50.0, look.opacity(claim));
        canvas.stick(0.0);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Swipe {
    Nothing,
    /// Where the press began.
    Pressed(f32),
    /// Where the swipe began, and the position of the pages then.
    Moving(f32, f32),
}

pub struct Shop {
    buttons: Buttons,
    view: View,
    time: f32,
    /// Orbs earned so far, and how many the counter goes down from.
    earned: u32,
    counted: (u32, f32),
    /// Position in pages, as in the level selector.
    position: f32,
    from: f32,
    page: i32,
    turned: f32,
    turn_time: f32,
    swipe: Swipe,
    /// The page whose dot is lit, and since when.
    dot: (i32, f32),
    /// Seconds since it began to leave.
    leaving: Option<f32>,
    /// What the keeper is doing, and for how long.
    moving: (usize, f32),
    mood: Mood,
    refused: usize,
    offer: Option<Offer>,
    talk: Option<Talk>,
    /// The gift was just given; its chest comes next.
    given: bool,
    gift: Option<Gift>,
    sparkle: Option<Emitter>,
    random: Random,
    pub cues: Vec<Cue>,
}

/// Places in the list of buttons.
const PLUSHIES: usize = 0;
const KEEPER: usize = 1;
const FIRST_GOOD: usize = 5;

impl Shop {
    pub fn new(assets: &Assets, view: View, earned: u32, seed: u32) -> Self {
        let sparkle = Emitter::load(assets.dir(), "glitterEffect", rgb(0, 200, 255));
        let mut sparkle = sparkle.map(|e| e.area(12.0, 10.0).size(2.5, 1.0)).ok();
        sparkle.iter_mut().for_each(|e| e.run(true));
        let mut this = Self {
            buttons: Buttons::default(),
            view,
            time: 0.0,
            earned,
            counted: (0, 1.0),
            position: 0.0,
            from: 0.0,
            page: 0,
            turned: TURN_TIME,
            turn_time: TURN_TIME,
            swipe: Swipe::Nothing,
            dot: (0, 0.0),
            leaving: None,
            moving: (0, 0.0),
            mood: Mood::default(),
            refused: 0,
            offer: None,
            talk: None,
            given: false,
            gift: None,
            sparkle,
            random: Random::new(seed),
            cues: vec![Cue::Music(Some("shop.mp3"))],
        };
        this.resize(view);
        this
    }

    pub fn resize(&mut self, view: View) {
        let (mid, top) = (view.0 / 2.0, view.1 - HEIGHT);
        self.view = view;
        self.offer = None;
        if let Some(gift) = &mut self.gift {
            gift.buttons.list[0] =
                Button::area(mid, 50.0 + top / 2.0, (53.5, 53.0), Action::Shop(Spot::Claim));
        }
        let spot = |x, y, size, spot| Button::area(mid + x, y, size, Action::Shop(spot));
        self.buttons = Buttons::default();
        self.buttons.list = vec![
            Button::new("plushies_001", mid - 130.0, 215.0, 1.1, Action::Locked),
            spot(100.0, 230.0, (70.0, 85.0), Spot::Keeper),
            Button::new("GJ_arrow_03_001", 24.0, 297.0 + top, 1.0, Action::OpenKit),
            Button::new("GJ_arrow_01_001", mid - 221.0, 93.0, 0.8, Action::Shop(Spot::Page(-1))),
            Button::new("GJ_arrow_01_001", mid + 221.0, 93.0, 0.8, Action::Shop(Spot::Page(1))).flipped(),
        ];
        for i in 0..PER_PAGE {
            let (x, y) = Self::place(i);
            self.buttons.list.push(spot(x, y, (33.0, 33.0), Spot::Good(i)));
        }
    }

    /// Where a page's things are, from the middle of the screen.
    fn place(i: usize) -> (f32, f32) {
        ((i % 4) as f32 * 85.0 - 127.5, if i < 4 { 130.5 } else { 55.5 })
    }

    /// While the Icon Kit can still be seen behind it.
    pub fn arriving(&self) -> bool {
        self.time < ARRIVE
    }

    /// Lifts it off the Icon Kit.
    pub fn leave(&mut self) {
        self.leaving = Some(0.0);
    }

    pub fn gone(&self) -> bool {
        self.leaving.is_some_and(|t| t >= LEAVE)
    }

    /// How far up it is, as a part of the screen's height.
    fn raised(&self) -> f32 {
        match self.leaving {
            Some(t) => (t / LEAVE).powi(2),
            None => 1.0 - bounce_out(self.time / ARRIVE),
        }
    }

    pub fn update(&mut self, assets: &mut Assets, dt: f32) {
        self.time += dt;
        self.leaving = self.leaving.map(|t| t + dt);
        self.buttons.update(dt);
        self.counted.1 += dt;
        self.turned += dt;
        if !matches!(self.swipe, Swipe::Moving(..)) {
            let turned = elastic_out(self.turned / self.turn_time, TURN_PERIOD);
            self.position = self.from + (self.page as f32 - self.from) * turned;
        }
        self.dot.1 += dt;
        if self.dot.1 >= DOT_TIME {
            self.dot = (self.position.round() as i32, self.dot.1 % DOT_TIME);
        }
        self.moving.1 += dt;
        if self.moving.1 >= MOVES[self.moving.0].2 {
            self.moving = (self.next_move(), 0.0);
        }
        if let Some(offer) = &mut self.offer {
            offer.since += dt;
            offer.buttons.update(dt);
        }
        if let Some(talk) = &mut self.talk {
            talk.open += dt;
            talk.since += dt;
        }
        if let Some(gift) = &mut self.gift {
            gift.update(dt, self.view.0, &mut self.random, &mut self.cues);
        }
        if let Some(sparkle) = &mut self.sparkle {
            sparkle.update(dt, self.view.0 - 21.0, 304.5, &mut self.random);
        }
        // The page on show first, then one thing at a time.
        let page = self.page.rem_euclid(PAGES) as usize;
        for (item, _) in GOODS.iter().skip(page * PER_PAGE).take(PER_PAGE) {
            item.load(assets);
        }
        if let Some((item, _)) = GOODS.iter().find(|g| !g.0.loaded(assets)) {
            item.load(assets);
        }
    }

    fn next_move(&mut self) -> usize {
        let mut left = self.random.below(100);
        for (i, movement) in MOVES.iter().enumerate() {
            // This one never came twice in a row.
            if left < movement.3 && (i, self.moving.0) != (2, 2) {
                return i;
            }
            left = left.saturating_sub(movement.3);
        }
        0
    }

    fn turn(&mut self, by: i32, time: f32) {
        self.page += by;
        (self.from, self.turned, self.turn_time) = (self.position, 0.0, time);
    }

    pub fn drag(&mut self, assets: &Assets, x: f32, y: f32) {
        match self.swipe {
            Swipe::Pressed(from) if (x - from).abs() >= SWIPE_START => {
                // Whatever was pressed isn't any more.
                self.buttons.cancel();
                self.swipe = Swipe::Moving(x, self.position);
            }
            Swipe::Moving(from, position) => self.position = position - (x - from) / self.view.0,
            _ => self.front().drag(assets, x, y),
        }
    }

    fn front(&mut self) -> &mut Buttons {
        match (&mut self.gift, &mut self.offer) {
            (Some(gift), _) => &mut gift.buttons,
            (None, Some(offer)) => &mut offer.buttons,
            _ => &mut self.buttons,
        }
    }

    pub fn press(&mut self, assets: &Assets, x: f32, y: f32) {
        if self.talk.is_none() && !self.arriving() {
            if self.offer.is_none() && self.gift.is_none() {
                self.swipe = Swipe::Pressed(x);
            }
            self.front().press(assets, x, y);
        }
    }

    pub fn release(&mut self, player: &str, rewards: &mut Rewards) -> Action {
        if let Swipe::Moving(_, position) = std::mem::replace(&mut self.swipe, Swipe::Nothing) {
            let moved = self.position - position;
            let far = moved.abs() * self.view.0 >= SWIPE_FAR;
            self.turn(if far { moved.signum() as i32 } else { 0 }, SWIPE_TIME);
            return Action::Nothing;
        }
        if self.talk.is_some() {
            return self.tap(rewards);
        }
        let spot = match self.front().release() {
            Action::Shop(spot) => spot,
            action => return action,
        };
        match spot {
            Spot::Page(by) => self.turn(by, TURN_TIME),
            Spot::Keeper => return self.poke(player, rewards),
            Spot::Good(i) => self.ask(i, rewards),
            Spot::Cancel => self.offer = None,
            Spot::Buy => return self.buy(rewards),
            Spot::Claim if self.gift.as_ref().is_some_and(|g| g.since > Gift::GONE) => self.gift = None,
            Spot::Claim => {}
        }
        Action::Nothing
    }

    /// The Escape key.
    pub fn back(&mut self, rewards: &mut Rewards) -> Action {
        if self.arriving() {
            return Action::Nothing;
        }
        if self.talk.is_some() {
            return self.tap(rewards);
        }
        if self.offer.take().is_some() || self.gift.is_some() {
            return Action::Nothing;
        }
        Action::OpenKit
    }

    /// Goes on with the messages; also with the space bar.
    pub fn tap(&mut self, rewards: &mut Rewards) -> Action {
        let Some(talk) = &mut self.talk else { return Action::Nothing };
        if !talk.tap() {
            return Action::Nothing;
        }
        let after = talk.after;
        self.talk = None;
        match after {
            After::Nothing => Action::Nothing,
            After::Gift => {
                rewards.give(GIFT);
                self.given = true;
                Action::SaveRewards
            }
            After::Out => {
                self.cues.extend([Cue::Music(None), Cue::Sound("door001.ogg", 0.8)]);
                Action::ThrowOut
            }
        }
    }

    /// Brings out the chest if the keeper has just told about it.
    pub fn show_gift_if_new(&mut self, assets: &mut Assets) {
        if !std::mem::take(&mut self.given) {
            return;
        }
        GIFT.load(assets);
        match Gift::new(assets, self.view, &mut self.random) {
            Ok(gift) => self.gift = Some(gift),
            Err(e) => eprintln!("{e}"),
        }
    }

    fn poke(&mut self, player: &str, rewards: &mut Rewards) -> Action {
        if self.moving.0 == REACT {
            return Action::Nothing;
        }
        let given = rewards.has(GIFT);
        if rewards.thrown_out && !given {
            self.mood = Mood { pokes: 2, ..Mood::default() };
            self.talk = Some(Talk::new(&WELCOME, player, After::Gift));
            return Action::Nothing;
        }
        match self.mood.poke() {
            Reply::Grunt(sound) => {
                self.moving = (REACT, 0.0);
                self.cues.push(Cue::Sound(sound, 0.65));
            }
            Reply::Say(_) if given => {
                // From now on he is always this patient.
                self.mood.pokes = 2;
                self.talk = Some(Talk::new(&HELP, player, After::Nothing));
            }
            Reply::Say(i) => {
                let last = i + 1 == PATIENCE.len();
                if i == DANGER {
                    self.cues.push(Cue::Music(Some("dangerLoop.mp3")));
                }
                let after = if last { After::Out } else { After::Nothing };
                self.talk = Some(Talk::new(PATIENCE[i], player, after));
                if last {
                    rewards.thrown_out = true;
                    return Action::SaveRewards;
                }
            }
        }
        Action::Nothing
    }

    /// Offers something on this page, or says that there aren't enough orbs.
    fn ask(&mut self, i: usize, rewards: &Rewards) {
        let good = self.page.rem_euclid(PAGES) as usize * PER_PAGE + i;
        let Some(&(item, price)) = GOODS.get(good) else { return };
        if rewards.has(item) {
            return;
        }
        if rewards.orbs(self.earned) < price {
            self.talk = Some(Talk::new(&REFUSALS[self.refused % REFUSALS.len()], "", After::Nothing));
            self.refused += 1;
            return;
        }
        let (mid, y) = (self.view.0 / 2.0, 87.0 + (self.view.1 - HEIGHT) / 2.0);
        let button = |text, scale, back, x, spot| {
            Button::plate(text, "bigFont", scale, back, mid + x, y, (66.0, 30.0), Action::Shop(spot))
        };
        let mut buttons = Buttons::default();
        buttons.list = vec![
            button("Cancel", 0.42, "GJ_button_06", -40.5, Spot::Cancel),
            button("Buy", 0.6, "GJ_button_01", 40.5, Spot::Buy),
        ];
        self.offer = Some(Offer { good, since: 0.0, buttons });
    }

    fn buy(&mut self, rewards: &mut Rewards) -> Action {
        let Some(offer) = self.offer.take() else { return Action::Nothing };
        let before = rewards.orbs(self.earned);
        if !rewards.buy(GOODS[offer.good].0, self.earned) {
            return Action::Nothing;
        }
        self.counted = (before, 0.0);
        self.cues.push(Cue::Sound("buyItem03.ogg", 1.0));
        Action::SaveRewards
    }

    pub fn draw(&self, canvas: &mut Canvas, rewards: &Rewards) {
        canvas.raise = canvas.height * self.raised();
        canvas.stick(0.0);
        let (width, mid) = (canvas.width, canvas.width / 2.0);
        canvas.stretch("shopBG_001", -2.5, -2.5, width + 5.0, canvas.height + 5.0, PLAIN);
        canvas.stick(2.0);
        canvas.sprite("shopSign_001", mid - 70.0, 282.0, PLAIN);
        canvas.stick(0.0);
        self.buttons.list[PLUSHIES].draw(canvas, 0.0);
        canvas.sprite("storeDesk_001", mid, 95.0, Look { scale: (0.96, 1.0), ..PLAIN });
        for button in &self.buttons.list[KEEPER + 1..FIRST_GOOD] {
            button.draw(canvas, 0.0);
        }
        self.draw_keeper(canvas, mid + 100.0, 230.0);
        canvas.stick(2.0);
        self.draw_orbs(canvas, rewards);
        canvas.stick(0.0);
        let nearest = self.position.floor() as i32;
        for page in [nearest, nearest + 1] {
            let shift = (page as f32 - self.position) * width;
            if shift.abs() < width {
                self.draw_page(canvas, page, mid + shift, rewards);
            }
        }
        for i in 0..PAGES {
            let shade = if i == self.dot.0.rem_euclid(PAGES) { 1.0 } else { 125.0 / 255.0 };
            let x = mid - 8.0 * (PAGES - 1) as f32 + 16.0 * i as f32;
            canvas.sprite("smallDot", x, 6.0, Look::tinted([shade; 3]));
        }
        if let Some(offer) = &self.offer {
            Self::draw_offer(canvas, offer);
        }
        if let Some(talk) = &self.talk {
            talk.draw(canvas);
        }
        if let Some(gift) = &self.gift {
            gift.draw(canvas);
        }
        canvas.raise = 0.0;
        canvas.stick(0.0);
    }

    fn draw_keeper(&self, canvas: &mut Canvas, x: f32, y: f32) {
        let (movement, since) = self.moving;
        for piece in canvas.assets.keeper(movement, since).to_vec() {
            let look = Look { scale: piece.scale, rotation: piece.rotation, ..PLAIN };
            canvas.sprite(&piece.texture, x + piece.x, y + piece.y, look);
        }
    }

    fn draw_orbs(&self, canvas: &mut Canvas, rewards: &Rewards) {
        let (now, (before, since)) = (rewards.orbs(self.earned), self.counted);
        let steps = ((since - COUNT_WAIT).max(0.0) * COUNT_RATE + 0.01) as u32;
        let spent = before.saturating_sub(now);
        let shown = if steps > 10 { now } else { now + spent - spent / 10 * steps };
        let text = shown.to_string();
        let half = canvas.assets.text_width("bigFont", &text) * 0.3;
        canvas.text("bigFont", &text, canvas.width - 34.0 - half, 305.0, 0.6, PLAIN);
        canvas.sprite("currencyOrbIcon_001", canvas.width - 21.0, 304.5, PLAIN);
        if let Some(sparkle) = &self.sparkle {
            sparkle.draw(canvas, 0.0, 0.0, true);
        }
    }

    fn draw_page(&self, canvas: &mut Canvas, page: i32, mid: f32, rewards: &Rewards) {
        let first = page.rem_euclid(PAGES) as usize * PER_PAGE;
        for (i, (item, price)) in GOODS.iter().skip(first).take(PER_PAGE).enumerate() {
            let (x, y) = Self::place(i);
            let (x, size) = (mid + x, 1.1 * self.buttons.list[FIRST_GOOD + i].swell());
            // Makes room for its dome.
            let low = if matches!(item, Icon(Ufo, _)) { 6.8 * size } else { 0.0 };
            if rewards.has(*item) {
                let look = Look { color: [0.0; 3], ..Look::scaled(size) }.opacity(120.0 / 255.0);
                item.paint(canvas, x, y - low, look, &SOLD);
                continue;
            }
            item.paint(canvas, x, y - low, Look::scaled(size), &FOR_SALE);
            // Grows with the thing it belongs to.
            let text = with_commas(*price);
            let long = canvas.assets.text_width("bigFont", &text) * 0.35;
            canvas.text("bigFont", &text, x - 4.0 * size, y - 21.5 * size, 0.35 * size, PLAIN);
            let orb = x + (long / 2.0 + 2.0) * size;
            canvas.sprite("currencyOrbIcon_001", orb, y - 22.0 * size, Look::scaled(0.5 * size));
        }
    }

    fn draw_offer(canvas: &mut Canvas, offer: &Offer) {
        let (item, price) = GOODS[offer.good];
        canvas.fill([0.0; 3], (offer.since / 0.14).min(1.0) * 75.0 / 255.0);
        let grown = 0.1 + 0.9 * elastic_out(offer.since / OPEN, 0.6);
        canvas.zoom = (grown, canvas.width / 2.0, canvas.height / 2.0);
        canvas.stick(1.0);
        let mid = canvas.width / 2.0;
        canvas.panel("GJ_square02", mid, 160.0, (260.0, 190.0), 80.0 / 3.0, PLAIN);
        canvas.text("bigFont", "Buy Item", mid, 239.0, 0.6, PLAIN);
        let low = if matches!(item, Icon(Ufo, _)) { 8.2 } else { 0.0 };
        item.paint(canvas, mid, 182.0 - low, Look::scaled(1.2), &FOR_SALE);
        let price = price.to_string();
        let lines: [&[(&str, [f32; 3])]; 2] = [
            &[("Do you want to ", WHITE), ("buy", GREEN), (" this ", WHITE), (item.name(), ORANGE)],
            &[("for ", WHITE), (&price, YELLOW), (" ", WHITE), ("Mana Orbs", LIGHT_BLUE), ("?", WHITE)],
        ];
        for (line, y) in lines.into_iter().zip([139.5, 125.5]) {
            let width = |t: &str| canvas.assets.text_width("bigFont", t);
            let long: f32 = line.iter().map(|(t, _)| width(t)).sum();
            let scale = (240.0 / long).min(0.4);
            let mut x = mid - long * scale / 2.0;
            for (text, color) in line {
                let part = canvas.assets.text_width("bigFont", text) * scale;
                canvas.text("bigFont", text, x + part / 2.0, y, scale, Look::tinted(*color));
                x += part;
            }
        }
        canvas.stick(0.0);
        offer.buttons.draw(canvas);
        canvas.zoom = (1.0, 0.0, 0.0);
    }
}

fn with_commas(number: u32) -> String {
    if number < 1000 { number.to_string() } else { format!("{},{:03}", number / 1000, number % 1000) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shop(orbs: u32) -> (Shop, Assets) {
        let assets = Assets::new(Default::default(), 2);
        let mut shop = Shop::new(&assets, (569.0, 320.0), orbs, 1);
        shop.time = 1.0;
        shop.cues.clear();
        (shop, assets)
    }

    #[test]
    fn drops_in_bouncing_and_lifts_off() {
        let (mut shop, _) = shop(0);
        // Heights measured in the original, in units, at 60 pictures a second.
        for (frame, height) in [(1, 317.311), (8, 147.911), (12, 28.8), (17, 78.911), (24, 19.2)] {
            shop.time = frame as f32 / 60.0;
            assert!((shop.raised() * 320.0 - height).abs() < 0.01, "{frame}: {}", shop.raised() * 320.0);
        }
        shop.leaving = Some(9.0 / 60.0);
        assert!((shop.raised() * 320.0 - 80.0).abs() < 0.01);
        assert!(!shop.gone());
    }

    #[test]
    fn swiping_turns_one_page_and_presses_nothing() {
        let (mut shop, mut assets) = shop(0);
        let mut rewards = Rewards::new();
        // Starts on the first thing for sale, which would bring up a message.
        for (far, page) in [(64.0, 0), (66.0, 1), (300.0, 2)] {
            shop.press(&assets, 157.0, 130.5);
            shop.drag(&assets, 157.0 - 40.0, 130.5);
            shop.drag(&assets, 157.0 - far, 130.5);
            assert_eq!(shop.release("", &mut rewards), Action::Nothing);
            assert!(shop.talk.is_none());
            assert_eq!(shop.page, page);
            shop.update(&mut assets, 1.0);
            assert_eq!(shop.position, page as f32);
        }
    }

    fn tap(shop: &mut Shop, assets: &Assets, rewards: &mut Rewards, x: f32, y: f32) -> Action {
        shop.press(assets, x, y);
        shop.release("Me", rewards)
    }

    /// Reads all messages to the end and returns what comes after.
    fn read(shop: &mut Shop, rewards: &mut Rewards) -> Action {
        let mut action = Action::Nothing;
        while shop.talk.is_some() {
            action = shop.tap(rewards);
        }
        action
    }

    #[test]
    fn everything_for_sale_can_be_unlocked_here() {
        let rewards = Rewards::new();
        for (i, (item, _)) in GOODS.iter().enumerate() {
            assert!(!rewards.has(*item), "{item:?}");
            assert_eq!(rewards.unlock(*item).unwrap().name, "Shop", "{item:?}");
            assert!(GOODS[..i].iter().all(|g| g.0 != *item), "{item:?} twice");
        }
    }

    #[test]
    fn buying_takes_orbs_once() {
        let (mut shop, assets) = shop(1400);
        let mut rewards = Rewards::new();
        let at = |i: usize| (284.5 + Shop::place(i).0, Shop::place(i).1);
        tap(&mut shop, &assets, &mut rewards, at(0).0, at(0).1);
        assert!(shop.offer.is_some());
        tap(&mut shop, &assets, &mut rewards, 244.0, 87.0);
        assert!(shop.offer.is_none() && !rewards.has(GOODS[0].0));
        tap(&mut shop, &assets, &mut rewards, at(0).0, at(0).1);
        assert_eq!(tap(&mut shop, &assets, &mut rewards, 325.0, 87.0), Action::SaveRewards);
        assert!(rewards.has(GOODS[0].0) && !rewards.has(GOODS[1].0));
        assert_eq!(rewards.orbs(1400), 900);
        // It can't be bought again, and the next one is too expensive.
        tap(&mut shop, &assets, &mut rewards, at(0).0, at(0).1);
        assert!(shop.offer.is_none() && shop.talk.is_none());
        tap(&mut shop, &assets, &mut rewards, at(1).0, at(1).1);
        assert!(shop.offer.is_none() && shop.talk.is_some());
        assert_eq!(read(&mut shop, &mut rewards), Action::Nothing);
        assert_eq!(rewards.orbs(1400), 900);
    }

    #[test]
    fn poking_him_ends_badly_and_then_well() {
        let (mut shop, _) = shop(0);
        let mut rewards = Rewards::new();
        let (mut pokes, mut said) = (Vec::new(), Vec::new());
        let mut grunts = 0;
        let last = loop {
            let action = shop.poke("Me", &mut rewards);
            if let Some(talk) = &shop.talk {
                said.push(talk.lines[0].1.clone());
                pokes.push(std::mem::take(&mut grunts));
                if action == Action::SaveRewards {
                    break read(&mut shop, &mut rewards);
                }
                assert_eq!(read(&mut shop, &mut rewards), Action::Nothing);
            } else {
                grunts += 1;
                // He doesn't notice another one until he is done.
                let heard = shop.cues.len();
                shop.poke("Me", &mut rewards);
                assert_eq!(shop.cues.len(), heard);
                shop.moving = (0, 0.0);
            }
        };
        assert_eq!(pokes, [5, 3, 3, 3, 3, 3, 3, 3, 3, 5]);
        assert_eq!((said.len(), last), (10, Action::ThrowOut));
        assert!(shop.cues.contains(&Cue::Music(Some("dangerLoop.mp3"))));
        assert!(rewards.thrown_out && !rewards.has(GIFT));

        let (mut shop, _) = self::shop(0);
        shop.poke("Me", &mut rewards);
        assert_eq!(shop.talk.as_ref().unwrap().lines.len(), 5);
        assert_eq!(read(&mut shop, &mut rewards), Action::SaveRewards);
        assert!(rewards.has(GIFT));
        // A gift costs nothing, and comes once.
        assert_eq!(rewards.orbs(700), 700);
        shop.poke("Me", &mut rewards);
        assert!(shop.talk.is_none());
    }

    #[test]
    fn messages_name_the_player_in_colour() {
        let talk = Talk::new(PATIENCE[9], "Me", After::Out);
        let lines = letters(&talk.lines[2].1);
        let text = |l: &Vec<(char, [f32; 3])>| l.iter().map(|c| c.0).collect::<String>();
        assert_eq!(lines.iter().map(text).collect::<Vec<_>>(), ["I have big things planned", "for you Me."]);
        assert_eq!((lines[1][0].1, lines[1][8].1, lines[1][10].1), (RED, BLUE, WHITE));
    }

    #[test]
    fn everything_can_be_pressed_in_a_square_window() {
        let (mut shop, assets) = shop(9000);
        let mut rewards = Rewards::new();
        shop.resize((480.0, 384.0));
        shop.turn(-1, TURN_TIME);
        tap(&mut shop, &assets, &mut rewards, 240.0 - 127.5, 130.5);
        assert_eq!(GOODS[shop.offer.as_ref().unwrap().good].0, Main(93));
        tap(&mut shop, &assets, &mut rewards, 280.5, 87.0 + 32.0);
        assert!(rewards.has(Main(93)));
        // The last page isn't full.
        tap(&mut shop, &assets, &mut rewards, 240.0 + 127.5, 55.5);
        assert!(shop.offer.is_none() && shop.talk.is_none());
    }
}
