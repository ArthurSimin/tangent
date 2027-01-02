//! What has been unlocked, what the rest takes, and the message that slides
//! in when something new is earned.

use crate::{
    assets::Assets,
    icons,
    play::{LEVELS, Progress},
    profile::{COLORS, KINDS, Kind, Palette, Profile, load_file, save_file},
    render::{Canvas, Look, PLAIN},
    select::{place, stars_and_orbs},
    shop::price,
    ui::{bounce_out, rgb},
};
use std::collections::{HashMap, VecDeque};

/// Something the Icon Kit hands out. Colours go by their place in the picker.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Item {
    Icon(Kind, u32),
    Main(usize),
    /// Second colours; the glow uses the same ones.
    Second(usize),
    Trail(u32),
    Fire(u32),
    Death(u32),
    /// The three animations below the flames.
    Special(u32),
}

/// One letter per kind of icon, in the order of `KINDS`.
const LETTERS: &str = "csbuwrpgj";

/// The game's own number of each colour of the picker.
const COLOR_NUMBERS: [u8; 107] = include!("color_numbers.in");

impl Item {
    fn parse(token: &str) -> Option<Self> {
        let letter = token.chars().next()?;
        let number: u32 = token.get(1..)?.parse().ok()?;
        let color = || (number < COLORS.len() as u32).then_some(number as usize);
        Some(match letter {
            'm' => Item::Main(color()?),
            'n' => Item::Second(color()?),
            't' => Item::Trail(number),
            'f' => Item::Fire(number),
            'd' => Item::Death(number),
            'x' => Item::Special(number),
            _ => Item::Icon(KINDS[LETTERS.find(letter)?], number),
        })
    }

    fn token(self) -> String {
        match self {
            Item::Icon(kind, n) => {
                format!("{}{n}", LETTERS.as_bytes()[kind as usize] as char)
            }
            Item::Main(n) => format!("m{n}"),
            Item::Second(n) => format!("n{n}"),
            Item::Trail(n) => format!("t{n}"),
            Item::Fire(n) => format!("f{n}"),
            Item::Death(n) => format!("d{n}"),
            Item::Special(n) => format!("x{n}"),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Item::Icon(kind, _) => match kind {
                Kind::Cube => "Cube",
                Kind::Ship => "Ship",
                Kind::Ball => "Ball",
                Kind::Ufo => "UFO",
                Kind::Wave => "Wave",
                Kind::Robot => "Robot",
                Kind::Spider => "Spider",
                Kind::Swing => "Swing",
                Kind::Jetpack => "Jetpack",
            },
            Item::Main(_) => "Main Color",
            Item::Second(_) => "Secondary Color",
            Item::Trail(_) => "Trail",
            Item::Fire(_) => "Ship Fire",
            Item::Death(_) => "Death Effect",
            Item::Special(_) => "Item",
        }
    }

    /// Its name and number, as a heading.
    pub fn title(self) -> String {
        let number = match self {
            Item::Main(n) | Item::Second(n) => COLOR_NUMBERS[n] as u32,
            Item::Icon(_, n) | Item::Trail(n) | Item::Fire(n) | Item::Death(n) | Item::Special(n) => n,
        };
        format!("{} {number}", self.name())
    }

    /// Loads whatever `draw` needs.
    pub fn load(self, assets: &mut Assets) {
        if let Item::Icon(kind, n) = self {
            icons::load(assets, kind, n);
        }
    }

    /// Whether `load` has nothing left to do.
    pub fn loaded(self, assets: &Assets) -> bool {
        !matches!(self, Item::Icon(kind, n) if !icons::loaded(assets, kind, n))
    }

    pub fn draw(self, canvas: &mut Canvas, x: f32, y: f32, look: Look) {
        let grey = Palette { primary: [0.686; 3], secondary: [1.0; 3], glow: None, details: true };
        self.paint(canvas, x, y, look, &grey);
    }

