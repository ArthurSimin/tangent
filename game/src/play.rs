//! Playing a level.

use crate::{
    assets::{Assets, Frame, PIXELS_PER_UNIT},
    audio::{Audio, Song},
    level::{Level, Object},
    icons,
    particles::{Emitter, Flow, Wave, draw_ribbon},
    pause::{Facts, Pause},
    prize::Prize,
    physics::{Course, Event, Kind as Shape, MINI_SIZE, Mode, Player, RUN, STEPS_PER_SECOND},
    profile::{Kind, Palette, Profile, load_file, save_file},
    render::{Canvas, HEIGHT, Look, PLAIN, view},
    rewards::{Stats, earned, load_results},
    runner::Random,
    scenery::{self, Pose},
    settings::{Opt, Options},
    ui::{
        Action, Button, Buttons, bounce_out, draw_board_back, draw_board_front, draw_chains,
        elastic_out, ground, mix, rgb,
    },
};

/// The levels that can be played, with their songs. Their files are numbered
/// from 1 in the same order.
pub const LEVELS: [(&str, &str); 13] = [
    ("Stereo Madness", "StereoMadness.mp3"),
    ("Back On Track", "BackOnTrack.mp3"),
    ("Polargeist", "Polargeist.mp3"),
    ("Dry Out", "DryOut.mp3"),
    ("Base After Base", "BaseAfterBase.mp3"),
    ("Cant Let Go", "CantLetGo.mp3"),
    ("Jumper", "Jumper.mp3"),
    ("Time Machine", "TimeMachine.mp3"),
    ("Cycles", "Cycles.mp3"),
    ("xStep", "xStep.mp3"),
    ("Clutterfunk", "Clutterfunk.mp3"),
    ("Theory of Everything", "TheoryOfEverything.mp3"),
    ("Electroman Adventures", "Electroman.mp3"),
];
const PRACTICE_SONG: &str = "StayInsideMe.mp3";

const FONT: &str = "bigFont";
const GOLD_FONT: &str = "goldFont";
/// Where the floor sits on screen while the camera is at rest.
const FLOOR: f32 = 90.0;
/// The player runs this far left of the middle of the screen.
const LEAD: f32 = 75.0;
/// The camera starts to follow this far above or below the middle.
const REACH_UP: f32 = 70.0;
const REACH_DOWN: f32 = 40.0;
/// How far ahead of mid-screen the attempt counter hangs after a restart.
const LABEL_AHEAD: f32 = 50.0;
/// Where the camera waits on the first attempt.
const ENTRANCE: f32 = 15.0;
/// It starts to settle this far before its last stop.
const SETTLE_FROM: f32 = 60.0;
/// Share of the way to its goal the camera moves per physics step.
const FOLLOW: f32 = 0.025;
/// Time for the camera, floor and ceiling to settle around a ship or a ball.
const ROOM_TIME: f32 = 0.5;
/// The same when going from one such portal into another.
const NEXT_ROOM_TIME: f32 = 0.4;
/// The player shrinks and grows this fast.
const RESIZE_TIME: f32 = 0.5;
/// The exit wall stands this far past the last object, and the run ends
/// this far before the wall.
const WALL_AFTER: f32 = 340.0;
const EXIT_BEFORE: f32 = 304.0;
/// Where the percentage would reach 100, before the wall. The level is over
/// a little earlier.
const FULL_BEFORE: f32 = 19.0;
const EXIT_TIME: f32 = 1.11;
/// Seconds after the exit until the title, and until the results drop in.
const TITLE_AT: f32 = 1.84;
const RESULTS_AT: f32 = 3.36;
/// The title shrinks away while the board comes in.
const TITLE_LEAVES: f32 = 0.24;
const RESULTS_DROP: f32 = 1.0;
/// The first coin drops this long after the board starts to.
const COINS_AT: f32 = 0.69;
/// Time between the beams of light from the exit, and how many there are.
const BEAM_EVERY: f32 = 0.19;
const BEAMS: usize = 9;
/// A pause this soon after the last one is a quick one; each attempt allows
/// only a few.
const QUICK_PAUSE: f32 = 0.3;
const QUICK_PAUSES: u32 = 3;
/// Pause after dying, and the longer one that shows a new best.
const RETRY: f32 = 1.0;
const FAST_RETRY: f32 = 0.5;
const RETRY_BEST: f32 = 1.45;
/// The cube blinks for this long after coming back.
const BLINK: f32 = 0.05;
const BLINKS: f32 = 0.3;
/// Objects fade in and out over this distance from the screen's edges.
const EDGE: f32 = 70.0;
const BACKGROUND_SIZE: f32 = 512.0 * 1.2;
const PARALLAX: f32 = 0.1;
const TRAIL_TIME: f32 = 0.3;
/// The bottom of a ship's engine from its middle, where the trail comes out.
const ENGINE: (f32, f32) = (-12.0, -9.0);
/// The same below a UFO.
const SAUCER: (f32, f32) = (0.0, -11.0);
/// Outlines of the cube left behind on the way into the exit.
const GHOST_EVERY: f32 = 0.05;
const GHOST_TIME: f32 = 0.4;
/// A collected coin rises this high, this long, and is gone after the last.
const COIN_RISE: f32 = 105.0;
const COIN_RISE_TIME: f32 = 0.42;
const COIN_TIME: f32 = 0.75;
/// A gravity change sends lines of light across the screen.
const STREAKS: usize = 26;
const STREAK_TIME: f32 = 0.36;
const STREAK_LENGTH: f32 = 130.0;
/// Everything changes sides this fast at a mirror portal. Measured from the
/// distance between objects in every frame: nearly one speed all the way.
const MIRROR_TIME: f32 = 0.4;
const MIRROR_EASE: f32 = 1.1;
/// Coin and portal effects show this long after the touch.
const EFFECT_DELAY: f32 = 0.03;

const YELLOW: [f32; 3] = rgb(255, 255, 0);
const CYAN: [f32; 3] = rgb(0, 255, 255);
const PINK: [f32; 3] = rgb(255, 0, 255);
const ORANGE: [f32; 3] = rgb(255, 150, 0);
const BLUE: [f32; 3] = rgb(0, 150, 255);
const RED: [f32; 3] = rgb(255, 50, 50);
/// Portals that make the player small, and those that undo it.
const SMALL: [f32; 3] = rgb(255, 0, 150);
const LARGE: [f32; 3] = rgb(0, 255, 150);

#[derive(Clone, Copy, PartialEq)]
enum Entry {
    Fade,
    Rise,
    Grow,
    Fall,
    /// From the left, and from the right.
    SlideBack,
    Slide,
    Shrink,
    /// Not even a fade.
    Still,
    /// Diagonally, away from the middle and to the left or right.
    CornerBack,
    Corner,
    /// From above and below, or out of the middle.
    Split,
    Join,
}

impl Entry {
    /// The entry effect a trigger turns on.
    fn of(id: u32) -> Option<Self> {
        Some(match id {
            22 => Entry::Still,
            23 => Entry::Rise,
            24 => Entry::Fall,
            25 => Entry::SlideBack,
            26 => Entry::Slide,
            27 => Entry::Grow,
            28 => Entry::Shrink,
            56 => Entry::CornerBack,
            57 => Entry::Corner,
            58 => Entry::Split,
            59 => Entry::Join,
            _ => return None,
        })
    }

    /// How far from its place something is, and its size, once this share of
    /// it has come in. Things above the middle may go another way.
    fn place(self, seen: f32, high: bool) -> (f32, f32, f32) {
        let away = (1.0 - seen) * 100.0;
        let side = if high { away } else { -away };
        let corner = std::f32::consts::FRAC_1_SQRT_2;
        match self {
            Entry::Fade | Entry::Still => (0.0, 0.0, 1.0),
            Entry::Rise => (0.0, -away, 1.0),
            Entry::Fall => (0.0, away, 1.0),
            Entry::SlideBack => (-away, 0.0, 1.0),
            Entry::Slide => (away, 0.0, 1.0),
            Entry::Grow => (0.0, 0.0, seen),
            Entry::Shrink => (0.0, 0.0, 1.75 - 0.75 * seen),
            Entry::CornerBack => (-away * corner, side * corner, 1.0),
            Entry::Corner => (away * corner, side * corner, 1.0),
            Entry::Split => (0.0, side, 1.0),
            Entry::Join => (0.0, -side, 1.0),
        }
    }
}

/// Starts and ends slowly.
fn gentle(t: f32) -> f32 {
    if t < 0.5 { 2.0 * t * t } else { 1.0 - 2.0 * (1.0 - t).powi(2) }
}

#[derive(Clone, Copy)]
struct Fade {
    now: [f32; 3],
    from: [f32; 3],
    to: [f32; 3],
    since: f32,
    time: f32,
}

impl Fade {
    fn still(color: [f32; 3]) -> Self {
        Self { now: color, from: color, to: color, since: 0.0, time: 0.0 }
    }
    fn start(&mut self, to: [f32; 3], time: f32) {
        *self = Self { now: self.now, from: self.now, to, since: 0.0, time };
    }
    fn update(&mut self, dt: f32) {
        self.since += dt;
        let t = if self.time > 0.0 { self.since / self.time } else { 1.0 };
        self.now = mix(self.from, self.to, t);
    }
}

#[derive(Clone, Copy)]
struct Move {
    from: f32,
    to: f32,
    since: f32,
    time: f32,
}

/// The bottom left corner of the view, in units above the resting height.
#[derive(Clone)]
struct Camera {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    /// On its way to a ship's room.
    room: Option<Move>,
    /// How far a room's floor and ceiling are from the edges of the screen,
    /// and how far they were in the room before.
    inset: f32,
    last_inset: f32,
    /// Waits for the player to run in from the left.
    entrance: bool,
    /// Steps since it began to settle at the exit.
    settling: Option<f32>,
}

impl Camera {
    fn new(width: f32, height: f32, entrance: bool) -> Self {
        let x = if entrance { ENTRANCE } else { LEAD - width / 2.0 };
        Self { x, y: 0.0, width, height, room: None, inset: 0.0, last_inset: 0.0, entrance, settling: None }
    }

    /// Eases toward its last stop, where the exit wall is at the right edge.
    fn settle(&mut self, wall: f32, dt: f32) {
        let steps = self.settling.get_or_insert(0.0);
        let rate = 0.0045 + 0.006 * (*steps / 33.0).min(1.0);
        let passed = dt * STEPS_PER_SECOND as f32;
        *steps += passed;
        self.x += (wall - self.width - self.x) * (1.0 - (-rate * passed).exp());
    }

    /// Moves along with the player for one physics step.
    fn follow(&mut self, player: &Player, wall: f32, dt: f32) {
        if self.settling.is_some() || self.x >= wall - self.width - SETTLE_FROM {
            self.settle(wall, dt);
        } else {
            self.x = player.x as f32 + LEAD - self.width / 2.0;
            if self.entrance {
                self.x = self.x.max(ENTRANCE);
            }
        }
        let middle = self.height / 2.0;
        if player.mode != Mode::Cube {
            let size = (player.room.1 - player.room.0) as f32;
            let to = player.room.0 as f32 + FLOOR + size / 2.0 - middle;
            let inset = middle - size / 2.0;
            if self.room.as_ref().is_none_or(|r| r.to != to) {
                let next = self.room.is_some();
                self.last_inset = if next { self.inset } else { inset };
                let time = if next { NEXT_ROOM_TIME } else { ROOM_TIME };
                self.room = Some(Move { from: self.y, to, since: 0.0, time });
            }
            if let Some(room) = &mut self.room {
                room.since += dt;
                let eased = gentle((room.since / room.time).min(1.0));
                self.y = room.from + (room.to - room.from) * eased;
                self.inset = self.last_inset + (inset - self.last_inset) * eased;
            }
        } else {
            self.room = None;
            let y = player.y as f32 + FLOOR;
            // The room ahead of a jump is kept on the side it goes to.
            let (up, down) =
                if player.flipped { (REACH_DOWN, REACH_UP) } else { (REACH_UP, REACH_DOWN) };
            let goal = self.y.clamp(y - middle - up, y - middle + down).max(0.0);
            self.y += (goal - self.y) * FOLLOW;
        }
    }
}

