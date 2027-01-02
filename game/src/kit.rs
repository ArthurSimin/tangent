//! The Icon Kit: choosing icons, trails, death effects and colours.
//!
//! Most of them have to be earned; pressing something locked tells how.

use crate::{
    assets::Assets,
    icons,
    profile::{COLORS, DEATHS, FIRES, KINDS, Kind, Palette, Profile, TRAILS},
    render::{Canvas, HEIGHT, Look, PLAIN, View},
    rewards::{Item, Rewards, earned, load_results},
    ui::{Action, Button, Buttons, PRESS_SCALE, PRESS_TIME, bounce_out},
};

const COLUMNS: usize = 12;
const PER_PAGE: usize = COLUMNS * 3;
const CELL: f32 = 30.0;
/// The first icon of a page, from the middle of the screen.
const FIRST: (f32, f32) = (-165.0, 125.3);
const LINE: f32 = 210.3;
/// Icon sheets read per frame, so that turning pages stays smooth.
const LOADS: usize = 6;
/// How dark the shadow of something locked is.
const SHADOW: f32 = 0.47;
const LONGEST_NAME: usize = 20;
/// Tabs after the nine kinds of icon.
const TRAIL_TAB: usize = 9;
const DEATH_TAB: usize = 10;

const TABS: [&str; 11] = [
    "gj_iconBtn", "gj_shipBtn", "gj_ballBtn", "gj_birdBtn", "gj_dartBtn", "gj_robotBtn",
    "gj_spiderBtn", "gj_swingBtn", "gj_jetpackBtn", "gj_streakBtn", "gj_explosionBtn",
];

/// The colour picker: which of the three colours is being chosen.
#[derive(Clone, Copy, PartialEq)]
enum Slot {
    Primary,
    Secondary,
    Glow,
}

/// What the pointer went down on, besides ordinary buttons.
#[derive(Clone, Copy, PartialEq)]
enum Spot {
    Tab(usize),
    Item(usize),
    Page(i32),
    Dot(usize),
    Name,
    Explode,
    OpenColors,
    CloseColors,
    ColorTab(Slot),
    Color(usize),
    Ship,
    Glow,
}

pub struct Kit {
    pub profile: Profile,
    pub buttons: Buttons,
    tab: usize,
    page: usize,
    counts: [u32; 9],
    /// The colour picker, while it is open.
    picker: Option<Slot>,
    down: Option<Spot>,
    typing: bool,
    /// Seconds since something was pressed.
    pressed: f32,
    time: f32,
    width: f32,
    /// How far the middle is above its usual height.
    up: f32,
    /// Stars, secret coins and orbs earned so far.
    earned: [u32; 3],
}

/// Where each swatch sits, from the middle of the screen.
fn swatch(i: usize) -> (f32, f32) {
    let (column, y) = match i {
        0..96 => {
            let (block, cell) = (i / 12, i % 12);
            let top = if block < 4 { 196.9 } else { 115.5 };
            let x = (block % 4) as f32 * 107.95 + (cell % 4) as f32 * 24.03;
            return (x - 198.0, top - (cell / 4) as f32 * 24.1);
        }
        96..100 => ((i - 96) as f32 * 24.03 + 107.95 - 198.0, 43.0),
        _ => ((i - 100) as f32 * 23.95 + 53.9, 33.6),
    };
    (column, y)
}

/// The icons shown in the colour picker, from the middle of the screen.
const PREVIEWS: [(Kind, f32); 8] = [
    (Kind::Cube, -182.0),
    (Kind::Ship, -130.0),
    (Kind::Ball, -78.0),
    (Kind::Ufo, -26.0),
    (Kind::Wave, 26.0),
    (Kind::Robot, 73.0),
    (Kind::Spider, 125.5),
    (Kind::Swing, 181.0),
];
const PREVIEW_Y: f32 = 248.4;

impl Kit {
    pub fn new(assets: &Assets, profile: &Profile, view: View) -> Self {
        let mut this = Self {
            profile: profile.clone(),
            buttons: Buttons::default(),
            tab: profile.shown,
            page: 0,
            counts: KINDS.map(|kind| icons::count(assets, kind)),
            picker: None,
            down: None,
            typing: false,
            pressed: 0.0,
            time: 0.0,
            width: 0.0,
            up: 0.0,
            earned: earned(&load_results()),
        };
        this.page = this.chosen_page();
        this.resize(view);
        this
    }

