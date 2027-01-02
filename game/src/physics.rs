//! Moves the player through a level in fixed steps.
//!
//! Every number here was measured from the real game, step by step, and the
//! recordings are what this has to reproduce. Speeds are per 1/60 second, as
//! the game keeps them.

use crate::level::Level;

pub const STEPS_PER_SECOND: f64 = 240.0;
/// Units moved right per step.
pub const RUN: f64 = 5.77 * 0.9 / 4.0;
/// Half the player's width and height.
pub const HALF: f64 = 15.0;

/// Vertical distance covered in one step at a speed of 1.
const RISE: f64 = 0.9 / 4.0;
const JUMP: f64 = 11.18;
/// Every pull is a share of this. Speeds are rounded to three places each step.
const GRAVITY: f64 = 0.215_595;
/// Small players jump and get thrown by this much of the usual speed.
const MINI: f64 = 0.8;
/// Small players are this wide and tall, and turn faster the smaller they are.
pub const MINI_SIZE: f64 = 0.6;
const MINI_SPIN: f64 = 1.3;
/// Small ships and UFOs are quicker: their speeds are divided by this.
const MINI_FLIGHT: f64 = 0.85;
const FASTEST_FALL: f64 = -15.0;
/// Degrees turned per step in the air.
const SPIN: f64 = 415.384_6 / STEPS_PER_SECOND;
/// Share of the remaining tilt kept per step on the ground.
const SETTLE: f64 = 0.881_875;
/// Past this many degrees beyond a flat side, the cube tips on to the next.
const TIP_OVER: f64 = 46.0;
/// How far into a block's edge the player may be, going by the height one step
/// earlier, and still slide onto it.
const STEP_UP: f64 = 10.0;
/// Half the small inner box that dies when it touches a solid block.
const CORE: f64 = 4.5;
/// Jumping between two blocks whose middles are this far apart (across, and
/// away from the floor) keeps the player in step: landing nudges them toward
/// the spot they left the last block from.
const LINKED_JUMPS: [(f64, f64); 3] = [(90.0, 60.0), (120.0, 30.0), (150.0, -30.0)];
/// The only such jump for a small cube.
const MINI_LINKED_JUMP: (f64, f64) = (90.0, 30.0);
const NUDGE: f64 = 1.0;
/// Upside down, the player can still jump off an edge until falling this fast.
const LATE_JUMP: f64 = -2.0;
/// Speeds given by yellow pads and orbs.
const PAD: f64 = 16.0;
const ORB: f64 = 11.18;
/// Pink ones throw less far.
const PINK_PAD: f64 = 10.4;
const BALL_PINK_PAD: f64 = 11.2;
const PINK_ORB: f64 = 0.72;
const BALL_PINK_ORB: f64 = 0.77;
/// Speed toward the new floor after touching a gravity pad or orb.
const FLIP_PAD: f64 = 6.4;
const FLIP_ORB: f64 = 0.4;
/// The ball's share of gravity and of what pads and orbs give the cube.
const BALL: f64 = 0.6;
const BALL_ORB: f64 = 0.7;
/// Speed toward the other side when the ball changes gravity.
const BALL_FLIP: f64 = JUMP * BALL / 2.0;
/// Degrees the ball rolls per step, and the share of it left after a flip.
const ROLL: f64 = 2.5;
const FLIP_ROLL: f64 = 0.708_333;
const MINI_ROLL: f64 = 1.25;
/// Room between floor and ceiling.
const FLIGHT_ROOM: f64 = 300.0;
const BALL_ROOM: f64 = 240.0;
/// Ships and UFOs handle differently above this upward speed.
const FLIGHT_SHIFT: f64 = 1.9164;
/// Share of the way to its heading the ship tilts per step.
const SHIP_TILT: f64 = 0.0375;
/// The UFO leans less, and only this many degrees when falling.
const UFO_TILT: f64 = 0.0175;
const UFO_LEAN: f64 = 0.4;
const UFO_NOD: f64 = 5.73;
const UFO_JUMP: f64 = 7.0;
const MINI_UFO_JUMP: f64 = 6.8;

/// What the player currently is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mode {
    #[default]
    Cube,
    Ship,
    Ball,
    Ufo,
}