/// A piece of the broken cube.
struct Shard {
    layers: Vec<(Frame, f32, f32, [f32; 3])>,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    rotation: f32,
    spin: f32,
    size: f32,
    scale: f32,
}

enum Phase {
    Running,
    /// Seconds since dying, and whether it was a new best.
    Dead(f32, bool),
    /// Seconds since reaching the exit.
    Leaving(f32),
    /// Seconds since the level was completed.
    Done(f32),
}

/// Best results so far, kept between sessions.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Progress {
    pub best: u32,
    pub practice: u32,
    pub coins: [bool; 3],
}

impl Progress {
    fn file(number: u32) -> String {
        let name = LEVELS[number as usize - 1].0;
        format!("{}.txt", name.to_lowercase().replace(' ', "-"))
    }

    pub fn load(number: u32) -> Self {
        load_file(&Self::file(number)).and_then(|t| Self::parse(&t)).unwrap_or_default()
    }

    /// The best run, the three coins, and since 1.1 the best practice run.
    fn parse(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        let best = words.next()?.parse::<u32>().ok()?.min(100);
        let coins = [(); 3].map(|_| words.next() == Some("1"));
        let practice = words.next().and_then(|w| w.parse::<u32>().ok()).unwrap_or(0).min(100);
        Some(Self { best, practice, coins })
    }

    /// Orbs come with progress; the last fifth is for finishing.
    pub fn orbs(&self, all: u32) -> u32 {
        if self.best >= 100 { all } else { all * 4 * self.best / 500 }
    }

    fn save(&self, number: u32) {
        let [a, b, c] = self.coins.map(u8::from);
        save_file(&Self::file(number), &format!("{} {a} {b} {c} {}\n", self.best, self.practice));
    }
}

/// Everything needed to go on from a point in the level.
struct Checkpoint {
    player: Player,
    next: usize,
    background: Fade,
    ground: Fade,
    line: Fade,
    block: Fade,
    broken: Vec<usize>,
    entry: Entry,
    camera: Camera,
    ceiling: f32,
    time: f32,
    taken: Vec<usize>,
    streaking: bool,
    ghosting: bool,
}

const BOLT_TIME: f32 = 0.5;

/// Lightning that strikes a portal which changes the player's size.
struct Bolt {
    age: f32,
    color: [f32; 3],
    points: Vec<(f32, f32)>,
}

impl Bolt {
    fn new(to: (f32, f32), from: (f32, f32), color: [f32; 3], random: &mut Random) -> Self {
        let mut points = vec![from, to];
        // Bends the middle of every part, less each time.
        for bend in [30.0, 15.0, 7.0] {
            let bent = points.windows(2).flat_map(|w| {
                let mut stray = || (random.unit() * 2.0 - 1.0) * bend;
                [w[0], ((w[0].0 + w[1].0) / 2.0 + stray(), (w[0].1 + w[1].1) / 2.0 + stray())]
            });
            points = bent.chain([to]).collect();
        }
        Self { age: 0.0, color, points }
    }

    fn draw(&self, canvas: &mut Canvas, ox: f32, oy: f32) {
        const HALF_LINE: f32 = 0.4;
        let opacity = 1.0 - self.age / BOLT_TIME;
        for w in self.points.windows(2) {
            let ((ax, ay), (bx, by)) = ((w[0].0 + ox, w[0].1 + oy), (w[1].0 + ox, w[1].1 + oy));
            let long = (bx - ax).hypot(by - ay).max(0.01);
            let (nx, ny) = ((ay - by) / long * HALF_LINE, (bx - ax) / long * HALF_LINE);
            let corners = [(ax + nx, ay + ny), (bx + nx, by + ny), (bx - nx, by - ny), (ax - nx, ay - ny)];
            canvas.shape(corners, Look { opacity, additive: true, ..Look::tinted(self.color) });
        }
    }
}

/// Lines of light rushing up or down the screen.
struct Streaks {
    age: f32,
    up: bool,
    color: [f32; 3],
    /// Place across the screen, width, head start and strength.
    lines: Vec<(f32, f32, f32, f32)>,
}

struct Effects {
    drag: Emitter,
    /// Behind a ship, and the extra ones while it climbs.
    sparks: Emitter,
    thrust: Emitter,
    /// Under a UFO, and when it jumps.
    hover: Emitter,
    puff: Emitter,
    /// What is left of broken bricks, and where they were.
    rubble: Vec<(f32, f32, Emitter)>,
    land: Emitter,
    explode: Emitter,
    coin: Emitter,
    glitter: Emitter,
    exit: Emitter,
    /// White, and the player's colour.
    finish: [Emitter; 2],
    /// Sparks around portals, pads, orbs and coins, by place in the level.
    objects: Vec<(usize, f32, f32, Emitter)>,
}

pub struct Play {
    number: u32,
    profile: Profile,
    palette: Palette,
    level: Level,
    course: Course,
    song: Option<Song>,
    practice_song: Option<Song>,
    practice: bool,
    checkpoints: Vec<Checkpoint>,
    /// Outlines of everything that can be touched, in practice.
    show_boxes: bool,
    /// Colour and entry changes still to come, by position in `level.objects`.
    next: usize,
    player: Player,
    phase: Phase,
    background: Fade,
    ground: Fade,
    /// The colours of the floor's line and of the blocks.
    line: Fade,
    block: Fade,
    entry: Entry,
    /// Bricks the player ran through, by place in `course.boxes`.
    broken: Vec<usize>,
    /// The player's size before the last change, and seconds since.
    resized: (f32, f32),
    camera: Camera,
    /// How far a room's floor and ceiling have slid in, 0 to 1.
    ceiling: f32,
    owed: f32,
    time: f32,
    /// Seconds since this attempt began, wherever that was.
    since_start: f32,
    clock: f32,
    pulse: f32,
    ring: usize,
    attempt: u32,
    /// Nothing has been played yet.
    fresh: bool,
    /// Where the attempt counter hangs in the level.
    label: f32,
    jumps: u32,
    taken: Vec<(usize, f32)>,
    /// How much of the way to the mirrored view has passed, 0 to 1.
    mirror: f32,
    /// How far the background and floor have moved, which turn around when
    /// mirrored, and where the camera was then.
    scroll: f32,
    scrolled_at: f32,
    /// Coins from earlier runs, which are drawn as outlines.
    had: [bool; 3],
    /// Seconds played since the last pause, and how many pauses in this
    /// attempt came too soon after the one before.
    resumed: f32,
    quick_pauses: u32,
    pub progress: Progress,
    /// What happened since the game last collected it.
    news: Stats,
    finished: bool,
    prize: Option<Prize>,
    /// The results are out of the way, to look at the level.
    peeking: bool,
    menu: Option<Pause>,
    /// On the results screen.
    buttons: Buttons,
    width: f32,
    height: f32,
    effects: Effects,
    waves: Vec<Wave>,
    bolt: Option<Bolt>,
    shards: Vec<Shard>,
    streaks: Vec<Streaks>,
    trail: Vec<(f32, f32, f32)>,
    /// The cube has a trail after a pad or an orb, until it lands.
    streaking: bool,
    /// The level wants outlines left behind.
    ghosting: bool,
    /// Outlines on the way out: x, y, rotation and age.
    ghosts: Vec<(f32, f32, f32, f32)>,
    /// Portals just used, and seconds since.
    lit: Vec<(usize, f32)>,
    /// Direction and width in degrees, and strength.
    beams: Vec<(f32, f32, f32)>,
    random: Random,
    events: Vec<Event>,
}

impl Play {
    pub fn new(
        assets: &Assets, number: u32, profile: &Profile, shape: f32, sound: bool,
    ) -> Result<Self, String> {
        let (width, height) = view(shape);
        let dir = assets.dir();
        let level = Level::load(dir, number)?;
        let song = |file| Song::load(dir, file).map_err(|e| eprintln!("{e}")).ok();
        let file = LEVELS.get(number as usize - 1).ok_or("This level isn't ready yet.")?.1;
        let song = if sound { song(file) } else { None };
        let palette = profile.palette();
        let primary = palette.primary;
        let load = |name, color| Emitter::load(dir, name, color);
        let mut objects = Vec::new();
        for (i, o) in level.objects.iter().enumerate() {
            let (name, color, dx) = match o.id {
                10 => ("portalEffect01", rgb(0, 255, 255), -5.0),
                11 => ("portalEffect02", YELLOW, -5.0),
                12 => ("portalEffect03", rgb(77, 255, 0), -5.0),
                13 => ("portalEffect04", PINK, -5.0),
                35 => ("bumpEffect", YELLOW, 0.0),
                36 => ("ringEffect", YELLOW, 0.0),
                45 => ("portalEffect02", ORANGE, -5.0),
                46 => ("portalEffect01", CYAN, -5.0),
                47 => ("portalEffect02", rgb(255, 100, 0), -5.0),
                67 => ("bumpEffect", CYAN, 0.0),
                84 => ("ringEffect", CYAN, 0.0),
                99 => ("portalEffect08", rgb(0, 255, 0), -5.0),
                101 => ("portalEffect09", PINK, -5.0),
                111 => ("portalEffect02", rgb(255, 200, 0), -5.0),
                140 => ("bumpEffect", PINK, 0.0),
                141 => ("ringEffect", PINK, 0.0),
                142 => ("coinEffect", rgb(255, 200, 0), 0.0),
                _ => continue,
            };
            let dx: f32 = if o.flip_x { -dx } else { dx };
            let (sin, cos) = (-o.rotation.to_radians()).sin_cos();
            // Coins let go of their sparks at the bottom edge.
            let dy = if o.id == 142 { -14.0 } else { 0.0 };
            let emitter = load(name, color)?;
            let emitter = match o.id {
                84 => emitter.cool(rgb(0, 125, 255)),
                111 => emitter.cool(rgb(255, 100, 0)),
                _ => emitter,
            };
            let emitter = emitter.aim(o.flip_x, o.flip_y, o.rotation);
            objects.push((i, o.x + dx * cos, o.y + dx * sin + dy, emitter));
        }
        let effects = Effects {
            drag: load("dragEffect", primary)?,
            sparks: load("dragEffect", rgb(255, 120, 0))?.cool(rgb(255, 0, 0)),
            thrust: load("dragEffect", rgb(255, 190, 0))?.cool(rgb(255, 0, 0)),
            hover: load("dragEffect", palette.secondary)?,
            puff: load("burstEffect", [1.0; 3])?,
            rubble: Vec::new(),
            land: load("landEffect", primary)?,
            explode: load("explodeEffect", mix(primary, [1.0; 3], 0.1))?,
            coin: load("coinPickupEffect", YELLOW)?,
            glitter: load("glitterEffect", primary)?.opacity(0.9, 0.1).area(width / 2.0, height / 2.0),
            exit: load("endEffectPortal", primary)?.area(3.0, 25.0).enlarge(1.5).opacity(1.0, 0.0),
            finish: [load("levelComplete01", [1.0; 3])?, load("levelComplete01", primary)?],
            objects,
        };
        let mut this = Self {
            number,
            profile: profile.clone(),
            palette,
            course: Course::new(&level),
            song,
            practice_song: None,
            practice: false,
            checkpoints: Vec::new(),
            show_boxes: false,
            next: 0,
            player: Player::default(),
            phase: Phase::Running,
            background: Fade::still(level.background),
            ground: Fade::still(level.ground),
            line: Fade::still([1.0; 3]),
            block: Fade::still([1.0; 3]),
            entry: Entry::Fade,
            broken: Vec::new(),
            resized: (1.0, RESIZE_TIME),
            camera: Camera::new(width, height, true),
            ceiling: 0.0,
            owed: 0.0,
            time: 0.0,
            since_start: 0.0,
            clock: 0.0,
            pulse: 0.1,
            ring: 0,
            attempt: 0,
            fresh: true,
            label: 0.0,
            jumps: 0,
            taken: Vec::new(),
            mirror: 0.0,
            scroll: 0.0,
            scrolled_at: 0.0,
            had: [false; 3],
            resumed: QUICK_PAUSE,
            quick_pauses: 0,
            progress: Progress::load(number),
            news: Stats::default(),
            finished: false,
            prize: None,
            peeking: false,
            menu: None,
            buttons: Buttons::default(),
            width,
            height,
            effects,
            waves: Vec::new(),
            bolt: None,
            shards: Vec::new(),
            streaks: Vec::new(),
            trail: Vec::new(),
            streaking: false,
            ghosting: false,
            ghosts: Vec::new(),
            lit: Vec::new(),
            beams: Vec::new(),
            random: Random::new(0x5EED),
            events: Vec::new(),
            level,
        };
        this.restart(None);
        this.scroll = this.camera.x;
        Ok(this)
    }

