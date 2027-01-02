//! Draws the player's icons, including robots and spiders, which are put
//! together from several pieces in a pose the game describes.

use crate::{
    assets::Assets,
    profile::{Kind, Palette, Profile},
    render::{Canvas, Look},
};

/// One piece of a robot or spider at rest.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// Its whole picture, for what comes in only one kind.
    pub texture: String,
    /// Which of the icon's pieces it is, such as `01`.
    pub part: String,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub scale: (f32, f32),
    /// Belongs to the far side, which is drawn darker.
    pub back: bool,
}

/// How much darker the far legs are.
const BACK_SHADE: f32 = 0.6;

/// Opens one of the game's animation files.
pub fn read_animations(text: &str) -> Option<plist::Dictionary> {
    // The files start with an empty line, which XML doesn't allow.
    plist::Value::from_reader_xml(text.trim_start().as_bytes()).ok()?.into_dictionary()
}

/// Reads one pose from an animation file.
pub fn read_pose(root: &plist::Dictionary, pose: &str) -> Option<Vec<Piece>> {
    let numbers = |v: &plist::Value| -> Option<Vec<f32>> {
        let text = v.as_string()?.trim_matches(['{', '}']);
        text.split(',').map(|n| n.trim().parse().ok()).collect()
    };
    let textures = root.get("usedTextures")?.as_dictionary()?;
    let back = |tag: &str| {
        textures.values().filter_map(|t| t.as_dictionary()).any(|t| {
            t.get("tag").and_then(|v| v.as_string()) == Some(tag)
                && t.get("customID")
                    .and_then(|v| v.as_string())
                    .is_some_and(|id| id.starts_with("back"))
        })
    };
    let sprites = root.get("animationContainer")?.as_dictionary()?.get(pose)?.as_dictionary()?;
    let mut pieces = Vec::new();
    for sprite in sprites.values().filter_map(|s| s.as_dictionary()) {
        let text = |key: &str| sprite.get(key).and_then(|v| v.as_string());
        // Named like robot_01_03_001.png; the third number is the piece.
        let texture = text("texture")?.trim_end_matches(".png").to_owned();
        let part = texture.split('_').nth(2)?.to_owned();
        let position = numbers(sprite.get("position")?)?;
        let scale = numbers(sprite.get("scale")?)?;
        let flip = numbers(sprite.get("flipped")?)?;
        let ([x, y], [sx, sy], [fx, fy]) = (&position[..], &scale[..], &flip[..]) else {
            return None;
        };
        let side = |scale: f32, flipped: f32| if flipped != 0.0 { -scale } else { scale };
        let layer: i32 = text("zValue")?.parse().ok()?;
        let piece = Piece {
            texture,
            part,
            x: *x,
            y: *y,
            rotation: text("rotation")?.parse().ok()?,
            scale: (side(*sx, *fx), side(*sy, *fy)),
            back: back(text("tag")?),
        };
        pieces.push((layer, piece));
    }
    pieces.sort_by_key(|p| p.0);
    Some(pieces.into_iter().map(|p| p.1).collect())
}

/// Loads an icon's sheet if it isn't there yet. Returns false if it can't.
pub fn load(assets: &mut Assets, kind: Kind, number: u32) -> bool {
    let name = kind.icon(number);
    assets.has(&probe(kind, &name))
        || assets.load_sheet(&format!("icons/{name}")).map_err(|e| eprintln!("{e}")).is_ok()
}

pub fn loaded(assets: &Assets, kind: Kind, number: u32) -> bool {
    assets.has(&probe(kind, &kind.icon(number)))
}

/// A sprite every icon of this kind has.
fn probe(kind: Kind, name: &str) -> String {
    match kind {
        Kind::Robot | Kind::Spider => format!("{name}_01_001"),
        _ => format!("{name}_001"),
    }
}

/// How many icons of a kind the game has; they are numbered without gaps.
pub fn count(assets: &Assets, kind: Kind) -> u32 {
    let dir = assets.dir();
    (1..1000)
        .take_while(|&i| dir.join(format!("icons/{}-uhd.plist", kind.icon(i))).is_file())
        .count() as u32
}