    pub fn resize(&mut self, (width, height): View) {
        let up = (height - HEIGHT) / 2.0;
        (self.width, self.up) = (width, up);
        self.buttons = Buttons::default();
        self.buttons.list = vec![
            Button::new("GJ_arrow_03_001", 24.6, 297.6 + up * 2.0, 1.0, Action::OpenMenu),
            Button::new("GJ_shardsBtn_001", 30.0, 240.3 + up * 2.0, 1.0, Action::Locked),
            Button::new("shopRope_001", width / 2.0 - 133.6, 295.0 + up * 2.0, 1.0, Action::OpenShop),
        ];
    }

    /// Everything on the current tab, one page after another. Trails come in
    /// rows of their own, so empty places are possible.
    fn items(&self) -> Vec<Option<Item>> {
        match self.tab {
            TRAIL_TAB => {
                let mut rows = vec![None; PER_PAGE];
                for i in 0..TRAILS {
                    rows[i as usize] = Some(Item::Trail(i + 1));
                }
                for i in 0..FIRES {
                    rows[COLUMNS + i as usize] = Some(Item::Fire(i + 1));
                }
                for i in 0..3 {
                    rows[COLUMNS * 2 + i] = Some(Item::Special(i as u32 + 1));
                }
                rows
            }
            DEATH_TAB => (1..=DEATHS).map(|i| Some(Item::Death(i))).collect(),
            tab => (1..=self.counts[tab]).map(|i| Some(Item::Icon(KINDS[tab], i))).collect(),
        }
    }

    fn pages(&self) -> usize {
        self.items().len().div_ceil(PER_PAGE).max(1)
    }

    /// The page with the icon in use.
    fn chosen_page(&self) -> usize {
        match self.profile.icons.get(self.tab) {
            Some(icon) => (*icon as usize - 1) / PER_PAGE,
            None => 0,
        }
    }

    fn cell(&self, i: usize) -> (f32, f32) {
        let (column, row) = (i % COLUMNS, i / COLUMNS);
        let x = self.width / 2.0 + FIRST.0 + column as f32 * CELL;
        (x, FIRST.1 - row as f32 * CELL)
    }

    fn is_chosen(&self, item: Item) -> bool {
        match item {
            Item::Icon(kind, n) => self.profile.icons[kind as usize] == n,
            Item::Trail(n) => self.profile.trail == n,
            Item::Fire(n) => self.profile.fire == n,
            Item::Death(n) => self.profile.death == n,
            _ => false,
        }
    }

    pub fn update(&mut self, assets: &mut Assets, dt: f32) {
        self.time += dt;
        self.pressed += dt;
        self.buttons.update(dt);
        let from = self.page * PER_PAGE;
        let missing: Vec<_> = self
            .items()
            .into_iter()
            .skip(from)
            .take(PER_PAGE)
            .filter_map(|item| match item {
                Some(Item::Icon(kind, n)) if !icons::loaded(assets, kind, n) => Some((kind, n)),
                _ => None,
            })
            .take(LOADS)
            .collect();
        for (kind, n) in missing {
            icons::load(assets, kind, n);
        }
    }

    fn tab_x(&self, i: usize) -> f32 {
        self.width / 2.0 - 169.9 + 33.97 * i as f32
    }

    fn dot_x(&self, i: usize) -> f32 {
        self.width / 2.0 + (i as f32 - (self.pages() - 1) as f32 / 2.0) * 24.4
    }