    /// The exit wall's position.
    fn wall(&self) -> f32 {
        self.level.objects.last().map_or(0.0, |o| o.x) + WALL_AFTER
    }

    fn on(&self, option: Opt) -> bool {
        self.profile.options.on(option)
    }

    /// The death effect to show. Practice keeps to the plain one unless asked.
    fn death(&self) -> u32 {
        if self.practice && !self.on(Opt::PracticeDeathEffect) { 1 } else { self.profile.death }
    }

    pub fn set_options(&mut self, options: Options) {
        let boxes = self.on(Opt::ShowBoxes);
        self.profile.options = options;
        if boxes != self.on(Opt::ShowBoxes) {
            self.show_boxes = self.practice && !boxes;
        }
    }

    /// Without the option to retry by itself, a board shows how it went:
    /// seconds since it began to drop in.
    fn over(&self) -> Option<f32> {
        match self.phase {
            Phase::Dead(since, best) if !self.practice && !self.on(Opt::AutoRetry) => {
                Some(since - self.wait(best)).filter(|t| *t >= 0.0)
            }
            _ => None,
        }
    }

    /// How long to stay after dying.
    fn wait(&self, best: bool) -> f32 {
        let usual = if best { RETRY_BEST } else { RETRY };
        if self.on(Opt::FasterReset) { usual - RETRY + FAST_RETRY } else { usual }
    }

    fn restart(&mut self, audio: Option<&mut Audio>) {
        let holding = self.player.holding;
        self.player = Player::default();
        self.player.holding = holding;
        self.next = 0;
        self.phase = Phase::Running;
        self.background = Fade::still(self.level.background);
        self.ground = Fade::still(self.level.ground);
        (self.line, self.block) = (Fade::still([1.0; 3]), Fade::still([1.0; 3]));
        self.entry = Entry::Fade;
        self.broken.clear();
        let entrance = std::mem::take(&mut self.fresh);
        self.camera = Camera::new(self.width, self.height, entrance);
        self.label = if entrance { ENTRANCE + self.width / 2.0 } else { LEAD + LABEL_AHEAD };
        self.ceiling = 0.0;
        self.owed = 0.0;
        self.time = 0.0;
        self.attempt += 1;
        self.news.attempts += 1;
        (self.prize, self.peeking) = (None, false);
        self.ring = (self.random.unit() * 3.0) as usize;
        self.taken.clear();
        self.had = self.progress.coins;
        (self.resumed, self.quick_pauses) = (QUICK_PAUSE, 0);
        self.waves.clear();
        self.bolt = None;
        self.shards.clear();
        self.streaks.clear();
        self.trail.clear();
        self.ghosts.clear();
        self.lit.clear();
        (self.streaking, self.ghosting) = (false, false);
        self.beams.clear();
        let e = &mut self.effects;
        for emitter in [
            &mut e.sparks, &mut e.thrust, &mut e.hover, &mut e.puff, &mut e.drag, &mut e.land, &mut e.explode, &mut e.coin, &mut e.glitter, &mut e.exit,
        ] {
            emitter.clear();
        }
        e.finish.iter_mut().for_each(Emitter::clear);
        e.rubble.clear();
        if let Some(from) = self.checkpoints.last() {
            self.player = from.player.clone();
            self.player.holding = holding;
            self.next = from.next;
            (self.background, self.ground) = (from.background, from.ground);
            (self.line, self.block) = (from.line, from.block);
            self.broken = from.broken.clone();
            self.entry = from.entry;
            self.camera = from.camera.clone();
            (self.camera.width, self.camera.height) = (self.width, self.height);
            self.ceiling = from.ceiling;
            self.time = from.time;
            self.taken = from.taken.iter().map(|&i| (i, COIN_TIME)).collect();
            (self.streaking, self.ghosting) = (from.streaking, from.ghosting);
            self.effects.glitter.run(self.player.mode.flies());
            self.label = self.camera.x + self.width / 2.0;
        }
        self.mirror = f32::from(self.player.mirrored);
        self.resized = (self.size(), RESIZE_TIME);
        // The background and ground carry on from where the last attempt left them.
        self.scrolled_at = self.camera.x;
        self.since_start = 0.0;
        if !entrance {
            for i in 0..3 {
                self.waves.push(Wave {
                    from: 70.0, time: 0.31, age: i as f32 * -0.095, color: self.palette.primary, ring: true,
                    flow: Flow::Gathering, follows: true, ..Wave::default()
                });
            }
        }
        // Practice has its own song, which doesn't start over.
        if let (Some(audio), Some(song), false) = (audio, &self.song, self.practice) {
            audio.play_song(song, false);
        }
    }

    /// Starts the first attempt's music.
    pub fn begin(&self, audio: Option<&mut Audio>) {
        if let (Some(audio), Some(song)) = (audio, &self.song) {
            audio.stop_menu();
            audio.play_song(song, false);
        }
    }

    /// The size of the view, in units.
    pub fn view(&self) -> (f32, f32) {
        (self.width, self.height)
    }

    pub fn resize(&mut self, shape: f32) {
        (self.width, self.height) = view(shape);
        (self.camera.width, self.camera.height) = (self.width, self.height);
        self.lay_out();
    }

    fn lay_out(&mut self) {
        let mid = self.width / 2.0;
        let lift = (self.height - HEIGHT) / 2.0;
        self.buttons = Buttons::default();
        if self.menu.is_some() {
            self.open_menu();
        }
        if self.over().is_some() {
            self.buttons.list = vec![
                Button::new("GJ_replayBtn_001", mid - 100.0, 38.5 + lift, 1.0, Action::Retry),
                Button::new("GJ_menuBtn_001", mid + 100.0, 38.5 + lift, 1.0, Action::OpenLevels),
            ];
        }
        if matches!(self.phase, Phase::Done(t) if t >= RESULTS_AT) {
            let corner = (self.width - 17.0, self.height - 15.2);
            let hide = Button::new("hideBtn_001", corner.0, corner.1, 1.0, Action::Peek);
            self.buttons.list = vec![hide];
            if !self.peeking {
                self.buttons.list.extend([
                    Button::new("GJ_replayBtn_001", mid - 100.0, 38.5 + lift, 1.0, Action::RetryAll),
                    Button::new("GJ_menuBtn_001", mid + 100.0, 38.5 + lift, 1.0, Action::OpenLevels),
                    Button::new("sideBtn_death_001", mid - 82.0, 198.0 + lift, 0.88, Action::Locked),
                ]);
            }
        }
    }

    fn open_menu(&mut self) {
        self.menu = Some(Pause::new(self.view(), self.practice, &self.profile));
    }

    pub fn set_paused(&mut self, paused: bool, audio: Option<&mut Audio>) {
        if matches!(self.phase, Phase::Done(_)) || self.over().is_some() {
            return;
        }
        if paused {
            if !self.may_pause() {
                return;
            }
            self.press(false);
            self.open_menu();
        } else {
            self.menu = None;
            self.resumed = 0.0;
        }
        if let Some(audio) = audio {
            audio.pause_song(paused);
        }
    }

    /// Pausing over and over would slow the game down. Like the original,
    /// each attempt allows a few quick pauses and then ignores more of them.
    fn may_pause(&mut self) -> bool {
        if self.resumed >= QUICK_PAUSE {
            return true;
        }
        self.quick_pauses += 1;
        self.quick_pauses <= QUICK_PAUSES
    }

    /// Jumps, attempts and close calls since the last time, and whether the
    /// level was finished.
    pub fn take_news(&mut self) -> (Stats, bool) {
        (std::mem::take(&mut self.news), std::mem::take(&mut self.finished))
    }

    pub fn paused(&self) -> bool {
        self.menu.is_some()
    }

    /// Whether clicks go to buttons instead of the player.
    pub fn in_menu(&self) -> bool {
        self.paused() || self.over().is_some() || matches!(self.phase, Phase::Done(_))
    }

    pub fn peek(&mut self) {
        if let Some(menu) = &mut self.menu {
            menu.peek();
        } else if matches!(self.phase, Phase::Done(_)) {
            self.peeking = !self.peeking;
            self.lay_out();
        }
    }

    pub fn point_down(&mut self, assets: &Assets, x: f32, y: f32) {
        match &mut self.menu {
            Some(menu) => menu.press(assets, x, y),
            None => {
                self.buttons.press(assets, x, y);
            }
        }
    }

    /// Returns the volumes of music and sounds if they changed.
    pub fn point(&mut self, assets: &Assets, x: f32, y: f32) -> Option<(f32, f32)> {
        match &mut self.menu {
            Some(menu) => {
                menu.drag(assets, x, y).then(|| (menu.music.value, menu.sound.value))
            }
            None => {
                self.buttons.drag(assets, x, y);
                None
            }
        }
    }

    pub fn point_up(&mut self) -> Action {
        match &mut self.menu {
            Some(menu) => menu.release(),
            None => self.buttons.release(),
        }
    }

    pub fn set_volumes(&mut self, music: f32, sound: f32) {
        (self.profile.music, self.profile.sound) = (music, sound);
    }

    /// Starts over, or from the last checkpoint in practice.
    pub fn retry(&mut self, audio: Option<&mut Audio>) {
        let mut audio = audio;
        self.menu = None;
        if matches!(self.phase, Phase::Done(_)) {
            (self.attempt, self.jumps, self.clock) = (0, 0, 0.0);
        }
        self.restart(audio.as_deref_mut());
        if let (Some(audio), true) = (audio, self.practice) {
            audio.pause_song(false);
        }
        self.lay_out();
    }

    pub fn retry_all(&mut self, audio: Option<&mut Audio>) {
        self.checkpoints.clear();
        self.retry(audio);
    }

    /// Switches practice mode on or off, starting over either way.
    pub fn toggle_practice(&mut self, assets: &Assets, mut audio: Option<&mut Audio>) {
        self.practice = !self.practice;
        self.show_boxes = self.practice && self.on(Opt::ShowBoxes);
        if self.practice && audio.is_some() && self.practice_song.is_none() {
            self.practice_song =
                Song::load(assets.dir(), PRACTICE_SONG).map_err(|e| eprintln!("{e}")).ok();
        }
        if let (true, Some(audio), Some(song)) =
            (self.practice, audio.as_deref_mut(), &self.practice_song)
        {
            audio.play_song(song, true);
        }
        self.retry_all(audio);
    }

