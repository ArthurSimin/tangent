//! Pictures and lettering from the player's own Geometry Dash folder, made
//! ready for the launcher. Nothing from the game is bundled with Tangent.

use gpui::RenderImage;
use image::{Frame, RgbaImage, imageops};
use std::{cell::RefCell, collections::HashMap, fs, path::Path, sync::Arc};

/// Tangent's own title.
const TITLE: &[u8] = include_bytes!("../docs/title.png");

/// A picture and its size in layout units, of which 320 fit the window.
#[derive(Clone)]
pub struct Picture {
    pub image: Arc<RenderImage>,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Default)]
struct Glyph {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    dx: f32,
    dy: f32,
    advance: f32,
}

struct Font {
    sheet: RgbaImage,
    line: f32,
    glyphs: HashMap<char, Glyph>,
    kerning: HashMap<(char, char), f32>,
    /// Pixels per layout unit.
    dots: f32,
}

pub struct Art {
    /// Screen pixels per layout unit.
    pub scale: f32,
    pieces: HashMap<&'static str, (RgbaImage, f32)>,
    fonts: HashMap<&'static str, Font>,
    made: RefCell<HashMap<String, Picture>>,
}

const SPRITES: [(&str, &[&str]); 2] = [
    ("GJ_GameSheet03", &["GJ_closeBtn_001", "GJ_checkOn_001", "GJ_checkOff_001"]),
    ("GJ_GameSheet04", &["GJ_playBtn_001"]),
];
const SINGLES: [&str; 4] = ["game_bg_01_001", "groundSquare_01_001", "GJ_button_01", "GJ_square01"];
const FONTS: [&str; 3] = ["bigFont", "goldFont", "chatFont"];

fn open(path: &Path) -> Result<RgbaImage, String> {
    let read = image::open(path).map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
    Ok(read.into_rgba8())
}

impl Art {
    pub fn load(resources: &Path, scale: f32) -> Result<Self, String> {
        // The smallest files that are sharp enough.
        let (ending, dots) = if scale > 2.0 { ("-uhd", 4.0) } else { ("-hd", 2.0) };
        let file = |name: &str, kind: &str| resources.join(format!("{name}{ending}.{kind}"));
        let mut pieces = HashMap::new();
        for name in SINGLES {
            pieces.insert(name, (open(&file(name, "png"))?, dots));
        }
        for (sheet, names) in SPRITES {
            let path = file(sheet, "plist");
            let bad = || format!("Couldn't read {}", path.display());
            let list = plist::Value::from_file(&path).map_err(|_| bad())?;
            let picture = open(&file(sheet, "png"))?;
            for name in names {
                let piece = cut(&list, &picture, name).ok_or_else(bad)?;
                pieces.insert(name, (piece, dots));
            }
        }
        let mut fonts = HashMap::new();
        for name in FONTS {
            let path = file(name, "fnt");
            let text = fs::read_to_string(&path)
                .map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
            fonts.insert(name, read_font(&text, open(&file(name, "png"))?, dots));
        }
        Ok(Self { scale, pieces, fonts, made: RefCell::default() })
    }

    /// Makes a picture once and keeps it.
    fn keep(&self, key: String, make: impl FnOnce() -> Option<(RgbaImage, f32, f32)>) -> Option<Picture> {
        if let Some(made) = self.made.borrow().get(&key) {
            return Some(made.clone());
        }
        let (image, width, height) = make()?;
        let picture = finish(&image, width, height, self.scale);
        self.made.borrow_mut().insert(key, picture.clone());
        Some(picture)
    }

    pub fn sprite(&self, name: &str) -> Option<Picture> {
        self.keep(name.to_owned(), || {
            let (image, dots) = self.pieces.get(name)?;
            Some((image.clone(), image.width() as f32 / dots, image.height() as f32 / dots))
        })
    }