    /// Draws it, with icons in the given colours.
    pub fn paint(self, canvas: &mut Canvas, x: f32, y: f32, look: Look, palette: &Palette) {
        let sprite = match self {
            Item::Icon(kind, n) => {
                icons::draw(canvas, kind, n, x, y, look, palette);
                return;
            }
            Item::Main(n) | Item::Second(n) => {
                // The first trail's picture is a plain white disc.
                let color = if palette.details { COLORS[n] } else { look.color };
                canvas.sprite("player_special_01_001", x, y, Look { color, ..look });
                return;
            }
            Item::Trail(n) => format!("player_special_{n:02}_001"),
            Item::Fire(n) => format!("shipfireIcon_{n:02}_001"),
            Item::Death(n) => format!("explosionIcon_{n:02}_001"),
            Item::Special(_) => "GJ_lock_001".into(),
        };
        canvas.sprite(&sprite, x, y, look);
    }
}

/// What has to happen before something unlocks.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Need {
    /// Completing a level, by position in `LEVELS`.
    Normal(usize),
    Practice(usize),
    AllCoins(usize),
    /// The first three levels.
    FirstThree,
    Coins(u32),
    Stars(u32),
    Jumps(u32),
    Attempts(u32),
    /// Menu characters blown up.
    Kills(u32),
    /// Crashing past 95%.
    CloseCall,
    /// Opening one of the links.
    Link(Site),
    /// Something Tangent doesn't have.
    Never,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Site {
    Facebook,
    Twitter,
    Youtube,
    Store,
}

const SITES: [(Site, &str); 4] = [
    (Site::Facebook, "facebook"),
    (Site::Twitter, "twitter"),
    (Site::Youtube, "youtube"),
    (Site::Store, "store"),
];

/// The page the original opens to be rated.
pub const STORE: &str = "https://store.steampowered.com/app/322170";

impl Need {
    fn parse(text: &str, name: &str) -> Self {
        let level = || {
            let name = text.split('\'').nth(1)?;
            LEVELS.iter().position(|l| l.0.eq_ignore_ascii_case(name))
        };
        let number = || {
            let word = text.split(' ').find(|w| w.starts_with(|c: char| c.is_ascii_digit()))?;
            word.replace(',', "").parse().ok()
        };
        let need = if text.starts_with("Complete '") && text.ends_with("in Normal mode") {
            level().map(Need::Normal)
        } else if text.starts_with("Complete '") && text.ends_with("in Practice mode") {
            level().map(Need::Practice)
        } else if text.starts_with("Collect all 3 Secret Coins on '") {
            level().map(Need::AllCoins)
        } else if text.starts_with("Complete level 1-3 in Normal") {
            Some(Need::FirstThree)
        } else if text.starts_with("Collect ") && text.ends_with(" Secret Coins") {
            number().map(Need::Coins)
        } else if text.starts_with("Collect ") && text.ends_with(" Stars") {
            number().map(Need::Stars)
        } else if text.starts_with("Jump ") {
            number().map(Need::Jumps)
        } else if text.starts_with("Do ") && text.ends_with(" attempts") {
            number().map(Need::Attempts)
        } else if text.starts_with("Crash at over 95%") {
            Some(Need::CloseCall)
        } else if text.ends_with(" on Facebook") {
            Some(Need::Link(Site::Facebook))
        } else if text.ends_with(" on Twitter") {
            Some(Need::Link(Site::Twitter))
        } else if text.ends_with(" on YouTube") {
            Some(Need::Link(Site::Youtube))
        } else if text.starts_with("Rate 'Geometry Dash' ") {
            Some(Need::Link(Site::Store))
        } else {
            // The original keeps these to itself.
            KILLS.iter().find(|k| k.0 == name).map(|k| Need::Kills(k.1))
        };
        need.unwrap_or(Need::Never)
    }
}

/// Rewards for blowing up characters in the menu, and how many it takes.
const KILLS: [(&str, u32); 3] = [("Rampage!", 1), ("Dominating!", 50), ("Ultrakill!", 100)];

