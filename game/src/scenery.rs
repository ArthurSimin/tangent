//! How each level object looks: its sprites, colour and drawing order.

use crate::{
    assets::{Assets, PIXELS_PER_UNIT},
    level::Object,
    profile::Palette,
    render::{Canvas, Look, PLAIN},
};

/// Objects at or above this layer are drawn in front of the player.
pub const FRONT: i32 = 5000;

#[derive(Clone, Copy)]
enum Paint {
    White,
    Black,
    /// The player's colours, drawn as light.
    Primary,
    Secondary,
}
use Paint::*;

struct Art {
    sprite: &'static str,
    glow: &'static str,
    paint: Paint,
    layer: i32,
}

const fn art(sprite: &'static str, glow: &'static str, paint: Paint, layer: i32) -> Art {
    Art { sprite, glow, paint, layer }
}

const BLOCKS: i32 = 5002;
const PADS: i32 = 5012;
const DECOR: i32 = 3009;
const RODS: i32 = 994;
const PORTAL_FRONT: i32 = 5013;
pub const PORTAL_BACK: i32 = 3911;

fn look_up(id: u32) -> Option<Art> {
    Some(match id {
        1 => art("square_01_001", "blockOutline_01_glow_001", White, BLOCKS),
        2 => art("square_02_001", "blockOutline_02_glow_001", White, BLOCKS),
        3 => art("square_03_001", "blockOutline_03_glow_001", White, BLOCKS),
        4 => art("square_04_001", "blockOutline_06_glow_001", White, BLOCKS),
        5 => art("square_05_001", "", White, 993),
        6 => art("square_06_001", "lightsquare_01_06_glow_001", White, BLOCKS),
        7 => art("square_07_001", "lightsquare_01_07_glow_001", White, BLOCKS),
        8 => art("spike_01_001", "spike_01_glow_001", White, BLOCKS),
        9 => art("pit_01_001", "", Black, BLOCKS),
        10 => art("portal_01_front_001", "", White, PORTAL_FRONT),
        11 => art("portal_02_front_001", "", White, PORTAL_FRONT),
        12 => art("portal_03_front_001", "", White, PORTAL_FRONT),
        13 => art("portal_04_front_001", "", White, PORTAL_FRONT),
        15 => art("rod_01_001", "", White, RODS),
        16 => art("rod_02_001", "", White, RODS),
        17 => art("rod_03_001", "", White, RODS),
        18 => art("d_spikes_01_001", "", Primary, DECOR),
        19 => art("d_spikes_02_001", "", Primary, DECOR),
        20 => art("d_spikes_03_001", "", Primary, DECOR),
        21 => art("d_spikes_04_001", "", Primary, DECOR),
        35 => art("bump_01_001", "bump_01_glow_001", White, PADS),
        36 => art("ring_01_001", "ring_01_glow_001", White, PADS),
        39 => art("spike_02_001", "spike_02_glow_001", White, BLOCKS),
        40 => art("colorPlank_01_001", "plank_01_glow_001", White, BLOCKS),
        41 => art("chain_01_001", "", Primary, DECOR),
        45 => art("portal_05_front_001", "", White, PORTAL_FRONT),
        46 => art("portal_06_front_001", "", White, PORTAL_FRONT),
        54 => art("d_ball_05_001", "", Secondary, DECOR),
        62 => art("square_b_01_001", "", Black, BLOCKS),
        65 => art("square_b_04_001", "", Black, BLOCKS),
        66 => art("square_b_05_001", "", Black, BLOCKS),
        67 => art("gravbump_01_001", "gravbump_01_glow_001", White, PADS),
        68 => art("square_b_06_001", "", Black, BLOCKS),
        73 => art("square_c_05_001", "", White, 993),
        103 => art("spike_03_001", "spike_03_glow_001", White, BLOCKS),
        110 => art("d_chain_02_001", "", Primary, DECOR),
        140 => art("bump_03_001", "bump_03_glow_001", White, PADS),
        141 => art("ring_03_001", "ring_03_glow_001", White, PADS),
        142 => art("secretCoin_01_001", "", White, 5009),
        _ => return None,
    })
}

const RINGS: [&str; 3] = ["rod_ball_01_001", "rod_ball_02_001", "rod_ball_03_001"];

/// How tall an object is at most, whichever way it is turned.
pub fn height(assets: &Assets, id: u32) -> f32 {
    let frame = look_up(id).and_then(|art| assets.frame(art.sprite));
    let ring = if matches!(id, 15..=17) { 60.0 } else { 0.0 };
    frame.map_or(0.0, |f| f.w.max(f.h) / PIXELS_PER_UNIT) + ring
}

/// The layers an object draws on; portals have a half behind the player.
pub fn layers(id: u32) -> Vec<i32> {
    match (look_up(id), id) {
        (None, _) => vec![],
        (Some(a), 10..=13 | 45 | 46) => vec![PORTAL_BACK, a.layer],
        (Some(a), 15..=17) => vec![a.layer, DECOR + 1],
        (Some(a), _) => vec![a.layer],
    }
}