    /// A square piece of scenery in a colour.
    pub fn tile(&self, name: &str, size: f32, color: [f32; 3]) -> Option<Picture> {
        self.keep(format!("{name} {size} {color:?}"), || {
            let mut image = self.pieces.get(name)?.0.clone();
            for pixel in image.pixels_mut() {
                for (value, shade) in pixel.0.iter_mut().zip(color) {
                    *value = (*value as f32 * shade) as u8;
                }
            }
            Some((image, size, size))
        })
    }

    /// A button or panel stretched to a size without stretching its edges.
    pub fn panel(&self, name: &str, width: f32, height: f32) -> Option<Picture> {
        self.keep(format!("{name} {width}x{height}"), || {
            let (image, dots) = self.pieces.get(name)?;
            let (w, h) = ((width * dots).round() as u32, (height * dots).round() as u32);
            Some((stretch(image, w.max(1), h.max(1)), width, height))
        })
    }

    /// A line of text, smaller if it would be wider than `most`. Letters the
    /// font doesn't have give nothing.
    pub fn text(&self, font: &str, text: &str, size: f32, most: f32) -> Option<Picture> {
        self.keep(format!("{font} {size} {most} {text}"), || {
            let font = self.fonts.get(font)?;
            let image = write(font, text)?;
            let size = size.min(most * font.dots / image.width() as f32);
            let (w, h) = (image.width() as f32, image.height() as f32);
            Some((image, w / font.dots * size, h / font.dots * size))
        })
    }
}

/// Tangent's title, `width` units wide.
pub fn title(width: f32, scale: f32) -> Option<Picture> {
    let image = image::load_from_memory(TITLE).ok()?.into_rgba8();
    let height = width * image.height() as f32 / image.width() as f32;
    Some(finish(&image, width, height, scale))
}

/// Resizes to the exact size on the screen, in the byte order gpui wants.
fn finish(image: &RgbaImage, width: f32, height: f32, scale: f32) -> Picture {
    let (w, h) = ((width * scale).round().max(1.0) as u32, (height * scale).round().max(1.0) as u32);
    let mut ready = image.clone();
    // See-through pixels mustn't darken the edges.
    for p in ready.pixels_mut() {
        let alpha = p.0[3] as u32;
        p.0 = [p.0[0], p.0[1], p.0[2], 255].map(|c| (c as u32 * alpha / 255) as u8);
    }
    let mut ready = imageops::resize(&ready, w, h, imageops::FilterType::CatmullRom);
    for p in ready.pixels_mut() {
        let alpha = p.0[3] as u32;
        let [r, g, b] = [p.0[0], p.0[1], p.0[2]].map(|c| (c as u32 * 255 / alpha.max(1)).min(255) as u8);
        p.0 = [b, g, r, alpha as u8];
    }
    Picture { image: Arc::new(RenderImage::new(vec![Frame::new(ready)])), width, height }
}

/// Takes one sprite out of a sheet.
fn cut(list: &plist::Value, sheet: &RgbaImage, name: &str) -> Option<RgbaImage> {
    let entry = list.as_dictionary()?.get("frames")?.as_dictionary()?.get(&format!("{name}.png"))?;
    let entry = entry.as_dictionary()?;
    let rect: Vec<u32> = entry
        .get("textureRect")?
        .as_string()?
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse().ok())
        .collect();
    let [x, y, w, h] = rect[..] else { return None };
    if entry.get("textureRotated")?.as_boolean()? {
        Some(imageops::rotate270(&imageops::crop_imm(sheet, x, y, h, w).to_image()))
    } else {
        Some(imageops::crop_imm(sheet, x, y, w, h).to_image())
    }
}

/// Keeps the outer thirds as they are and repeats the middle.
fn stretch(image: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    let from = |at: u32, size: u32, source: u32| {
        let edge = (source / 3).min(size / 2);
        if at < edge {
            at
        } else if at >= size - edge {
            source - (size - at)
        } else {
            source / 2
        }
    };
    RgbaImage::from_fn(w, h, |x, y| *image.get_pixel(from(x, w, image.width()), from(y, h, image.height())))
}

