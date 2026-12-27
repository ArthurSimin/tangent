//! Playing a level.

use crate::{
    assets::{Assets, Frame, PIXELS_PER_UNIT},
    audio::{Audio, Song},
    level::{Level, Object},
    particles::{Emitter, Flow, Wave},
    physics::{Course, Event, Player, RUN, STEPS_PER_SECOND},
    render::{Canvas, HEIGHT, Look, PLAIN, level_view},
    runner::Random,
    scenery::{self, PRIMARY, Pose, SECONDARY},
    ui::{Action, Button, Buttons, bounce_out, elastic_out, ground, mix, rgb},
};
use std::path::PathBuf;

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
/// Time for the camera and the ceiling to settle around a ship.
const ROOM_TIME: f32 = 0.5;
/// The same when flying from one ship portal into another.
const NEXT_ROOM_TIME: f32 = 0.4;
const SHIP_ROOM: f32 = 300.0;
/// The exit wall stands this far past the last object, and the run ends
/// this far before the wall.
const WALL_AFTER: f32 = 340.0;
const EXIT_BEFORE: f32 = 304.0;
const EXIT_TIME: f32 = 1.02;
/// Seconds after the exit until the title, and until the results drop in.
const TITLE_AT: f32 = 2.2;
const RESULTS_AT: f32 = 3.7;
const RESULTS_DROP: f32 = 0.6;
/// Time between the beams of light from the exit, and how many there are.
const BEAM_EVERY: f32 = 0.19;
const BEAMS: usize = 9;
/// Pause after dying, and the longer one that shows a new best.
const RETRY: f32 = 1.0;
const RETRY_BEST: f32 = 1.45;
/// The cube blinks for this long after coming back.
const BLINK: f32 = 0.05;
const BLINKS: f32 = 0.3;
/// Objects fade in and out over this distance from the screen's edges.
const EDGE: f32 = 70.0;
const BACKGROUND_SIZE: f32 = 512.0 * 1.2;
const PARALLAX: f32 = 0.1;
const TRAIL_TIME: f32 = 0.3;
const TRAIL_WIDTH: f32 = 8.0;
/// Outlines of the cube left behind on the way into the exit.
const GHOST_EVERY: f32 = 0.05;
const GHOST_TIME: f32 = 0.4;
/// A collected coin rises this high, this long, and is gone after the last.
const COIN_RISE: f32 = 105.0;
const COIN_RISE_TIME: f32 = 0.42;
const COIN_TIME: f32 = 0.75;
/// Coin and portal effects show this long after the touch.
const EFFECT_DELAY: f32 = 0.03;

#[derive(Clone, Copy, PartialEq)]
enum Entry {
    Fade,
    Rise,
    Grow,
}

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

struct Move {
    from: f32,
    to: f32,
    since: f32,
    time: f32,
}

/// The bottom left corner of the view, in units above the resting height.
struct Camera {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    /// On its way to a ship's room.
    room: Option<Move>,
    /// The floor and ceiling stay put on screen from one room to the next.
    pinned: bool,
    /// Waits for the player to run in from the left.
    entrance: bool,
    /// Steps since it began to settle at the exit.
    settling: Option<f32>,
}