pub struct Unlock {
    pub name: String,
    /// What to do, up to "to unlock this ...", or a whole sentence with `{}`
    /// where the thing goes and `[letter...]` around coloured words.
    text: String,
    need: Need,
    items: Vec<Item>,
}

const BLUE: [f32; 3] = rgb(96, 171, 239);
const GREEN: [f32; 3] = rgb(64, 227, 72);
const YELLOW: [f32; 3] = rgb(255, 255, 0);
const PINK: [f32; 3] = rgb(255, 0, 255);

/// Words and their colours.
pub type Words = Vec<(String, [f32; 3])>;

impl Unlock {
    /// How to get it, in coloured words. Each word keeps the space after it.
    pub fn explain(&self, item: Item) -> Vec<Words> {
        let thing = format!("[g{}]", item.name());
        let text = if self.text.contains("{}") {
            self.text.replace("{}", &thing)
        } else {
            format!("{} to [bunlock] this {thing}!", self.text)
        };
        let (mut words, mut word) = (Vec::new(), Words::new());
        let mut color = [1.0; 3];
        let mut letters = text.chars();
        while let Some(c) = letters.next() {
            match c {
                '[' => {
                    color = match letters.next() {
                        Some('b') => BLUE,
                        Some('g') => GREEN,
                        Some('y') => YELLOW,
                        _ => PINK,
                    }
                }
                ']' => color = [1.0; 3],
                ' ' => words.push(std::mem::take(&mut word)),
                _ => match word.last_mut() {
                    Some((part, same)) if *same == color => part.push(c),
                    _ => word.push((c.into(), color)),
                },
            }
        }
        words.push(word);
        words
    }
}

/// A line in the list of achievements.
pub struct Feat {
    pub name: String,
    pub text: String,
    pub done: bool,
    pub item: Option<Item>,
}

/// What an achievement says once it's earned.
fn past(text: &str) -> String {
    for (now, then) in [
        ("Complete ", "Completed "), ("Collect ", "Collected "), ("Jump ", "Jumped "), ("Do ", "Did "),
        ("Crash ", "Crashed "), ("Like ", "Liked "), ("Follow ", "Followed "),
        ("Subscribe ", "Subscribed "), ("Rate ", "Rated "),
    ] {
        if let Some(rest) = text.strip_prefix(now) {
            return format!("{then}{rest}");
        }
    }
    text.into()
}

fn read_table() -> Vec<Unlock> {
    include_str!("unlocks.txt")
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('|');
            let (text, name, items) = (parts.next()?, parts.next()?, parts.next()?);
            Some(Unlock {
                name: name.into(),
                text: text.into(),
                need: Need::parse(text, name),
                items: items.split(' ').filter_map(Item::parse).collect(),
            })
        })
        .collect()
}

/// Counted over every session.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Stats {
    pub jumps: u32,
    pub attempts: u32,
    pub kills: u32,
    pub close_call: bool,
    /// Which of `SITES` have been opened.
    sites: [bool; SITES.len()],
}

/// The best results of every level that can be played.
type Results = [Progress; LEVELS.len()];

/// Stars, secret coins and orbs earned so far.
pub fn earned(results: &[Progress]) -> [u32; 3] {
    let mut earned = [0; 3];
    for (i, progress) in results.iter().enumerate() {
        let (stars, orbs) = stars_and_orbs(i);
        earned[0] += if progress.best == 100 { stars } else { 0 };
        earned[1] += progress.coins.iter().filter(|c| **c).count() as u32;
        earned[2] += progress.orbs(orbs);
    }
    earned
}

pub fn load_results() -> Results {
    std::array::from_fn(|i| Progress::load(i as u32 + 1))
}

