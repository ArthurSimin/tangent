//! What the player has chosen, kept between sessions: icons, colours, volume.

use crate::{settings::Options, ui::rgb};
use std::path::PathBuf;

/// Where Tangent keeps its own files.
pub fn config_dir() -> Option<PathBuf> {
    std::env::var_os("TANGENT_CONFIG_DIR").map(PathBuf::from).or_else(|| {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .or_else(|| std::env::var_os("APPDATA"))
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?;
        Some(base.join("tangent"))
    })
}

/// Writes one of Tangent's files; a failure is only reported. The old file
/// stays whole until the new one is finished.
pub fn save_file(name: &str, text: &str) {
    let Some(file) = config_dir().map(|d| d.join(name)) else { return };
    let result = file
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| {
            let new = file.with_extension("new");
            std::fs::write(&new, text)?;
            std::fs::rename(&new, &file)
        });
    if let Err(e) = result {
        eprintln!("Couldn't save {}: {e}", file.display());
    }
}

pub fn load_file(name: &str) -> Option<String> {
    std::fs::read_to_string(config_dir()?.join(name)).ok()
}

/// The kinds of icon, in the order the Icon Kit lists them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Cube,
    Ship,
    Ball,
    Ufo,
    Wave,
    Robot,
    Spider,
    Swing,
    Jetpack,
}

pub const KINDS: [Kind; 9] = [
    Kind::Cube,
    Kind::Ship,
    Kind::Ball,
    Kind::Ufo,
    Kind::Wave,
    Kind::Robot,
    Kind::Spider,
    Kind::Swing,
    Kind::Jetpack,
];

impl Kind {
    /// The start of its file names in `Resources/icons`.
    pub fn prefix(self) -> &'static str {
        match self {
            Kind::Cube => "player",
            Kind::Ship => "ship",
            Kind::Ball => "player_ball",
            Kind::Ufo => "bird",
            Kind::Wave => "dart",
            Kind::Robot => "robot",
            Kind::Spider => "spider",
            Kind::Swing => "swing",
            Kind::Jetpack => "jetpack",
        }
    }

    pub fn icon(self, number: u32) -> String {
        format!("{}_{number:02}", self.prefix())
    }
}

/// Every colour of the picker, in its order: eight blocks of three rows of
/// four, one more row of blues, then the greys.
pub const COLORS: [[f32; 3]; 107] = {
    const HEX: [u32; 107] = [
        0xffd2d2, 0xff7d7d, 0xff3a3a, 0xff0000, 0x960000, 0x700000, 0x520200, 0x380106,
        0xaf004b, 0x804f4f, 0x7a3535, 0x512424, 0xffb972, 0xffa040, 0xff7d00, 0xff4b00,
        0xaf4b00, 0xa36246, 0x754936, 0x563528, 0x963200, 0x66311e, 0x5b2700, 0x472000,
        0xffffc0, 0xfffa7f, 0xffff00, 0x7d7d00, 0xfde0a0, 0xffb900, 0x966400, 0x50320e,
        0xcda576, 0xa77b4d, 0x6d5339, 0x513e2a, 0xc0ffa0, 0xb1ff6d, 0x7dff00, 0x00ff00,
        0xd2ff32, 0x4baf00, 0x649600, 0x00af4b, 0x00ff7d, 0x009600, 0x006000, 0x004000,
        0xc0ffe0, 0x94ffe4, 0x00ffc0, 0x00ffff, 0x7dffaf, 0x43a18a, 0x316d5f, 0x265449,
        0x009664, 0x007d7d, 0x006060, 0x004040, 0xa0ffff, 0x00c8ff, 0x007dff, 0x0000ff,
        0x004baf, 0x000096, 0x010770, 0x000a4c, 0x006496, 0x00496d, 0x00324c, 0x002638,
        0xbeb5ff, 0x7d7dff, 0x7d00ff, 0x640096, 0xb680ff, 0x4b00af, 0x3d068c, 0x370860,
        0x4d4d8f, 0x6f49a4, 0x54367f, 0x422a63, 0xfcb5ff, 0xff007d, 0x960064, 0x66033e,
        0xff00ff, 0xb900ff, 0x7d007d, 0x470134, 0xfa7fff, 0xaf57af, 0x824382, 0x5e315e,
        0x76bdff, 0x5080ad, 0x335375, 0x233c56, 0xffffff, 0xe0e0e0, 0xafafaf, 0x808080,
        0x5a5a5a, 0x404040, 0x000000,
    ];
    let mut colors = [[0.0; 3]; 107];
    let mut i = 0;
    while i < HEX.len() {
        colors[i] = rgb((HEX[i] >> 16) as u8, (HEX[i] >> 8) as u8, HEX[i] as u8);
        i += 1;
    }
    colors
};

pub const TRAILS: u32 = 7;
/// Flames behind the ship; the first is none.
pub const FIRES: u32 = 6;
pub const DEATHS: u32 = 20;