fn read_font(text: &str, sheet: RgbaImage, dots: f32) -> Font {
    let mut font = Font { sheet, line: 0.0, glyphs: HashMap::new(), kerning: HashMap::new(), dots };
    for line in text.lines() {
        let fields: HashMap<&str, f32> = line
            .split_whitespace()
            .filter_map(|f| f.split_once('='))
            .filter_map(|(k, v)| Some((k, v.parse().ok()?)))
            .collect();
        let get = |k| fields.get(k).copied().unwrap_or(0.0);
        let letter = |k| char::from_u32(get(k) as u32).unwrap_or_default();
        match line.split_whitespace().next() {
            Some("common") => font.line = get("lineHeight"),
            Some("char") => {
                let glyph = Glyph {
                    x: get("x") as u32,
                    y: get("y") as u32,
                    w: get("width") as u32,
                    h: get("height") as u32,
                    dx: get("xoffset"),
                    dy: get("yoffset"),
                    advance: get("xadvance"),
                };
                font.glyphs.insert(letter("id"), glyph);
            }
            Some("kerning") => {
                font.kerning.insert((letter("first"), letter("second")), get("amount"));
            }
            _ => {}
        }
    }
    font
}

fn write(font: &Font, text: &str) -> Option<RgbaImage> {
    let (mut at, mut last, mut placed) = (0.0f32, None, Vec::new());
    for c in text.chars() {
        let glyph = *font.glyphs.get(&c)?;
        at += last.and_then(|l| font.kerning.get(&(l, c))).copied().unwrap_or(0.0);
        placed.push((at + glyph.dx, glyph));
        at += glyph.advance;
        last = Some(c);
    }
    let left = placed.iter().map(|(x, _)| *x).fold(0.0, f32::min);
    let right = placed.iter().map(|(x, g)| x + g.w as f32).fold(at, f32::max);
    let bottom = placed.iter().map(|(_, g)| g.dy + g.h as f32).fold(font.line, f32::max);
    let mut image = RgbaImage::new((right - left).ceil().max(1.0) as u32, bottom.ceil().max(1.0) as u32);
    for (x, g) in placed {
        let letter = imageops::crop_imm(&font.sheet, g.x, g.y, g.w, g.h).to_image();
        imageops::overlay(&mut image, &letter, (x - left) as i64, g.dy as i64);
    }
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn panels_keep_their_edges() {
        let source = RgbaImage::from_fn(9, 9, |x, y| Rgba([x as u8, y as u8, 0, 255]));
        let wide = stretch(&source, 30, 12);
        assert_eq!(wide.get_pixel(0, 0).0, [0, 0, 0, 255]);
        assert_eq!(wide.get_pixel(15, 6).0, [4, 4, 0, 255]);
        assert_eq!(wide.get_pixel(29, 11).0, [8, 8, 0, 255]);
        // Smaller than its edges is fine too.
        assert_eq!(stretch(&source, 2, 1).dimensions(), (2, 1));
    }

    #[test]
    fn text_uses_the_fonts_letters() {
        let list = "common lineHeight=10\n\
                    char id=65 x=0 y=0 width=4 height=6 xoffset=0 yoffset=2 xadvance=5\n\
                    char id=66 x=4 y=0 width=4 height=6 xoffset=0 yoffset=2 xadvance=5\n\
                    kerning first=65 second=66 amount=-1\n";
        let font = read_font(list, RgbaImage::from_pixel(8, 6, Rgba([255; 4])), 2.0);
        let line = write(&font, "AB").unwrap();
        assert_eq!(line.dimensions(), (9, 10));
        assert_eq!((line.get_pixel(0, 0).0[3], line.get_pixel(0, 2).0[3]), (0, 255));
        assert!(write(&font, "AC").is_none());
    }

    #[test]
    fn the_title_is_there() {
        assert!(title(100.0, 1.0).is_some_and(|t| t.height > 10.0));
    }
}