pub struct Rewards {
    table: Vec<Unlock>,
    /// Where each item is in the table. What isn't there is free.
    places: HashMap<Item, usize>,
    /// Which parts of the table have been earned.
    open: Vec<bool>,
    /// What was bought or given, one by one.
    bought: Vec<Item>,
    /// The shopkeeper has had enough of the player once.
    pub thrown_out: bool,
    pub stats: Stats,
    banners: VecDeque<(Item, String)>,
    /// Seconds the first banner has been shown.
    shown: f32,
}

const FILE: &str = "rewards.txt";

impl Rewards {
    pub fn load() -> Self {
        let mut this = Self::parse(&load_file(FILE).unwrap_or_default());
        // Whatever was earned before rewards existed.
        this.earn(&load_results());
        this
    }

    /// Nothing earned yet.
    #[cfg(test)]
    pub fn new() -> Self {
        Self::parse("")
    }

    #[cfg(test)]
    pub fn everything() -> Self {
        let mut this = Self::new();
        this.open.fill(true);
        this
    }

    fn parse(text: &str) -> Self {
        let table = read_table();
        let places: HashMap<_, _> =
            table.iter().enumerate().flat_map(|(i, u)| u.items.iter().map(move |t| (*t, i))).collect();
        let mut stats = Stats::default();
        let mut open = vec![false; table.len()];
        let (mut bought, mut thrown_out) = (Vec::new(), false);
        for line in text.lines() {
            let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
            let number = rest.trim().parse().unwrap_or(0);
            match key {
                "jumps" => stats.jumps = number,
                "attempts" => stats.attempts = number,
                "kills" => stats.kills = number,
                "close" => stats.close_call = number > 0,
                "thrown" => thrown_out = number > 0,
                "bought" => {
                    for item in rest.split(' ').filter_map(Item::parse) {
                        if !bought.contains(&item) {
                            bought.push(item);
                        }
                    }
                }
                "sites" => {
                    for (on, (_, name)) in stats.sites.iter_mut().zip(SITES) {
                        *on = rest.split(' ').any(|w| w == name);
                    }
                }
                "open" => {
                    for item in rest.split(' ').filter_map(Item::parse) {
                        if let Some(&i) = places.get(&item) {
                            open[i] = true;
                        }
                    }
                }
                _ => {}
            }
        }
        Self { table, places, open, bought, thrown_out, stats, banners: VecDeque::new(), shown: 0.0 }
    }

    fn write(&self) -> String {
        let s = &self.stats;
        let sites = SITES.iter().zip(s.sites).filter(|(_, on)| *on).map(|((_, name), _)| *name);
        let sites = sites.collect::<Vec<_>>().join(" ");
        let open = self.table.iter().zip(&self.open).filter(|(_, open)| **open);
        let open: Vec<_> = open.filter_map(|(u, _)| Some(u.items.first()?.token())).collect();
        let bought: Vec<_> = self.bought.iter().map(|item| item.token()).collect();
        format!(
            "jumps {}\nattempts {}\nkills {}\nclose {}\nsites {sites}\nopen {}\nbought {}\nthrown {}\n",
            s.jumps, s.attempts, s.kills, s.close_call as u8, open.join(" "), bought.join(" "),
            self.thrown_out as u8
        )
    }

    pub fn save(&self) {
        save_file(FILE, &self.write());
    }

    pub fn has(&self, item: Item) -> bool {
        self.places.get(&item).is_none_or(|&i| self.open[i]) || self.bought.contains(&item)
    }

    /// How many of the orbs earned haven't been spent.
    pub fn orbs(&self, earned: u32) -> u32 {
        earned.saturating_sub(self.bought.iter().map(|&item| price(item)).sum())
    }

    /// Returns whether there were enough orbs.
    pub fn buy(&mut self, item: Item, earned: u32) -> bool {
        let enough = !self.has(item) && self.orbs(earned) >= price(item);
        if enough {
            self.bought.push(item);
        }
        enough
    }

    pub fn give(&mut self, item: Item) {
        if !self.has(item) {
            self.bought.push(item);
        }
    }