/// Draws an icon centred on (x, y). `look` gives its size, rotation and
/// opacity; the colours come from the palette.
pub fn draw(
    canvas: &mut Canvas, kind: Kind, number: u32, x: f32, y: f32, look: Look, palette: &Palette,
) {
    draw_moving(canvas, kind, number, (x, y), look, palette, None);
}

/// The same, but robots and spiders run if given their speed, 0 to 3, and
/// how long they have been going.
pub fn draw_moving(
    canvas: &mut Canvas, kind: Kind, number: u32, (x, y): (f32, f32), look: Look,
    palette: &Palette, running: Option<(usize, f32)>,
) {
    let name = kind.icon(number);
    let (sin, cos) = (-look.rotation.to_radians()).sin_cos();
    let layers = [
        ("_glow_001", palette.glow),
        ("_3_001", palette.details.then_some([1.0; 3])),
        ("_2_001", palette.details.then_some(palette.secondary)),
        ("_001", Some(palette.primary)),
        ("_extra_001", palette.details.then_some([1.0; 3])),
    ];
    if !matches!(kind, Kind::Robot | Kind::Spider) {
        for (layer, color) in layers {
            if let Some(color) = color {
                canvas.sprite(&format!("{name}{layer}"), x, y, Look { color, ..look });
            }
        }
        return;
    }
    let pose = canvas.assets.pose(kind, running).to_vec();
    // The outline goes behind every piece.
    for outline in [true, false] {
        for piece in &pose {
            let (px, py) = (piece.x * look.scale.0, piece.y * look.scale.1);
            let at = (x + px * cos - py * sin, y + px * sin + py * cos);
            let turned = Look {
                scale: (look.scale.0 * piece.scale.0, look.scale.1 * piece.scale.1),
                rotation: look.rotation
                    + piece.rotation * (look.scale.0 * look.scale.1).signum(),
                ..look
            };
            for (layer, color) in layers {
                let Some(mut color) = color.filter(|_| outline == (layer == "_glow_001")) else {
                    continue;
                };
                if piece.back && !outline {
                    color = color.map(|c| c * BACK_SHADE);
                }
                let sprite = format!("{name}_{}{layer}", piece.part);
                canvas.sprite(&sprite, at.0, at.1, Look { color, ..turned });
            }
        }
    }
}

/// The icon the player uses for a kind.
pub fn draw_own(canvas: &mut Canvas, profile: &Profile, kind: Kind, x: f32, y: f32, look: Look) {
    draw(canvas, kind, profile.icons[kind as usize], x, y, look, &profile.palette());
}

/// Loads every icon the player uses, going back to the first where one is
/// missing from this version of the game.
pub fn load_own(assets: &mut Assets, profile: &mut Profile) {
    for kind in crate::profile::KINDS {
        let icon = &mut profile.icons[kind as usize];
        let file = assets.dir().join(format!("icons/{}-uhd.plist", kind.icon(*icon)));
        if !file.is_file() {
            *icon = 1;
        }
        load(assets, kind, *icon);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_pose_in_drawing_order() {
        let sprite = |n: u32, part: &str, z: u32| {
            format!(
                "<key>sprite_{n}</key><dict><key>texture</key><string>robot_01_{part}_001.png</string>\
                 <key>tag</key><string>{n}</string><key>position</key><string>{{-7.5,{n}}}</string>\
                 <key>scale</key><string>{{1.0,0.5}}</string><key>rotation</key><string>30</string>\
                 <key>flipped</key><string>{{0,1}}</string><key>zValue</key><string>{z}</string></dict>"
            )
        };
        let text = format!(
            "\r\n<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict>\
             <key>usedTextures</key><dict><key>t</key><dict><key>tag</key><string>1</string>\
             <key>customID</key><string>back02</string></dict></dict>\
             <key>animationContainer</key><dict><key>rest</key><dict>{}{}</dict></dict></dict></plist>",
            sprite(0, "01", 3),
            sprite(1, "04", 0),
        );
        let pose = read_pose(&read_animations(&text).unwrap(), "rest").unwrap();
        assert_eq!(pose.iter().map(|p| p.part.as_str()).collect::<Vec<_>>(), ["04", "01"]);
        assert!(pose[0].back && !pose[1].back);
        assert_eq!((pose[0].x, pose[0].y, pose[0].scale), (-7.5, 1.0, (1.0, -0.5)));
        assert!(read_animations("nonsense").is_none());
    }
}