impl Mode {
    pub fn flies(self) -> bool {
        matches!(self, Mode::Ship | Mode::Ufo)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Solid,
    Hazard,
    /// Breaks when the player runs into it, and carries them from above.
    Brick,
    Portal(Mode),
    /// Makes the player small, or their usual size.
    Shrink,
    Grow,
    Coin,
    /// Throws the player up.
    Pad,
    /// Turns gravity around and throws the player to the other side.
    FlipPad,
    /// Lets the player jump again in the air.
    Orb,
    /// Turns gravity around instead.
    FlipOrb,
    /// Sets gravity: pulling down, or up.
    Down,
    Up,
    /// Turns the view around, or back.
    Mirror,
    Unmirror,
    /// Something in the level starts when it is hit.
    Trigger,
}

#[derive(Clone, Copy, Debug)]
pub struct Hitbox {
    pub id: u32,
    pub kind: Kind,
    pub x: f64,
    pub y: f64,
    pub half_w: f64,
    pub half_h: f64,
    /// Saw blades are round.
    pub radius: Option<f64>,
    /// Hangs from a ceiling.
    pub hanging: bool,
    pub order: usize,
}

impl Hitbox {
    /// Whether a player with this half size is touching it.
    fn meets(&self, x: f64, y: f64, half: f64) -> bool {
        let (dx, dy) = ((x - self.x).abs(), (y - self.y).abs());
        match self.radius {
            Some(r) => (dx - half).max(0.0).hypot((dy - half).max(0.0)) < r,
            None => dx < self.half_w + half && dy < self.half_h + half,
        }
    }
}

fn radius(id: u32) -> Option<f64> {
    Some(match id {
        88 | 186 => 32.3,
        89 => 21.6,
        98 => 11.775,
        187 => 21.87,
        188 => 12.6,
        _ => return None,
    })
}

/// What each object does and the size of its box. Anything else is scenery.
pub fn hitbox(id: u32) -> Option<(Kind, f64, f64)> {
    use Kind::*;
    Some(match id {
        1..=4 | 6 | 7 | 69..=72 | 74..=78 | 81..=83 | 90..=96 | 116..=119 | 121 | 122 => (Solid, 30.0, 30.0),
        161..=163 | 165..=167 | 173 | 175 => (Solid, 30.0, 30.0),
        170 | 171 | 174 | 192 => (Solid, 30.0, 21.0),
        176 => (Solid, 14.0, 21.0),
        194 => (Solid, 21.0, 21.0),
        197 => (Solid, 22.0, 21.0),
        143 => (Brick, 30.0, 30.0),
        40 => (Solid, 30.0, 14.0),
        62 | 65 | 66 | 68 => (Solid, 30.0, 16.0),
        8 => (Hazard, 6.0, 12.0),
        9 => (Hazard, 9.0, 10.8),
        39 => (Hazard, 6.0, 5.6),
        103 => (Hazard, 4.0, 7.6),
        61 => (Hazard, 9.0, 7.2),
        135 => (Hazard, 14.1, 20.0),
        177 => (Hazard, 6.0, 12.0),
        178 => (Hazard, 6.0, 6.4),
        179 => (Hazard, 4.0, 8.0),
        88 | 89 | 98 | 186..=188 => (Hazard, 2.0 * radius(id)?, 2.0 * radius(id)?),
        12 => (Portal(Mode::Cube), 34.0, 86.0),
        13 => (Portal(Mode::Ship), 34.0, 86.0),
        47 => (Portal(Mode::Ball), 34.0, 86.0),
        111 => (Portal(Mode::Ufo), 34.0, 86.0),
        99 => (Grow, 31.0, 90.0),
        101 => (Shrink, 31.0, 90.0),
        10 => (Down, 25.0, 75.0),
        11 => (Up, 25.0, 75.0),
        35 => (Pad, 25.0, 4.0),
        67 => (FlipPad, 25.0, 6.0),
        140 => (Pad, 25.0, 5.0),
        36 | 141 => (Orb, 36.0, 36.0),
        84 => (FlipOrb, 36.0, 36.0),
        45 => (Mirror, 44.0, 92.0),
        46 => (Unmirror, 44.0, 92.0),
        142 => (Coin, 40.0, 40.0),
        _ => return None,
    })
}

/// Everything in a level that can be touched, from left to right.
pub struct Course {
    pub boxes: Vec<Hitbox>,
    /// The first box that could still matter at each 30 units.
    starts: Vec<usize>,
}

impl Course {
    pub fn new(level: &Level) -> Self {
        let mut boxes: Vec<_> = level
            .objects
            .iter()
            .filter_map(|o| {
                let (kind, w, h) =
                    if o.touch { (Kind::Trigger, 30.0, 30.0) } else { hitbox(o.id)? };
                let sideways = (o.rotation / 90.0).round() as i32 % 2 != 0;
                let (w, h) = if sideways { (h, w) } else { (w, h) };
                let (x, y) = (o.x as f64, o.y as f64);
                let radius = if o.touch { None } else { radius(o.id) };
                let (half_w, half_h) = (w / 2.0, h / 2.0);
                let hanging = o.flip_y != (o.rotation.rem_euclid(360.0) == 180.0);
                Some(Hitbox { id: o.id, kind, x, y, half_w, half_h, radius, hanging, order: o.order })
            })
            .collect();
        boxes.sort_by(|a, b| a.x.total_cmp(&b.x));
        let end = boxes.last().map_or(0.0, |b| b.x);
        let starts = (0..=(end / 30.0) as usize + 1)
            .map(|i| boxes.partition_point(|b| b.x < i as f64 * 30.0 - 60.0))
            .collect();
        Self { boxes, starts }
    }