    pub fn place_checkpoint(&mut self) {
        if !self.practice || !matches!(self.phase, Phase::Running) || self.paused() {
            return;
        }
        self.checkpoints.push(Checkpoint {
            player: self.player.clone(),
            next: self.next,
            background: self.background,
            ground: self.ground,
            line: self.line,
            block: self.block,
            broken: self.broken.clone(),
            entry: self.entry,
            camera: self.camera.clone(),
            ceiling: self.ceiling,
            time: self.time,
            taken: self.taken.iter().map(|t| t.0).collect(),
            streaking: self.streaking,
            ghosting: self.ghosting,
        });
    }

    pub fn remove_checkpoint(&mut self) {
        if !self.paused() {
            self.checkpoints.pop();
        }
    }

    pub fn toggle_boxes(&mut self) {
        self.show_boxes = self.practice && !self.show_boxes;
    }

    pub fn press(&mut self, down: bool) {
        if matches!(self.phase, Phase::Running) {
            self.player.hold(down, &self.course, &mut self.events);
        } else {
            // Kept for the next attempt, so a held button jumps right away.
            self.player.holding = down;
        }
    }

    pub fn update(&mut self, assets: &Assets, dt: f32, mut audio: Option<&mut Audio>) {
        self.buttons.update(dt);
        if let Some(menu) = &mut self.menu {
            menu.buttons.update(dt);
            return;
        }
        match &mut self.phase {
            Phase::Running => {
                self.clock += dt;
                self.resumed += dt;
                self.owed += dt;
                let step = 1.0 / STEPS_PER_SECOND as f32;
                while self.owed >= step && matches!(self.phase, Phase::Running) {
                    self.owed -= step;
                    self.time += step;
                    self.step(assets, audio.as_deref_mut());
                }
            }
            Phase::Dead(since, best) => {
                *since += dt;
                let (now, best) = (*since, *best);
                if now >= self.wait(best) {
                    match self.over() {
                        None => self.restart(audio.as_deref_mut()),
                        Some(_) if self.buttons.list.is_empty() => self.lay_out(),
                        Some(_) => {}
                    }
                }
            }
            Phase::Leaving(since) => {
                *since += dt;
                self.time += dt;
                let over = *since >= EXIT_TIME;
                let wall = self.wall();
                self.camera.settle(wall, dt);
                if over {
                    self.finish(assets, audio.as_deref_mut());
                }
            }
            Phase::Done(since) => {
                let before = *since;
                *since += dt;
                let now = *since;
                self.time += dt;
                self.celebrate(before, now);
                if now > RESULTS_AT + COINS_AT
                    && let Some(prize) = &mut self.prize
                {
                    let mut sound = |name: &str| {
                        if let Some(audio) = &audio {
                            audio.play_sound(assets.dir(), name);
                        }
                    };
                    prize.update(dt, self.width / 2.0, &mut self.random, &mut sound);
                }
            }
        }
        self.animate(dt);
    }

    fn step(&mut self, assets: &Assets, mut audio: Option<&mut Audio>) {
        let before = self.player.mode;
        self.player.step(&self.course, &mut self.events);
        let x = self.player.x as f32;
        let dt = 1.0 / STEPS_PER_SECOND as f32;

        while let Some(o) = self.level.objects.get(self.next).filter(|o| o.x <= x) {
            self.next += 1;
            match (o.id, o.color) {
                _ if o.touch => {}
                (29, Some((color, time))) => self.background.start(color, time),
                (30, Some((color, time))) => self.ground.start(color, time),
                (104, Some((color, time))) => self.line.start(color, time),
                (105, Some((color, time))) => self.block.start(color, time),
                (32, _) => self.ghosting = true,
                (33, _) => self.ghosting = false,
                _ => self.entry = Entry::of(o.id).unwrap_or(self.entry),
            }
        }
        self.background.update(dt);
        self.ground.update(dt);
        self.line.update(dt);
        self.block.update(dt);

        self.camera.follow(&self.player, self.wall(), dt);

        for event in std::mem::take(&mut self.events) {
            match event {
                Event::Jumped => {
                    self.jumps += 1;
                    self.news.jumps += 1;
                }
                Event::Landed if !self.player.mode.flies() => {
                    self.effects.land.burst();
                    self.streaking = false;
                }
                Event::Landed => {}
                Event::Became(i) => {
                    let mode = self.player.mode;
                    self.effects.glitter.run(mode.flies());
                    self.streaking &= !mode.flies();
                    self.lit.push((i, 0.0));
                    let color = match mode {
                        Mode::Cube => continue,
                        Mode::Ship => PINK,
                        Mode::Ball => RED,
                        Mode::Ufo => ORANGE,
                    };
                    if mode != before {
                        self.flare(i, color);
                    }
                }
                Event::Resized(i) => {
                    let mini = self.player.mini;
                    self.resized = (if mini { 1.0 } else { self.player_size(true) }, 0.0);
                    self.lit.push((i, 0.0));
                    self.flare(i, if mini { SMALL } else { LARGE });
                    // Closes in on a player that shrinks, and bursts from one that grows.
                    self.waves.push(if mini {
                        Wave {
                            from: 50.0, time: 0.25, flow: Flow::Gathering, color: SMALL, follows: true, behind: true,
                            ..Wave::default()
                        }
                    } else {
                        Wave {
                            from: 10.0, to: 40.0, time: 0.3, color: LARGE, follows: true, behind: true,
                            ..Wave::default()
                        }
                    });
                    let (x, y) = (self.course.boxes[i].x as f32, self.course.boxes[i].y as f32);
                    let color = if mini { SMALL } else { LARGE };
                    self.bolt = Some(Bolt::new((x, y), self.bolt_from(x), color, &mut self.random));
                }
                Event::Broke(i) => {
                    self.broken.push(i);
                    let b = self.course.boxes[i];
                    match Emitter::load(assets.dir(), "glassDestroy01", self.block.now) {
                        Ok(mut pieces) => {
                            pieces.burst();
                            self.effects.rubble.push((b.x as f32, b.y as f32, pieces));
                        }
                        Err(e) => eprintln!("{e}"),
                    }
                }
                Event::Coin(i) => {
                    self.taken.push((i, -EFFECT_DELAY));
                    let b = self.course.boxes[i];
                    let wave = || Wave {
                        x: b.x as f32, y: b.y as f32, color: rgb(255, 255, 0), behind: true,
                        age: -EFFECT_DELAY, ..Wave::default()
                    };
                    self.waves.push(Wave {
                        from: 25.0, time: 0.35, opacity: 0.75, flow: Flow::Steady, ..wave()
                    });
                    self.waves.push(Wave { from: 20.0, to: 62.0, time: 0.4, ring: true, ..wave() });
                    self.effects.coin.burst();
                }
                Event::Near(i) => {
                    let b = self.course.boxes[i];
                    self.waves.push(Wave {
                        x: b.x as f32, y: b.y as f32, from: 10.0, to: 55.0, time: 0.4,
                        opacity: 0.5, ring: true, ..Wave::default()
                    });
                }
                Event::Boosted(i) => {
                    self.streaking = true;
                    let b = self.course.boxes[i];
                    let wave = || Wave { x: b.x as f32, y: b.y as f32, ..Wave::default() };
                    let color = match b.id {
                        140 | 141 => PINK,
                        67 | 84 => CYAN,
                        _ => YELLOW,
                    };
                    self.waves.push(match b.id {
                        36 | 84 | 141 => {
                            self.lit.push((i, 0.0));
                            Wave {
                                from: 35.0, time: 0.4, flow: Flow::Gathering, color,
                                behind: true, ..wave()
                            }
                        }
                        _ => Wave {
                            from: 14.0, to: 45.0, time: 0.3, opacity: 0.6,
                            color, behind: true, ..wave()
                        },
                    });
                    if matches!(b.id, 67 | 84) {
                        self.rush();
                    }
                }
                Event::Turned(i) => {
                    self.streaking = true;
                    self.lit.push((i, 0.0));
                    let id = self.course.boxes[i].id;
                    self.flare(i, if id == 10 { BLUE } else { YELLOW });
                    self.rush();
                }
                Event::Mirrored(i) => {
                    self.lit.push((i, 0.0));
                    let id = self.course.boxes[i].id;
                    self.flare(i, if id == 45 { ORANGE } else { CYAN });
                }
                Event::Triggered(i) => {
                    let (b, objects) = (self.course.boxes[i], &self.level.objects);
                    let hit = |o: &&Object| o.touch && o.id == b.id && o.order == b.order;
                    if let Some((color, time)) = objects.iter().find(hit).and_then(|o| o.color) {
                        let part = match b.id {
                            29 => &mut self.background,
                            104 => &mut self.line,
                            105 => &mut self.block,
                            _ => &mut self.ground,
                        };
                        part.start(color, time);
                    }
                }
                Event::Died => {
                    self.die(assets, audio.as_deref_mut());
                    return;
                }
            }
        }
        if x >= self.wall() - EXIT_BEFORE {
            self.phase = Phase::Leaving(0.0);
        }
    }

    /// Where lightning toward something at `x` starts: above the screen.
    fn bolt_from(&mut self, x: f32) -> (f32, f32) {
        (x - 50.0 + self.random.unit() * 150.0, self.camera.y - FLOOR + self.height + 50.0)
    }

    /// Lightning makes the background and the floor flicker.
    fn lit_up(&self, color: [f32; 3]) -> [f32; 3] {
        let on = self.bolt.as_ref().is_some_and(|b| b.age < 0.1 || (0.16..0.21).contains(&b.age));
        // Black stays black.
        if on && color != [0.0; 3] { scenery::brighten(color, 0.2, 0.25) } else { color }
    }

    /// The light a portal gives off when it is used.
    fn flare(&mut self, index: usize, color: [f32; 3]) {
        let b = self.course.boxes[index];
        self.waves.push(Wave {
            x: b.x as f32, y: b.y as f32, from: 50.0, time: 0.35, flow: Flow::Flare, color,
            behind: true, age: -EFFECT_DELAY, ..Wave::default()
        });
    }

    /// Lines of light in the direction gravity now pulls.
    fn rush(&mut self) {
        if self.on(Opt::NoGravityEffect) {
            return;
        }
        let up = self.player.flipped;
        let mut unit = || self.random.unit();
        let lines = (0..STREAKS)
            .map(|_| (unit(), 1.2 + 2.6 * unit(), 0.05 * unit(), 0.15 + 0.35 * unit()))
            .collect();
        let color = if up { YELLOW } else { rgb(60, 200, 255) };
        self.streaks.push(Streaks { age: 0.0, up, color, lines });
    }

    pub fn percent(&self) -> u32 {
        (self.done() * 100.0) as u32
    }

    /// The share of the level that has passed.
    fn done(&self) -> f32 {
        if matches!(self.phase, Phase::Done(_)) {
            return 1.0;
        }
        (self.player.x as f32 / (self.wall() - FULL_BEFORE)).clamp(0.0, 0.9999)
    }

    /// How far the run is, at the top of the screen.
    fn draw_progress(&self, canvas: &mut Canvas) {
        const Y: f32 = 312.2;
        // Half the length of the part that fills up.
        const HALF_BAR: f32 = 101.3;
        let mid = canvas.width / 2.0;
        canvas.stick(2.0);
        let bar = self.on(Opt::ProgressBar);
        if bar {
            let look = Look::tinted(self.palette.primary);
            canvas.tile("sliderBar2", mid - HALF_BAR, Y - 2.6, HALF_BAR * 2.0 * self.done(), 5.2, look);
            canvas.sprite("slidergroove_02", mid, Y, PLAIN);
        }
        if self.on(Opt::Percentage) {
            let share = self.done() * 100.0;
            let text = if self.on(Opt::Decimals) && share < 100.0 {
                format!("{share:.2}%")
            } else {
                format!("{}%", share as u32)
            };
            let half = canvas.assets.text_width(FONT, &text) * 0.25;
            let x = if bar { mid + 111.7 + half } else { mid };
            canvas.text(FONT, &text, x, Y, 0.5, PLAIN);
        }
        canvas.stick(0.0);
    }

