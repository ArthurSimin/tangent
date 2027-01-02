//! How each level object looks: its sprites, colour and drawing order.

use crate::{
    assets::{Assets, PIXELS_PER_UNIT},
    level::Object,
    profile::Palette,
    render::{Canvas, Look, PLAIN},
    ui::mix,
};

/// Objects at or above this layer are drawn in front of the player.
pub const FRONT: i32 = 5000;

#[derive(Clone, Copy)]
enum Paint {
    White,
    Black,
    /// White until the level paints its blocks.
    Block,
    /// A lighter version of the background.
    Light,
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
/// Behind other decorations, and in front of them.
const THORNS: i32 = 3001;
const SIGNS: i32 = 3010;
const SAWS: i32 = 5001;
const INNER: i32 = 993;
const RODS: i32 = 994;
const PORTAL_FRONT: i32 = 5013;
pub const PORTAL_BACK: i32 = 3911;

fn look_up(id: u32) -> Option<Art> {
    Some(match id {
        1 => art("square_01_001", "blockOutline_01_glow_001", Block, BLOCKS),
        2 => art("square_02_001", "blockOutline_02_glow_001", Block, BLOCKS),
        3 => art("square_03_001", "blockOutline_03_glow_001", Block, BLOCKS),
        4 => art("square_04_001", "blockOutline_06_glow_001", Block, BLOCKS),
        5 => art("square_05_001", "", Block, INNER),
        6 => art("square_06_001", "lightsquare_01_06_glow_001", Block, BLOCKS),
        7 => art("square_07_001", "lightsquare_01_07_glow_001", Block, BLOCKS),
        8 => art("spike_01_001", "spike_01_glow_001", Block, BLOCKS),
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
        39 => art("spike_02_001", "spike_02_glow_001", Block, BLOCKS),
        40 => art("colorPlank_01_001", "plank_01_glow_001", Block, BLOCKS),
        41 => art("chain_01_001", "", Primary, DECOR),
        45 => art("portal_05_front_001", "", White, PADS),
        46 => art("portal_06_front_001", "", White, PADS),
        47 => art("portal_07_front_001", "", White, PORTAL_FRONT),
        48 => art("d_cloud_01_001", "", Secondary, DECOR),
        49 => art("d_cloud_02_001", "", Secondary, DECOR),
        50 => art("d_ball_01_001", "", Secondary, DECOR),
        51 => art("d_ball_02_001", "", Secondary, DECOR),
        52 => art("d_ball_03_001", "", Secondary, DECOR),
        53 => art("d_ball_04_001", "", Secondary, DECOR),
        54 => art("d_ball_05_001", "", Secondary, DECOR),
        60 => art("d_ball_06_001", "", Secondary, DECOR),
        61 => art("pit_04_001", "", Black, BLOCKS),
        62 => art("square_b_01_001", "", Black, BLOCKS),
        65 => art("square_b_04_001", "", Black, BLOCKS),
        66 => art("square_b_05_001", "", Black, BLOCKS),
        67 => art("gravbump_01_001", "gravbump_01_glow_001", White, PADS),
        68 => art("square_b_06_001", "", Black, BLOCKS),
        69 => art("lightsquare_05_01_001", "square_h_06_glow_001", Block, BLOCKS),
        70 | 91 | 161 => art("persp_outline_02_001", "square_f_02_glow_001", Block, BLOCKS),
        71 | 92 | 162 => art("lightsquare_05_03_001", "square_f_03_glow_001", Block, BLOCKS),
        72 | 119 | 163 | 167 => art("smallOutline_05_001", "square_04_glow_001", Block, BLOCKS),
        73 => art("square_c_05_001", "", Block, INNER),
        74 | 95 | 165 => art("blockOutline_04_001", "blockOutline_04_glow_001", Block, BLOCKS),
        75 | 96 | 166 => art("blockOutline_05_001", "blockOutline_05_glow_001", Block, BLOCKS),
        76..=78 | 81 => art("lightsquare_04_02_001", "lightsquare_04_02_glow_001", Block, BLOCKS),
        80 => art("square_d_05_001", "", Block, INNER),
        82 => art("lightsquare_04_sideLine_001", "lightsquare_04_sideLine_glow_001", Block, BLOCKS),
        83 => art("square_08_001", "square_h_06_glow_001", Block, BLOCKS),
        84 => art("gravring_01_001", "ring_01_glow_001", White, PADS),
        85 => art("d_cogwheel_01_001", "", Primary, DECOR),
        86 => art("d_cogwheel_02_001", "", Primary, DECOR),
        87 => art("d_cogwheel_03_001", "", Primary, DECOR),
        88 => art("sawblade_01_001", "", Black, SAWS),
        89 => art("sawblade_02_001", "", Black, SAWS),
        90 => art("lightsquare_05_01_001", "square_h_06_glow_001", Block, BLOCKS),
        93 => art("smallOutline_05_001", "", Block, BLOCKS),
        94 => art("whiteSquare60_001", "", Black, SAWS),
        97 => art("d_cogwheel_04_001", "", Primary, DECOR),
        98 => art("sawblade_03_001", "", Black, SAWS),
        99 => art("portal_08_front_001", "", White, PADS),
        101 => art("portal_09_front_001", "", White, PADS),
        103 => art("spike_03_001", "spike_03_glow_001", Block, BLOCKS),
        106 => art("d_02_chain_01_001", "", Secondary, DECOR),
        107 => art("d_02_chain_02_001", "", Secondary, DECOR),
        110 => art("d_chain_02_001", "", Primary, DECOR),
        111 => art("portal_10_front_001", "", White, PORTAL_FRONT),
        113 => art("d_brick_01_001", "", Primary, DECOR),
        114 => art("d_brick_02_001", "", Primary, DECOR),
        115 => art("d_brick_03_001", "", Primary, DECOR),
        116 => art("square_f_01_001", "square_h_06_glow_001", Block, BLOCKS),
        117 => art("square_f_02_001", "square_f_02_glow_001", Block, BLOCKS),
        118 => art("square_f_03_001", "square_f_03_glow_001", Block, BLOCKS),
        120 => art("square_f_05_001", "", Block, INNER),
        121 => art("square_f_06_001", "square_f_06_glow_001", Block, BLOCKS),
        122 => art("square_f_07_001", "square_f_07_glow_001", Block, BLOCKS),
        123 => art("d_thorn_01_001", "", Primary, THORNS),
        124 => art("d_thorn_02_001", "", Primary, THORNS),
        125 => art("d_thorn_03_001", "", Primary, THORNS),
        126 => art("d_thorn_04_001", "", Primary, THORNS),
        127 => art("d_thorn_05_001", "", Primary, THORNS),
        128 => art("d_thorn_06_001", "", Primary, THORNS),
        129 => art("d_cloud_03_001", "", Primary, DECOR),
        130 => art("d_cloud_04_001", "", Primary, DECOR),
        131 => art("d_cloud_05_001", "", Primary, DECOR),
        132 => art("d_arrow_01_001", "", Secondary, SIGNS),
        133 => art("d_exmark_01_001", "", Secondary, SIGNS),
        135 => art("pit_b_01_001", "", Black, BLOCKS),
        136 => art("d_qmark_01_001", "", Secondary, SIGNS),
        137 => art("d_wheel_01_001", "", Secondary, DECOR),
        138 => art("d_wheel_02_001", "", Secondary, DECOR),
        139 => art("d_wheel_03_001", "", Secondary, DECOR),
        140 => art("bump_03_001", "bump_03_glow_001", White, PADS),
        141 => art("ring_03_001", "ring_03_glow_001", White, PADS),
        142 => art("secretCoin_01_001", "", White, 5009),
        143 => art("brick_02_001", "brick_02_glow_001", Block, BLOCKS),
        150 => art("d_cross_01_001", "", Secondary, SIGNS),
        154 => art("d_spikewheel_01_001", "", Primary, DECOR),
        155 => art("d_spikewheel_02_001", "", Primary, DECOR),
        157 => art("d_wave_01_001", "", Light, DECOR),
        158 => art("d_wave_02_001", "", Light, DECOR),
        159 => art("d_wave_03_001", "", Light, DECOR),
        164 => art("square_g_05_001", "", Block, INNER),
        170 => art("square_h_01_001", "square_h_08_glow_001", Block, BLOCKS),
        171 => art("square_h_02_001", "square_h_08_glow_001", Block, BLOCKS),
        173 => art("square_h_04_001", "square_h_04_glow_001", Block, BLOCKS),
        174 => art("square_h_05_001", "square_h_05_glow_001", Block, BLOCKS),
        175 => art("square_h_06_001", "square_h_06_glow_001", Block, BLOCKS),
        176 => art("square_h_07_001", "square_h_07_glow_001", Block, BLOCKS),
        177 => art("iceSpike_01_001", "iceSpike_01_glow_001", Block, BLOCKS),
        178 => art("iceSpike_02_001", "iceSpike_02_glow_001", Block, BLOCKS),
        179 => art("iceSpike_03_001", "iceSpike_03_glow_001", Block, BLOCKS),
        180 => art("d_cartwheel_01_001", "", Secondary, DECOR),
        181 => art("d_cartwheel_02_001", "", Secondary, DECOR),
        182 => art("d_cartwheel_03_001", "", Secondary, DECOR),
        186 => art("blade_01_001", "blade_01_glow_001", Block, SAWS),
        187 => art("blade_02_001", "blade_02_glow_001", Block, SAWS),
        188 => art("blade_03_001", "blade_03_glow_001", Block, SAWS),
        190 => art("d_art_02_001", "", Secondary, DECOR),
        191 => art("fakeSpike_01_001", "", Black, 996),
        192 => art("square_h_08_001", "square_h_08_glow_001", Block, BLOCKS),
        193 => art("square_g_11_001", "", Block, INNER),
        194 => art("square_h_09_001", "square_h_09_glow_001", Block, BLOCKS),
        197 => art("square_h_10_001", "square_h_10_glow_001", Block, BLOCKS),
        _ => return None,
    })
}

/// What fills a block whose art is only its outline.
fn fill(id: u32) -> Option<&'static str> {
    Some(match id {
        69..=72 | 74 | 75 => "square_c_05_001",
        76..=78 | 81 | 82 => "square_d_05_001",
        90..=93 | 95 | 96 => "whiteSquare60_001",
        119 => "square_f_05_001",
        161 => "square_g_05_001",
        162 => "square_g_03_001",
        163 => "square_g_04_001",
        165 => "square_g_06_001",
        166 => "square_g_07_001",
        167 => "square_g_08_001",
        _ => return None,
    })
}