    fn near(&self, x: f64) -> impl Iterator<Item = (usize, &Hitbox)> {
        let from = *self
            .starts
            .get((x.max(0.0) / 30.0) as usize)
            .unwrap_or(&self.boxes.len());
        (from..).zip(&self.boxes[from..]).take_while(move |(_, b)| b.x < x + 60.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Jumped,
    Landed,
    /// Went through a portal and is something else now.
    Became(usize),
    /// Went through a portal that changed the player's size.
    Resized(usize),
    Broke(usize),
    Coin(usize),
    Triggered(usize),
    /// Came within reach of an orb.
    Near(usize),
    /// Hit a pad, or used an orb.
    Boosted(usize),
    /// Went through a gravity portal that changed something.
    Turned(usize),
    /// Went through a mirror portal that changed something.
    Mirrored(usize),
    Died,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub x: f64,
    pub y: f64,
    /// Away from the side gravity pulls to.
    pub speed: f64,
    /// Gravity pulls up instead of down.
    pub flipped: bool,
    /// The button went down in the air and hasn't been used on an orb yet.
    ready: bool,
    /// The view is the wrong way around. The run itself stays the same.
    pub mirrored: bool,
    /// Clockwise, in degrees.
    pub rotation: f64,
    pub grounded: bool,
    pub mode: Mode,
    pub mini: bool,
    /// Degrees turned per step in the air, or by a ball.
    spin: f64,
    pub dead: bool,
    pub holding: bool,
    /// The floor and ceiling around ships, balls and UFOs.
    pub room: (f64, f64),
    /// Used up, and broken bricks.
    touched: Vec<usize>,
    /// An orb within reach right now.
    orb: Option<usize>,
    /// The same a step earlier: an orb just left still works.
    last_orb: Option<usize>,
    /// Left the ground without jumping.
    ledge: bool,
    /// Orbs come within reach of.
    near: Vec<usize>,
    /// Height before this step, and after it before anything was in the way.
    last_y: f64,
    free_y: f64,
    /// The last block stood on: its middle, and how far right of it.
    block: Option<(f64, f64, f64)>,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: HALF,
            speed: 0.0,
            flipped: false,
            ready: false,
            mirrored: false,
            rotation: 0.0,
            grounded: true,
            mode: Mode::Cube,
            mini: false,
            spin: 0.0,
            dead: false,
            holding: false,
            room: (0.0, f64::INFINITY),
            touched: Vec::new(),
            orb: None,
            last_orb: None,
            ledge: false,
            near: Vec::new(),
            last_y: HALF,
            free_y: HALF,
            block: None,
        }
    }
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

impl Player {
    /// Presses or lets go of the button, before the next step.
    pub fn hold(&mut self, down: bool, course: &Course, events: &mut Vec<Event>) {
        self.holding = down;
        let footed = self.grounded || (self.ledge && self.flipped && self.speed > LATE_JUMP);
        self.ready = down && !footed;
        if !down || self.dead {
            return;
        }
        if let (false, Some(index)) = (footed, self.orb.or(self.last_orb)) {
            self.use_orb(index, course, events);
        } else if self.mode == Mode::Ufo {
            self.speed = if self.mini { MINI_UFO_JUMP } else { UFO_JUMP };
            self.grounded = false;
            self.ready = false;
            events.push(Event::Jumped);
        } else if footed && self.mode != Mode::Ship {
            self.jump(events);
        }
    }

    /// Half the player's width and height.
    pub fn half(&self) -> f64 {
        if self.mini { HALF * MINI_SIZE } else { HALF }
    }

    /// Half the small inner box that dies when it touches a solid block.
    pub fn core(&self) -> f64 {
        if self.mini { CORE * MINI_SIZE } else { CORE }
    }

    /// What jumps, pads and orbs give, next to a cube of the usual size.
    fn power(&self, ball: f64) -> f64 {
        (if self.mini { MINI } else { 1.0 }) * (if self.mode == Mode::Ball { ball } else { 1.0 })
    }

    /// 1 while gravity pulls down, -1 while it pulls up. Heights times this
    /// always grow away from the player's floor.
    pub fn up(&self) -> f64 {
        if self.flipped { -1.0 } else { 1.0 }
    }

    fn jump(&mut self, events: &mut Vec<Event>) {
        if self.mode == Mode::Ball {
            self.flipped = !self.flipped;
            self.speed = -BALL_FLIP * self.power(1.0);
            self.kick_roll();
        } else {
            self.speed = JUMP * self.power(1.0);
            self.spin = self.air_spin();
        }
        self.ready = false;
        (self.grounded, self.ledge) = (false, false);
        events.push(Event::Jumped);
    }