    pub fn unlock(&self, item: Item) -> Option<&Unlock> {
        self.places.get(&item).map(|&i| &self.table[i])
    }

    /// The achievements: first the levels in order, practice before normal,
    /// then the rest by what they ask for and how much of it.
    pub fn feats(&self) -> Vec<Feat> {
        let order = |unlock: &Unlock| {
            let text = &unlock.text;
            if let Some(level) = text.split('\'').nth(1).and_then(place) {
                let kind = if text.ends_with("Practice mode") { 0 } else { 1 };
                return (text.starts_with("Collect") as usize, level * 2 + kind, String::new());
            }
            let digits: String = text.chars().filter(char::is_ascii_digit).collect();
            let words = text.chars().filter(|c| !c.is_ascii_digit() && *c != ',').collect();
            (2, digits.parse().unwrap_or(0), words)
        };
        let mut list: Vec<_> =
            self.table.iter().zip(&self.open).filter(|(u, _)| !u.text.contains("{}")).collect();
        list.sort_by_cached_key(|(u, _)| {
            let (group, number, words) = order(u);
            (group, words, number)
        });
        list.into_iter()
            .map(|(u, &done)| Feat {
                name: u.name.clone(),
                text: if done { past(&u.text) } else { u.text.clone() },
                done,
                item: u.items.first().copied(),
            })
            .collect()
    }

    /// The statistics, in the original's order. Tangent has nothing to count
    /// for some of them.
    pub fn numbers(&self) -> Vec<(&'static str, u32)> {
        let results = load_results();
        let [stars, coins, orbs] = earned(&results);
        let levels = results.iter().filter(|r| r.best == 100).count() as u32;
        vec![
            ("Total Jumps", self.stats.jumps),
            ("Total Attempts", self.stats.attempts),
            ("Collected Stars", stars),
            ("Collected Moons", 0),
            ("Collected Diamonds", 0),
            ("Total orbs collected", orbs),
            ("Completed Levels", levels),
            ("Completed Online Levels", 0),
            ("Completed Insane Levels", 0),
            ("Completed Demon Levels", 0),
            ("Completed Daily Levels", 0),
            ("Collected Secret Coins", coins),
            ("Collected User Coins", 0),
            ("Completed Map Packs", 0),
            ("Completed Gauntlets", 0),
            ("Liked/Disliked Levels", 0),
            ("Rated Levels", 0),
            ("Collected List Rewards", 0),
            ("Players destroyed", self.stats.kills),
        ]
    }

    /// Opens everything that has been earned; returns what is new.
    fn earn(&mut self, results: &Results) -> Vec<usize> {
        let [stars, coins, _] = earned(results);
        let s = self.stats;
        let met = |need| match need {
            Need::Normal(i) => results[i].best == 100,
            Need::Practice(i) => results[i].practice == 100,
            Need::AllCoins(i) => results[i].coins == [true; 3],
            Need::FirstThree => results[..3].iter().all(|r| r.best == 100),
            Need::Coins(n) => coins >= n,
            Need::Stars(n) => stars >= n,
            Need::Jumps(n) => s.jumps >= n,
            Need::Attempts(n) => s.attempts >= n,
            Need::Kills(n) => s.kills >= n,
            Need::CloseCall => s.close_call,
            Need::Link(site) => SITES.iter().zip(s.sites).any(|(k, on)| k.0 == site && on),
            Need::Never => false,
        };
        let new: Vec<_> =
            (0..self.table.len()).filter(|&i| !self.open[i] && met(self.table[i].need)).collect();
        for &i in &new {
            self.open[i] = true;
        }
        new
    }

    /// Looks for new rewards, announces them, and saves everything.
    pub fn check(&mut self, assets: &mut Assets) {
        for i in self.earn(&load_results()) {
            let unlock = &self.table[i];
            if let Some(&item) = unlock.items.first() {
                item.load(assets);
                self.banners.push_back((item, unlock.name.clone()));
            }
        }
        self.save();
    }