#[derive(Clone, PartialEq, Debug)]
pub struct Profile {
    /// Empty until the player picks one.
    pub name: String,
    /// Icon numbers, one per kind.
    pub icons: [u32; 9],
    /// The kind picked last; the Icon Kit shows it large.
    pub shown: usize,
    pub primary: usize,
    pub secondary: usize,
    /// The outline's colour, and whether there is one.
    pub glow: usize,
    pub glowing: bool,
    /// Fly on the jetpack instead of the ship.
    pub jetpack: bool,
    pub trail: u32,
    pub fire: u32,
    pub death: u32,
    /// The icon breaks into pieces.
    pub explode: bool,
    pub music: f32,
    pub sound: f32,
    /// What is switched on in the settings.
    pub options: Options,
    /// The size of the window, when it doesn't fill the screen.
    pub window: (u32, u32),
    /// Which pictures to load: 0 picks by itself, 1 to 3 are low to high.
    pub quality: usize,
    /// How many pictures a second to draw when that is unlocked.
    pub fps: u32,
    /// The notice on the first start has been accepted.
    pub accepted: bool,
    /// The Icon Kit has been opened, so the menu needn't point at it.
    pub visited: bool,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: String::new(),
            icons: [1; 9],
            shown: 0,
            primary: 38,
            secondary: 51,
            glow: 51,
            glowing: false,
            jetpack: false,
            trail: 1,
            fire: 1,
            death: 1,
            explode: true,
            music: 1.0,
            sound: 1.0,
            options: Options::default(),
            window: (1280, 720),
            quality: 0,
            fps: 60,
            accepted: false,
            visited: false,
        }
    }
}

const FILE: &str = "profile.txt";

impl Profile {
    pub fn load() -> Self {
        load_file(FILE).map(|t| Self::parse(&t)).unwrap_or_default()
    }

    pub fn save(&self) {
        save_file(FILE, &self.write());
    }

    fn write(&self) -> String {
        let icons = self.icons.map(|i| i.to_string()).join(" ");
        format!(
            "name {}\nicons {icons}\nshown {}\ncolors {} {} {}\nglow {}\njetpack {}\ntrail {}\nfire {}\ndeath {}\n\
             explode {}\nmusic {}\nsound {}\nwindow {} {}\nquality {}\nfps {}\naccepted {}\nvisited {}\n{}",
            self.name, self.shown, self.primary, self.secondary, self.glow, self.glowing as u8,
            self.jetpack as u8, self.trail, self.fire, self.death, self.explode as u8, self.music, self.sound,
            self.window.0, self.window.1, self.quality, self.fps, self.accepted as u8, self.visited as u8, self.options.write(),
        )
    }

    /// Anything missing or odd keeps its usual value.
    fn parse(text: &str) -> Self {
        let mut this = Self::default();
        for line in text.lines() {
            if let Some(name) = line.strip_prefix("name ") {
                this.name = name.trim().chars().take(20).collect();
                continue;
            }
            if let Some(option) = line.strip_prefix("set ") {
                this.options.read(option);
                continue;
            }
            let mut words = line.split_whitespace();
            let key = words.next().unwrap_or("");
            let values: Vec<f32> =
                words.filter_map(|w| w.parse().ok()).filter(|v: &f32| v.is_finite()).collect();
            let Some(&first) = values.first() else { continue };
            let on = first != 0.0;
            match key {
                "icons" => {
                    for (icon, v) in this.icons.iter_mut().zip(&values) {
                        *icon = (*v as u32).max(1);
                    }
                }
                "shown" => this.shown = (first as usize).min(KINDS.len() - 1),
                "colors" => {
                    let slots = [&mut this.primary, &mut this.secondary, &mut this.glow];
                    for (slot, v) in slots.into_iter().zip(&values) {
                        *slot = (*v as usize).min(COLORS.len() - 1);
                    }
                }
                "glow" => this.glowing = on,
                "jetpack" => this.jetpack = on,
                "trail" => this.trail = (first as u32).clamp(1, TRAILS),
                "fire" => this.fire = (first as u32).clamp(1, FIRES),
                "death" => this.death = (first as u32).clamp(1, DEATHS),
                "explode" => this.explode = on,
                "music" => this.music = first.clamp(0.0, 1.0),
                "sound" => this.sound = first.clamp(0.0, 1.0),
                "window" => {
                    if let [w, h] = values[..] {
                        this.window = ((w as u32).clamp(320, 7680), (h as u32).clamp(240, 4320));
                    }
                }
                "quality" => this.quality = (first as usize).min(3),
                "fps" => this.fps = (first as u32).clamp(30, 1000),
                "accepted" => this.accepted = on,
                "visited" => this.visited = on,
                _ => {}
            }
        }
        this
    }

    /// The three colours: main, second and outline.
    pub fn palette(&self) -> Palette {
        Palette {
            primary: COLORS[self.primary],
            secondary: COLORS[self.secondary],
            glow: self.glowing.then_some(COLORS[self.glow]),
            details: true,
        }
    }

    pub fn icon(&self, kind: Kind) -> String {
        kind.icon(self.icons[kind as usize])
    }

    /// What the player flies on.
    pub fn flyer(&self) -> Kind {
        if self.jetpack { Kind::Jetpack } else { Kind::Ship }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub primary: [f32; 3],
    pub secondary: [f32; 3],
    pub glow: Option<[f32; 3]>,
    /// Everything besides the main colour is drawn too.
    pub details: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_saving_and_odd_files() {
        let mut p = Profile { primary: 3, jetpack: true, music: 0.25, name: "A B".into(), ..Profile::default() };
        p.icons[0] = 44;
        (p.window, p.quality, p.fps) = ((800, 600), 2, 144);
        p.options.flip(crate::settings::Opt::ShowFps);
        assert_eq!(Profile::parse(&p.write()), p);
        assert_eq!(Profile::parse("icons\ncolors 9999 x\nmusic 7\ntrail 0\nhm 3"), Profile {
            primary: 106,
            ..Profile::default()
        });
    }

    #[test]
    fn starts_with_the_original_colours() {
        let colors = Profile::default().palette();
        assert_eq!(colors.primary, rgb(125, 255, 0));
        assert_eq!(colors.secondary, rgb(0, 255, 255));
        assert!(colors.glow.is_none());
    }
}
