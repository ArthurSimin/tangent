//! Reads sprite sheets and bitmap fonts from the player's own Geometry Dash
//! folder. Nothing from the game is bundled with Tangent.

use crate::{
    icons::{Piece, read_animations, read_pose},
    profile::Kind,
    shop::MOVES,
};
use std::{collections::HashMap, fs, path::PathBuf};

/// The `-uhd` art has four pixels per layout unit.
pub const PIXELS_PER_UNIT: f32 = 4.0;

/// Measured against the original at several sizes.
const BIG_FONT_SHIFT: f32 = -1.86;

pub type TextureId = usize;

/// The names of the files' three qualities, from the smallest, and how many
/// times larger than theirs the `-uhd` art is.
const QUALITIES: [(&str, f32); 3] = [("", 4.0), ("-hd", 2.0), ("-uhd", 1.0)];

/// A straight-alpha image waiting to be uploaded.
pub struct Image {
    pub width: u32,
    pub height: u32,
    /// How many pixels of the `-uhd` art one of its pixels stands for.
    /// Everything else counts in those.
    pub zoom: f32,
    pub rgba: Vec<u8>,
}

/// Where a sprite sits in its sheet, in pixels.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub texture: TextureId,
    pub x: f32,
    pub y: f32,
    /// Size as displayed, before the sheet's 90° rotation.
    pub w: f32,
    pub h: f32,
    pub rotated: bool,
    /// Shift from the untrimmed sprite's centre, y up.
    pub offset: (f32, f32),
}

#[derive(Clone, Copy)]
struct Glyph {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    dx: f32,
    dy: f32,
    advance: f32,
}

pub struct Font {
    texture: TextureId,
    line_height: f32,
    /// Nudges centred lines sideways, as the original does.
    pub shift: f32,
    glyphs: HashMap<char, Glyph>,
    kerning: HashMap<(char, char), f32>,
}

/// How robots and spiders move at each of the four speeds: the name of the
/// animation, and seconds per step.
const GAITS: [(&str, [(&str, f32); 4]); 2] = [
    ("Robot", [("run", 0.026), ("run", 0.026), ("run2", 0.0275), ("run3", 0.0275)]),
    ("Spider", [("walk", 0.0333), ("run", 0.0333), ("run2", 0.0333), ("run2", 0.0333)]),
];

pub struct Assets {
    dir: PathBuf,
    /// The place in `QUALITIES` to load.
    quality: usize,
    frames: HashMap<String, Frame>,
    fonts: HashMap<&'static str, Font>,
    /// How robots and spiders stand, and the steps of their gaits.
    poses: [(Vec<Piece>, [Vec<Vec<Piece>>; 4]); 2],
    /// The steps of each of the shopkeeper's `MOVES`.
    keeper: [Vec<Vec<Piece>>; MOVES.len()],
    /// Images loaded since the renderer last collected them, in id order.
    pub pending: Vec<Image>,
    next_id: TextureId,
}

fn numbers(text: &str) -> Vec<f32> {
    text.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .filter_map(|n| n.parse().ok())
        .collect()
}

impl Assets {
    pub fn new(dir: PathBuf, quality: usize) -> Self {
        Self {
            dir,
            quality: quality.min(QUALITIES.len() - 1),
            frames: HashMap::new(),
            fonts: HashMap::new(),
            poses: Default::default(),
            keeper: Default::default(),
            pending: Vec::new(),
            next_id: 0,
        }
    }

    pub fn dir(&self) -> &PathBuf {
        &self.dir
    }

    /// Keeps the first texture id for the renderer's built-in white pixel.
    pub fn reserve_white(&mut self) {
        self.next_id = 1;
    }

    /// The path of a file in the quality to load, without its ending, and its
    /// zoom. A file missing there comes from the best quality.
    fn find(&self, name: &str, ending: &str) -> (PathBuf, f32) {
        let path = |(dash, zoom): (&str, f32)| (self.dir.join(format!("{name}{dash}.{ending}")), zoom);
        let wanted = path(QUALITIES[self.quality]);
        if wanted.0.is_file() { wanted } else { path(QUALITIES[2]) }
    }

    fn load_png(&mut self, path: PathBuf, zoom: f32) -> Result<(TextureId, u32, u32), String> {
        let img = image::open(&path)
            .map_err(|e| format!("Couldn't read {}: {e}", path.display()))?
            .into_rgba8();
        let (width, height) = img.dimensions();
        self.pending.push(Image { width, height, zoom, rgba: img.into_raw() });
        self.next_id += 1;
        Ok((self.next_id - 1, width, height))
    }