impl Camera {
    fn new(width: f32, height: f32, entrance: bool) -> Self {
        let x = if entrance { ENTRANCE } else { LEAD - width / 2.0 };
        Self { x, y: 0.0, width, height, room: None, pinned: false, entrance, settling: None }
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
        if player.ship {
            let to = player.room.0 as f32 + FLOOR + SHIP_ROOM / 2.0 - middle;
            if self.room.as_ref().is_none_or(|r| r.to != to) {
                self.pinned = self.room.is_some();
                let time = if self.pinned { NEXT_ROOM_TIME } else { ROOM_TIME };
                self.room = Some(Move { from: self.y, to, since: 0.0, time });
            }
            if let Some(room) = &mut self.room {
                room.since += dt;
                let t = (room.since / room.time).min(1.0);
                let eased = if t < 0.5 { 2.0 * t * t } else { 1.0 - 2.0 * (1.0 - t).powi(2) };
                self.y = room.from + (room.to - room.from) * eased;
            }
        } else {
            (self.room, self.pinned) = (None, false);
            let y = player.y as f32 + FLOOR;
            let goal = self.y.clamp(y - middle - REACH_UP, y - middle + REACH_DOWN).max(0.0);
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

/// Best result so far, kept between sessions.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Progress {
    pub best: u32,
    pub coins: [bool; 3],
}

impl Progress {
    fn file() -> Option<PathBuf> {
        let dir = std::env::var_os("TANGENT_CONFIG_DIR").map(PathBuf::from).or_else(|| {
            let base = std::env::var_os("XDG_CONFIG_HOME")
                .or_else(|| std::env::var_os("APPDATA"))
                .map(PathBuf::from)
                .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?;
            Some(base.join("tangent"))
        })?;
        Some(dir.join("stereo-madness.txt"))
    }

    pub fn load() -> Self {
        Self::file()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|t| Self::parse(&t))
            .unwrap_or_default()
    }

    fn parse(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        let best = words.next()?.parse::<u32>().ok()?.min(100);
        let mut coins = words.map(|w| w == "1");
        Some(Self { best, coins: [(); 3].map(|_| coins.next().unwrap_or(false)) })
    }

    fn save(&self) {
        let Some(file) = Self::file() else { return };
        let [a, b, c] = self.coins.map(u8::from);
        let result = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&file, format!("{} {a} {b} {c}\n", self.best)));
        if let Err(e) = result {
            eprintln!("Couldn't save progress to {}: {e}", file.display());
        }
    }
}

struct Effects {
    drag: Emitter,
    land: Emitter,
    explode: Emitter,
    coin: Emitter,
    glitter: Emitter,
    exit: Emitter,
    finish: Emitter,
    portals: Vec<(f32, f32, Emitter)>,
}

pub struct Play {
    level: Level,
    course: Course,
    song: Option<Song>,
    /// Colour and entry changes still to come, by position in `level.objects`.
    next: usize,
    player: Player,
    phase: Phase,
    background: Fade,
    ground: Fade,
    entry: Entry,
    camera: Camera,
    /// How far the ship's ceiling has slid in, 0 to 1.
    ceiling: f32,
    owed: f32,
    time: f32,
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
    pub progress: Progress,
    paused: bool,
    pub buttons: Buttons,
    width: f32,
    height: f32,
    effects: Effects,
    waves: Vec<Wave>,
    shards: Vec<Shard>,
    trail: Vec<(f32, f32, f32)>,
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
    pub fn new(assets: &Assets, shape: f32, sound: bool) -> Result<Self, String> {
        let (width, height) = level_view(shape);
        let dir = assets.dir();
        let level = Level::load(dir, 1)?;
        let song = if sound {
            Song::load(dir, "StereoMadness.mp3").map_err(|e| eprintln!("{e}")).ok()
        } else {
            None
        };
        let load = |name, color| Emitter::load(dir, name, color);
        let mut portals = Vec::new();
        for o in &level.objects {
            let (name, color) = match o.id {
                12 => ("portalEffect01", rgb(0, 255, 50)),
                13 => ("portalEffect02", rgb(255, 0, 255)),
                _ => continue,
            };
            portals.push((o.x, o.y, load(name, color)?));
        }
        let effects = Effects {
            drag: load("dragEffect", PRIMARY)?,
            land: load("landEffect", PRIMARY)?,
            explode: load("explodeEffect", mix(PRIMARY, [1.0; 3], 0.1))?,
            coin: load("coinPickupEffect", rgb(255, 255, 0))?,
            glitter: load("glitterEffect", PRIMARY)?.opacity(0.9, 0.1).area(width / 2.0, height / 2.0),
            exit: load("endEffectPortal", PRIMARY)?.area(3.0, 25.0).enlarge(1.5).opacity(1.0, 0.0),
            finish: load("levelComplete01", mix(PRIMARY, [1.0; 3], 0.5))?,
            portals,
        };
        let mut this = Self {
            course: Course::new(&level),
            song,
            next: 0,
            player: Player::default(),
            phase: Phase::Running,
            background: Fade::still(level.background),
            ground: Fade::still(level.ground),
            entry: Entry::Fade,
            camera: Camera::new(width, height, true),
            ceiling: 0.0,
            owed: 0.0,
            time: 0.0,
            clock: 0.0,
            pulse: 0.1,
            ring: 0,
            attempt: 0,
            fresh: true,
            label: 0.0,
            jumps: 0,
            taken: Vec::new(),
            progress: Progress::load(),
            paused: false,
            buttons: Buttons::default(),
            width,
            height,
            effects,
            waves: Vec::new(),
            shards: Vec::new(),
            trail: Vec::new(),
            ghosts: Vec::new(),
            lit: Vec::new(),
            beams: Vec::new(),
            random: Random::new(0x5EED),
            events: Vec::new(),
            level,
        };
        this.restart(None);
        Ok(this)
    }