    fn die(&mut self, assets: &Assets, audio: Option<&mut Audio>) {
        let percent = self.percent();
        let record =
            if self.practice { &mut self.progress.practice } else { &mut self.progress.best };
        self.news.close_call |= percent > 95 && !self.practice;
        // Practice keeps its best quietly.
        let best = percent > *record && !self.practice;
        if percent > *record {
            *record = percent;
            self.progress.save(self.number);
        }
        self.phase = Phase::Dead(0.0, best);
        for e in [&mut self.effects.drag, &mut self.effects.sparks, &mut self.effects.thrust] {
            e.run(false);
        }
        self.effects.explode.burst();
        if self.profile.explode {
            self.shatter(assets);
        }
        if self.death() == 1 {
            self.waves.push(Wave {
                x: self.player.x as f32, y: self.player.y as f32, from: 10.0, to: 70.0, time: 0.5,
                opacity: 0.6, color: self.palette.primary, ..Wave::default()
            });
        }
        if let Some(audio) = audio {
            if !self.practice {
                audio.stop_song();
            }
            audio.play_sound(assets.dir(), "explode_11.ogg");
        }
    }

    /// Cuts the icon into uneven pieces and throws them.
    fn shatter(&mut self, assets: &Assets) {
        let icon = self.profile.icon(self.shape());
        let layers = [("_2_001", self.palette.secondary), ("_001", self.palette.primary)]
            .map(|(part, color)| (assets.frame(&format!("{icon}{part}")), color));
        let half = match self.player.mode {
            Mode::Cube => (15.5, 15.5),
            Mode::Ship => (19.0, 12.0),
            Mode::Ball => (18.0, 18.0),
            Mode::Ufo => (19.0, 8.5),
        };
        let scale = self.player_size(self.player.mini);
        let mut cuts = |half: f32| {
            let mut at = vec![-half];
            while at[at.len() - 1] < half - 6.0 {
                at.push(at[at.len() - 1] + 5.0 + self.random.unit() * 9.0);
            }
            *at.last_mut().unwrap() = half;
            at
        };
        let columns = cuts(half.0);
        let rows = cuts(half.1);
        let turn = -(self.player.rotation as f32).to_radians();
        for c in columns.windows(2) {
            for r in rows.windows(2) {
                let (mx, my) = ((c[0] + c[1]) / 2.0, (r[0] + r[1]) / 2.0);
                let pieces: Vec<_> = layers
                    .iter()
                    .filter_map(|&(frame, color)| {
                        let (f, x, y) = cut(frame?, (c[0], c[1]), (r[0], r[1]))?;
                        Some((f, x - mx, y - my, color))
                    })
                    .collect();
                if pieces.is_empty() {
                    continue;
                }
                let mut random = |low: f32, high: f32| low + self.random.unit() * (high - low);
                self.shards.push(Shard {
                    layers: pieces,
                    x: self.player.x as f32 + (mx * turn.cos() - my * turn.sin()) * scale,
                    y: self.player.y as f32 + (mx * turn.sin() + my * turn.cos()) * scale,
                    vx: mx * 4.0 + random(-20.0, 140.0),
                    vy: my * 5.0 + random(160.0, 420.0),
                    rotation: self.player.rotation as f32,
                    spin: random(-500.0, 500.0),
                    size: (c[1] - c[0]).min(r[1] - r[0]) / 2.0 * scale,
                    scale,
                });
            }
        }
    }

    /// What the player is right now.
    fn shape(&self) -> Kind {
        match self.player.mode {
            Mode::Cube => Kind::Cube,
            Mode::Ship => self.profile.flyer(),
            Mode::Ball => Kind::Ball,
            Mode::Ufo => Kind::Ufo,
        }
    }

    fn player_size(&self, mini: bool) -> f32 {
        if mini { MINI_SIZE as f32 } else { 1.0 }
    }

    /// How large the player is drawn; it springs to a new size.
    fn size(&self) -> f32 {
        let (from, since) = self.resized;
        let to = self.player_size(self.player.mini);
        if since >= RESIZE_TIME { to } else { from + (to - from) * elastic_out(since / RESIZE_TIME, 0.3) }
    }

    /// The coins collected before or on this attempt.
    fn coins(&self) -> [bool; 3] {
        let mut coins = self.progress.coins;
        let all = self.course.boxes.iter().enumerate().filter(|(_, b)| b.id == 142);
        for (coin, (i, _)) in coins.iter_mut().zip(all) {
            *coin |= self.taken.iter().any(|t| t.0 == i);
        }
        coins
    }

    fn finish(&mut self, assets: &Assets, audio: Option<&mut Audio>) {
        let before = earned(&load_results());
        let old = self.progress.coins;
        if self.practice {
            self.progress.practice = 100;
        } else {
            self.progress.best = 100;
            self.progress.coins = self.coins();
        }
        self.progress.save(self.number);
        self.finished = true;
        let after = earned(&load_results());
        let coins = self.progress.coins;
        self.prize = Some(Prize::new(old, coins, [before[0], before[2]], [after[0], after[2]]));
        self.phase = Phase::Done(0.0);
        self.effects.glitter.run(false);
        let (x, y) = self.exit();
        let wave = || Wave { x, y, color: self.palette.primary, ..Wave::default() };
        self.waves.push(Wave { from: 45.0, to: 200.0, time: 0.5, ..wave() });
        for i in 0..6 {
            self.waves.push(Wave {
                from: 5.0, to: 550.0, time: 0.65, age: i as f32 * -0.045, ring: true,
                flow: Flow::Steady, ..wave()
            });
        }
        // No two beams in a row point the same way.
        self.beams = (0..BEAMS)
            .map(|i| {
                let side = if i % 4 < 2 { -1.0 } else { 1.0 };
                let angle = side * (3.0 + 40.0 * self.random.unit());
                let strong = i % 4 == 3;
                (angle, 2.0 + 2.5 * self.random.unit(), if strong { 0.9 } else { 0.45 })
            })
            .collect();
        // The song plays on behind the results, as in the original.
        if let Some(audio) = audio {
            audio.play_sound(assets.dir(), "endStart_02.ogg");
        }
    }

    /// The point on the wall the player vanished into.
    fn exit(&self) -> (f32, f32) {
        (self.wall() - 15.0, self.camera.y - FLOOR + self.height / 2.0)
    }

    /// A burst of light with thin rings running ahead of it.
    fn flash(&mut self, x: f32, y: f32, size: f32) {
        let color = self.palette.primary;
        self.waves.push(Wave {
            x, y, from: 10.0, to: size, time: 0.6, opacity: 0.7, color, ..Wave::default()
        });
        for i in 0..5 {
            let to = size * (0.6 + 0.4 * i as f32);
            self.waves.push(Wave {
                x, y, from: 5.0, to, time: 0.8, opacity: 0.9, color, ring: true, ..Wave::default()
            });
        }
    }

    /// What happens after the exit, between two moments.
    fn celebrate(&mut self, before: f32, now: f32) {
        let passed = |at: f32| before < at && now >= at;
        let (left, bottom) = (self.camera.x, self.camera.y - FLOOR);
        if passed(TITLE_AT - 0.06) {
            self.effects.finish.iter_mut().for_each(Emitter::burst);
        }
        if passed(TITLE_AT) {
            self.flash(left + self.width / 2.0, bottom + self.height / 2.0 + 20.0, 200.0);
        }
        // Small fireworks around the title.
        const EVERY: f32 = 0.16;
        let next = (before / EVERY).floor() * EVERY + EVERY;
        if passed(next) && now > TITLE_AT && now < RESULTS_AT + 0.3 {
            let x = left + self.width * (0.15 + 0.7 * self.random.unit());
            let y = bottom + self.height * (0.2 + 0.6 * self.random.unit());
            let color = [self.palette.primary, self.palette.secondary, [1.0; 3]][(self.random.unit() * 3.0) as usize % 3];
            self.waves.push(Wave {
                x, y, from: 8.0, to: 45.0, time: 0.5, opacity: 0.8, color, ..Wave::default()
            });
        }
        if passed(RESULTS_AT) {
            self.lay_out();
        }
    }

    /// Where the player is drawn: position in the level, and rotation.
    fn pose(&self) -> (f32, f32, f32) {
        let (x, y, turn) =
            (self.player.x as f32, self.player.y as f32, self.player.rotation as f32);
        let Phase::Leaving(since) = self.phase else { return (x, y, turn) };
        // Swings back, up over the middle and down into the wall, spinning.
        let t = ((since - 0.02) / EXIT_TIME).clamp(0.0, 1.0);
        let u = t.powf(1.2);
        let v = 1.0 - u;
        let curve = |a: f32, b: f32, c: f32, d: f32| {
            v * v * v * a + 3.0 * v * v * u * b + 3.0 * v * u * u * c + u * u * u * d
        };
        let middle = self.camera.y - FLOOR + self.height / 2.0;
        (
            x + curve(0.0, -8.0, 57.0, EXIT_BEFORE + 53.0),
            curve(y, y + 3.0, middle + 164.0, y + 0.33 * (y - middle) - 36.0),
            turn + 360.0 * t.powf(1.52),
        )
    }