/// How often an outline is drawn: mirrored across, mirrored up and down, and
/// turned by this many degrees.
fn sides(id: u32) -> &'static [(bool, bool, f32)] {
    const ONE: (bool, bool, f32) = (false, false, 0.0);
    match id {
        75 | 96 | 166 | 167 => &[ONE, (true, false, 0.0)],
        76 => &[ONE, (false, true, 0.0), (false, false, 90.0), (false, false, -90.0)],
        78 => &[ONE, (false, false, -90.0)],
        81 => &[ONE, (false, false, 90.0), (false, false, -90.0)],
        _ => &[ONE],
    }
}

/// Things that keep turning: how many degrees a second, how much faster some
/// of them are, and into how many parts their picture is cut.
fn spin(id: u32) -> Option<(f32, f32, usize)> {
    Some(match id {
        88 => (300.0, 0.0, 2),
        186 => (300.0, 0.0, 4),
        89 | 98 | 187 | 188 => (360.0, 0.0, 1),
        85 | 180 => (90.0, 90.0, 4),
        137 => (90.0, 90.0, 2),
        86 | 87 | 97 | 138 | 139 | 181 | 182 => (90.0, 90.0, 1),
        154 => (180.0, 90.0, 4),
        155 => (180.0, 90.0, 1),
        _ => return None,
    })
}