    fn air_spin(&self) -> f64 {
        SPIN * self.up() * if self.mini { MINI_SPIN } else { 1.0 }
    }

    fn roll(&self) -> f64 {
        ROLL * self.up() * if self.mini { MINI_ROLL } else { 1.0 }
    }

    /// The ball keeps its way of rolling for a while when gravity turns.
    fn kick_roll(&mut self) {
        self.spin = -self.roll() * FLIP_ROLL;
    }

    pub fn step(&mut self, course: &Course, events: &mut Vec<Event>) {
        if self.dead {
            return;
        }
        if self.mode.flies() {
            self.fly();
        } else if self.grounded && self.holding && (self.mode == Mode::Cube || self.ready) {
            // Still held from before landing: jumps at full speed. A ball needs
            // a new press for every flip.
            self.jump(events);
        } else {
            let pull = GRAVITY * if self.mode == Mode::Ball { BALL } else { 1.0 };
            self.speed = round3(self.speed - pull).max(FASTEST_FALL);
        }
        let airborne = !self.grounded;
        self.grounded = false;
        // The game keeps positions in single precision; the rounding adds up.
        self.x = (self.x + RUN) as f32 as f64;
        self.last_y = self.y;
        self.y = (self.y + self.up() * self.speed * RISE) as f32 as f64;
        self.free_y = self.y;
        let mode = self.mode;
        self.collide(course, airborne, events);
        let thrown = matches!(events.last(), Some(Event::Boosted(_)));
        if self.grounded && airborne {
            events.push(Event::Landed);
        }
        if self.mode == Mode::Ball && self.grounded {
            self.spin = self.roll();
        }
        if self.mode == mode || self.mode.flies() {
            self.turn((!airborne && !thrown) || self.grounded);
        } else if mode.flies() && self.mode == Mode::Cube && !self.grounded {
            self.spin = self.air_spin();
            self.rotation = self.spin;
        }
    }

    fn fly(&mut self) {
        // The game goes by the speed on screen, so gravity matters.
        let slow = self.speed < FLIGHT_SHIFT * self.up();
        let pull = match (self.mode, self.holding, slow) {
            (Mode::Ufo, _, true) => -0.4,
            (Mode::Ufo, _, false) => -0.6,
            (_, true, true) => 0.5,
            (_, true, false) => 0.4,
            (_, false, true) => -0.32,
            (_, false, false) => -0.48,
        };
        let quick = if self.mini { MINI_FLIGHT } else { 1.0 };
        self.speed = round3(self.speed + pull * GRAVITY / quick).clamp(round3(-6.4 / quick), round3(8.0 / quick));
    }

    /// The turn onto a flat side starts on landing and still runs on the step
    /// that slides off an edge.
    fn turn(&mut self, settling: bool) {
        let heading = -(self.y - self.last_y).atan2(RUN).to_degrees();
        match self.mode {
            Mode::Ship => self.rotation += (heading - self.rotation) * SHIP_TILT,
            Mode::Ufo => {
                // Leans back on the way up, whichever way that is.
                let lean = (-heading * self.up() * UFO_LEAN).max(-UFO_NOD) * self.up();
                self.rotation += (lean - self.rotation) * UFO_TILT;
            }
            Mode::Ball => self.rotation += self.spin,
            Mode::Cube if settling => {
                if self.rotation > 360.0 {
                    self.rotation -= 720.0;
                }
                // Close calls go to the side nearer to upright.
                let sides = (self.rotation.abs() / 90.0 + 1.0 - TIP_OVER / 90.0).floor();
                let rest = sides * 90.0 * self.rotation.signum();
                self.rotation = rest + (self.rotation - rest) * SETTLE;
                self.spin = 0.0;
            }
            Mode::Cube => {
                // Coming off an edge or out of a ball, it only turns once it falls.
                if self.spin == 0.0 && self.speed < 0.0 {
                    self.spin = self.air_spin();
                }
                self.rotation += self.spin;
            }
        }
    }

    fn use_orb(&mut self, index: usize, course: &Course, events: &mut Vec<Event>) {
        let b = &course.boxes[index];
        self.touched.push(index);
        (self.orb, self.last_orb) = (None, None);
        let speed = ORB * self.power(BALL_ORB);
        let (ball, spin) = (self.mode == Mode::Ball, self.air_spin());
        if b.kind == Kind::FlipOrb {
            self.flipped = !self.flipped;
            self.boost(-speed * FLIP_ORB);
        } else if b.id == 141 {
            self.boost(speed * if ball { BALL_PINK_ORB } else { PINK_ORB });
        } else {
            self.boost(speed);
        }
        if ball {
            self.kick_roll();
        } else {
            // The way it turned before, also when gravity changes.
            self.spin = spin;
        }
        events.push(Event::Boosted(index));
    }