    pub fn visit(&mut self, address: &str) {
        for (on, (site, name)) in self.stats.sites.iter_mut().zip(SITES) {
            *on |= if site == Site::Store { address == STORE } else { address.contains(name) };
        }
    }

    /// Puts the usual thing in place of whatever hasn't been earned.
    pub fn check_profile(&self, profile: &mut Profile) {
        let usual = Profile::default();
        for kind in KINDS {
            let icon = &mut profile.icons[kind as usize];
            if !self.has(Item::Icon(kind, *icon)) {
                *icon = 1;
            }
        }
        if !self.has(Item::Main(profile.primary)) {
            profile.primary = usual.primary;
        }
        if !self.has(Item::Second(profile.secondary)) {
            profile.secondary = usual.secondary;
        }
        if !self.has(Item::Second(profile.glow)) {
            profile.glow = usual.glow;
        }
        for (slot, item) in [
            (&mut profile.trail, Item::Trail as fn(u32) -> Item),
            (&mut profile.fire, Item::Fire),
            (&mut profile.death, Item::Death),
        ] {
            if !self.has(item(*slot)) {
                *slot = 1;
            }
        }
    }

    const STAYS: f32 = 2.45;
    const LEAVES: f32 = 0.65;

    /// Returns true when a new banner appears.
    pub fn update(&mut self, dt: f32) -> bool {
        if self.banners.is_empty() {
            return false;
        }
        let new = self.shown == 0.0;
        self.shown += dt;
        if self.shown >= Self::STAYS + Self::LEAVES {
            self.banners.pop_front();
            self.shown = 0.0;
        }
        new
    }

    pub fn draw(&self, canvas: &mut Canvas) {
        let Some((item, name)) = self.banners.front() else { return };
        let t = self.shown;
        let (mid, y) = (canvas.width / 2.0, canvas.height - 48.0);
        let grown = 1.0 + 0.22 * (1.0 - t / 0.33).max(0.0).powf(1.5);
        let zoom = std::mem::replace(&mut canvas.zoom, (grown, mid, y));
        let fade = canvas.fade;
        canvas.fade = (1.0 - (t - Self::STAYS) / Self::LEAVES).clamp(0.0, 1.0);
        canvas.panel("GJ_square01", mid, y, (300.0, 80.0), 80.0 / 3.0, PLAIN);
        item.draw(canvas, mid - 110.8, y, PLAIN);
        let what = if matches!(item, Item::Icon(Kind::Cube, _)) { "Icon" } else { item.name() };
        let left = mid - 80.0;
        for (font, text, usual, dy) in [
            ("bigFont", name.as_str(), 0.68, 11.0),
            ("chatFont", &format!("Unlocked new {what}!"), 1.0, -14.0),
        ] {
            let width = canvas.assets.text_width(font, text);
            let scale = (215.0 / width.max(1.0)).min(usual);
            canvas.text(font, text, left + width * scale / 2.0, y + dy, scale, PLAIN);
        }
        // Comes in as a flash of white.
        let white = (1.0 - t / 0.55).clamp(0.0, 1.0);
        let look = Look { additive: true, ..PLAIN }.opacity((white * 1.15).min(1.0));
        canvas.panel("square02b_001", mid, y, (300.0, 80.0), 80.0 / 3.0, look);
        (canvas.zoom, canvas.fade) = (zoom, fade);
    }
}