    fn spot(&self, x: f32, y: f32) -> Option<Spot> {
        let mid = self.width / 2.0;
        // Most things are in the middle; a few stay at the top or bottom.
        let (bottom, top, y) = (y, y - self.up * 2.0, y - self.up);
        let near = |cx: f32, cy: f32, w: f32, h: f32| (x - cx).abs() <= w && (y - cy).abs() <= h;
        if let Some(slot) = self.picker {
            if near(mid - 215.0, 299.9, 17.0, 17.0) {
                return Some(Spot::CloseColors);
            }
            for (slot, dx) in [(Slot::Primary, 87.9), (Slot::Secondary, 137.6), (Slot::Glow, 187.3)] {
                if near(mid + dx, 293.1, 21.0, 9.0) {
                    return Some(Spot::ColorTab(slot));
                }
            }
            if near(mid + PREVIEWS[1].1, PREVIEW_Y, 24.0, 20.0) {
                return Some(Spot::Ship);
            }
            if slot == Slot::Glow && near(mid - 170.0, 43.0, 45.0, 11.0) {
                return Some(Spot::Glow);
            }
            let hit = |&i: &usize| {
                let (dx, cy) = swatch(i);
                near(mid + dx, cy, 11.5, 11.5)
            };
            return (0..COLORS.len()).find(hit).map(Spot::Color);
        }
        let near_top = |cx: f32, cy: f32, w: f32, h: f32| near(cx, cy + y - top, w, h);
        if near_top(30.0, 200.5, 19.0, 17.0) {
            return Some(Spot::OpenColors);
        }
        if near_top(mid, 283.0, 85.0, 15.0) {
            return Some(Spot::Name);
        }
        if let Some(i) = (0..TABS.len()).find(|&i| near(self.tab_x(i), 189.8, 14.5, 14.5)) {
            return Some(Spot::Tab(i));
        }
        if self.pages() > 1 {
            for (side, by) in [(-1.0, -1), (1.0, 1)] {
                if near(mid + side * 219.5, 95.3, 15.0, 18.0) {
                    return Some(Spot::Page(by));
                }
            }
            if let Some(i) = (0..self.pages()).find(|&i| near(self.dot_x(i), 25.0 + y - bottom, 11.0, 11.0)) {
                return Some(Spot::Dot(i));
            }
        }
        if self.tab == DEATH_TAB && near(mid - 135.0, 65.0, 48.0, 13.0) {
            return Some(Spot::Explode);
        }
        (0..PER_PAGE)
            .find(|&i| {
                let (cx, cy) = self.cell(i);
                near(cx, cy, CELL / 2.0, CELL / 2.0)
            })
            .map(Spot::Item)
    }

    pub fn press(&mut self, assets: &Assets, x: f32, y: f32) {
        self.typing = false;
        if self.picker.is_some() || !self.buttons.press(assets, x, y) {
            self.down = self.spot(x, y);
            self.pressed = 0.0;
        }
    }

    pub fn release(&mut self, x: f32, y: f32, rewards: &Rewards) -> Action {
        if let Some(spot) = self.down.take() {
            if self.spot(x, y) == Some(spot) {
                return self.use_spot(spot, rewards);
            }
            return Action::Nothing;
        }
        self.buttons.release()
    }

    fn use_spot(&mut self, spot: Spot, rewards: &Rewards) -> Action {
        match spot {
            Spot::Tab(i) => {
                self.tab = i;
                self.page = self.chosen_page();
            }
            Spot::Item(i) => {
                let item = self.items().get(self.page * PER_PAGE + i).copied().flatten();
                match item {
                    Some(item) if !rewards.has(item) => return Action::Explain(item),
                    Some(Item::Icon(kind, n)) => {
                        self.profile.icons[kind as usize] = n;
                        self.profile.shown = kind as usize;
                    }
                    Some(Item::Trail(n)) => self.profile.trail = n,
                    Some(Item::Fire(n)) => self.profile.fire = n,
                    Some(Item::Death(n)) => self.profile.death = n,
                    _ => return Action::Nothing,
                }
            }
            Spot::Page(by) => self.turn(by),
            Spot::Dot(i) => self.page = i,
            Spot::Name => self.typing = true,
            Spot::Explode => self.profile.explode = !self.profile.explode,
            Spot::OpenColors => self.picker = Some(Slot::Primary),
            Spot::CloseColors => self.picker = None,
            Spot::ColorTab(slot) => self.picker = Some(slot),
            Spot::Color(i) if !rewards.has(self.color_item(i)) => {
                return Action::Explain(self.color_item(i));
            }
            Spot::Color(i) => match self.picker {
                Some(Slot::Primary) => self.profile.primary = i,
                Some(Slot::Secondary) => self.profile.secondary = i,
                Some(Slot::Glow) => (self.profile.glow, self.profile.glowing) = (i, true),
                None => {}
            },
            Spot::Ship => self.profile.jetpack = !self.profile.jetpack,
            Spot::Glow => self.profile.glowing = !self.profile.glowing,
        }
        Action::SaveProfile
    }