    /// Everything that only matters for looks.
    fn animate(&mut self, dt: f32) {
        self.since_start += dt;
        let turn = if self.player.mirrored { dt } else { -dt } / MIRROR_TIME;
        self.mirror = (self.mirror + turn).clamp(0.0, 1.0);
        self.scroll += (self.camera.x - self.scrolled_at) * (1.0 - 2.0 * mirrored(self.mirror));
        self.scrolled_at = self.camera.x;
        self.pulse = self.song.as_ref().map_or(0.5, |s| s.beat(self.time));
        for (_, age) in &mut self.taken {
            *age += dt;
        }

        for (_, age) in &mut self.lit {
            *age += dt;
        }

        let running = matches!(self.phase, Phase::Running);
        let (x, y, turn) = self.pose();
        self.resized.1 += dt;
        let mode = self.player.mode;
        let flying = mode == Mode::Ship;
        let (size, half) = (self.size(), self.player.half() as f32);
        let slide = if mode != Mode::Cube { dt } else { -dt } / ROOM_TIME;
        self.ceiling = (self.ceiling + slide).clamp(0.0, 1.0);

        let r = &mut self.random;
        let e = &mut self.effects;
        e.drag.run(running && self.player.grounded && !mode.flies());
        e.sparks.run(running && flying);
        e.thrust.run(running && flying && self.player.holding);
        e.hover.run(running && mode == Mode::Ufo);
        e.puff.run(running && mode == Mode::Ufo && self.player.holding);
        let up = self.player.up() as f32;
        e.drag.upside_down = self.player.flipped;
        e.land.upside_down = self.player.flipped;
        e.sparks.upside_down = self.player.flipped;
        e.thrust.upside_down = self.player.flipped;
        e.hover.upside_down = self.player.flipped;
        e.puff.upside_down = self.player.flipped;
        e.drag.update(dt, x - 10.0 * size, y - (half - 2.0) * up, r);
        // The bottom of the ship's engine or the UFO, where the trail starts as well.
        let (sin, cos) = (-turn.to_radians()).sin_cos();
        let engine = |(dx, dy): (f32, f32)| {
            let (dx, dy) = (dx * size, dy * up * size);
            (x + dx * cos - dy * sin, y + dx * sin + dy * cos)
        };
        let from = engine(if mode == Mode::Ufo { SAUCER } else { ENGINE });
        e.sparks.update(dt, from.0, from.1, r);
        e.thrust.update(dt, from.0, from.1, r);
        e.hover.update(dt, from.0, from.1, r);
        e.puff.update(dt, from.0, from.1, r);
        for (px, py, pieces) in &mut e.rubble {
            pieces.update(dt, *px, *py, r);
        }
        e.land.update(dt, x, y - half * up, r);
        e.explode.update(dt, x, y, r);
        if let Some((i, _)) = self.taken.last() {
            let b = self.course.boxes[*i];
            e.coin.update(dt, b.x as f32, b.y as f32, r);
        }
        let middle = (self.camera.x + self.width / 2.0, self.camera.y - FLOOR + self.height / 2.0);
        e.glitter.update(dt, middle.0, middle.1, r);
        for finish in &mut e.finish {
            finish.update(dt, middle.0, middle.1 + 40.0, r);
        }
        let wall = self.level.objects.last().map_or(0.0, |o| o.x) + WALL_AFTER;
        e.exit.run(wall - self.camera.x < self.width + 100.0);
        e.exit.update(dt, wall, middle.1, r);
        // Coins from earlier runs don't sparkle.
        let coins = self.course.boxes.iter().filter(|b| b.id == 142);
        let had: Vec<_> = coins.zip(self.had).filter(|c| c.1).map(|c| (c.0.x as f32, c.0.y as f32)).collect();
        for (i, px, py, emitter) in &mut e.objects {
            let near = (*px - middle.0).abs() < self.width * 0.6;
            let o = &self.level.objects[*i];
            let gone = o.id == 142
                && self.taken.iter().any(|t| {
                    let b = &self.course.boxes[t.0];
                    b.x as f32 == o.x && b.y as f32 == o.y
                });
            let gone = gone || (o.id == 142 && had.contains(&(o.x, o.y)));
            emitter.run(near && !gone);
            emitter.update(dt, *px, *py, r);
        }
        for s in &mut self.streaks {
            s.age += dt;
        }
        self.streaks.retain(|s| s.age < STREAK_TIME + 0.1);

        for (_, _, age) in &mut self.trail {
            *age += dt;
        }
        self.trail.retain(|t| t.2 < TRAIL_TIME);
        let leaving = if let Phase::Leaving(since) = self.phase { Some(since) } else { None };
        if mode.flies() && (running || leaving.is_some()) {
            self.trail.push((from.0, from.1, 0.0));
        } else if self.streaking && running {
            self.trail.push((x, y, 0.0));
        }
        for g in &mut self.ghosts {
            g.3 += dt;
        }
        self.ghosts.retain(|g| g.3 < GHOST_TIME);
        let ghosts = leaving.or((self.ghosting && running).then_some(self.time));
        if ghosts.is_some_and(|t| (t / GHOST_EVERY) as u32 != ((t - dt) / GHOST_EVERY) as u32) {
            self.ghosts.push((x, y, turn, 0.0));
        }
        self.bolt = self.bolt.take().filter(|b| b.age < BOLT_TIME);
        if let Some(bolt) = &mut self.bolt {
            bolt.age += dt;
        }
        self.waves.retain_mut(|w| {
            if w.follows {
                (w.x, w.y) = (x, y);
            }
            w.update(dt)
        });
        for s in &mut self.shards {
            s.vy -= 1100.0 * dt;
            s.x += s.vx * dt;
            s.y += s.vy * dt;
            s.rotation += s.spin * dt;
            if s.y < s.size {
                s.y = s.size;
                s.vy = s.vy.abs() * 0.5;
                s.vx *= 0.8;
                s.spin *= 0.6;
            }
        }
    }

    pub fn draw(&self, canvas: &mut Canvas) {
        let (cx, cy) = (self.camera.x, self.camera.y);
        // Level coordinates to screen.
        let (ox, oy) = (-cx, FLOOR - cy);
        let start = -(self.scroll * PARALLAX).rem_euclid(BACKGROUND_SIZE);
        let mut x = start;
        while x < canvas.width {
            canvas.stretch(
                "game_bg_01_001", x, -cy * PARALLAX, BACKGROUND_SIZE, BACKGROUND_SIZE,
                Look::tinted(self.lit_up(self.background.now)),
            );
            x += BACKGROUND_SIZE;
        }

        canvas.mirror = mirrored(self.mirror);
        let first = self.level.objects.partition_point(|o| o.x < cx - 70.0);
        let last = self.level.objects.partition_point(|o| o.x < cx + canvas.width + 70.0);
        let mut order: Vec<(i32, usize)> = (first..last)
            .flat_map(|i| scenery::layers(self.level.objects[i].id).into_iter().map(move |l| (l, i)))
            .collect();
        order.sort_unstable();
        let split = order.partition_point(|(layer, _)| *layer < scenery::FRONT);
        // The light of a portal shines on its back half.
        let backs = order.partition_point(|(layer, _)| *layer <= scenery::PORTAL_BACK);
        for &(layer, i) in &order[..backs] {
            self.draw_object(canvas, layer, i, ox, oy);
        }
        for wave in self.waves.iter().filter(|w| w.behind) {
            wave.draw(canvas, ox, oy);
        }
        if let Some(bolt) = &self.bolt {
            bolt.draw(canvas, ox, oy);
        }
        self.effects.coin.draw(canvas, ox, oy, true);
        for &(layer, i) in &order[backs..split] {
            self.draw_object(canvas, layer, i, ox, oy);
        }
        for (.., emitter) in &self.effects.objects {
            emitter.draw(canvas, ox, oy, true);
        }
        for c in &self.checkpoints {
            let x = c.player.x as f32 + ox;
            let seen = (x.min(canvas.width - x) / EDGE).clamp(0.0, 1.0);
            let y = c.player.y as f32 + oy;
            canvas.sprite("checkpoint_01_001", x, y, PLAIN.opacity(seen));
        }
        self.effects.glitter.draw(canvas, ox, oy, true);
        let e = &self.effects;
        for e in [&e.drag, &e.sparks, &e.thrust, &e.hover, &e.puff] {
            e.draw(canvas, ox, oy, true);
        }
        self.draw_trail(canvas, ox, oy);
        canvas.anchor = Some(self.pose().0 + ox);
        self.draw_player(canvas, ox, oy);
        canvas.anchor = None;
        for &(index, age) in &self.taken {
            self.draw_taken(canvas, index, age, ox, oy);
        }
        for &(layer, i) in &order[split..] {
            self.draw_object(canvas, layer, i, ox, oy);
        }
        self.draw_beams(canvas, ox, oy);
        self.draw_wall(canvas, ox, oy);
        for wave in self.waves.iter().filter(|w| !w.behind) {
            wave.draw(canvas, ox, oy);
        }
        self.draw_shards(canvas, ox, oy);
        if let Phase::Dead(since, _) = self.phase
            && self.death() > 1
            && let Some(name) = death_frame(canvas.assets, self.death(), since)
        {
            let at = (self.player.x as f32 + ox, self.player.y as f32 + oy);
            canvas.sprite(&name, at.0, at.1, Look { additive: true, ..PLAIN });
        }
        for emitter in [&self.effects.land, &self.effects.explode] {
            emitter.draw(canvas, ox, oy, true);
        }

        // A room's floor and ceiling slide in from the edges of the screen.
        let (inside, inset) = (gentle(self.ceiling), self.camera.inset);
        let from = if self.player.mode == Mode::Cube { oy } else { oy.max(0.0) };
        let floor = from + (inset - from) * inside;
        let label_x = canvas.across(self.label + ox);
        canvas.mirror = 0.0;
        ground(canvas, floor, self.scroll, self.lit_up(self.ground.now), self.line.now, false);
        if self.ceiling > 0.0 {
            let top = self.height - inset * inside;
            ground(canvas, top, self.scroll, self.lit_up(self.ground.now), self.line.now, true);
        }
        let label = format!("Attempt {}", self.attempt);
        let hide = if self.practice { Opt::HidePracticeAttempts } else { Opt::HideAttempts };
        let label = if self.on(hide) { String::new() } else { label };
        canvas.text(FONT, &label, label_x, self.height / 2.0 + 82.5 - cy, 1.0, PLAIN);
        for finish in &self.effects.finish {
            finish.draw(canvas, ox, oy, true);
        }
        self.draw_streaks(canvas);
        if self.show_boxes || (self.on(Opt::DeathBoxes) && matches!(self.phase, Phase::Dead(..))) {
            canvas.mirror = mirrored(self.mirror);
            self.draw_boxes(canvas, ox, oy);
            canvas.mirror = 0.0;
        }
        if self.practice && !self.on(Opt::HidePracticeButtons) {
            self.draw_practice(canvas);
        }
        self.draw_progress(canvas);
        self.draw_messages(canvas);
    }

    /// Whether a level object is the one with this box.
    fn is_box(&self, index: usize, o: &Object) -> bool {
        let b = &self.course.boxes[index];
        b.x as f32 == o.x && b.y as f32 == o.y
    }

    /// Whether the coin with this box was collected in an earlier run.
    fn had_coin(&self, index: usize) -> bool {
        let coins = self.course.boxes.iter().enumerate().filter(|(_, b)| b.id == 142);
        coins.zip(self.had).any(|((i, _), had)| had && i == index)
    }

    /// A collected coin hops up, then drops away.
    fn draw_taken(&self, canvas: &mut Canvas, index: usize, age: f32, ox: f32, oy: f32) {
        if age >= COIN_TIME {
            return;
        }
        let age = age.max(0.0);
        let b = &self.course.boxes[index];
        let x = b.x as f32 + ox;
        let hop = if age < COIN_RISE_TIME {
            COIN_RISE * (1.0 - (1.0 - age / COIN_RISE_TIME).powi(2))
        } else {
            COIN_RISE - 1400.0 * (age - COIN_RISE_TIME).powi(2)
        };
        let seen = (x.min(canvas.width - x) / EDGE).clamp(0.0, 1.0);
        let left = ((COIN_TIME - age) / 0.2).min(1.0);
        let frame = (self.time * 10.0) as usize % 4 + 1;
        let look = PLAIN.opacity(seen * left);
        let kind = if self.had_coin(index) { "b_01" } else { "01" };
        canvas.sprite(&format!("secretCoin_{kind}_{frame:03}"), x, b.y as f32 + oy + hop, look);
    }

    fn draw_object(&self, canvas: &mut Canvas, layer: i32, index: usize, ox: f32, oy: f32) {
        let o = &self.level.objects[index];
        let (mut x, mut y) = (o.x + ox, o.y + oy);
        let still = self.entry == Entry::Still;
        let seen = if still { 1.0 } else { (x.min(canvas.width - x) / EDGE).clamp(0.0, 1.0) };
        let opacity = seen;
        // What belongs above or below the screen stays hidden, even where the
        // entry effect would move it into view.
        let half = scenery::height(canvas.assets, o.id) / 2.0;
        if y - half > canvas.height || y + half < 0.0 {
            return;
        }
        let (dx, dy, scale) = self.entry.place(seen, y > self.height / 2.0);
        (x, y) = (x + dx, y + dy);
        if o.id == 143 && self.broken.iter().any(|i| self.is_box(*i, o)) {
            return;
        }
        if o.id == 142 && self.taken.iter().any(|(i, _)| self.is_box(*i, o)) {
            return;
        }
        let flash = self.lit.iter().find(|(i, _)| self.is_box(*i, o)).map_or(0.0, |(_, age)| {
            (age / 0.05).min((0.35 - age) / 0.25).clamp(0.0, 1.0)
        });
        let still = matches!(o.id, 36 | 84 | 141) && self.on(Opt::NoOrbScale);
        let pose = Pose {
            x, y, scale, opacity, ring: self.ring, time: self.time, flash,
            pulse: if still { 1.0 } else { self.pulse },
            palette: self.palette,
            block: self.block.now,
            light: scenery::light(self.background.now, self.palette.primary),
            had: o.id == 142
                && (0..self.course.boxes.len()).any(|i| self.is_box(i, o) && self.had_coin(i)),
        };
        canvas.anchor = Some(x);
        scenery::draw(canvas, o, layer, &pose);
        canvas.anchor = None;
    }

