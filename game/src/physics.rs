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
const GRAVITY: f64 = 0.216;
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
const NUDGE: f64 = 1.0;
/// Speeds given by yellow pads and orbs.
const PAD: f64 = 16.0;
const ORB: f64 = 11.18;
/// Pink ones throw less far.
const PINK_PAD: f64 = 10.5;
const PINK_ORB: f64 = 8.05;
/// Speed toward the new floor after touching a gravity pad.
const FLIP_PAD: f64 = 6.4;
const SHIP_ROOM: f64 = 300.0;
/// The ship handles differently above this upward speed.
const SHIP_SHIFT: f64 = 1.916;
/// Share of the way to its heading the ship tilts per step.
const SHIP_TILT: f64 = 0.0375;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Solid,
    Hazard,
    ShipPortal,
    CubePortal,
    Coin,
    /// Throws the player up.
    Pad,
    /// Turns gravity around and throws the player to the other side.
    FlipPad,
    /// Lets the player jump again in the air.
    Orb,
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
    pub order: usize,
}

/// What each object does and the size of its box. Anything else is scenery.
fn hitbox(id: u32) -> Option<(Kind, f64, f64)> {
    use Kind::*;
    Some(match id {
        1..=4 | 6 | 7 => (Solid, 30.0, 30.0),
        40 => (Solid, 30.0, 14.0),
        62 | 65 | 66 | 68 => (Solid, 30.0, 16.0),
        8 => (Hazard, 6.0, 12.0),
        9 => (Hazard, 9.0, 10.8),
        39 => (Hazard, 6.0, 5.6),
        103 => (Hazard, 4.0, 7.6),
        12 => (CubePortal, 34.0, 86.0),
        13 => (ShipPortal, 34.0, 86.0),
        10 => (Down, 25.0, 75.0),
        11 => (Up, 25.0, 75.0),
        35 => (Pad, 25.0, 4.0),
        67 => (FlipPad, 25.0, 6.0),
        140 => (Pad, 25.0, 5.0),
        36 | 141 => (Orb, 36.0, 36.0),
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
                Some(Hitbox { id: o.id, kind, x, y, half_w: w / 2.0, half_h: h / 2.0, order: o.order })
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
    BecameShip(usize),
    BecameCube(usize),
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
    pub ship: bool,
    pub dead: bool,
    pub holding: bool,
    /// The ship's floor and ceiling.
    pub room: (f64, f64),
    touched: Vec<usize>,
    /// Orbs come within reach of.
    near: Vec<usize>,
    /// Height before this step.
    last_y: f64,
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
            ship: false,
            dead: false,
            holding: false,
            room: (0.0, f64::INFINITY),
            touched: Vec::new(),
            near: Vec::new(),
            last_y: HALF,
            block: None,
        }
    }
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

impl Player {
    /// Presses or lets go of the button, before the next step.
    pub fn hold(&mut self, down: bool, events: &mut Vec<Event>) {
        self.holding = down;
        self.ready = down && !self.grounded;
        if down && self.grounded && !self.ship && !self.dead {
            self.jump(events);
        }
    }

    /// 1 while gravity pulls down, -1 while it pulls up. Heights times this
    /// always grow away from the player's floor.
    pub fn up(&self) -> f64 {
        if self.flipped { -1.0 } else { 1.0 }
    }

    fn jump(&mut self, events: &mut Vec<Event>) {
        self.speed = JUMP;
        self.grounded = false;
        events.push(Event::Jumped);
    }

    pub fn step(&mut self, course: &Course, events: &mut Vec<Event>) {
        if self.dead {
            return;
        }
        if self.ship {
            self.fly();
        } else if self.grounded && self.holding {
            // Still held from before landing: jumps again at full speed.
            self.jump(events);
        } else {
            self.speed = round3(self.speed - GRAVITY).max(FASTEST_FALL);
        }
        let airborne = !self.grounded;
        self.grounded = false;
        // The game keeps positions in single precision; the rounding adds up.
        self.x = (self.x + RUN) as f32 as f64;
        self.last_y = self.y;
        self.y = (self.y + self.up() * self.speed * RISE) as f32 as f64;
        self.collide(course, airborne, events);
        if self.grounded && airborne {
            events.push(Event::Landed);
        }
        self.turn(!airborne || self.grounded);
    }

    fn fly(&mut self) {
        let slow = self.speed < SHIP_SHIFT;
        let pull = match (self.holding, slow) {
            (true, true) => 0.108,
            (true, false) => 0.086,
            (false, true) => -0.069,
            (false, false) => -0.103,
        };
        self.speed = round3(self.speed + pull).clamp(-6.4, 8.0);
    }

    /// The turn onto a flat side starts on landing and still runs on the step
    /// that slides off an edge.
    fn turn(&mut self, settling: bool) {
        if self.ship {
            let goal = -(self.y - self.last_y).atan2(RUN).to_degrees();
            self.rotation += (goal - self.rotation) * SHIP_TILT;
        } else if settling {
            if self.rotation > 360.0 {
                self.rotation -= 720.0;
            }
            // Close calls go to the side nearer to upright.
            let sides = (self.rotation.abs() / 90.0 + 1.0 - TIP_OVER / 90.0).floor();
            let rest = sides * 90.0 * self.rotation.signum();
            self.rotation = rest + (self.rotation - rest) * SETTLE;
        } else {
            self.rotation += SPIN * self.up();
        }
    }

    fn collide(&mut self, course: &Course, airborne: bool, events: &mut Vec<Event>) {
        let (floor, ceiling) = self.room;
        for (hit, edge, below) in [
            (self.y - HALF <= floor, floor + HALF, true),
            (self.y + HALF >= ceiling, ceiling - HALF, false),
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
        for (index, b) in course.near(self.x) {
            let (dx, dy) = ((self.x - b.x).abs(), (self.y - b.y).abs());
            // Already set down on a neighbour of the same height.
            let level = self.grounded
                && b.kind == Kind::Solid
                && (self.y - b.y) * self.up() == b.half_h + HALF;
            if dx >= b.half_w + HALF || (dy >= b.half_h + HALF && !level) {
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
                Kind::Coin => {
                    self.touched.push(index);
                    events.push(Event::Coin(index));
                }
                Kind::Orb => {
                    if !self.near.contains(&index) {
                        self.near.push(index);
                        events.push(Event::Near(index));
                    }
                    if !(self.ready && self.holding) {
                        continue;
                    }
                    self.touched.push(index);
                    self.boost(if b.id == 141 { PINK_ORB } else { ORB });
                    events.push(Event::Boosted(index));
                }
                Kind::Pad => {
                    self.touched.push(index);
                    self.boost(if b.id == 140 { PINK_PAD } else { PAD });
                    events.push(Event::Boosted(index));
                }
                Kind::FlipPad => {
                    self.touched.push(index);
                    self.flipped = !self.flipped;
                    self.boost(-FLIP_PAD);
                    events.push(Event::Boosted(index));
                }
                Kind::Down | Kind::Up => {
                    self.touched.push(index);
                    if self.flipped != (b.kind == Kind::Up) {
                        self.flipped = !self.flipped;
                        // Keeps moving the same way at first, at half the speed.
                        self.speed /= -2.0;
                        self.grounded = false;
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
                Kind::ShipPortal | Kind::CubePortal => {
                    self.touched.push(index);
                    self.enter(b, index, events);
                }
            }
        }
        if let (Some((first, last)), false) = (under, self.ship || !self.grounded) {
            self.stand_on(first, last, airborne);
        }
        // Landing first can lift the player clear of a spike.
        let hazard = course.near(self.x).any(|(_, b)| {
            b.kind == Kind::Hazard
                && (self.x - b.x).abs() < b.half_w + HALF
                && (self.y - b.y).abs() < b.half_h + HALF
        });
        if hazard || self.dead {
            self.dead = true;
            events.push(Event::Died);
        }
    }

    fn boost(&mut self, speed: f64) {
        self.speed = speed;
        self.grounded = false;
        self.ready = false;
        self.block = None;
    }

    fn rest(&mut self, y: f64) {
        self.y = y;
        self.speed = 0.0;
        self.grounded = true;
    }

    /// Returns whether the player is now resting on the block.
    fn touch_block(&mut self, b: &Hitbox) -> bool {
        // Heights counted away from the floor, whichever way gravity pulls.
        let up = self.up();
        let (top, bottom, last_y) = (b.y * up + b.half_h, b.y * up - b.half_h, self.last_y * up);
        if self.speed <= 0.0 && last_y - HALF >= top - STEP_UP {
            self.rest((top + HALF) * up);
            return true;
        } else if self.ship && self.speed >= 0.0 && last_y + HALF <= bottom + STEP_UP {
            self.y = (bottom - HALF) * up;
            self.speed = 0.0;
        } else if (self.x - b.x).abs() < b.half_w + CORE && (self.y - b.y).abs() < b.half_h + CORE
        {
            self.dead = true;
        }
        false
    }

    /// A jump is measured from the first block underfoot to the last one.
    fn stand_on(&mut self, first: &Hitbox, last: &Hitbox, airborne: bool) {
        if let Some((x, y, offset)) = self.block
            && airborne
            && LINKED_JUMPS.contains(&(last.x - x, (last.y - y) * self.up()))
        {
            self.x += (last.x + offset - self.x).clamp(-NUDGE, NUDGE);
        }
        self.block = Some((first.x, first.y, self.x - first.x));
    }

    fn enter(&mut self, portal: &Hitbox, index: usize, events: &mut Vec<Event>) {
        if portal.kind == Kind::ShipPortal {
            let floor = ((portal.y - SHIP_ROOM / 2.0) / 30.0).floor().max(0.0) * 30.0;
            self.room = (floor, floor + SHIP_ROOM);
            if !self.ship {
                self.speed /= 2.0;
            }
            self.ship = true;
            self.rotation = 0.0;
            events.push(Event::BecameShip(index));
        } else {
            self.room = (0.0, f64::INFINITY);
            self.ship = false;
            // A click held since flying doesn't use the next orb.
            self.ready = false;
            events.push(Event::BecameCube(index));
        }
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
                player.hold(true, &mut events);
                player.hold(false, &mut events);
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
        player.hold(true, &mut events);
        player.hold(false, &mut events);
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
                id: 1, kind: Kind::Solid, x: 0.0, y: 100.0, half_w: 15.0, half_h: 15.0, order: 0,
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
        assert!(player.ship && !player.dead);
        let (player, events) = run(&portals, 500, None);
        assert!(!player.ship && !player.dead);
        assert_eq!(events.iter().filter(|e| matches!(e, Event::Coin(_))).count(), 1);
    }

    #[test]
    fn pads_throw_on_touch_and_orbs_only_on_a_press() {
        let top = |c: &Course, press| {
            let (mut player, mut events) = (Player::default(), Vec::new());
            let mut top = 0.0f64;
            for step in 0..300 {
                if press == Some(step) {
                    player.hold(true, &mut events);
                    player.hold(false, &mut events);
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
                140 | 200 => player.hold(true, &mut events),
                150 | 210 => player.hold(false, &mut events),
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
        player.hold(true, &mut events);
        player.hold(false, &mut events);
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
}