    /// Loads a single-image texture as a sprite with the same name.
    pub fn load_image(&mut self, name: &str) -> Result<(), String> {
        let (path, zoom) = self.find(name, "png");
        self.load_single(name, path, zoom)
    }

    /// For the few images that only come in medium quality. Their natural size
    /// comes out halved, so draw them with `stretch`.
    pub fn load_image_hd(&mut self, name: &str) -> Result<(), String> {
        self.load_single(name, self.dir.join(format!("{name}-hd.png")), 1.0)
    }

    /// For images that only come in the smallest quality.
    pub fn load_image_low(&mut self, name: &str) -> Result<(), String> {
        self.load_single(name, self.dir.join(format!("{name}.png")), 1.0)
    }

    fn load_single(&mut self, name: &str, path: PathBuf, zoom: f32) -> Result<(), String> {
        let (texture, w, h) = self.load_png(path, zoom)?;
        let frame = Frame {
            texture,
            x: 0.0,
            y: 0.0,
            w: w as f32 * zoom,
            h: h as f32 * zoom,
            rotated: false,
            offset: (0.0, 0.0),
        };
        self.frames.insert(name.to_owned(), frame);
        Ok(())
    }

    pub fn load_sheet(&mut self, name: &str) -> Result<(), String> {
        let (path, zoom) = self.find(name, "plist");
        let bad = |why: &str| format!("Couldn't read {}: {why}", path.display());
        let value = plist::Value::from_file(&path).map_err(|e| bad(&e.to_string()))?;
        let frames = value
            .as_dictionary()
            .and_then(|d| d.get("frames")?.as_dictionary())
            .ok_or_else(|| bad("no frames"))?;
        let (texture, ..) = self.load_png(path.with_extension("png"), zoom)?;
        let numbers = |text: &str| -> Vec<f32> { numbers(text).iter().map(|n| n * zoom).collect() };
        for (frame_name, entry) in frames {
            let parsed = (|| {
                let entry = entry.as_dictionary()?;
                let rect = numbers(entry.get("textureRect")?.as_string()?);
                let offset = numbers(entry.get("spriteOffset")?.as_string()?);
                let [x, y, w, h] = rect[..] else { return None };
                let [dx, dy] = offset[..] else { return None };
                let rotated = entry.get("textureRotated")?.as_boolean()?;
                Some(Frame { texture, x, y, w, h, rotated, offset: (dx, dy) })
            })()
            .ok_or_else(|| bad(frame_name))?;
            self.frames.insert(frame_name.trim_end_matches(".png").to_owned(), parsed);
        }
        Ok(())
    }

    pub fn load_font(&mut self, name: &'static str) -> Result<(), String> {
        let (path, zoom) = self.find(name, "fnt");
        let text = fs::read_to_string(&path)
            .map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
        let (texture, ..) = self.load_png(path.with_extension("png"), zoom)?;
        let mut font = parse_font(&text, texture, zoom);
        if matches!(name, "bigFont" | "goldFont") {
            font.shift = BIG_FONT_SHIFT;
        }
        self.fonts.insert(name, font);
        Ok(())
    }

    pub fn load_poses(&mut self) -> Result<(), String> {
        for (slot, (name, gaits)) in self.poses.iter_mut().zip(GAITS) {
            let path = self.dir.join(format!("{name}_AnimDesc.plist"));
            let text = fs::read_to_string(&path)
                .map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
            let file = read_animations(&text).unwrap_or_default();
            let rest = read_pose(&file, &format!("{name}_idle_001.png"))
                .ok_or_else(|| format!("Couldn't read {}: no pose", path.display()))?;
            let steps = |gait: (&str, f32)| {
                let step = |i| read_pose(&file, &format!("{name}_{}_{i:03}.png", gait.0));
                (1..).map_while(step).collect()
            };
            *slot = (rest, gaits.map(steps));
        }
        let path = self.dir.join("GJShopKeeper_AnimDesc.plist");
        let text = fs::read_to_string(&path)
            .map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
        let file = read_animations(&text).unwrap_or_default();
        self.keeper = MOVES.map(|(name, ..)| {
            let step = |i| read_pose(&file, &format!("GJShopKeeper_{name}_{i:03}.png"));
            (1..).map_while(step).collect()
        });
        Ok(())
    }

    /// The shopkeeper, some time into one of his `MOVES`.
    pub fn keeper(&self, movement: usize, since: f32) -> &[Piece] {
        let steps = &self.keeper[movement];
        let step = (since / MOVES[movement].1) as usize;
        steps.get(step.min(steps.len().saturating_sub(1))).map_or(&[], Vec::as_slice)
    }