/// Something that drops onto its place from in front of the screen: how large
/// it is after `t` of `time` seconds.
pub fn drop_in(t: f32, time: f32, from: f32) -> f32 {
    1.0 + (from - 1.0) * (1.0 - bounce_out(t / time))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn done(best: u32, practice: u32, coins: [bool; 3]) -> Progress {
        Progress { best, practice, coins }
    }

    #[test]
    fn a_new_player_has_the_original_starting_set() {
        let rewards = Rewards::parse("");
        for kind in KINDS {
            let free = if kind == Kind::Cube { 4 } else { 1 };
            for n in 1..=8 {
                assert_eq!(rewards.has(Item::Icon(kind, n)), n <= free, "{kind:?} {n}");
            }
        }
        let free = [38, 39, 44, 51];
        for i in 0..COLORS.len() {
            assert_eq!(rewards.has(Item::Main(i)), free.contains(&i), "main {i}");
            assert_eq!(rewards.has(Item::Second(i)), free.contains(&i), "second {i}");
        }
        assert!(rewards.has(Item::Trail(1)) && !rewards.has(Item::Trail(2)));
        assert!(rewards.has(Item::Death(1)) && !rewards.has(Item::Death(2)));
    }

    #[test]
    fn levels_hand_out_an_icon_and_a_colour() {
        let mut rewards = Rewards::parse("");
        let mut results: Results = Default::default();
        results[0] = done(100, 0, [false; 3]);
        assert_eq!(rewards.earn(&results).len(), 1);
        assert!(rewards.has(Item::Icon(Kind::Cube, 5)) && !rewards.has(Item::Main(62)));
        results[0].practice = 100;
        assert_eq!(rewards.earn(&results).len(), 1);
        assert!(rewards.has(Item::Main(62)));
        assert!(rewards.earn(&results).is_empty());
        for (i, (cube, color)) in [(6, 63), (7, 74), (8, 88)].into_iter().enumerate() {
            results[i + 1] = done(100, 100, [false; 3]);
            rewards.earn(&results);
            assert!(rewards.has(Item::Icon(Kind::Cube, cube)) && rewards.has(Item::Main(color)));
        }
        results[0].coins = [true; 3];
        results[1].coins = [true, true, false];
        rewards.earn(&results);
        assert!(rewards.has(Item::Icon(Kind::Cube, 5)));
    }

    #[test]
    fn saving_keeps_everything() {
        let mut rewards = Rewards::parse("");
        rewards.stats = Stats { jumps: 5, attempts: 6, kills: 1, close_call: true, ..Stats::default() };
        rewards.visit("https://www.facebook.com/geometrydash");
        assert!(!rewards.earn(&Default::default()).is_empty());
        assert!(rewards.buy(Item::Icon(Kind::Cube, 79), 600) && !rewards.buy(Item::Icon(Kind::Cube, 77), 600));
        rewards.thrown_out = true;
        let again = Rewards::parse(&rewards.write());
        assert_eq!((again.stats, &again.open), (rewards.stats, &rewards.open));
        assert_eq!((&again.bought, again.thrown_out), (&rewards.bought, true));
        assert_eq!(again.orbs(600), 100);
        // Odd files are harmless.
        Rewards::parse("open z9 c c99999\njumps x\n\nsites\nbought ? c79 c79\nthrown");
    }

    #[test]
    fn locked_choices_go_back_to_the_usual() {
        let mut profile = Profile { primary: 3, trail: 4, ..Profile::default() };
        profile.icons = [7; 9];
        Rewards::parse("").check_profile(&mut profile);
        assert_eq!(profile, Profile::default());
    }

    #[test]
    fn explanations_name_the_thing() {
        let rewards = Rewards::parse("");
        for (item, text) in [
            (Item::Icon(Kind::Cube, 6), "Complete 'Back On Track' in Normal mode to unlock this Cube!"),
            (Item::Main(62), "Complete 'Stereo Madness' in Practice mode to unlock this Main Color!"),
            (Item::Icon(Kind::Ball, 21), "You can find this Ball in a secret chest!"),
        ] {
            let words = rewards.unlock(item).unwrap().explain(item);
            let words = words.iter().map(|w| w.iter().map(|p| p.0.as_str()).collect::<String>());
            assert_eq!(words.collect::<Vec<_>>().join(" "), text);
        }
        assert_eq!(Item::Main(0).title(), "Main Color 51");
    }
}