    fn draw_streaks(&self, canvas: &mut Canvas) {
        for s in &self.streaks {
            for &(at, width, head, strength) in &s.lines {
                let t = (s.age - 0.05 + head) / STREAK_TIME;
                if !(0.0..1.0).contains(&t) {
                    continue;
                }
                let x = at * canvas.width;
                let front = t * (self.height + STREAK_LENGTH);
                let place = |y: f32| if s.up { y } else { self.height - y };
                // Brightest in the middle, fading toward both ends.
                const PARTS: usize = 10;
                for i in 0..PARTS {
                    let part = |i: usize| place(front - STREAK_LENGTH * i as f32 / PARTS as f32);
                    let bright = ((i as f32 + 0.5) / PARTS as f32 * std::f32::consts::PI).sin();
                    let look = Look { additive: true, ..Look::tinted(s.color) }
                        .opacity(strength * bright * (1.0 - t * 0.5));
                    let (a, b) = (part(i), part(i + 1));
                    canvas.shape([(x, a), (x + width, a), (x + width, b), (x, b)], look);
                }
            }
        }
    }

    fn draw_boxes(&self, canvas: &mut Canvas, ox: f32, oy: f32) {
        const LINE: f32 = 0.8;
        let frame = |canvas: &mut Canvas, x: f32, y: f32, w: f32, h: f32, color: [f32; 3]| {
            let look = Look::tinted(color);
            let (l, r, b, t) = (x - w, x + w, y - h, y + h);
            let mut bar = |l: f32, r: f32, b: f32, t: f32| {
                canvas.shape([(l, t), (r, t), (r, b), (l, b)], look)
            };
            bar(l, r, t - LINE, t);
            bar(l, r, b, b + LINE);
            bar(l, l + LINE, b, t);
            bar(r - LINE, r, b, t);
        };
        // Saw blades are round.
        let circle = |canvas: &mut Canvas, x: f32, y: f32, radius: f32, color: [f32; 3]| {
            const PARTS: usize = 32;
            let at = |i: usize, r: f32| {
                let (sin, cos) = (i as f32 / PARTS as f32 * std::f32::consts::TAU).sin_cos();
                (x + r * cos, y + r * sin)
            };
            for i in 0..PARTS {
                let inner = radius - LINE;
                let corners = [at(i, radius), at(i + 1, radius), at(i + 1, inner), at(i, inner)];
                canvas.shape(corners, Look::tinted(color));
            }
        };
        for b in &self.course.boxes {
            let x = b.x as f32 + ox;
            if x < -60.0 || x > self.width + 60.0 {
                continue;
            }
            if self.broken.iter().any(|&i| std::ptr::eq(b, &self.course.boxes[i])) {
                continue;
            }
            let color = match b.kind {
                Shape::Solid | Shape::Brick => rgb(0, 60, 255),
                Shape::Hazard => rgb(255, 0, 0),
                Shape::Trigger => continue,
                _ => rgb(0, 255, 0),
            };
            let (x, y) = (x, b.y as f32 + oy);
            match b.radius {
                Some(radius) => circle(canvas, x, y, radius as f32, color),
                None => frame(canvas, x, y, b.half_w as f32, b.half_h as f32, color),
            }
        }
        let (x, y) = (self.player.x as f32 + ox, self.player.y as f32 + oy);
        if self.practice && self.on(Opt::NoPlayerBox) {
            return;
        }
        let (half, core) = (self.player.half() as f32, self.player.core() as f32);
        frame(canvas, x, y, half, half, rgb(255, 0, 0));
        frame(canvas, x, y, core, core, rgb(0, 60, 255));
    }

    /// The boxes that say which keys place and remove checkpoints.
    fn draw_practice(&self, canvas: &mut Canvas) {
        let mid = canvas.width / 2.0;
        for (sprite, key, dx) in
            [("GJ_checkpointBtn_001", "Z", -28.1), ("GJ_removeCheckBtn_001", "X", 41.2)]
        {
            canvas.sprite(sprite, mid + dx, 40.0, PLAIN);
            canvas.text(FONT, key, mid + dx, 13.0, 0.55, PLAIN);
        }
    }

    fn draw_trail(&self, canvas: &mut Canvas, ox: f32, oy: f32) {
        for &(x, y, turn, age) in &self.ghosts {
            let look = Look { rotation: turn, additive: true, ..Look::scaled(0.55) };
            let look = Look { color: self.palette.primary, ..look }.opacity(0.6 * (1.0 - age / GHOST_TIME));
            let (sin, cos) = (-turn.to_radians()).sin_cos();
            let size = self.player_size(self.player.mini);
            // Only the rider of something that flies leaves one.
            let kind = if self.player.mode == Mode::Ball { Kind::Ball } else { Kind::Cube };
            let icon = format!("{}_001", self.profile.icon(kind));
            let (scale, up) = if self.player.mode.flies() { (0.55 * size, 5.0 * size) } else { (size, 0.0) };
            canvas.sprite(&icon, x + ox - up * sin, y + oy + up * cos, Look { scale: (scale, scale), ..look });
        }
        if self.on(Opt::NoPlayerTrail) {
            return;
        }
        // The rainbow and the flames have colours of their own.
        let color =
            if matches!(self.profile.trail, 2 | 7) { [1.0; 3] } else { self.palette.secondary };
        draw_ribbon(canvas, &self.trail, TRAIL_TIME, self.profile.trail, color, (ox, oy));
    }

    fn draw_player(&self, canvas: &mut Canvas, ox: f32, oy: f32) {
        let (x, y, turn) = self.pose();
        let (x, y) = (x + ox, y + oy);
        match self.phase {
            Phase::Running => {
                let odd = (self.since_start / BLINK) as u32 % 2 == 1;
                if self.attempt > 1 && self.since_start < BLINKS && odd {
                    return;
                }
            }
            Phase::Leaving(_) => {}
            Phase::Dead(..) | Phase::Done(_) => return,
        }
        let up = self.player.up() as f32;
        let grown = self.size();
        let icon = |canvas: &mut Canvas, kind: Kind, dx: f32, dy: f32, size: f32| {
            let (sin, cos) = (-turn.to_radians()).sin_cos();
            let (dx, dy, size) = (dx * grown, dy * grown, size * grown);
            let (px, py) = (x + dx * cos - dy * sin, y + dx * sin + dy * cos);
            let look = Look { scale: (size, size * up), rotation: turn, ..PLAIN };
            icons::draw(
                canvas, kind, self.profile.icons[kind as usize], px, py, look, &self.palette,
            );
        };
        match self.shape() {
            Kind::Cube => icon(canvas, Kind::Cube, 0.0, 0.0, 1.0),
            Kind::Ball => icon(canvas, Kind::Ball, 0.0, 0.0, 1.0),
            Kind::Ufo => {
                icon(canvas, Kind::Cube, 0.0, 5.0 * up, 0.55);
                icon(canvas, Kind::Ufo, 0.0, -7.0 * up, 1.0);
            }
            // The rider sits on a ship, but wears the jetpack.
            Kind::Jetpack => {
                icon(canvas, Kind::Jetpack, -7.0, 0.0, 0.8);
                icon(canvas, Kind::Cube, 0.0, 0.0, 0.75);
            }
            ship => {
                let flame = format!("shipfire{:02}_{:03}", self.profile.fire, self.flame(canvas));
                if self.player.holding && canvas.assets.has(&flame) {
                    let (sin, cos) = (-turn.to_radians()).sin_cos();
                    // The flames are drawn upright and have to point backwards.
                    let look =
                        Look { rotation: turn - 90.0, additive: true, ..Look::scaled(1.6 * grown) };
                    let (dx, dy) = (-30.0 * grown, ENGINE.1 * up * grown);
                    let at = (x + dx * cos - dy * sin, y + dx * sin + dy * cos);
                    canvas.sprite(&flame, at.0, at.1, look);
                }
                icon(canvas, Kind::Cube, 0.0, 5.0 * up, 0.55);
                icon(canvas, ship, 0.0, -5.0 * up, 1.0);
            }
        }
    }

    /// Which picture of the ship's flame to show now.
    fn flame(&self, canvas: &Canvas) -> u32 {
        let count = (1..)
            .take_while(|i| canvas.assets.has(&format!("shipfire{:02}_{i:03}", self.profile.fire)))
            .count() as u32;
        (self.time * 20.0) as u32 % count.max(1) + 1
    }

    fn draw_beams(&self, canvas: &mut Canvas, ox: f32, oy: f32) {
        let Phase::Done(since) = self.phase else { return };
        let left = 1.0 - (since - TITLE_AT) / 0.4;
        if left <= 0.0 {
            return;
        }
        let (x, y) = self.exit();
        let start = (x + ox, y + oy);
        for (i, &(angle, width, strength)) in self.beams.iter().enumerate() {
            let at = 0.03 + i as f32 * BEAM_EVERY;
            let grown = ((since - at) / 0.25).clamp(0.0, 1.0);
            if grown == 0.0 {
                continue;
            }
            let reach = grown * canvas.width * 1.3;
            let end = |degrees: f32| {
                let a = degrees.to_radians();
                (start.0 - a.cos() * reach, start.1 + a.sin() * reach)
            };
            let look = Look { additive: true, ..Look::tinted(self.palette.primary) }
                .opacity(strength * left.min(1.0));
            let (low, high) = (end(angle - width / 2.0), end(angle + width / 2.0));
            canvas.shape([start, low, high, start], look);
        }
    }

    fn draw_wall(&self, canvas: &mut Canvas, ox: f32, oy: f32) {
        let wall = self.wall() + ox;
        // The sparks fly ahead of the wall, so they show before it does.
        if wall > canvas.width + 60.0 {
            self.effects.exit.draw(canvas, ox, oy, true);
            return;
        }
        // Light along the wall, fading over a short way.
        const GLOW: usize = 24;
        for i in 0..GLOW {
            let left = 1.0 - (i as f32 + 0.5) / GLOW as f32;
            let look = Look { additive: true, ..Look::tinted(self.palette.primary) }.opacity(left.powf(1.3));
            canvas.stretch("square02b_001", wall - 16.0 - i as f32, 0.0, 1.0, self.height, look);
        }
        for column in 0..3 {
            let name = if column == 0 { "square_02_001" } else { "square_05_001" };
            for row in -4..16 {
                let look = Look { rotation: -90.0, ..PLAIN };
                let y = 15.0 + row as f32 * 30.0 + oy;
                canvas.sprite(name, wall + column as f32 * 30.0, y, look);
            }
        }
        self.effects.exit.draw(canvas, ox, oy, true);
    }

    fn draw_shards(&self, canvas: &mut Canvas, ox: f32, oy: f32) {
        let Phase::Dead(since, _) = self.phase else { return };
        let opacity = ((RETRY_BEST - since) / 0.4).clamp(0.0, 1.0);
        for s in &self.shards {
            let (sin, cos) = (-s.rotation.to_radians()).sin_cos();
            for &(frame, dx, dy, color) in &s.layers {
                let look = Look { rotation: s.rotation, color, opacity, ..Look::scaled(s.scale) };
                let (dx, dy) = (dx * s.scale, dy * s.scale);
                let (x, y) = (s.x + dx * cos - dy * sin, s.y + dx * sin + dy * cos);
                canvas.frame(frame, x + ox, y + oy, look);
            }
        }
    }