    fn collide(&mut self, course: &Course, airborne: bool, events: &mut Vec<Event>) {
        let (floor, ceiling) = self.room;
        let half = self.half();
        for (hit, edge, below) in [
            (self.y - half <= floor, floor + half, true),
            (self.y + half >= ceiling, ceiling - half, false),
        ] {
            if hit && below != self.flipped {
                self.rest(edge);
            } else if hit {
                self.y = edge;
                self.speed = self.speed.min(0.0);
            }
        }
        // Of several blocks underfoot, the level's first and last ones.
        let mut under: Option<(&Hitbox, &Hitbox)> = None;
        self.last_orb = self.orb.take();
        for (index, b) in course.near(self.x) {
            let half = self.half();
            let (dx, dy) = ((self.x - b.x).abs(), (self.y - b.y).abs());
            // Already set down on a neighbour of the same height.
            let level = self.grounded
                && b.kind == Kind::Solid
                && (self.y - b.y) * self.up() == b.half_h + half;
            if dx >= b.half_w + half || (dy >= b.half_h + half && !level) {
                continue;
            }
            match b.kind {
                Kind::Hazard => {}
                Kind::Solid => {
                    if self.touch_block(b) {
                        under = Some(match under {
                            None => (b, b),
                            Some((first, last)) => (
                                if b.order < first.order { b } else { first },
                                if b.order > last.order { b } else { last },
                            ),
                        });
                    }
                }
                _ if self.touched.contains(&index) => {}
                Kind::Brick => {
                    self.touch_block(b);
                    if self.dead {
                        self.dead = false;
                        self.touched.push(index);
                        events.push(Event::Broke(index));
                    }
                }
                Kind::Coin => {
                    self.touched.push(index);
                    events.push(Event::Coin(index));
                }
                Kind::Orb | Kind::FlipOrb => {
                    if !self.near.contains(&index) {
                        self.near.push(index);
                        events.push(Event::Near(index));
                    }
                    if self.ready && self.holding {
                        self.use_orb(index, course, events);
                    } else {
                        self.orb = Some(index);
                    }
                }
                Kind::Pad => {
                    self.touched.push(index);
                    self.y = self.free_y.clamp(floor + half, ceiling - half);
                    let pink = if self.mode == Mode::Ball { BALL_PINK_PAD } else { PINK_PAD };
                    self.boost(if b.id == 140 { pink } else { PAD } * self.power(BALL));
                    self.spin = if self.mode == Mode::Ball { self.roll() } else { self.air_spin() };
                    events.push(Event::Boosted(index));
                }
                // Only for a player whose floor it lies on.
                Kind::FlipPad if b.hanging != self.flipped => {}
                Kind::FlipPad => {
                    self.touched.push(index);
                    self.y = self.free_y.clamp(floor + half, ceiling - half);
                    // A cube keeps turning the way it did.
                    self.spin = self.air_spin();
                    self.flipped = !self.flipped;
                    self.boost(-FLIP_PAD * self.power(BALL));
                    if self.mode == Mode::Ball {
                        self.kick_roll();
                    }
                    events.push(Event::Boosted(index));
                }
                Kind::Down | Kind::Up => {
                    self.touched.push(index);
                    if self.flipped != (b.kind == Kind::Up) {
                        self.flipped = !self.flipped;
                        // Keeps moving the same way at first, at half the speed.
                        self.speed /= -2.0;
                        // A cube keeps turning the way it did, unless it was on its feet.
                        if self.mode == Mode::Ball {
                            self.kick_roll();
                        } else if self.ledge {
                            self.spin = 0.0;
                        }
                        (self.grounded, self.ledge) = (false, false);
                        events.push(Event::Turned(index));
                    }
                }
                Kind::Mirror | Kind::Unmirror => {
                    self.touched.push(index);
                    if self.mirrored != (b.kind == Kind::Mirror) {
                        self.mirrored = !self.mirrored;
                        events.push(Event::Mirrored(index));
                    }
                }
                Kind::Trigger => {
                    self.touched.push(index);
                    events.push(Event::Triggered(index));
                }
                Kind::Portal(mode) => {
                    self.touched.push(index);
                    self.enter(mode, b.y);
                    events.push(Event::Became(index));
                }
                Kind::Shrink | Kind::Grow => {
                    self.touched.push(index);
                    if self.mini != (b.kind == Kind::Shrink) {
                        self.mini = !self.mini;
                        if self.grounded || !airborne {
                            self.y += (self.half() - half).max(0.0) * self.up();
                        }
                        events.push(Event::Resized(index));
                    }
                }
            }
        }
        if let (Some((first, last)), false) = (under, self.mode != Mode::Cube || !self.grounded) {
            self.stand_on(first, last, airborne);
        }
        // Landing first can lift the player clear of a spike.
        let hazard = course.near(self.x).any(|(_, b)| {
            b.kind == Kind::Hazard && b.meets(self.x, self.y, self.half())
        });
        if hazard || self.dead {
            self.dead = true;
            events.push(Event::Died);
        }
    }

