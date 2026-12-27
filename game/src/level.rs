//! Reads the built-in levels from the player's own Geometry Dash folder
//! (`Resources/levels/<number>.txt`). No level data ships with Tangent.

use base64::{
    Engine,
    alphabet::URL_SAFE,
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
};
use flate2::read::MultiGzDecoder;
use std::{collections::HashMap, fs, io::Read, path::Path};

const BASE64: GeneralPurpose = GeneralPurpose::new(
    &URL_SAFE,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// A block, spike, portal, decoration or trigger, as saved in the level.
/// Positions are in units with y measured up from the floor.
#[derive(Clone, Debug, PartialEq)]
pub struct Object {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    /// Place in the level's own list, which decides ties between blocks.
    pub order: usize,
    pub flip_x: bool,
    pub flip_y: bool,
    /// Clockwise, in degrees.
    pub rotation: f32,
    /// For colour triggers: the target colour and blend time in seconds.
    pub color: Option<([f32; 3], f32)>,
    /// Its colour change starts when the player hits it, not when passing.
    pub touch: bool,
}

#[derive(Debug)]
pub struct Level {
    /// Sorted from left to right.
    pub objects: Vec<Object>,
    pub background: [f32; 3],
    pub ground: [f32; 3],
}

impl Level {
    pub fn load(resources: &Path, number: u32) -> Result<Self, String> {
        let path = resources.join(format!("levels/{number}.txt"));
        let bad = |e: String| format!("Couldn't read {}: {e}", path.display());
        let packed = fs::read_to_string(&path).map_err(|e| bad(e.to_string()))?;
        parse(&unpack(packed.trim()).map_err(bad)?).map_err(bad)
    }
}

/// Levels are gzipped, then written as URL-safe base64.
fn unpack(packed: &str) -> Result<String, String> {
    let zipped = BASE64.decode(packed).map_err(|e| e.to_string())?;
    let mut text = String::new();
    MultiGzDecoder::new(&zipped[..]).read_to_string(&mut text).map_err(|e| e.to_string())?;
    Ok(text)
}

fn pairs(text: &str, separator: char) -> HashMap<&str, &str> {
    let mut fields = text.split(separator);
    let mut map = HashMap::new();
    while let (Some(key), Some(value)) = (fields.next(), fields.next()) {
        map.insert(key, value);
    }
    map
}

fn parse(text: &str) -> Result<Level, String> {
    let mut parts = text.split(';').filter(|p| !p.trim().is_empty());
    let header = pairs(parts.next().ok_or("it's empty")?, ',');
    let start_color = |key| {
        let fields = pairs(header.get(key).copied().unwrap_or(""), '_');
        ["1", "2", "3"].map(|k| fields.get(k).and_then(|v| v.parse().ok()).unwrap_or(255.0) / 255.0)
    };
    let mut objects = parts
        .map(|part| object(part).ok_or_else(|| format!("bad object \"{part}\"")))
        .collect::<Result<Vec<_>, _>>()?;
    for (order, object) in objects.iter_mut().enumerate() {
        object.order = order;
    }
    objects.sort_by(|a, b| a.x.total_cmp(&b.x));
    Ok(Level { background: start_color("kS29"), ground: start_color("kS30"), objects })
}

fn object(text: &str) -> Option<Object> {
    let fields = pairs(text, ',');
    let number = |key| fields.get(key).and_then(|v| v.parse::<f32>().ok());
    let flag = |key| fields.get(key) == Some(&"1");
    let color = match (number("7"), number("8"), number("9")) {
        (Some(r), Some(g), Some(b)) => {
            Some(([r, g, b].map(|c| c / 255.0), number("10").unwrap_or(0.0)))
        }
        _ => None,
    };
    Some(Object {
        order: 0,
        id: fields.get("1")?.parse().ok()?,
        x: number("2")?,
        y: number("3")?,
        flip_x: flag("4"),
        flip_y: flag("5"),
        rotation: number("6").unwrap_or(0.0),
        color,
        touch: color.is_some() && flag("11"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::GzEncoder};
    use std::io::Write;

    // Made up for this test, not taken from a real level.
    const SAMPLE: &str = "kS29,1_51_2_102_3_255,kS30,1_0_2_0_3_255,kA13,0;\
        1,8,2,90,3,15,5,1,6,180;1,1,2,30,3,15;1,29,2,60,3,0,7,255,8,0,9,51,10,0.5;";

    #[test]
    fn unpacks_and_parses_a_level() {
        let mut zip = GzEncoder::new(Vec::new(), Compression::default());
        zip.write_all(SAMPLE.as_bytes()).unwrap();
        let packed = BASE64.encode(zip.finish().unwrap());
        for packed in [packed.as_str(), packed.trim_end_matches('=')] {
            let level = parse(&unpack(packed).unwrap()).unwrap();
            assert_eq!(level.background, [0.2, 0.4, 1.0]);
            assert_eq!(level.objects.iter().map(|o| o.id).collect::<Vec<_>>(), [1, 29, 8]);
            assert_eq!(level.objects[1].color, Some(([1.0, 0.0, 0.2], 0.5)));
            assert!(!level.objects[1].touch);
            let spike = &level.objects[2];
            assert!(spike.flip_y && !spike.flip_x && spike.rotation == 180.0);
        }
    }

    #[test]
    fn rejects_damaged_files() {
        assert!(unpack("not a level!").is_err());
        assert!(parse("kA13,0;1,8,2,oops,3,15;").is_err());
    }
}