    fn color_item(&self, i: usize) -> Item {
        if self.picker == Some(Slot::Primary) { Item::Main(i) } else { Item::Second(i) }
    }

    pub fn turn(&mut self, by: i32) {
        self.page = (self.page as i32 + by).rem_euclid(self.pages() as i32) as usize;
    }

    /// Closes the colour picker or stops typing. Returns false if there was
    /// nothing to close.
    pub fn back(&mut self) -> bool {
        std::mem::take(&mut self.typing) | self.picker.take().is_some()
    }

    pub fn typing(&self) -> bool {
        self.typing
    }

    /// Adds typed letters to the name, or takes the last one away.
    pub fn type_name(&mut self, text: Option<&str>) {
        let name = &mut self.profile.name;
        match text {
            None => _ = name.pop(),
            Some(text) => {
                let letters = text.chars().filter(|c| c.is_ascii_graphic() || *c == ' ');
                for c in letters {
                    if name.len() < LONGEST_NAME {
                        name.push(c);
                    }
                }
            }
        }
    }

    pub fn stop_typing(&mut self) {
        self.typing = false;
    }

    /// How large something is drawn while it is pressed.
    fn swell(&self, spot: Spot) -> f32 {
        if self.down == Some(spot) { 1.0 + PRESS_SCALE * bounce_out(self.pressed / PRESS_TIME) } else { 1.0 }
    }

    pub fn draw(&self, canvas: &mut Canvas, rewards: &Rewards) {
        let (width, mid) = (canvas.width, canvas.width / 2.0);
        let grey = Look::tinted([150.0 / 255.0; 3]);
        canvas.stretch("GJ_gradientBG", 0.0, 0.0, width, canvas.height, grey);
        let upside = Look { scale: (1.0, -1.0), ..PLAIN };
        canvas.sprite("GJ_sideArt_001", 34.75, 34.25, PLAIN);
        canvas.sprite("GJ_sideArt_001", width - 34.75, 34.25, PLAIN.flip_x());
        canvas.sprite("GJ_sideArt_001", 34.75, canvas.height - 34.25, upside);

        canvas.stick(2.0);
        self.draw_name(canvas, mid);
        self.draw_counters(canvas, rewards);
        canvas.stick(1.0);
        let line = Look { scale: (0.96, 1.0), additive: true, ..PLAIN };
        canvas.sprite("floorLine_01_001", mid, LINE, line);
        let kind = KINDS[self.profile.shown];
        let lift = if kind == Kind::Cube { 24.2 } else { 23.0 };
        let look = Look::scaled(1.6);
        icons::draw_own(canvas, &self.profile, kind, mid, LINE + lift, look);

        for (i, tab) in TABS.iter().enumerate() {
            let state = if i == self.tab { "on" } else { "off" };
            let look = Look::scaled(0.9 * self.swell(Spot::Tab(i)));
            canvas.sprite(&format!("{tab}_{state}_001"), self.tab_x(i), 189.8, look);
        }
        self.draw_grid(canvas, mid, rewards);

        let look = Look::scaled(self.swell(Spot::OpenColors));
        canvas.stick(2.0);
        canvas.sprite("GJ_paintBtn_001", 30.0, 200.5, look);
        canvas.stick(0.0);
        self.buttons.draw(canvas);
        if let Some(slot) = self.picker {
            canvas.stick(1.0);
            self.draw_picker(canvas, mid, slot, rewards);
            canvas.stick(0.0);
        }
    }

    fn draw_name(&self, canvas: &mut Canvas, mid: f32) {
        let name = &self.profile.name;
        let cursor = if self.typing && self.time % 1.0 < 0.5 { "|" } else { "" };
        let shown = if name.is_empty() && !self.typing { "Player" } else { name };
        let natural = canvas.assets.text_width("bigFont", shown);
        let scale = (170.0 / natural.max(1.0)).min(1.0);
        canvas.text("bigFont", shown, mid, 283.0, scale, PLAIN);
        canvas.text("bigFont", cursor, mid + natural * scale / 2.0 + 4.0, 283.0, scale, PLAIN);
        if name.is_empty() && !self.typing {
            canvas.sprite("GJ_nameTxt_001", mid + 115.3, 293.6, PLAIN);
        }
    }