/// Where and how to draw one object this frame.
pub struct Pose {
    pub x: f32,
    pub y: f32,
    /// Shrinks and fades objects at the screen's edges.
    pub scale: f32,
    pub opacity: f32,
    /// Beat of the music, for the rings on rods and the stars.
    pub pulse: f32,
    /// Which of the three ring pictures this attempt uses.
    pub ring: usize,
    pub time: f32,
    /// How strongly a portal lights up after it is used, 0 to 1.
    pub flash: f32,
    /// A coin collected in an earlier run.
    pub had: bool,
    pub palette: Palette,
}

pub fn draw(canvas: &mut Canvas, object: &Object, layer: i32, pose: &Pose) {
    let Some(art) = look_up(object.id) else { return };
    let side = |flip| if flip { -pose.scale } else { pose.scale };
    let scale = (side(object.flip_x), side(object.flip_y));
    let base = Look {
        scale,
        rotation: object.rotation,
        color: [1.0; 3],
        opacity: pose.opacity,
        ..PLAIN
    };
    let (color, additive) = match art.paint {
        White => ([1.0; 3], false),
        Black => ([0.0; 3], false),
        Primary => (pose.palette.primary, true),
        Secondary => (pose.palette.secondary, true),
    };
    let look = Look { color, additive, ..base };
    // Drawn on top as light, so its dark parts stay dark.
    let lit = Look { white: true, opacity: pose.opacity * pose.flash, ..base };
    // Turns a point on the object into one on screen.
    let place = |dx: f32, dy: f32| {
        let (sin, cos) = (-object.rotation.to_radians()).sin_cos();
        let (dx, dy) = (dx * scale.0, dy * scale.1);
        (pose.x + dx * cos - dy * sin, pose.y + dx * sin + dy * cos)
    };

    match object.id {
        10..=13 | 45 | 46 if layer == PORTAL_BACK => {
            let back = art.sprite.replace("front", "back");
            canvas.sprite(&back, pose.x, pose.y, look);
            canvas.unturned = true;
            canvas.sprite(&back, pose.x, pose.y, lit);
            canvas.unturned = false;
        }
        45 | 46 => {
            canvas.sprite(art.sprite, pose.x, pose.y, look);
            // The light keeps facing the old way when the portal turns around.
            canvas.unturned = true;
            canvas.sprite(art.sprite, pose.x, pose.y, lit);
            canvas.unturned = false;
        }
        10..=13 => {
            canvas.sprite(art.sprite, pose.x, pose.y, look);
            canvas.sprite(art.sprite, pose.x, pose.y, lit);
            let (teeth, sign) = if object.id < 12 { (13.0, 12.2) } else { (11.5, 9.5) };
            // The arrow is turned back upright, but inside the portal: when
            // that is mirrored, it turns the other way instead.
            let mirrored = object.flip_x != object.flip_y;
            let arrow = if mirrored { 2.0 * object.rotation } else { 0.0 };
            for (part, dx) in [("extra", teeth), ("extra_2", sign)] {
                let (x, y) = place(dx, -0.25);
                let name = art.sprite.replace("front", part);
                let upright = |look: Look| {
                    if object.id < 12 && part == "extra_2" {
                        Look { rotation: arrow, ..look }
                    } else {
                        look
                    }
                };
                canvas.sprite(&name, x, y, upright(look));
                canvas.sprite(&name, x, y, upright(lit));
            }
        }
        // Rods carry a ring that beats with the music.
        15..=17 if layer != art.layer => {
            let reach = [31.0, 23.25, 16.25][object.id as usize - 15];
            let (x, y) = place(0.0, reach);
            let size = pose.scale * pose.pulse;
            let look = Look { scale: (size, size), color: pose.palette.primary, additive: true, ..base };
            canvas.sprite(RINGS[pose.ring % RINGS.len()], x, y, look);
        }
        // Orbs beat with the music too, and light up when used.
        36 | 141 => {
            let size = pose.scale * (0.3 + pose.pulse).max(1.1 * pose.flash);
            let look = Look { scale: (size, size), ..base };
            canvas.sprite(art.glow, pose.x, pose.y, Look { additive: true, ..look });
            canvas.sprite(art.sprite, pose.x, pose.y, look);
        }
        // Stars beat like the rings do.
        54 => {
            let size = pose.scale * pose.pulse;
            canvas.sprite(art.sprite, pose.x, pose.y, Look { scale: (size, size), ..look });
        }
        142 => {
            let frame = (pose.time * 10.0) as usize % 4 + 1;
            let kind = if pose.had { "b_01" } else { "01" };
            canvas.sprite(&format!("secretCoin_{kind}_{frame:03}"), pose.x, pose.y, look);
        }
        _ => {
            if !art.glow.is_empty() {
                // This one is stored without the empty space that places it on
                // the block's top edge.
                let lift = if object.id == 2 { 14.5 } else { 0.0 };
                let (x, y) = place(0.0, lift);
                let opacity = pose.opacity * pose.opacity;
                canvas.sprite(art.glow, x, y, Look { additive: true, opacity, ..base });
            }
            if object.id == 40 {
                canvas.sprite("plank_01_color_001", pose.x, pose.y, Look { color: [0.0; 3], ..base });
            }
            canvas.sprite(art.sprite, pose.x, pose.y, look);
            if matches!(object.id, 62 | 65 | 66 | 68) {
                let (x, y) = place(0.0, 7.25);
                canvas.sprite("blockOutline_02_001", x, y, base);
            }
        }
    }
}