    fn boost(&mut self, speed: f64) {
        self.speed = speed;
        (self.grounded, self.ledge) = (false, false);
        self.ready = false;
        self.block = None;
    }

    fn rest(&mut self, y: f64) {
        self.y = y;
        self.speed = 0.0;
        (self.grounded, self.ledge) = (true, true);
    }

    /// Returns whether the player is now resting on the block.
    fn touch_block(&mut self, b: &Hitbox) -> bool {
        // Heights counted away from the floor, whichever way gravity pulls.
        let (up, half) = (self.up(), self.half());
        let core = self.core();
        let (top, bottom, last_y) = (b.y * up + b.half_h, b.y * up - b.half_h, self.last_y * up);
        if self.speed <= 0.0 && last_y - half >= top - STEP_UP {
            self.rest((top + half) * up);
            return true;
        } else if self.mode != Mode::Cube && self.speed >= 0.0 && last_y + half <= bottom + STEP_UP {
            self.y = (bottom - half) * up;
            self.speed = 0.0;
        } else if (self.x - b.x).abs() < b.half_w + core && (self.y - b.y).abs() < b.half_h + core
        {
            // With its middle already out of the block, only a cube dies.
            if self.mode != Mode::Cube && self.y * up <= bottom {
                self.y = (bottom - half) * up;
                self.speed = 0.0;
            } else {
                self.dead = true;
            }
        }
        false
    }

    /// A jump is measured from the first block underfoot to the last one.
    fn stand_on(&mut self, first: &Hitbox, last: &Hitbox, airborne: bool) {
        if let Some((x, y, offset)) = self.block
            && airborne
            && let jump = (last.x - x, (last.y - y) * self.up())
            && if self.mini { jump == MINI_LINKED_JUMP } else { LINKED_JUMPS.contains(&jump) }
        {
            self.x += (last.x + offset - self.x).clamp(-NUDGE, NUDGE);
        }
        self.block = Some((first.x, first.y, self.x - first.x));
    }