    fn end_title(&self) -> &'static str {
        if self.practice { "GJ_practiceComplete_001" } else { "GJ_levelComplete_001" }
    }

    fn draw_messages(&self, canvas: &mut Canvas) {
        let mid = canvas.width / 2.0;
        match self.phase {
            Phase::Dead(since, true) if self.over().is_none() => {
                let size = elastic_out((since - 0.03) / 0.4, 0.6);
                let middle = self.height / 2.0;
                canvas.sprite("GJ_newBest_001", mid, middle + 49.5 * size, Look::scaled(size));
                let text = format!("{}%", self.progress.best);
                canvas.text(FONT, &text, mid, middle - 3.7 * size, 0.8 * size, PLAIN);
            }
            Phase::Dead(..) if self.over().is_some() => self.draw_over(canvas),
            Phase::Done(since) => {
                let fall = ((since - RESULTS_AT) / RESULTS_DROP).clamp(0.0, 1.0);
                let left = 1.0 - ((since - RESULTS_AT) / TITLE_LEAVES).max(0.0).powf(2.2);
                if since > TITLE_AT && left > 0.0 {
                    let size = 1.1 * elastic_out((since - TITLE_AT) / 0.66, 0.6) * left;
                    let y = self.height / 2.0 + 35.0;
                    canvas.sprite(self.end_title(), mid, y, Look::scaled(size));
                }
                if fall > 0.0 {
                    self.draw_results(canvas, fall);
                }
            }
            _ => {}
        }
        if let Some(menu) = &self.menu {
            menu.draw(canvas, &Facts {
                name: LEVELS[self.number as usize - 1].0,
                progress: self.progress,
                percent: self.percent(),
                coins: self.coins(),
            });
        }
    }

    /// The board after dying, when it doesn't start over by itself.
    fn draw_over(&self, canvas: &mut Canvas) {
        let fall = (self.over().unwrap_or(0.0) / RESULTS_DROP).min(1.0);
        let mid = canvas.width / 2.0;
        canvas.fill([0.0; 3], 0.4 * fall);
        let lift = (self.height - HEIGHT) / 2.0;
        let up = (1.0 - bounce_out(fall)) * self.height + lift;
        draw_board_back(canvas, up, 290.0, 35.0, 0.65);
        draw_board_front(canvas, up, 290.0, 35.0);
        let name = LEVELS[self.number as usize - 1].0;
        canvas.text(FONT, name, mid, 228.7 + up, 1.0, PLAIN);
        canvas.text(FONT, &format!("Attempt {}", self.attempt), mid, 197.8 + up, 0.5, PLAIN);
        let dark = Look::tinted([0.0; 3]).opacity(125.0 / 255.0);
        canvas.sprite("GJ_progressBar_001", mid, 175.0 + up, dark);
        if self.percent() > 0 {
            canvas.progress("GJ_progressBar_001", mid, 175.0 + up, self.done(), rgb(0, 255, 0));
        }
        canvas.text(FONT, &format!("{}%", self.percent()), mid, 175.0 + up, 0.5, PLAIN);
        let time = self.clock as u32;
        canvas.text(GOLD_FONT, &format!("Jumps: {}", self.jumps), mid, 138.3 + up, 0.8, PLAIN);
        let time = format!("Time: {:02}:{:02}", time / 60, time % 60);
        canvas.text(GOLD_FONT, &time, mid, 114.1 + up, 0.8, PLAIN);
        for button in &self.buttons.list {
            button.draw(canvas, up - lift);
        }
    }

    fn draw_results(&self, canvas: &mut Canvas, fall: f32) {
        if self.peeking {
            canvas.fade = 0.4;
            self.buttons.draw(canvas);
            canvas.fade = 1.0;
            return;
        }
        let mid = canvas.width / 2.0;
        canvas.fill([0.0; 3], 0.4 * fall);
        let lift = (self.height - HEIGHT) / 2.0;
        let up = (1.0 - bounce_out(fall)) * self.height + lift;
        draw_board_back(canvas, up, 290.0, 35.0, 0.65);
        draw_chains(canvas, up, 290.0);
        draw_board_front(canvas, up, 290.0, 35.0);
        canvas.sprite(self.end_title(), mid, 240.5 + up, Look::scaled(0.8));
        let time = self.clock as u32;
        let lines = [
            format!("Attempts: {}", self.attempt),
            format!("Jumps: {}", self.jumps),
            format!("Time: {:02}:{:02}", time / 60, time % 60),
        ];
        for (i, line) in lines.iter().enumerate() {
            canvas.text(GOLD_FONT, line, mid, 198.0 - 24.0 * i as f32 + up, 0.8, PLAIN);
        }
        // The button in the corner doesn't move with the board.
        let (corner, board) = self.buttons.list.split_at(self.buttons.list.len().min(1));
        for button in board {
            button.draw(canvas, up - lift);
        }
        canvas.fade = 0.4;
        for button in corner {
            button.draw(canvas, 0.0);
        }
        canvas.fade = 1.0;
        if let Some(prize) = &self.prize {
            prize.draw_board(canvas, up);
            prize.draw_over(canvas, lift);
        }
    }

    /// Plays `inputs` (step numbers, alternately press and release) up to
    /// `until`, then `after` more seconds. For screenshots and tests; set
    /// `TANGENT_TRACE` to a file to log every step.
    pub fn replay(&mut self, assets: &Assets, inputs: &[u32], until: u32, after: f32) {
        let mut trace =
            std::env::var_os("TANGENT_TRACE").and_then(|f| std::fs::File::create(f).ok());
        let mut camera = Camera::new(self.width, self.height, true);
        for tick in 0..until {
            if let Some(file) = &mut trace {
                use std::io::Write;
                let (p, c, coins) = (&self.player, &camera, self.taken.len());
                // A failed write only means a shorter trace.
                _ = writeln!(file, "{tick} {} {} {} {} {} {coins}", p.x, p.y, p.rotation, c.x, c.y);
            }
            for (i, &at) in inputs.iter().enumerate() {
                if at == tick {
                    self.press(i % 2 == 0);
                }
            }
            self.owed = 0.0;
            let step = 1.0 / STEPS_PER_SECOND as f32;
            self.update(assets, step * 1.000_1, None);
            camera.follow(&self.player, self.wall(), step);
            if !matches!(self.phase, Phase::Running) {
                break;
            }
        }
        for _ in 0..(after * 60.0) as u32 {
            self.update(assets, 1.0 / 60.0, None);
        }
    }

    /// Plays one frame's worth of steps, pressing and letting go at `inputs`.
    pub fn film(&mut self, assets: &Assets, inputs: &[u32], from: u32, steps: u32) {
        let step = 1.0 / STEPS_PER_SECOND as f32;
        for tick in from..from + steps {
            for (i, &at) in inputs.iter().enumerate() {
                if at == tick {
                    self.press(i % 2 == 0);
                }
            }
            self.owed = 0.0;
            self.update(assets, step * 1.000_1, None);
        }
    }

    pub fn state(&self) -> String {
        let phase = match self.phase {
            Phase::Running => "running",
            Phase::Dead(..) => "dead",
            Phase::Leaving(_) => "reached the exit",
            Phase::Done(_) => "complete",
        };
        format!("{phase} at x = {:.2} after step {:.0}", self.player.x, self.player.x / RUN)
    }
}

/// Loads the pictures the player's trail, flames and death effect need.
pub fn load_effects(assets: &mut Assets, profile: &Profile) {
    let trail = format!("streak_{:02}_001", profile.trail);
    let mut done = Ok(());
    if !assets.has(&trail) {
        done = assets.load_image_low(&trail);
    }
    if profile.death > 1 && death_frame(assets, profile.death, 0.1).is_none() {
        done = done.and(assets.load_sheet(&format!("PlayerExplosion_{:02}", profile.death - 1)));
    }
    for i in 1.. {
        let flame = format!("shipfire{:02}_{i:03}", profile.fire);
        if profile.fire == 1 || !assets.dir().join(format!("{flame}.png")).is_file() {
            break;
        }
        if !assets.has(&flame) {
            done = done.and(assets.load_image_low(&flame));
        }
    }
    if let Err(e) = done {
        eprintln!("{e}");
    }
}

/// The share of the way across after some share of the time.
fn mirrored(t: f32) -> f32 {
    if t < 0.5 {
        0.5 * (2.0 * t).powf(MIRROR_EASE)
    } else {
        1.0 - 0.5 * (2.0 - 2.0 * t).powf(MIRROR_EASE)
    }
}

/// The picture of a death effect some time after dying.
fn death_frame(assets: &Assets, death: u32, since: f32) -> Option<String> {
    let name = format!("playerExplosion_{:02}_{:03}", death - 1, (since * 24.0) as u32 + 1);
    assets.has(&name).then_some(name)
}

/// The part of a sprite inside a rectangle given in units from its centre
/// (y up), and that part's own centre.
fn cut(f: Frame, xs: (f32, f32), ys: (f32, f32)) -> Option<(Frame, f32, f32)> {
    let unit = PIXELS_PER_UNIT;
    let left = f.offset.0 - f.w / 2.0;
    let top = f.offset.1 + f.h / 2.0;
    let u0 = (xs.0 * unit - left).max(0.0);
    let u1 = (xs.1 * unit - left).min(f.w);
    let v0 = (top - ys.1 * unit).max(0.0);
    let v1 = (top - ys.0 * unit).min(f.h);
    let (w, h) = (u1 - u0, v1 - v0);
    if w <= 0.5 || h <= 0.5 {
        return None;
    }
    // Sheets store rotated sprites turned 90° clockwise.
    let (x, y) = if f.rotated { (f.x + f.h - v1, f.y + u0) } else { (f.x + u0, f.y + v0) };
    let part = Frame { x, y, w, h, offset: (0.0, 0.0), ..f };
    Some((part, (left + u0 + w / 2.0) / unit, (top - v0 - h / 2.0) / unit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_keep_their_place() {
        let f = Frame { texture: 1, x: 10.0, y: 20.0, w: 40.0, h: 80.0, rotated: false, offset: (0.0, 0.0) };
        let (part, x, y) = cut(f, (0.0, 5.0), (5.0, 20.0)).unwrap();
        assert_eq!((part.x, part.y, part.w, part.h), (30.0, 20.0, 20.0, 20.0));
        assert_eq!((x, y), (2.5, 7.5));
        let (turned, ..) = cut(Frame { rotated: true, ..f }, (0.0, 5.0), (5.0, 20.0)).unwrap();
        assert_eq!((turned.x, turned.y, turned.w, turned.h), (70.0, 40.0, 20.0, 20.0));
        assert!(cut(f, (30.0, 40.0), (0.0, 5.0)).is_none());
    }

    #[test]
    fn camera_glides_from_one_ship_room_to_the_next() {
        let step = 1.0 / STEPS_PER_SECOND as f32;
        let mut camera = Camera::new(480.0, 384.0, false);
        let mut player = Player::default();
        (player.mode, player.room) = (Mode::Ship, (0.0, 300.0));
        for _ in 0..200 {
            camera.follow(&player, 1e6, step);
        }
        assert!((camera.y - 48.0).abs() < 0.01 && camera.inset == 42.0);
        player.room = (150.0, 450.0);
        for _ in 0..48 {
            camera.follow(&player, 1e6, step);
        }
        assert!((camera.y - 123.0).abs() < 1.0 && camera.inset == 42.0);
        for _ in 0..60 {
            camera.follow(&player, 1e6, step);
        }
        assert!((camera.y - 198.0).abs() < 0.01);
    }

    #[test]
    fn progress_survives_odd_files() {
        let p = Progress::parse("42 1 0 1").unwrap();
        assert_eq!((p.best, p.practice, p.coins), (42, 0, [true, false, true]));
        assert_eq!(Progress::parse("42 1 0 1 77").unwrap().practice, 77);
        assert_eq!(Progress::parse("900").unwrap().best, 100);
        assert!(Progress::parse("").is_none());
        // As the original shows them at 53% and 18%.
        assert_eq!(Progress::parse("53").unwrap().orbs(75), 31);
        assert_eq!(Progress::parse("18").unwrap().orbs(100), 14);
        assert_eq!(Progress::parse("100").unwrap().orbs(50), 50);
    }
}