    fn draw_counters(&self, canvas: &mut Canvas, rewards: &Rewards) {
        let [stars, coins, orbs] = self.earned;
        let rows = [
            ("GJ_starsIcon_001", stars),
            ("GJ_moonsIcon_001", 0),
            ("GJ_coinsIcon_001", coins),
            ("GJ_coinsIcon2_001", 0),
            ("currencyOrbIcon_001", rewards.orbs(orbs)),
            ("GJ_diamondsIcon_001", 0),
            ("currencyDiamondIcon_001", 0),
        ];
        for (i, (icon, value)) in rows.into_iter().enumerate() {
            let y = 307.9 - 15.0 * i as f32;
            canvas.sprite(icon, canvas.width - 18.0, y, Look::scaled(0.52));
            let text = value.to_string();
            let half = canvas.assets.text_width("bigFont", &text) * 0.175;
            canvas.text("bigFont", &text, canvas.width - 31.0 - half, y, 0.35, PLAIN);
        }
    }

    fn draw_grid(&self, canvas: &mut Canvas, mid: f32, rewards: &Rewards) {
        canvas.sprite("GJ_unlockTxt_001", mid, 156.7, PLAIN);
        let dark = Look::tinted([0.0; 3]).opacity(75.0 / 255.0);
        canvas.panel("square02b_001", mid, 94.9, (384.5, 99.8), 80.0 / 3.0, dark);
        let plain = Palette { primary: [0.686; 3], secondary: [1.0; 3], glow: None, details: true };
        let black = Palette { primary: [0.0; 3], secondary: [0.0; 3], glow: None, details: true };
        let items = self.items();
        for (i, item) in items.iter().skip(self.page * PER_PAGE).take(PER_PAGE).enumerate() {
            let Some(item) = *item else { continue };
            let (x, y) = self.cell(i);
            let size = 0.8 * self.swell(Spot::Item(i));
            let open = rewards.has(item);
            // Locked things are only shadows behind their locks.
            let color = if open { [1.0; 3] } else { [0.0; 3] };
            let look = Look::tinted(color).opacity(if open { 1.0 } else { SHADOW });
            let look = Look { scale: (size, size), ..look };
            match item {
                Item::Icon(kind, n) => {
                    // Ships and spiders are wider than their place.
                    let fit = match kind {
                        Kind::Cube => 1.0,
                        Kind::Ball | Kind::Wave | Kind::Swing => 0.9,
                        _ => 0.8,
                    };
                    let look = Look { scale: (size * fit, size * fit), ..look };
                    icons::draw(canvas, kind, n, x, y, look, if open { &plain } else { &black });
                }
                Item::Trail(n) => canvas.sprite(&format!("player_special_{n:02}_001"), x, y, look),
                Item::Fire(n) => canvas.sprite(&format!("shipfireIcon_{n:02}_001"), x, y, look),
                Item::Death(n) => canvas.sprite(&format!("explosionIcon_{n:02}_001"), x, y, look),
                _ => {}
            }
            if !open {
                canvas.sprite("GJ_lockGray_001", x, y, Look::scaled(size).opacity(0.5));
            }
            if self.is_chosen(item) {
                canvas.sprite("GJ_select_001", x, y, Look::scaled(0.8));
            }
        }
        if self.tab == DEATH_TAB {
            let name = if self.profile.explode { "GJ_checkOn_001" } else { "GJ_checkOff_001" };
            let look = Look::scaled(0.6 * self.swell(Spot::Explode));
            canvas.sprite(name, mid - 165.0, 65.0, look);
            canvas.text("goldFont", "Explode", mid - 121.0, 65.0, 0.5, PLAIN);
        }
        if self.pages() > 1 {
            for (side, by) in [(-1.0, -1), (1.0, 1)] {
                let size = 0.8 * self.swell(Spot::Page(by));
                let look = Look { scale: (-side * size, size), ..PLAIN };
                canvas.sprite("GJ_arrow_01_001", mid + side * 219.5, 95.3, look);
            }
            canvas.stick(0.0);
            for i in 0..self.pages() {
                let state = if i == self.page { "on" } else { "off" };
                let look = Look::scaled(0.8);
                canvas.sprite(&format!("gj_navDotBtn_{state}_001"), self.dot_x(i), 25.0, look);
            }
        }
    }