    /// The exit wall's position.
    fn wall(&self) -> f32 {
        self.level.objects.last().map_or(0.0, |o| o.x) + WALL_AFTER
    }

    fn restart(&mut self, audio: Option<&mut Audio>) {
        let holding = self.player.holding;
        self.player = Player::default();
        self.player.holding = holding;
        self.next = 0;
        self.phase = Phase::Running;
        self.background = Fade::still(self.level.background);
        self.ground = Fade::still(self.level.ground);
        self.entry = Entry::Fade;
        let entrance = std::mem::take(&mut self.fresh);
        self.camera = Camera::new(self.width, self.height, entrance);
        self.label = if entrance { ENTRANCE + self.width / 2.0 } else { LEAD + LABEL_AHEAD };
        self.ceiling = 0.0;
        self.owed = 0.0;
        self.time = 0.0;
        self.attempt += 1;
        self.ring = (self.random.unit() * 3.0) as usize;
        self.taken.clear();
        self.waves.clear();
        self.shards.clear();
        self.trail.clear();
        self.ghosts.clear();
        self.lit.clear();
        self.beams.clear();
        let e = &mut self.effects;
        for emitter in [
            &mut e.drag, &mut e.land, &mut e.explode, &mut e.coin, &mut e.glitter, &mut e.exit,
            &mut e.finish,
        ] {
            emitter.clear();
        }
        if !entrance {
            for i in 0..3 {
                self.waves.push(Wave {
                    from: 70.0, time: 0.31, age: i as f32 * -0.095, color: PRIMARY, ring: true,
                    flow: Flow::Gathering, follows: true, ..Wave::default()
                });
            }
        }
        if let (Some(audio), Some(song)) = (audio, &self.song) {
            audio.play_song(song);
        }
    }

    /// Starts the first attempt's music.
    pub fn begin(&self, audio: Option<&mut Audio>) {
        if let (Some(audio), Some(song)) = (audio, &self.song) {
            audio.stop_menu();
            audio.play_song(song);
        }
    }

    /// The size of the view, in units.
    pub fn view(&self) -> (f32, f32) {
        (self.width, self.height)
    }

    pub fn resize(&mut self, shape: f32) {
        (self.width, self.height) = level_view(shape);
        (self.camera.width, self.camera.height) = (self.width, self.height);
        self.lay_out();
    }

    fn lay_out(&mut self) {
        let mid = self.width / 2.0;
        let lift = (self.height - HEIGHT) / 2.0;
        self.buttons = Buttons::default();
        if self.paused {
            self.buttons.list = vec![
                Button::new("GJ_replayBtn_001", mid - 80.0, 130.0 + lift, 1.0, Action::Retry),
                Button::new("GJ_playBtn2_001", mid, 130.0 + lift, 1.0, Action::Resume),
                Button::new("GJ_menuBtn_001", mid + 80.0, 130.0 + lift, 1.0, Action::OpenLevels),
            ];
        } else if matches!(self.phase, Phase::Done(t) if t >= RESULTS_AT + RESULTS_DROP) {
            self.buttons.list = vec![
                Button::new("GJ_replayBtn_001", mid - 100.0, 38.5 + lift, 1.0, Action::Retry),
                Button::new("GJ_menuBtn_001", mid + 100.0, 38.5 + lift, 1.0, Action::OpenLevels),
            ];
        }
    }