/// A number from 0 to 1 that stays with an object.
fn luck(object: &Object, salt: u32) -> f32 {
    let mix = (object.order as u32 ^ salt.wrapping_mul(0x9E37_79B9)).wrapping_mul(0x85EB_CA51);
    ((mix ^ (mix >> 15)).wrapping_mul(0xC2B2_AE35) >> 8) as f32 / (1 << 24) as f32
}

/// Takes this much off how strong a colour is, and adds this much light.
pub fn brighten(color: [f32; 3], paler: f32, brighter: f32) -> [f32; 3] {
    let most = color.into_iter().fold(0.0, f32::max);
    let least = color.into_iter().fold(1.0, f32::min);
    let strong = if most > 0.0 { (most - least) / most } else { 0.0 };
    let (strong, bright) = ((strong - paler).max(0.0), (most + brighter).min(1.0));
    color.map(|c| {
        let share = if most > least { (most - c) / (most - least) } else { 0.0 };
        bright * (1.0 - strong * share)
    })
}

/// The lighter version of the background: paler and brighter. When that is
/// dark, the player's colour takes over.
pub fn light(background: [f32; 3], primary: [f32; 3]) -> [f32; 3] {
    let lit = brighten(background, 0.2, 0.2);
    let sum: f32 = background.iter().sum();
    mix(primary, lit, (sum * 255.0 / 150.0).min(1.0))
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
        (Some(a), 10..=13 | 45..=47 | 99 | 101 | 111) => vec![PORTAL_BACK, a.layer],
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
    /// What blocks are painted with, and the lighter background.
    pub block: [f32; 3],
    pub light: [f32; 3],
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
        Block => (pose.block, false),
        Light => (pose.light, true),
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
        10..=13 | 45..=47 | 99 | 101 | 111 if layer == PORTAL_BACK => {
            let back = art.sprite.replace("front", "back");
            canvas.sprite(&back, pose.x, pose.y, look);
            canvas.unturned = true;
            canvas.sprite(&back, pose.x, pose.y, lit);
            canvas.unturned = false;
        }
        45 | 46 | 99 | 101 => {
            canvas.sprite(art.sprite, pose.x, pose.y, look);
            // The light keeps facing the old way when the portal turns around.
            canvas.unturned = true;
            canvas.sprite(art.sprite, pose.x, pose.y, lit);
            canvas.unturned = false;
        }
        10..=13 | 47 | 111 => {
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
        36 | 84 | 141 => {
            let size = pose.scale * (0.3 + pose.pulse).max(1.1 * pose.flash);
            let look = Look { scale: (size, size), ..base };
            canvas.sprite(art.glow, pose.x, pose.y, Look { additive: true, ..look });
            canvas.sprite(art.sprite, pose.x, pose.y, look);
        }
        // Stars, balls and signs beat like the rings do.
        50..=54 | 60 | 132 | 133 | 136 | 150 => {
            let beat = if art.layer == SIGNS { 0.76 + 0.4 * pose.pulse } else { pose.pulse };
            let size = pose.scale * beat;
            let scale = (size * scale.0.signum(), size * scale.1.signum());
            canvas.sprite(art.sprite, pose.x, pose.y, Look { scale, ..look });
        }
        // Thorns come in a few shapes, and so do pits.
        9 | 135 => {
            let (kinds, name) = if object.id == 9 { (3.0, "pit") } else { (4.0, "pit_b") };
            let kind = (luck(object, 1) * kinds) as u32 + 1;
            canvas.sprite(&format!("{name}_{kind:02}_001"), pose.x, pose.y, look);
        }
        id if spin(id).is_some() => {
            let (speed, more, parts) = spin(id).unwrap_or_default();
            let way = if luck(object, 2) < 0.5 { -1.0 } else { 1.0 };
            let turn = pose.time * way * (speed + more * luck(object, 3)) + 360.0 * luck(object, 4);
            let glow = Look { color: pose.light, opacity: pose.opacity * pose.opacity, additive: true, ..base };
            for (sprite, look) in [(art.glow, glow), (art.sprite, look)] {
                for part in (0..parts).filter(|_| !sprite.is_empty()) {
                    let side = |flip| if flip { -1.0 } else { 1.0 };
                    let scale = (scale.0 * side(part % 2 == 1), scale.1 * side(part >= 2));
                    let rotation = object.rotation + turn;
                    canvas.sprite(sprite, pose.x, pose.y, Look { scale, rotation, ..look });
                }
            }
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
                // Ice and bricks shine like the background.
                let color = if matches!(object.id, 143 | 177..=179) { pose.light } else { color };
                for &(x_way, y_way, turn) in sides(object.id) {
                    let glow = Look { color, additive: true, opacity, ..base };
                    canvas.sprite(art.glow, x, y, side_of(glow, x_way, y_way, turn));
                }
                // The odd side of this one is longer than the others.
                if object.id == 82 {
                    let glow = Look { color, additive: true, opacity, ..base };
                    canvas.sprite("lightsquare_04_02_glow_001", x, y, side_of(glow, false, false, 90.0));
                }
            }
            if let Some(fill) = fill(object.id) {
                let dark = fill == "whiteSquare60_001";
                let look = Look { color: if dark { [0.0; 3] } else { color }, ..base };
                canvas.sprite(fill, pose.x, pose.y, look);
            }
            if object.id == 40 {
                canvas.sprite("plank_01_color_001", pose.x, pose.y, Look { color: [0.0; 3], ..base });
            }
            for &(x_way, y_way, turn) in sides(object.id) {
                let look = side_of(look, x_way, y_way, turn);
                let (dx, dy) = corner(art.sprite, look);
                canvas.sprite(art.sprite, pose.x + dx, pose.y + dy, look);
            }
            if object.id == 82 {
                canvas.sprite("lightsquare_04_02_001", pose.x, pose.y, side_of(look, false, false, 90.0));
            }
            if matches!(object.id, 62 | 65 | 66 | 68) {
                let (x, y) = place(0.0, 7.25);
                canvas.sprite("blockOutline_02_001", x, y, Look { color: pose.block, ..base });
            }
        }
    }
}