    fn enter(&mut self, mode: Mode, y: f64) {
        let height = if mode == Mode::Ball { BALL_ROOM } else { FLIGHT_ROOM };
        self.room = if mode == Mode::Cube {
            (0.0, f64::INFINITY)
        } else {
            let floor = ((y - height / 2.0) / 30.0).floor().max(0.0) * 30.0;
            (floor, floor + height)
        };
        if self.mode == mode {
            return;
        }
        // Starting to fly halves the speed, and so does stopping.
        for one in [self.mode, mode] {
            if one.flies() {
                self.speed /= 2.0;
            }
        }
        // A click held since flying doesn't use the next orb.
        if mode == Mode::Cube {
            self.ready = false;
        }
        if mode != Mode::Ball || self.mode.flies() {
            self.rotation = 0.0;
        }
        self.spin = 0.0;
        self.mode = mode;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::Object;

    /// A made-up course: (id, x, y) for each object.
    fn course(objects: &[(u32, f32, f32)]) -> Course {
        let object = |(order, &(id, x, y)): (usize, &(u32, f32, f32))| Object {
            order,
            id,
            x,
            y,
            flip_x: false,
            flip_y: false,
            rotation: 0.0,
            color: None,
            touch: false,
        };
        let objects = objects.iter().enumerate().map(object).collect();
        Course::new(&Level { objects, background: [0.0; 3], ground: [0.0; 3] })
    }

    fn run(course: &Course, steps: usize, press: Option<usize>) -> (Player, Vec<Event>) {
        let (mut player, mut events) = (Player::default(), Vec::new());
        for step in 0..steps {
            if press == Some(step) {
                player.hold(true, course, &mut events);
                player.hold(false, course, &mut events);
            }
            player.step(course, &mut events);
            if player.dead {
                break;
            }
        }
        (player, events)
    }

    #[test]
    fn a_jump_lands_flat_on_the_floor() {
        let empty = course(&[]);
        let mut top = 0.0f64;
        let (mut player, mut events) = (Player::default(), Vec::new());
        player.hold(true, &empty, &mut events);
        player.hold(false, &empty, &mut events);
        for _ in 0..240 {
            player.step(&empty, &mut events);
            top = top.max(player.y);
        }
        // Just over two blocks high.
        assert!((60.0..70.0).contains(&(top - HALF)), "{top}");
        assert!(player.grounded && player.y == HALF);
        assert!((player.rotation / 90.0 - (player.rotation / 90.0).round()).abs() < 0.01);
    }

    #[test]
    fn spikes_kill_unless_jumped() {
        let spike = course(&[(8, 300.0, 15.0)]);
        assert!(run(&spike, 400, None).0.dead);
        assert!(!run(&spike, 400, Some(190)).0.dead);
    }

    #[test]
    fn blocks_carry_from_above_and_kill_from_the_side() {
        let block = course(&[(1, 300.0, 15.0), (1, 330.0, 15.0), (1, 360.0, 15.0)]);
        assert!(run(&block, 400, None).0.dead);
        let (player, _) = run(&block, 265, Some(165));
        assert!(!player.dead && player.grounded);
        assert_eq!(player.y, 45.0);
    }

    #[test]
    fn touch_triggers_only_start_when_hit() {
        let trigger = |y| Object {
            order: 0,
            id: 29,
            x: 200.0,
            y,
            flip_x: false,
            flip_y: false,
            rotation: 0.0,
            color: Some(([1.0, 0.0, 0.0], 0.5)),
            touch: true,
        };
        let hits = |y| {
            let level =
                Level { objects: vec![trigger(y)], background: [0.0; 3], ground: [0.0; 3] };
            let (_, events) = run(&Course::new(&level), 300, None);
            events.iter().filter(|e| matches!(e, Event::Triggered(_))).count()
        };
        assert_eq!(hits(20.0), 1);
        assert_eq!(hits(200.0), 0);
    }

    #[test]
    fn a_block_edge_carries_only_when_shallow() {
        // Falling one step from this far below the block's top, a step earlier.
        let lands = |deep: f64| {
            let block = Hitbox {
                id: 1, kind: Kind::Solid, x: 0.0, y: 100.0, half_w: 15.0, half_h: 15.0, radius: None,
                hanging: false, order: 0,
            };
            let last_y = 115.0 + HALF - deep;
            let mut player = Player { last_y, y: last_y - 1.5, speed: -7.0, ..Player::default() };
            player.touch_block(&block)
        };
        assert!(lands(9.85));
        assert!(!lands(10.54));
    }

    #[test]
    fn portals_switch_and_coins_count_once() {
        let portals = course(&[(13, 200.0, 45.0), (142, 260.0, 20.0), (12, 500.0, 45.0)]);
        let (player, _) = run(&portals, 200, None);
        assert!(player.mode == Mode::Ship && !player.dead);
        let (player, events) = run(&portals, 500, None);
        assert!(player.mode == Mode::Cube && !player.dead);
        assert_eq!(events.iter().filter(|e| matches!(e, Event::Coin(_))).count(), 1);
    }

    #[test]
    fn pads_throw_on_touch_and_orbs_only_on_a_press() {
        let top = |c: &Course, press| {
            let (mut player, mut events) = (Player::default(), Vec::new());
            let mut top = 0.0f64;
            for step in 0..300 {
                if press == Some(step) {
                    player.hold(true, c, &mut events);
                    player.hold(false, c, &mut events);
                }
                player.step(c, &mut events);
                top = top.max(player.y);
            }
            assert!(!player.dead);
            (top, events.iter().filter(|e| matches!(e, Event::Boosted(_))).count())
        };
        let (high, boosts) = top(&course(&[(35, 200.0, 2.0)]), None);
        assert!(high > 100.0 && boosts == 1, "{high} {boosts}");
        // An orb over the first jump's landing gives a second one in the air.
        let orb = course(&[(36, 260.0, 60.0)]);
        assert_eq!(top(&orb, None).1, 0);
        let (mut player, mut events) = (Player::default(), Vec::new());
        for step in 0..260 {
            match step {
                140 | 200 => player.hold(true, &orb, &mut events),
                150 | 210 => player.hold(false, &orb, &mut events),
                _ => {}
            }
            player.step(&orb, &mut events);
        }
        assert_eq!(events.iter().filter(|e| matches!(e, Event::Boosted(_))).count(), 1);
    }

    #[test]
    fn gravity_portals_turn_the_world_over_and_back() {
        // A ceiling to run on, between the two portals.
        let mut objects = vec![(11, 200.0, 30.0)];
        objects.extend((0..20).map(|i| (1, 200.0 + 30.0 * i as f32, 135.0)));
        let up = course(&objects);
        let (player, events) = run(&up, 400, None);
        assert!(player.flipped && player.grounded && !player.dead);
        assert_eq!(player.y, 120.0 - HALF);
        assert_eq!(events.iter().filter(|e| matches!(e, Event::Turned(_))).count(), 1);
        objects.push((10, 600.0, 100.0));
        let (player, _) = run(&course(&objects), 620, None);
        assert!(!player.flipped && player.grounded && player.y == HALF);
    }

    /// How far off its usual pace the player is after jumping from one row of
    /// blocks to another.
    fn drift(rows: &[(u32, f32, f32)]) -> f64 {
        let course = course(rows);
        let (mut player, mut events) = (Player::default(), Vec::new());
        // Starts standing on the first block and jumps at once.
        (player.x, player.y) = (290.0, 45.0);
        player.step(&course, &mut events);
        player.hold(true, &course, &mut events);
        player.hold(false, &course, &mut events);
        let mut steps = 1;
        while !player.grounded {
            player.step(&course, &mut events);
            steps += 1;
            assert!(steps < 200 && !player.dead);
        }
        player.x - 290.0 - steps as f64 * RUN
    }

    #[test]
    fn matching_jumps_nudge_the_landing() {
        let nudge = drift(&[(1, 300.0, 15.0), (6, 420.0, 45.0)]);
        assert!((nudge - 1.0).abs() < 0.01, "{nudge}");
        // A plank's middle is not level with a block's.
        assert!(drift(&[(1, 300.0, 15.0), (40, 420.0, 53.0)]).abs() < 0.01);
        // The level's last block underfoot is the one that counts.
        let (near, far) = ((1, 420.0, 45.0), (1, 390.0, 45.0));
        assert!((drift(&[(1, 300.0, 15.0), far, near]) - 1.0).abs() < 0.01);
        assert!(drift(&[(1, 300.0, 15.0), near, far]).abs() < 0.01);
    }

    /// Goes through the portal or pad `id` at the start of a course and runs on
    /// for a while.
    fn after(id: u32, steps: usize) -> Player {
        run(&course(&[(id, 0.0, 45.0)]), steps, None).0
    }

    #[test]
    fn a_ball_changes_sides_once_for_every_press() {
        let course = course(&[(47, 0.0, 45.0)]);
        let (mut player, mut events) = (after(47, 5), Vec::new());
        assert!(player.mode == Mode::Ball && player.room == (0.0, 240.0));
        player.hold(true, &course, &mut events);
        for _ in 0..200 {
            player.step(&course, &mut events);
        }
        assert!(player.flipped && player.grounded && player.y == 240.0 - HALF);
        player.hold(false, &course, &mut events);
        player.hold(true, &course, &mut events);
        // Pressed again in the air, it turns back as soon as it lands.
        player.hold(false, &course, &mut events);
        player.step(&course, &mut events);
        player.hold(true, &course, &mut events);
        for _ in 0..200 {
            player.step(&course, &mut events);
        }
        assert!(player.flipped && player.y == 240.0 - HALF);
    }

    #[test]
    fn a_ufo_jumps_in_the_air_with_every_press() {
        let course = course(&[(111, 0.0, 45.0)]);
        let (mut player, mut events) = (after(111, 5), Vec::new());
        for _ in 0..3 {
            player.hold(true, &course, &mut events);
            assert_eq!(player.speed, UFO_JUMP);
            let from = player.y;
            for _ in 0..10 {
                player.step(&course, &mut events);
            }
            assert!(player.y > from && player.mode == Mode::Ufo);
            player.hold(false, &course, &mut events);
        }
    }

    #[test]
    fn a_small_player_is_low_and_grows_back_on_its_feet() {
        let player = after(101, 40);
        assert!(player.mini && player.y == HALF * MINI_SIZE && player.grounded);
        let both = course(&[(101, 0.0, 45.0), (99, 200.0, 45.0)]);
        let (player, _) = run(&both, 200, None);
        assert!(!player.mini && player.y == HALF && player.grounded);
    }

    #[test]
    fn blades_are_round_and_bricks_break() {
        // The corner of a square this size would reach the player.
        let blade = course(&[(88, 40.0, 60.0)]).boxes[0];
        assert!(blade.meets(40.0, 15.0, HALF) && !blade.meets(0.0, 15.0, HALF));
        let (player, events) = run(&course(&[(143, 150.0, 15.0)]), 300, None);
        assert!(!player.dead && events.contains(&Event::Broke(0)));
    }

    #[test]
    fn a_blue_pad_only_works_on_its_own_side() {
        let mut floor = course(&[(67, 100.0, 3.0), (67, 122.0, 3.0)]);
        assert!(run(&floor, 90, None).0.flipped);
        floor.boxes.iter_mut().for_each(|b| b.hanging = true);
        assert!(!run(&floor, 90, None).0.flipped);
    }

    #[test]
    fn upside_down_a_jump_may_come_late() {
        for (flipped, jumps) in [(false, false), (true, true)] {
            let empty = course(&[]);
            let mut player = Player { flipped, ledge: true, y: 200.0, speed: -1.0, ..Player::default() };
            let mut events = Vec::new();
            player.grounded = false;
            player.hold(true, &empty, &mut events);
            assert_eq!(events == [Event::Jumped], jumps);
        }
    }
}