    pub fn set_paused(&mut self, paused: bool, audio: Option<&mut Audio>) {
        if matches!(self.phase, Phase::Done(_)) {
            return;
        }
        self.paused = paused;
        self.lay_out();
        if paused {
            self.press(false);
        }
        if let Some(audio) = audio {
            audio.pause_song(paused);
        }
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    /// Whether clicks go to buttons instead of the player.
    pub fn in_menu(&self) -> bool {
        self.paused || matches!(self.phase, Phase::Done(_))
    }

    pub fn retry(&mut self, audio: Option<&mut Audio>) {
        self.paused = false;
        if matches!(self.phase, Phase::Done(_)) {
            (self.attempt, self.jumps, self.clock) = (0, 0, 0.0);
        }
        self.restart(audio);
        self.lay_out();
    }

    pub fn press(&mut self, down: bool) {
        if matches!(self.phase, Phase::Running) {
            self.player.hold(down, &mut self.events);
        } else {
            // Kept for the next attempt, so a held button jumps right away.
            self.player.holding = down;
        }
    }

    pub fn update(&mut self, assets: &Assets, dt: f32, mut audio: Option<&mut Audio>) {
        self.buttons.update(dt);
        if self.paused {
            return;
        }
        match &mut self.phase {
            Phase::Running => {
                self.clock += dt;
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
                if *since >= if *best { RETRY_BEST } else { RETRY } {
                    self.restart(audio.as_deref_mut());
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
            }
        }
        self.animate(dt);
    }

    fn step(&mut self, assets: &Assets, mut audio: Option<&mut Audio>) {
        let flying = self.player.ship;
        self.player.step(&self.course, &mut self.events);
        let x = self.player.x as f32;
        let dt = 1.0 / STEPS_PER_SECOND as f32;

        while let Some(o) = self.level.objects.get(self.next).filter(|o| o.x <= x) {
            self.next += 1;
            match (o.id, o.color) {
                _ if o.touch => {}
                (29, Some((color, time))) => self.background.start(color, time),
                (30, Some((color, time))) => self.ground.start(color, time),
                (22, _) => self.entry = Entry::Fade,
                (23, _) => self.entry = Entry::Rise,
                (27, _) => self.entry = Entry::Grow,
                _ => {}
            }
        }
        self.background.update(dt);
        self.ground.update(dt);

        self.camera.follow(&self.player, self.wall(), dt);

        for event in std::mem::take(&mut self.events) {
            match event {
                Event::Jumped => self.jumps += 1,
                Event::Landed if !self.player.ship => self.effects.land.burst(),
                Event::Landed => {}
                Event::BecameShip(i) => {
                    self.effects.glitter.run(true);
                    self.lit.push((i, 0.0));
                    if !flying {
                        let b = self.course.boxes[i];
                        self.waves.push(Wave {
                            x: b.x as f32, y: b.y as f32, from: 50.0, time: 0.35, flow: Flow::Flare,
                            color: rgb(255, 0, 255), behind: true, age: -EFFECT_DELAY,
                            ..Wave::default()
                        });
                    }
                }
                Event::BecameCube(i) => {
                    self.effects.glitter.run(false);
                    self.lit.push((i, 0.0));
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
                    if let Some(audio) = &audio {
                        audio.play_sound(assets.dir(), "gold02.ogg");
                    }
                }
                Event::Triggered(i) => {
                    let (b, objects) = (self.course.boxes[i], &self.level.objects);
                    let hit = |o: &&Object| o.touch && o.id == b.id && o.order == b.order;
                    if let Some((color, time)) = objects.iter().find(hit).and_then(|o| o.color) {
                        let part = if b.id == 29 { &mut self.background } else { &mut self.ground };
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

    pub fn percent(&self) -> u32 {
        let end = self.wall() - EXIT_BEFORE;
        ((self.player.x as f32 / end * 100.0) as u32).min(99)
    }

    fn die(&mut self, assets: &Assets, audio: Option<&mut Audio>) {
        let percent = self.percent();
        let best = percent > self.progress.best;
        if best {
            self.progress.best = percent;
            self.progress.save();
        }
        self.phase = Phase::Dead(0.0, best);
        self.effects.drag.run(false);
        self.effects.explode.burst();
        self.shatter(assets);
        self.waves.push(Wave {
            x: self.player.x as f32, y: self.player.y as f32, from: 10.0, to: 70.0, time: 0.5,
            opacity: 0.6, color: PRIMARY, ..Wave::default()
        });
        if let Some(audio) = audio {
            audio.stop_song();
            audio.play_sound(assets.dir(), "explode_11.ogg");
        }
    }

    /// Cuts the icon into uneven pieces and throws them.
    fn shatter(&mut self, assets: &Assets) {
        let icon = if self.player.ship { "ship_01" } else { "player_01" };
        let layers = [("_2_001", SECONDARY), ("_001", PRIMARY)]
            .map(|(part, color)| (assets.frame(&format!("{icon}{part}")), color));
        let half = if self.player.ship { (19.0, 12.0) } else { (15.5, 15.5) };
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
                    x: self.player.x as f32 + mx * turn.cos() - my * turn.sin(),
                    y: self.player.y as f32 + mx * turn.sin() + my * turn.cos(),
                    vx: mx * 4.0 + random(-20.0, 140.0),
                    vy: my * 5.0 + random(160.0, 420.0),
                    rotation: self.player.rotation as f32,
                    spin: random(-500.0, 500.0),
                    size: (c[1] - c[0]).min(r[1] - r[0]) / 2.0,
                });
            }
        }
    }

    fn finish(&mut self, assets: &Assets, audio: Option<&mut Audio>) {
        for (index, _) in &self.taken {
            let coins = self.course.boxes.iter().enumerate().filter(|(_, b)| b.id == 142);
            if let Some(n) = coins.map(|(i, _)| i).position(|i| i == *index)
                && let Some(coin) = self.progress.coins.get_mut(n)
            {
                *coin = true;
            }
        }
        self.progress.best = 100;
        self.progress.save();
        self.phase = Phase::Done(0.0);
        self.effects.glitter.run(false);
        let (x, y) = self.exit();
        let wave = || Wave { x, y, color: PRIMARY, ..Wave::default() };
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
        let color = PRIMARY;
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
        if passed(TITLE_AT) {
            self.effects.finish.burst();
            self.flash(left + self.width / 2.0, bottom + self.height / 2.0 + 20.0, 200.0);
        }
        // Small fireworks around the title.
        const EVERY: f32 = 0.16;
        let next = (before / EVERY).floor() * EVERY + EVERY;
        if passed(next) && now > TITLE_AT && now < RESULTS_AT + 0.3 {
            let x = left + self.width * (0.15 + 0.7 * self.random.unit());
            let y = bottom + self.height * (0.2 + 0.6 * self.random.unit());
            let color = [PRIMARY, SECONDARY, [1.0; 3]][(self.random.unit() * 3.0) as usize % 3];
            self.waves.push(Wave {
                x, y, from: 8.0, to: 45.0, time: 0.5, opacity: 0.8, color, ..Wave::default()
            });
        }
        if passed(RESULTS_AT + RESULTS_DROP) {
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
        self.pulse = self.song.as_ref().map_or(0.5, |s| s.beat(self.time));
        for (_, age) in &mut self.taken {
            *age += dt;
        }

        for (_, age) in &mut self.lit {
            *age += dt;
        }

        let running = matches!(self.phase, Phase::Running);
        let (x, y, turn) = self.pose();
        let flying = self.player.ship;
        let slide = if self.player.ship { dt } else { -dt } / ROOM_TIME;
        self.ceiling = (self.ceiling + slide).clamp(0.0, 1.0);

        let r = &mut self.random;
        let e = &mut self.effects;
        e.drag.run(running && (self.player.grounded || flying));
        let foot = if flying { (x - 14.0, y - 5.0) } else { (x - 10.0, y - 13.0) };
        e.drag.update(dt, foot.0, foot.1, r);
        e.land.update(dt, x, y - 15.0, r);
        e.explode.update(dt, x, y, r);
        if let Some((i, _)) = self.taken.last() {
            let b = self.course.boxes[*i];
            e.coin.update(dt, b.x as f32, b.y as f32, r);
        }
        let middle = (self.camera.x + self.width / 2.0, self.camera.y - FLOOR + self.height / 2.0);
        e.glitter.update(dt, middle.0, middle.1, r);
        e.finish.update(dt, middle.0, middle.1 + 40.0, r);
        let wall = self.level.objects.last().map_or(0.0, |o| o.x) + WALL_AFTER;
        e.exit.run(wall - self.camera.x < self.width + 100.0);
        e.exit.update(dt, wall, middle.1, r);
        for (px, py, emitter) in &mut e.portals {
            emitter.run((*px - middle.0).abs() < self.width);
            emitter.update(dt, *px - 5.0, *py, r);
        }

        for (_, _, age) in &mut self.trail {
            *age += dt;
        }
        self.trail.retain(|t| t.2 < TRAIL_TIME);
        let leaving = if let Phase::Leaving(since) = self.phase { Some(since) } else { None };
        if flying && (running || leaving.is_some()) {
            let (sin, cos) = (-turn.to_radians()).sin_cos();
            self.trail.push((x - 12.0 * cos + 3.0 * sin, y - 12.0 * sin - 3.0 * cos, 0.0));
        }
        for g in &mut self.ghosts {
            g.3 += dt;
        }
        self.ghosts.retain(|g| g.3 < GHOST_TIME);
        if leaving.is_some_and(|t| (t / GHOST_EVERY) as u32 != ((t - dt) / GHOST_EVERY) as u32) {
            self.ghosts.push((x, y, turn, 0.0));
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
        let start = -(cx * PARALLAX).rem_euclid(BACKGROUND_SIZE);
        let mut x = start;
        while x < canvas.width {
            canvas.stretch(
                "game_bg_01_001", x, -cy * PARALLAX, BACKGROUND_SIZE, BACKGROUND_SIZE,
                Look::tinted(self.background.now),
            );
            x += BACKGROUND_SIZE;
        }

        for wave in self.waves.iter().filter(|w| w.behind) {
            wave.draw(canvas, ox, oy);
        }
        self.effects.coin.draw(canvas, ox, oy, true);
        let first = self.level.objects.partition_point(|o| o.x < cx - 70.0);
        let last = self.level.objects.partition_point(|o| o.x < cx + canvas.width + 70.0);
        let mut order: Vec<(i32, usize)> = (first..last)
            .flat_map(|i| scenery::layers(self.level.objects[i].id).into_iter().map(move |l| (l, i)))
            .collect();
        order.sort_unstable();
        let split = order.partition_point(|(layer, _)| *layer < scenery::FRONT);
        for &(layer, i) in &order[..split] {
            self.draw_object(canvas, layer, i, ox, oy);
        }
        for (_, _, emitter) in &self.effects.portals {
            emitter.draw(canvas, ox, oy, true);
        }
        self.effects.glitter.draw(canvas, ox, oy, true);
        self.effects.drag.draw(canvas, ox, oy, true);
        self.draw_trail(canvas, ox, oy);
        self.draw_player(canvas, ox, oy);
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
        for emitter in [&self.effects.land, &self.effects.explode] {
            emitter.draw(canvas, ox, oy, true);
        }

        let floor = if self.camera.pinned { (self.height - SHIP_ROOM) / 2.0 } else { oy };
        ground(canvas, floor, cx, self.ground.now, false);
        if self.ceiling > 0.0 {
            let hidden = (1.0 - self.ceiling).powi(2) * 60.0;
            ground(canvas, floor + SHIP_ROOM + hidden, cx, self.ground.now, true);
        }
        let label = format!("Attempt {}", self.attempt);
        canvas.text(FONT, &label, self.label + ox, self.height / 2.0 + 82.5 - cy, 1.0, PLAIN);
        self.effects.finish.draw(canvas, ox, oy, false);
        self.draw_messages(canvas);
    }

    /// Whether a level object is the one with this box.
    fn is_box(&self, index: usize, o: &Object) -> bool {
        let b = &self.course.boxes[index];
        b.x as f32 == o.x && b.y as f32 == o.y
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
        canvas.sprite(&format!("secretCoin_01_{frame:03}"), x, b.y as f32 + oy + hop, look);
    }

    fn draw_object(&self, canvas: &mut Canvas, layer: i32, index: usize, ox: f32, oy: f32) {
        let o = &self.level.objects[index];
        let (x, mut y) = (o.x + ox, o.y + oy);
        let seen = (x.min(canvas.width - x) / EDGE).clamp(0.0, 1.0);
        let opacity = seen;
        let mut scale = 1.0;
        match self.entry {
            Entry::Fade => {}
            Entry::Rise => y -= (1.0 - seen) * 100.0,
            Entry::Grow => scale = seen,
        }
        if o.id == 142 && self.taken.iter().any(|(i, _)| self.is_box(*i, o)) {
            return;
        }
        let flash = self.lit.iter().find(|(i, _)| self.is_box(*i, o)).map_or(0.0, |(_, age)| {
            (age / 0.07).min((0.45 - age) / 0.35).clamp(0.0, 1.0)
        });
        let pose = Pose { x, y, scale, opacity, pulse: self.pulse, ring: self.ring, time: self.time, flash };
        scenery::draw(canvas, o, layer, &pose);
    }

    fn draw_trail(&self, canvas: &mut Canvas, ox: f32, oy: f32) {
        for &(x, y, turn, age) in &self.ghosts {
            let look = Look { rotation: turn, additive: true, ..Look::scaled(0.55) };
            let look = Look { color: PRIMARY, ..look }.opacity(0.6 * (1.0 - age / GHOST_TIME));
            let (sin, cos) = (-turn.to_radians()).sin_cos();
            canvas.sprite("player_01_001", x + ox - 5.0 * sin, y + oy + 5.0 * cos, look);
        }
        // The two edges of the ribbon at each point, square to its direction.
        let edges: Vec<_> = (0..self.trail.len())
            .map(|i| {
                let (x, y, _) = self.trail[i];
                let a = self.trail[i.saturating_sub(1)];
                let b = self.trail[(i + 1).min(self.trail.len() - 1)];
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let k = TRAIL_WIDTH / 2.0 / dx.hypot(dy).max(0.001);
                ((x + ox - dy * k, y + oy + dx * k), (x + ox + dy * k, y + oy - dx * k))
            })
            .collect();
        for (pair, point) in edges.windows(2).zip(&self.trail) {
            let look = Look { additive: true, ..Look::tinted(SECONDARY) }
                .opacity((1.0 - point.2 / TRAIL_TIME) * 0.17);
            // Three widths on top of each other make the sides soft.
            for k in [0.0, 0.12, 0.24] {
                let inner = |a: (f32, f32), b: (f32, f32)| {
                    (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)
                };
                let [(a, b), (c, d)] = [pair[0], pair[1]];
                canvas.shape([inner(a, b), inner(c, d), inner(d, c), inner(b, a)], look);
            }
        }
    }

    fn draw_player(&self, canvas: &mut Canvas, ox: f32, oy: f32) {
        let (x, y, turn) = self.pose();
        let (x, y) = (x + ox, y + oy);
        match self.phase {
            Phase::Running => {
                let odd = (self.time / BLINK) as u32 % 2 == 1;
                if self.attempt > 1 && self.time < BLINKS && odd {
                    return;
                }
            }
            Phase::Leaving(_) => {}
            Phase::Dead(..) | Phase::Done(_) => return,
        }
        let icon = |canvas: &mut Canvas, name: &str, dy: f32, size: f32| {
            let a = -turn.to_radians();
            let (px, py) = (x - dy * a.sin(), y + dy * a.cos());
            for (part, color) in [("_2_001", SECONDARY), ("_001", PRIMARY)] {
                let look = Look { rotation: turn, color, ..Look::scaled(size) };
                canvas.sprite(&format!("{name}{part}"), px, py, look);
            }
        };
        if self.player.ship {
            icon(canvas, "player_01", 5.0, 0.55);
            icon(canvas, "ship_01", -5.0, 1.0);
        } else {
            icon(canvas, "player_01", 0.0, 1.0);
        }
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
            let look = Look { additive: true, ..Look::tinted(PRIMARY) }
                .opacity(strength * left.min(1.0));
            let (low, high) = (end(angle - width / 2.0), end(angle + width / 2.0));
            canvas.shape([start, low, high, start], look);
        }
    }

    fn draw_wall(&self, canvas: &mut Canvas, ox: f32, oy: f32) {
        let wall = self.wall() + ox;
        if wall > canvas.width + 60.0 {
            return;
        }
        // Light along the wall, fading over a short way.
        const GLOW: usize = 24;
        for i in 0..GLOW {
            let left = 1.0 - (i as f32 + 0.5) / GLOW as f32;
            let look = Look { additive: true, ..Look::tinted(PRIMARY) }.opacity(left.powf(1.3));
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
                let look = Look { rotation: s.rotation, color, opacity, ..PLAIN };
                let (x, y) = (s.x + dx * cos - dy * sin, s.y + dx * sin + dy * cos);
                canvas.frame(frame, x + ox, y + oy, look);
            }
        }
    }

    fn draw_messages(&self, canvas: &mut Canvas) {
        let mid = canvas.width / 2.0;
        match self.phase {
            Phase::Dead(since, true) => {
                let size = elastic_out((since - 0.03) / 0.4, 0.6);
                let middle = self.height / 2.0;
                canvas.sprite("GJ_newBest_001", mid, middle + 49.5 * size, Look::scaled(size));
                let text = format!("{}%", self.progress.best);
                canvas.text(FONT, &text, mid, middle - 3.7 * size, 0.8 * size, PLAIN);
            }
            Phase::Done(since) => {
                let fall = ((since - RESULTS_AT) / RESULTS_DROP).clamp(0.0, 1.0);
                if fall > 0.0 {
                    self.draw_results(canvas, fall);
                } else if since > TITLE_AT {
                    let size = 1.1 * elastic_out((since - TITLE_AT) / 0.66, 0.6);
                    let y = self.height / 2.0 + 35.0;
                    canvas.sprite("GJ_levelComplete_001", mid, y, Look::scaled(size));
                }
            }
            _ => {}
        }
        if self.paused {
            canvas.fill([0.0; 3], 0.6);
            let lift = (self.height - HEIGHT) / 2.0;
            canvas.text(FONT, "Stereo Madness", mid, 265.0 + lift, 0.8, PLAIN);
            canvas.text(FONT, &format!("Best: {}%", self.progress.best), mid, 215.0 + lift, 0.5, PLAIN);
            self.buttons.draw(canvas);
        }
    }

    fn draw_results(&self, canvas: &mut Canvas, fall: f32) {
        let mid = canvas.width / 2.0;
        canvas.fill([0.0; 3], 0.4 * fall);
        let lift = (self.height - HEIGHT) / 2.0;
        let up = (1.0 - bounce_out(fall)) * self.height + lift;
        const SIDE: f32 = 183.0;
        let dark = Look::tinted([0.0; 3]).opacity(0.65);
        canvas.stretch("square02b_001", mid - SIDE, 35.0 + up, SIDE * 2.0, 255.0, dark);
        for side in [-1.0, 1.0] {
            for i in 0..4 {
                let y = 325.0 + 40.0 * i as f32 + up;
                let look = Look { opacity: 0.7, ..Look::scaled(0.58) };
                canvas.sprite("chain_01_001", mid + side * 156.0, y, look);
            }
            let look = Look { scale: (-side, 225.0 / 64.0), ..PLAIN };
            canvas.sprite("GJ_table_side_001", mid + side * SIDE, 162.5 + up, look);
        }
        canvas.sprite("GJ_table_top_001", mid, 290.0 + up, PLAIN);
        canvas.sprite("GJ_table_bottom_001", mid, 35.0 + up, PLAIN);
        canvas.sprite("GJ_levelComplete_001", mid, 240.5 + up, Look::scaled(0.8));
        let time = self.clock as u32;
        let lines = [
            format!("Attempts: {}", self.attempt),
            format!("Jumps: {}", self.jumps),
            format!("Time: {:02}:{:02}", time / 60, time % 60),
        ];
        for (i, line) in lines.iter().enumerate() {
            canvas.text(GOLD_FONT, line, mid, 198.0 - 24.0 * i as f32 + up, 0.8, PLAIN);
        }
        for (i, &taken) in self.progress.coins.iter().enumerate() {
            let name = if taken { "secretCoinUI_001" } else { "secretCoin_b_01_001" };
            canvas.sprite(name, mid + (i as f32 - 1.0) * 60.0, 101.5 + up, PLAIN);
        }
        self.buttons.draw(canvas);
    }

    /// Plays `inputs` (step numbers, alternately press and release) up to
    /// `until`, then `after` more seconds. For screenshots and tests; set
    /// `TANGENT_TRACE` to a file to log every step.
    pub fn replay(&mut self, assets: &Assets, inputs: &[u32], until: u32, after: f32) {
        let mut trace =
            std::env::var_os("TANGENT_TRACE").and_then(|f| std::fs::File::create(f).ok());
        // The view of the recordings made in the original.
        let mut camera = Camera::new(480.0, 384.0, true);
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
        (player.ship, player.room) = (true, (0.0, 300.0));
        for _ in 0..200 {
            camera.follow(&player, 1e6, step);
        }
        assert!((camera.y - 48.0).abs() < 0.01 && !camera.pinned);
        player.room = (150.0, 450.0);
        for _ in 0..48 {
            camera.follow(&player, 1e6, step);
        }
        assert!((camera.y - 123.0).abs() < 1.0 && camera.pinned);
        for _ in 0..60 {
            camera.follow(&player, 1e6, step);
        }
        assert!((camera.y - 198.0).abs() < 0.01);
    }

    #[test]
    fn progress_survives_odd_files() {
        let p = Progress::parse("42 1 0 1").unwrap();
        assert_eq!((p.best, p.coins), (42, [true, false, true]));
        assert_eq!(Progress::parse("900").unwrap().best, 100);
        assert!(Progress::parse("").is_none());
    }
}