/// One side of an outline: turned and mirrored inside its block, which may be
/// mirrored itself.
fn side_of(look: Look, flip_x: bool, flip_y: bool, turn: f32) -> Look {
    let side = |flip| if flip { -1.0 } else { 1.0 };
    let mirrored = look.scale.0 * look.scale.1 < 0.0;
    Look {
        scale: (look.scale.0 * side(flip_x), look.scale.1 * side(flip_y)),
        rotation: look.rotation + if mirrored { -turn } else { turn },
        ..look
    }
}

/// Some outlines are cut smaller than their block and belong in its top left
/// corner: how far that is from the middle.
fn corner(sprite: &str, look: Look) -> (f32, f32) {
    let (x, y) = match sprite {
        "persp_outline_02_001" => (0.0, 10.0),
        "smallOutline_05_001" => (-7.5, 7.5),
        _ => return (0.0, 0.0),
    };
    let ((x, y), (sin, cos)) = ((x * look.scale.0, y * look.scale.1), look.rotation.to_radians().sin_cos());
    (x * cos + y * sin, y * cos - x * sin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::rgb;

    #[test]
    fn the_light_colour_follows_the_background() {
        let light = |b: [u8; 3]| light(rgb(b[0], b[1], b[2]), rgb(125, 255, 0)).map(|c| (c * 255.0).round() as i32);
        // Measured in the original, with a green player.
        for (background, wanted) in
            [([102, 0, 99], [153, 30, 149]), ([18, 54, 247], [69, 98, 255]), ([47, 3, 32], [110, 129, 39])]
        {
            let got = light(background);
            assert!(got.iter().zip(wanted).all(|(a, b)| (a - b).abs() <= 2), "{got:?} {wanted:?}");
        }
    }

    #[test]
    fn a_turned_side_stays_on_its_side_when_mirrored() {
        let look = side_of(Look { scale: (-1.0, 1.0), ..PLAIN }, false, false, 90.0);
        assert_eq!((look.scale, look.rotation), ((-1.0, 1.0), -90.0));
        assert_eq!(side_of(PLAIN, true, false, 90.0).rotation, 90.0);
    }

    #[test]
    fn everything_that_can_be_touched_can_be_seen() {
        use crate::physics::hitbox;
        for id in (1..200).filter(|&id| hitbox(id).is_some()) {
            assert!(look_up(id).is_some(), "{id}");
        }
    }
}