    /// Standing, or some time into running at one of the four speeds.
    pub fn pose(&self, kind: Kind, running: Option<(usize, f32)>) -> &[Piece] {
        let which = (kind == Kind::Spider) as usize;
        let (rest, gaits) = &self.poses[which];
        let Some((speed, time)) = running else { return rest };
        let steps = &gaits[speed];
        let step = (time / GAITS[which].1[speed].1) as usize % steps.len().max(1);
        steps.get(step).unwrap_or(rest)
    }

    pub fn frame(&self, name: &str) -> Option<Frame> {
        self.frames.get(name).copied()
    }

    pub fn has(&self, name: &str) -> bool {
        self.frames.contains_key(name)
    }

    pub fn text_width(&self, font: &str, text: &str) -> f32 {
        self.layout(font, text).1
    }

    /// Places each glyph of a line centred on (0, 0), in layout units.
    /// Returns the glyph frames with their centres, and the line's width.
    pub fn layout(&self, font: &str, text: &str) -> (Vec<(Frame, f32, f32)>, f32) {
        let Some(font) = self.fonts.get(font) else {
            return (Vec::new(), 0.0);
        };
        let mut pen = 0.0;
        let mut previous = None;
        let mut out = Vec::new();
        for c in text.chars() {
            let Some(g) = font.glyphs.get(&c) else { continue };
            if let Some(p) = previous {
                pen += font.kerning.get(&(p, c)).copied().unwrap_or(0.0);
            }
            if g.w > 0.0 {
                let frame = Frame {
                    texture: font.texture,
                    x: g.x,
                    y: g.y,
                    w: g.w,
                    h: g.h,
                    rotated: false,
                    offset: (0.0, 0.0),
                };
                out.push((
                    frame,
                    pen + g.dx + g.w / 2.0,
                    font.line_height / 2.0 - g.dy - g.h / 2.0,
                ));
            }
            pen += g.advance;
            previous = Some(c);
        }
        for (_, x, y) in &mut out {
            *x = (*x - pen / 2.0) / PIXELS_PER_UNIT + font.shift;
            *y /= PIXELS_PER_UNIT;
        }
        (out, pen / PIXELS_PER_UNIT)
    }
}

fn parse_font(text: &str, texture: TextureId, zoom: f32) -> Font {
    let mut font = Font {
        texture,
        line_height: 0.0,
        shift: 0.0,
        glyphs: HashMap::new(),
        kerning: HashMap::new(),
    };
    for line in text.lines() {
        let fields: HashMap<&str, f32> = line
            .split_whitespace()
            .filter_map(|f| f.split_once('='))
            .filter_map(|(k, v)| Some((k, v.parse().ok()?)))
            .collect();
        let get = |k| fields.get(k).copied().unwrap_or(0.0);
        let char_of = |k| char::from_u32(get(k) as u32);
        let get = |k| get(k) * zoom;
        match line.split_whitespace().next() {
            Some("common") => font.line_height = get("lineHeight"),
            Some("char") => {
                if let Some(c) = char_of("id") {
                    let glyph = Glyph {
                        x: get("x"),
                        y: get("y"),
                        w: get("width"),
                        h: get("height"),
                        dx: get("xoffset"),
                        dy: get("yoffset"),
                        advance: get("xadvance"),
                    };
                    font.glyphs.insert(c, glyph);
                }
            }
            Some("kerning") => {
                if let (Some(a), Some(b)) = (char_of("first"), char_of("second")) {
                    font.kerning.insert((a, b), get("amount"));
                }
            }
            _ => {}
        }
    }
    font
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_sheet_numbers() {
        assert_eq!(numbers("{{1573,1623},{236,284}}"), [1573.0, 1623.0, 236.0, 284.0]);
        assert_eq!(numbers("{3,-3}"), [3.0, -3.0]);
    }

    #[test]
    fn lays_out_kerned_text_centred() {
        let mut assets = Assets::new(PathBuf::new(), 2);
        let source = "common lineHeight=40 base=30\n\
            char id=65 x=0 y=0 width=20 height=40 xoffset=0 yoffset=0 xadvance=24\n\
            char id=66 x=0 y=0 width=20 height=40 xoffset=0 yoffset=0 xadvance=24\n\
            kerning first=65 second=66 amount=-8\n";
        assets.fonts.insert("f", parse_font(source, 0, 1.0));
        let (glyphs, width) = assets.layout("f", "AB");
        assert_eq!(width, 10.0);
        assert_eq!((glyphs[0].1, glyphs[0].2), (-2.5, 0.0));
        assert_eq!(glyphs[1].1, 1.5);
    }
}