    fn draw_picker(&self, canvas: &mut Canvas, mid: f32, slot: Slot, rewards: &Rewards) {
        canvas.fill([0.0; 3], 150.0 / 255.0);
        canvas.panel("GJ_square05", mid, 160.2, (450.0, 300.0), 80.0 / 3.0, PLAIN);
        let dark = Look::tinted([0.0; 3]).opacity(50.0 / 255.0);
        canvas.panel("square02b_001", mid, PREVIEW_Y - 0.5, (420.0, 60.0), 80.0 / 3.0, dark);
        for (name, dx, this) in [
            ("Col1", 87.9, Slot::Primary),
            ("Col2", 137.6, Slot::Secondary),
            ("Glow", 187.3, Slot::Glow),
        ] {
            Button::tab(name, mid + dx, 293.1, 42.0, slot == this, Action::Nothing).draw(canvas, 0.0);
        }
        for (kind, dx) in PREVIEWS {
            let kind = if kind == Kind::Ship { self.profile.flyer() } else { kind };
            let pressed = if dx == PREVIEWS[1].1 { self.swell(Spot::Ship) } else { 1.0 };
            // The UFO makes room for its dome.
            let (size, down) = match kind {
                Kind::Ball => (1.04, 0.0),
                Kind::Ufo => (1.15, 8.0),
                _ => (1.15, 0.0),
            };
            let look = Look::scaled(size * pressed);
            icons::draw_own(canvas, &self.profile, kind, mid + dx, PREVIEW_Y - down, look);
        }
        let p = &self.profile;
        for (i, color) in COLORS.iter().enumerate() {
            let (dx, y) = swatch(i);
            let look = Look { color: *color, ..Look::scaled(0.6 * self.swell(Spot::Color(i))) };
            canvas.sprite("GJ_colorBtn_001", mid + dx, y, look);
            if !rewards.has(self.color_item(i)) {
                canvas.sprite("GJ_lockGray_001", mid + dx, y, Look::scaled(0.57));
            }
        }
        // The other colours in use are marked too, but darker.
        for (this, color) in
            [(Slot::Primary, p.primary), (Slot::Secondary, p.secondary), (Slot::Glow, p.glow)]
        {
            if this == Slot::Glow && !p.glowing {
                continue;
            }
            let (dx, y) = swatch(color);
            let shade = if this == slot { 1.0 } else { 0.25 };
            let look = Look { color: [shade; 3], ..Look::scaled(0.65) };
            canvas.sprite("GJ_select_001", mid + dx, y, look);
        }
        if slot == Slot::Glow {
            let name = if p.glowing { "GJ_checkOn_001" } else { "GJ_checkOff_001" };
            let look = Look::scaled(0.6 * self.swell(Spot::Glow));
            canvas.sprite(name, mid - 198.0, 43.0, look);
            canvas.text("goldFont", "Glow", mid - 165.0, 43.0, 0.5, PLAIN);
        }
        let look = Look::scaled(0.8 * self.swell(Spot::CloseColors));
        canvas.sprite("GJ_closeBtn_001", mid - 215.0, 299.9, look);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kit() -> Kit {
        let assets = Assets::new(Default::default(), 2);
        let mut kit = Kit::new(&assets, &Profile::default(), (569.0, 320.0));
        kit.counts = [100; 9];
        kit
    }

    fn tap(kit: &mut Kit, x: f32, y: f32) -> Action {
        let assets = Assets::new(Default::default(), 2);
        kit.press(&assets, x, y);
        kit.release(x, y, &Rewards::everything())
    }

    #[test]
    fn everything_can_be_pressed_in_a_square_window() {
        let mut kit = kit();
        kit.resize((480.0, 384.0));
        let up = 32.0;
        let x = kit.tab_x(1);
        tap(&mut kit, x, 189.8 + up);
        assert_eq!(kit.tab, 1);
        let x = kit.dot_x(1);
        tap(&mut kit, x, 25.0);
        assert_eq!(kit.page, 1);
        tap(&mut kit, 240.0, 283.0 + up * 2.0);
        assert!(kit.typing);
        tap(&mut kit, 30.0, 200.5 + up * 2.0);
        assert!(kit.picker.is_some());
        tap(&mut kit, 240.0 + swatch(5).0, swatch(5).1 + up);
        assert_eq!(kit.profile.primary, 5);
        assert_eq!(tap(&mut kit, 24.6, 297.6 + up * 2.0), Action::Nothing);
        tap(&mut kit, 240.0 - 215.0, 299.9 + up);
        assert!(kit.picker.is_none());
        assert_eq!(tap(&mut kit, 24.6, 297.6 + up * 2.0), Action::OpenMenu);
    }

    #[test]
    fn locked_things_explain_themselves() {
        let assets = Assets::new(Default::default(), 2);
        let rewards = Rewards::new();
        let mut kit = kit();
        let tap = |kit: &mut Kit, x: f32, y: f32| {
            kit.press(&assets, x, y);
            kit.release(x, y, &rewards)
        };
        let (x, y) = kit.cell(1);
        assert_eq!(tap(&mut kit, x, y), Action::SaveProfile);
        let (x, y) = kit.cell(4);
        assert_eq!(tap(&mut kit, x, y), Action::Explain(Item::Icon(Kind::Cube, 5)));
        assert_eq!(kit.profile.icons[0], 2);
        let mid = kit.width / 2.0;
        tap(&mut kit, 30.0, 200.5);
        let at = |i: usize| (mid + swatch(i).0, swatch(i).1);
        assert_eq!(tap(&mut kit, at(0).0, at(0).1), Action::Explain(Item::Main(0)));
        tap(&mut kit, mid + 187.3, 293.1);
        assert_eq!(tap(&mut kit, at(0).0, at(0).1), Action::Explain(Item::Second(0)));
        assert_eq!(tap(&mut kit, at(39).0, at(39).1), Action::SaveProfile);
        assert!(kit.profile.glowing && kit.profile.glow == 39);
    }

    #[test]
    fn picks_icons_across_pages() {
        let mut kit = kit();
        let (x, y) = kit.cell(13);
        assert_eq!(tap(&mut kit, x, y), Action::SaveProfile);
        assert_eq!(kit.profile.icons[0], 14);
        let ship = kit.tab_x(1);
        tap(&mut kit, ship, 189.8);
        kit.turn(-1);
        assert_eq!(kit.page, 2);
        let (x, y) = kit.cell(0);
        tap(&mut kit, x, y);
        assert_eq!((kit.profile.icons[1], kit.profile.shown), (73, 1));
        // Past the last icon there is nothing to pick.
        let (x, y) = kit.cell(35);
        assert_eq!(tap(&mut kit, x, y), Action::Nothing);
    }

    #[test]
    fn colours_and_the_jetpack() {
        let mut kit = kit();
        let mid = kit.width / 2.0;
        tap(&mut kit, 30.0, 200.5);
        for i in 0..COLORS.len() {
            let (dx, y) = swatch(i);
            tap(&mut kit, mid + dx, y);
            assert_eq!(kit.profile.primary, i);
        }
        tap(&mut kit, mid + 187.3, 293.1);
        tap(&mut kit, mid + swatch(3).0, swatch(3).1);
        assert!(kit.profile.glowing && kit.profile.glow == 3 && kit.profile.primary == 106);
        tap(&mut kit, mid - 130.0, PREVIEW_Y);
        assert_eq!(kit.profile.flyer(), Kind::Jetpack);
        tap(&mut kit, mid - 130.0, PREVIEW_Y);
        assert_eq!(kit.profile.flyer(), Kind::Ship);
        assert!(kit.back() && !kit.back());
    }

    #[test]
    fn names_stay_short_and_plain() {
        let mut kit = kit();
        kit.type_name(Some("Cube\n Fan é and a very long rest"));
        assert_eq!(kit.profile.name, "Cube Fan  and a very");
        kit.type_name(None);
        assert_eq!(kit.profile.name, "Cube Fan  and a ver");
    }
}
