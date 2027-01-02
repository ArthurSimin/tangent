#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod audio;
mod icons;
mod kit;
mod level;
mod menu;
mod particles;
mod pause;
mod physics;
mod play;
mod prize;
mod profile;
mod render;
mod rewards;
mod runner;
mod scenery;
mod select;
mod settings;
mod shop;
mod shot;
mod ui;

use assets::Assets;
use audio::Audio;
use kit::Kit;
use menu::Menu;
use play::{LEVELS, Play};
use profile::Profile;
use render::{Canvas, Renderer, view};
use rewards::{Item, Rewards, earned, load_results};
use runner::Runner;
use select::Select;
use settings::{Opt, Options, Panel, Window as Page};
use shop::{Cue, Shop};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use ui::{Action, Popup};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, ModifiersState, PhysicalKey},
    window::{CursorGrabMode, Fullscreen, Window, WindowId},
};

/// Time for each half of a scene change: out to black, then back in.
const FADE: f32 = 0.25;

/// Finds the art inside a Geometry Dash folder.
fn resources(game: &Path) -> Option<PathBuf> {
    [
        "Resources",
        "Contents/Resources",
        "Geometry Dash.app/Contents/Resources",
    ]
    .into_iter()
    .map(|p| game.join(p))
    .find(|p| p.join("GJ_GameSheet03-uhd.plist").is_file())
}

const SHEETS: [&str; 8] = [
    "GJ_LaunchSheet", "GJ_GameSheet02", "GJ_GameSheet03", "GJ_GameSheet04", "GJ_GameSheet", "GJ_GameSheetGlow",
    "GJ_ShopSheet", "GJ_ShopSheet01",
];
const PICTURES: [&str; 32] = [
    "game_bg_01_001", "groundSquare_01_001", "square02b_001", "GJ_progressBar_001", "smallDot", "square01_001",
    "square04_001", "GJ_square01", "GJ_square05", "GJ_button_01", "GJ_button_04", "slidergroove", "sliderBar",
    "sliderBar2", "slidergroove_02", "GJ_button_02", "GJ_button_05", "sliderthumb", "sliderthumbsel",
    "GJ_square02", "GJ_square04", "GJ_button_06", "dialogIcon_005", "dialogIcon_006", "dialogIcon_029",
    "dialogIcon_030", "dialogIcon_031", "dialogIcon_032", "dialogIcon_033", "dialogIcon_034", "dialogIcon_035",
    "dialogIcon_036",
];

/// Reads everything the screens share, a part at a time.
struct Loading {
    assets: Assets,
    done: usize,
}

impl Loading {
    const PARTS: usize = SHEETS.len() + 2;

    /// `quality` is the player's choice: 0 for the best, or 1 to 3.
    fn new(dir: PathBuf, quality: usize) -> Self {
        let mut assets = Assets::new(dir, if quality == 0 { 2 } else { quality - 1 });
        // Texture 0 is the renderer's own white pixel.
        assets.reserve_white();
        Self { assets, done: 0 }
    }

    /// Reads the next part. Returns whether that was the last.
    fn step(&mut self) -> Result<bool, String> {
        let assets = &mut self.assets;
        if let Some(sheet) = SHEETS.get(self.done) {
            assets.load_sheet(sheet)?;
        } else if self.done == SHEETS.len() {
            for picture in PICTURES {
                assets.load_image(picture)?;
            }
            assets.load_image_hd("GJ_gradientBG")?;
            assets.load_image_low("square")?;
        } else {
            for font in ["bigFont", "goldFont", "chatFont"] {
                assets.load_font(font)?;
            }
            assets.load_poses()?;
        }
        self.done += 1;
        Ok(self.done >= Self::PARTS)
    }

    fn all(mut self) -> Result<Assets, String> {
        while !self.step()? {}
        Ok(self.assets)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Scene {
    Menu,
    Select,
    Play,
    Kit,
    Shop,
}

struct Game {
    assets: Assets,
    menu: Menu,
    select: Select,
    play: Option<Play>,
    kit: Option<Kit>,
    shop: Option<Shop>,
    profile: Profile,
    rewards: Rewards,
    /// The settings, achievements or stats, in front of the menu or a level.
    panel: Option<Panel>,
    /// A message in front of everything.
    popup: Option<Popup>,
    pointer: (f32, f32),
    audio: Option<Audio>,
    scene: Scene,
    /// The scene being faded to, and seconds since the fade began.
    fade: Option<(Scene, f32)>,
    /// Seconds each half of it takes.
    fade_time: f32,
    /// Pictures drawn in the last half second, and how long ago it began.
    frames: (u32, f32),
    fps: u32,
    /// The window's width over its height.
    shape: f32,
    /// The pictures being read again, after the video options changed.
    loading: Option<Loading>,
    /// How large the screen is, once the window is on one.
    screen: Option<(u32, u32)>,
}

impl Game {
    fn new(mut assets: Assets, seed: u32, mut audio: Option<Audio>) -> Self {
        let mut profile = Profile::load();
        let rewards = Rewards::load();
        rewards.check_profile(&mut profile);
        icons::load_own(&mut assets, &mut profile);
        if let Some(audio) = &mut audio {
            audio.set_volumes(profile.music, profile.sound);
        }
        let runner = Runner::new(&assets, seed).map_err(|e| eprintln!("{e}")).ok();
        let shape = 16.0 / 9.0;
        let size = render::view(shape);
        let mut menu = Menu::new(size, runner);
        menu.hint = !profile.visited;
        Self {
            assets,
            menu,
            select: Select::new(size, 0),
            play: None,
            kit: None,
            shop: None,
            panel: None,
            popup: (!profile.accepted).then(|| Popup::notice(size)),
            profile,
            rewards,
            pointer: (0.0, 0.0),
            audio,
            scene: Scene::Menu,
            fade: None,
            fade_time: FADE,
            frames: (0, 0.0),
            fps: 0,
            shape,
            loading: None,
            screen: None,
        }
    }

    /// Reads another part of the pictures. Returns whether they are all new.
    fn load_more(&mut self) -> bool {
        let Some(loading) = &mut self.loading else { return false };
        match loading.step() {
            Ok(false) => return false,
            Ok(true) => {}
            Err(e) => {
                eprintln!("{e}");
                self.loading = None;
                return false;
            }
        }
        if let Some(loading) = self.loading.take() {
            self.assets = loading.assets;
        }
        icons::load_own(&mut self.assets, &mut self.profile);
        self.menu.restart();
        self.with_panel(|panel, profile| panel.lay_out(profile));
        true
    }

    fn resize(&mut self, shape: f32) {
        self.shape = shape;
        self.menu.resize(view(shape));
        self.select.resize(view(shape));
        if let Some(play) = &mut self.play {
            play.resize(shape);
        }
        if let Some(kit) = &mut self.kit {
            kit.resize(view(shape));
        }
        if let Some(shop) = &mut self.shop {
            shop.resize(view(shape));
        }
        if let Some(panel) = &mut self.panel {
            panel.resize(view(shape), &self.profile);
        }
        if self.popup.as_ref().is_some_and(Popup::is_notice) {
            self.popup = Some(Popup::notice(view(shape)));
        } else {
            self.popup = None;
        }
    }

    /// The size of the view on the current screen, in units.
    fn view(&self) -> (f32, f32) {
        match &self.play {
            Some(play) if self.scene == Scene::Play => play.view(),
            _ => view(self.shape),
        }
    }

    fn update(&mut self, dt: f32) {
        if let Some((next, since)) = &mut self.fade {
            *since += dt;
            let half = self.fade_time;
            let (next, middle, over) = (*next, *since >= half, *since >= half * 2.0);
            if middle && self.scene != next {
                self.enter(next);
            }
            if over {
                (self.fade, self.fade_time) = (None, FADE);
            }
        }
        if let Some(popup) = &mut self.popup {
            popup.update(dt);
        }
        if let Some(panel) = &mut self.panel {
            panel.update(dt);
            if panel.gone() {
                self.panel = None;
            }
        }
        self.frames = (self.frames.0 + 1, self.frames.1 + dt);
        if self.frames.1 >= 0.5 {
            self.fps = (self.frames.0 as f32 / self.frames.1).round() as u32;
            self.frames = (0, 0.0);
        }
        if self.rewards.update(dt)
            && let Some(audio) = &self.audio
        {
            audio.play_sound(self.assets.dir(), "achievement_01.ogg");
        }
        match self.scene {
            Scene::Kit => {
                if let Some(kit) = &mut self.kit {
                    kit.update(&mut self.assets, dt);
                }
                // On its way out.
                if let Some(shop) = &mut self.shop {
                    shop.update(&mut self.assets, dt);
                }
                self.shop = self.shop.take().filter(|shop| !shop.gone());
            }
            Scene::Shop => {
                if let Some(shop) = &mut self.shop {
                    shop.update(&mut self.assets, dt);
                }
                self.follow_cues();
            }
            Scene::Menu => {
                self.menu.update(dt, view(self.shape).0);
                if let Some(runner) = &mut self.menu.runner {
                    runner.load(&mut self.assets);
                }
            }
            Scene::Select => self.select.update(dt),
            Scene::Play => {
                if let Some(play) = &mut self.play {
                    play.update(&self.assets, dt, self.audio.as_mut());
                }
                self.collect_news();
            }
        }
    }

    /// Plays what the shop asks for.
    fn follow_cues(&mut self) {
        let cues = self.shop.as_mut().map(|shop| std::mem::take(&mut shop.cues)).unwrap_or_default();
        for cue in cues {
            match (cue, &mut self.audio) {
                (Cue::Sound(file, volume), Some(audio)) => {
                    audio.play_sound_at(self.assets.dir(), file, volume);
                }
                (Cue::Music(Some(file)), _) => self.music(file, 0.0),
                (Cue::Music(None), Some(audio)) => audio.stop_menu(),
                _ => {}
            }
        }
    }

    /// Counts what happened in the level, and hands out rewards when an
    /// attempt begins, and when the level is finished.
    fn collect_news(&mut self) {
        let Some((news, finished)) = self.play.as_mut().map(Play::take_news) else { return };
        let stats = &mut self.rewards.stats;
        stats.jumps += news.jumps;
        stats.attempts += news.attempts;
        let close = news.close_call && !stats.close_call;
        stats.close_call |= news.close_call;
        if finished || close || news.attempts > 0 {
            self.rewards.check(&mut self.assets);
        }
    }

    /// Saves what hasn't been written yet, before the game closes.
    fn save(&mut self) {
        self.collect_news();
        self.rewards.save();
        if let Some(kit) = &self.kit {
            self.profile = kit.profile.clone();
        }
        self.profile.save();
    }

    /// Switches scenes while the screen is black.
    fn enter(&mut self, scene: Scene) {
        // The shop comes down in front of the Icon Kit.
        if scene != Scene::Shop
            && let Some(kit) = self.kit.take()
        {
            self.profile = kit.profile;
        }
        self.shop = (scene == Scene::Shop).then(|| {
            let [.., orbs] = earned(&load_results());
            Shop::new(&self.assets, view(self.shape), orbs, seed())
        });
        if scene == Scene::Kit {
            if !self.profile.visited {
                self.profile.visited = true;
                self.profile.save();
            }
            self.menu.hint = false;
            self.kit = Some(Kit::new(&self.assets, &self.profile, view(self.shape)));
        }
        if scene == Scene::Play {
            let number = self.select.page().min(LEVELS.len() - 1) as u32 + 1;
            play::load_effects(&mut self.assets, &self.profile);
            let sound = self.audio.is_some();
            match Play::new(&self.assets, number, &self.profile, self.shape, sound) {
                Ok(play) => {
                    play.begin(self.audio.as_mut());
                    self.play = Some(play);
                }
                Err(e) => {
                    eprintln!("Couldn't start the level: {e}");
                    self.fade = None;
                    return;
                }
            }
        } else if self.play.take().is_some() {
            // Jumps since the last attempt began.
            self.rewards.save();
            self.select.refresh();
            self.menu_music();
        }
        // Both start over every time, except when leaving a level.
        if scene == Scene::Menu {
            self.menu.restart();
            // It may have been silent since the shop.
            self.menu_music();
        } else if scene == Scene::Select && self.scene == Scene::Menu {
            self.select = Select::new(view(self.shape), 0);
        }
        self.scene = scene;
    }

    fn menu_music(&mut self) {
        self.music("menuLoop.mp3", 1.0);
    }

    fn music(&mut self, file: &'static str, fade: f32) {
        if !self.profile.options.on(Opt::MenuMusic) {
            if let Some(audio) = &mut self.audio {
                audio.stop_song();
                audio.stop_menu();
            }
            return;
        }
        if let Some(audio) = &mut self.audio
            && let Err(e) = audio.menu_music(self.assets.dir(), file, fade)
        {
            eprintln!("Playing without music: {e}");
        }
    }

    fn typing(&self) -> bool {
        self.kit.as_ref().is_some_and(Kit::typing) || self.panel.as_ref().is_some_and(Panel::typing)
    }

    /// Whether a level is being played right now, with nothing in the way.
    fn playing(&self) -> bool {
        self.scene == Scene::Play
            && self.popup.is_none()
            && self.panel.is_none()
            && self.play.as_ref().is_some_and(|p| !p.in_menu())
    }

    /// Lays the open window out again after something in it changed.
    fn with_panel(&mut self, change: impl FnOnce(&mut Panel, &mut Profile)) {
        if let Some(panel) = &mut self.panel {
            change(panel, &mut self.profile);
            panel.load(&mut self.assets);
        }
    }

    /// Jumps, or lets go. Returns false while a menu is in the way.
    fn jump(&mut self, down: bool) -> bool {
        match &mut self.play {
            Some(play)
                if self.scene == Scene::Play
                    && !play.in_menu()
                    && self.popup.is_none()
                    && self.panel.is_none() =>
            {
                play.press(down);
                true
            }
            _ => false,
        }
    }

    /// Returns true when the game should close.
    fn act(&mut self, action: Action) -> bool {
        let still = self.fade.is_none();
        let mut go = |scene| {
            if self.fade.is_none() {
                self.fade = Some((scene, 0.0));
            }
        };
        match action {
            Action::Nothing => {}
            Action::Quit => return true,
            Action::AskQuit => self.popup = Some(Popup::quit(view(self.shape))),
            Action::Locked => self.popup = Some(Popup::locked(view(self.shape))),
            Action::ClosePopup => self.popup = None,
            Action::AcceptNotice => {
                self.popup = None;
                self.profile.accepted = true;
                self.profile.save();
            }
            Action::Link(address) => {
                browse(address);
                self.rewards.visit(address);
                self.rewards.check(&mut self.assets);
            }
            // The original opens the store to be rated, and says thanks.
            Action::Explain(Item::Icon(profile::Kind::Cube, 13)) => {
                return self.act(Action::Link(rewards::STORE));
            }
            Action::Explain(item) => {
                item.load(&mut self.assets);
                if let Some(unlock) = self.rewards.unlock(item) {
                    self.popup = Some(Popup::unlock(view(self.shape), item, unlock));
                }
            }
            Action::OpenKit if self.scene == Scene::Shop => {
                if still && let Some(mut shop) = self.shop.take() {
                    self.enter(Scene::Kit);
                    self.menu_music();
                    shop.leave();
                    self.shop = Some(shop);
                }
            }
            Action::OpenKit => go(Scene::Kit),
            Action::OpenShop if still => self.enter(Scene::Shop),
            Action::OpenShop | Action::Shop(_) => {}
            Action::SaveRewards => {
                self.rewards.save();
                if let Some(shop) = &mut self.shop {
                    shop.show_gift_if_new(&mut self.assets);
                }
            }
            Action::ThrowOut => {
                go(Scene::Kit);
                self.fade_time = 0.5;
            }
            Action::SaveProfile => {
                if let Some(kit) = &self.kit {
                    self.profile = kit.profile.clone();
                    self.profile.save();
                }
            }
            Action::OpenLevels
                if self.profile.options.on(Opt::ConfirmExit)
                    && self.scene == Scene::Play
                    && self.play.as_ref().is_some_and(Play::paused) =>
            {
                self.popup = Some(Popup::leave(view(self.shape)));
            }
            Action::OpenLevels => go(Scene::Select),
            Action::LeaveLevel => {
                go(Scene::Select);
                self.popup = None;
            }
            Action::OpenPanel(page) => {
                if self.panel.is_none() {
                    let view = view(self.shape);
                    self.panel = Some(Panel::new(page, view, &self.profile, &self.rewards));
                }
                let screen = self.screen;
                self.with_panel(|panel, profile| {
                    screen.into_iter().for_each(|s| panel.fit(s));
                    panel.open(page, profile);
                });
            }
            Action::ClosePanel => self.with_panel(|panel, profile| panel.back(profile)),
            Action::Toggle(option) => {
                self.with_panel(|panel, profile| {
                    profile.options.flip(option);
                    panel.lay_out(profile);
                });
                self.profile.save();
                if let Some(play) = &mut self.play {
                    play.set_options(self.profile.options);
                } else if option == Opt::MenuMusic {
                    self.menu_music();
                }
            }
            Action::About(name, text) => {
                self.popup = Some(Popup::about(&self.assets, view(self.shape), name, text));
            }
            Action::Tab(tab) => self.with_panel(|panel, profile| panel.tab(tab, profile)),
            Action::Turn(by) => self.with_panel(|panel, profile| panel.turn(by, profile)),
            Action::Pick(option) => self.with_panel(|panel, profile| panel.pick(option, profile)),
            Action::Size(by) => self.with_panel(|panel, _| panel.choose_size(by)),
            Action::Quality(by) => self.with_panel(|panel, _| panel.choose_quality(by)),
            Action::ApplyVideo => {
                let mut new = false;
                self.with_panel(|panel, profile| new = panel.apply(profile));
                if new {
                    self.profile.save();
                    self.loading = Some(Loading::new(self.assets.dir().clone(), self.profile.quality));
                } else {
                    let text = "No changes have been made.";
                    self.popup = Some(Popup::about(&self.assets, view(self.shape), "Graphics", text));
                }
            }
            Action::EditFps => self.with_panel(|panel, _| panel.edit_fps()),
            Action::ApplyFps => {
                self.with_panel(|panel, profile| {
                    profile.fps = panel.fps();
                    panel.lay_out(profile);
                });
                self.profile.save();
            }
            Action::OpenMenu => go(Scene::Menu),
            Action::PreviousPage => self.select.turn(-1),
            Action::NextPage => self.select.turn(1),
            Action::PlayLevel => go(Scene::Play),
            Action::Resume => {
                if let Some(play) = &mut self.play {
                    play.set_paused(false, self.audio.as_mut());
                }
            }
            Action::Retry => {
                if let Some(play) = &mut self.play {
                    play.retry(self.audio.as_mut());
                }
            }
            Action::RetryAll => {
                if let Some(play) = &mut self.play {
                    play.retry_all(self.audio.as_mut());
                }
            }
            Action::Practice => {
                if let Some(play) = &mut self.play {
                    play.toggle_practice(&self.assets, self.audio.as_mut());
                }
            }
            Action::PlaceCheckpoint => {
                if let Some(play) = &mut self.play {
                    play.place_checkpoint();
                }
            }
            Action::RemoveCheckpoint => {
                if let Some(play) = &mut self.play {
                    play.remove_checkpoint();
                }
            }
            Action::Peek => {
                if let Some(play) = &mut self.play {
                    play.peek();
                }
            }
        }
        false
    }

    fn pointer(&mut self, x: f32, y: f32) {
        self.pointer = (x, y);
        if let Some(popup) = &mut self.popup {
            popup.buttons.drag(&self.assets, x, y);
            return;
        }
        if let Some(panel) = &mut self.panel {
            if panel.drag(&self.assets, x, y) {
                let (music, sound) = panel.volumes();
                self.set_volumes(music, sound);
            }
            return;
        }
        match self.scene {
            Scene::Kit => {
                if let Some(kit) = &mut self.kit {
                    kit.buttons.drag(&self.assets, x, y);
                }
            }
            Scene::Shop => {
                if let Some(shop) = &mut self.shop {
                    shop.drag(&self.assets, x, y);
                }
            }
            Scene::Menu => self.menu.buttons.drag(&self.assets, x, y),
            Scene::Select => self.select.pointer(&self.assets, x, y),
            Scene::Play => {
                if let Some((music, sound)) =
                    self.play.as_mut().and_then(|play| play.point(&self.assets, x, y))
                {
                    self.set_volumes(music, sound);
                }
            }
        }
    }

    fn set_volumes(&mut self, music: f32, sound: f32) {
        (self.profile.music, self.profile.sound) = (music, sound);
        if let Some(play) = &mut self.play {
            play.set_volumes(music, sound);
        }
        if let Some(audio) = &mut self.audio {
            audio.set_volumes(music, sound);
        }
    }

    fn click(&mut self, down: bool, x: f32, y: f32) -> bool {
        if self.loading.is_some() {
            return false;
        }
        if let Some(popup) = &mut self.popup {
            if down {
                popup.buttons.press(&self.assets, x, y);
                return false;
            }
            let action = popup.buttons.release();
            return self.act(action);
        }
        if let Some(panel) = &mut self.panel {
            if !down {
                let action = panel.release();
                if panel.window == Page::Settings {
                    self.profile.save();
                }
                return self.act(action);
            }
            // A press on a slider moves it right away.
            if panel.press(&self.assets, x, y) {
                let (music, sound) = panel.volumes();
                self.set_volumes(music, sound);
            }
            return false;
        }
        if self.jump(down) {
            return false;
        }
        let action = match (self.scene, down) {
            (_, true) if self.fade.is_some() => Action::Nothing,
            (Scene::Kit, _) if self.shop.is_some() => Action::Nothing,
            (Scene::Menu, true) => {
                if !self.menu.buttons.press(&self.assets, x, y) && self.menu.press_runner(x, y) {
                    if let Some(audio) = &self.audio {
                        audio.play_sound(self.assets.dir(), "explode_11.ogg");
                    }
                    self.rewards.stats.kills += 1;
                    self.rewards.check(&mut self.assets);
                }
                Action::Nothing
            }
            (Scene::Select, true) => {
                self.select.press(&self.assets, x, y);
                Action::Nothing
            }
            (Scene::Menu, false) => self.menu.buttons.release(),
            (Scene::Select, false) => self.select.release(),
            (Scene::Kit, _) => match &mut self.kit {
                Some(kit) if down => {
                    kit.press(&self.assets, x, y);
                    Action::Nothing
                }
                Some(kit) => kit.release(x, y, &self.rewards),
                None => Action::Nothing,
            },
            (Scene::Shop, _) => match &mut self.shop {
                Some(shop) if down => {
                    shop.press(&self.assets, x, y);
                    Action::Nothing
                }
                Some(shop) => shop.release(&self.profile.name, &mut self.rewards),
                None => Action::Nothing,
            },
            (Scene::Play, _) => match &mut self.play {
                Some(play) if down => {
                    play.point_down(&self.assets, x, y);
                    // A press on a slider moves it right away.
                    if let Some((music, sound)) = play.point(&self.assets, x, y) {
                        self.set_volumes(music, sound);
                    }
                    Action::Nothing
                }
                Some(play) => {
                    let action = play.point_up();
                    if play.paused() {
                        self.profile.save();
                    }
                    action
                }
                None => Action::Nothing,
            },
        };
        self.act(action)
    }

    /// The original's own keys, as listed in its settings.
    fn key(&mut self, key: KeyCode, text: Option<&str>, control: bool, down: bool) -> bool {
        if self.loading.is_some() {
            return false;
        }
        if let (Some(popup), true) = (&self.popup, down) {
            let action = match key {
                // The notice only goes away by accepting it.
                KeyCode::Escape if popup.is_notice() => Action::Quit,
                KeyCode::Escape => Action::ClosePopup,
                KeyCode::Space | KeyCode::Enter if popup.is_notice() => Action::Nothing,
                KeyCode::Space | KeyCode::Enter => Action::ClosePopup,
                _ => Action::Nothing,
            };
            return self.act(action);
        }
        if let Some(panel) = &mut self.panel {
            let action = match key {
                _ if !down => Action::Nothing,
                KeyCode::Enter | KeyCode::NumpadEnter if panel.typing() => Action::ApplyFps,
                KeyCode::Backspace if panel.typing() => {
                    panel.type_fps(None);
                    Action::Nothing
                }
                KeyCode::Escape => Action::ClosePanel,
                _ if panel.typing() => {
                    panel.type_fps(text);
                    Action::Nothing
                }
                _ => Action::Nothing,
            };
            return self.act(action);
        }
        if let (Scene::Kit, Some(kit), true) = (self.scene, &mut self.kit, down)
            && kit.typing()
        {
            match key {
                KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Escape => kit.stop_typing(),
                KeyCode::Backspace => kit.type_name(None),
                _ if !control => kit.type_name(Some(text.unwrap_or(""))),
                _ => {}
            }
            return self.act(Action::SaveProfile);
        }
        if matches!(key, KeyCode::Space | KeyCode::ArrowUp | KeyCode::KeyW) && self.jump(down) {
            return false;
        }
        if !down {
            return false;
        }
        if let (Scene::Play, Some(play)) = (self.scene, &mut self.play) {
            let action = match key {
                KeyCode::Escape if play.in_menu() && !play.paused() => Action::OpenLevels,
                KeyCode::Escape if play.paused() => Action::OpenLevels,
                KeyCode::Escape => {
                    play.set_paused(true, self.audio.as_mut());
                    Action::Nothing
                }
                KeyCode::KeyR if control => Action::RetryAll,
                KeyCode::KeyR if !play.in_menu() => Action::Retry,
                KeyCode::KeyZ => Action::PlaceCheckpoint,
                KeyCode::KeyX => Action::RemoveCheckpoint,
                KeyCode::KeyP => {
                    play.toggle_boxes();
                    Action::Nothing
                }
                KeyCode::Space | KeyCode::Enter if play.paused() => Action::Resume,
                KeyCode::Space | KeyCode::Enter if play.in_menu() => Action::RetryAll,
                _ => Action::Nothing,
            };
            return self.act(action);
        }
        let action = match (self.scene, key) {
            (Scene::Menu, KeyCode::Escape) => Action::AskQuit,
            (Scene::Kit, _) if self.shop.is_some() => Action::Nothing,
            (Scene::Kit, KeyCode::Escape) => {
                let closed = self.kit.as_mut().is_some_and(Kit::back);
                if closed { Action::Nothing } else { Action::OpenMenu }
            }
            (Scene::Kit, KeyCode::ArrowLeft | KeyCode::KeyA | KeyCode::ArrowRight | KeyCode::KeyD) => {
                if let Some(kit) = &mut self.kit {
                    let back = matches!(key, KeyCode::ArrowLeft | KeyCode::KeyA);
                    kit.turn(if back { -1 } else { 1 });
                }
                Action::Nothing
            }
            (Scene::Shop, _) if self.fade.is_some() => Action::Nothing,
            (Scene::Shop, _) => match (&mut self.shop, key) {
                (Some(shop), KeyCode::Escape) => shop.back(&mut self.rewards),
                (Some(shop), KeyCode::Space | KeyCode::Enter) => shop.tap(&mut self.rewards),
                _ => Action::Nothing,
            },
            (Scene::Menu, KeyCode::Space | KeyCode::Enter) => Action::OpenLevels,
            (Scene::Select, KeyCode::Escape) => Action::OpenMenu,
            (Scene::Select, KeyCode::Space | KeyCode::Enter) => self.select.play(),
            (Scene::Select, KeyCode::ArrowLeft | KeyCode::KeyA) => Action::PreviousPage,
            (Scene::Select, KeyCode::ArrowRight | KeyCode::KeyD) => Action::NextPage,
            _ => Action::Nothing,
        };
        self.act(action)
    }

    fn draw(screens: &Screens, canvas: &mut Canvas) {
        if let Some(part) = screens.loading {
            return menu::draw_loading(canvas, part);
        }
        match screens.scene {
            Scene::Menu => screens.menu.draw(canvas),
            Scene::Select => screens.select.draw(canvas),
            Scene::Play => {
                if let Some(play) = screens.play {
                    play.draw(canvas);
                }
            }
            Scene::Kit => {
                if let Some(kit) = screens.kit {
                    kit.draw(canvas, screens.rewards);
                }
                if let Some(shop) = screens.shop {
                    shop.draw(canvas, screens.rewards);
                }
            }
            Scene::Shop => {
                if let (Some(kit), Some(shop)) = (screens.kit, screens.shop) {
                    if shop.arriving() {
                        kit.draw(canvas, screens.rewards);
                    }
                    shop.draw(canvas, screens.rewards);
                }
            }
        }
        if let Some(panel) = screens.panel {
            panel.draw(canvas);
        }
        if let Some(popup) = screens.popup {
            popup.draw(canvas);
        }
        screens.rewards.draw(canvas);
        if let Some(since) = screens.fade {
            canvas.fill([0.0; 3], 1.0 - ((since - screens.fade_time).abs() / screens.fade_time).min(1.0));
        }
        if let Some(fps) = screens.fps {
            let text = format!("FPS: {fps}");
            let half = canvas.assets.text_width("chatFont", &text) / 4.0;
            canvas.stick(2.0);
            canvas.text("chatFont", &text, 1.0 + half, 315.0, 0.5, render::PLAIN);
            canvas.stick(0.0);
        }
    }
}

/// Everything that can be drawn, apart from the assets it's drawn with.
struct Screens<'a> {
    menu: &'a Menu,
    select: &'a Select,
    play: Option<&'a Play>,
    kit: Option<&'a Kit>,
    shop: Option<&'a Shop>,
    panel: Option<&'a Panel>,
    popup: Option<&'a Popup>,
    fps: Option<u32>,
    rewards: &'a Rewards,
    scene: Scene,
    fade: Option<f32>,
    fade_time: f32,
    /// How much has been read, 0 to 1, while the pictures are read again.
    loading: Option<f32>,
}

/// Something different every time.
fn seed() -> u32 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |t| t.subsec_nanos() / 1000)
}

/// Opens a page in the player's own browser.
fn browse(address: &str) {
    let mut command = if cfg!(target_os = "windows") {
        let mut command = std::process::Command::new("rundll32");
        command.arg("url.dll,FileProtocolHandler");
        command
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open")
    } else {
        std::process::Command::new("xdg-open")
    };
    match command.arg(address).spawn() {
        // Waits for it elsewhere, so it doesn't linger as a dead process.
        Ok(mut child) => _ = std::thread::spawn(move || child.wait()),
        Err(e) => eprintln!("Couldn't open {address}: {e}"),
    }
}

struct View {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
}

struct App {
    game: Game,
    view: Option<View>,
    last: Instant,
    cursor: (f32, f32),
    keys: ModifiersState,
    error: Option<String>,
    /// What the window was last told to be.
    shown: Shown,
    wayland: bool,
    /// Time that Smooth Fix has left out so far.
    owed: f32,
}

/// The ways the window can be on the screen.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Windowed,
    /// The screen belongs to the game alone, where the system allows it.
    Fullscreen,
    Borderless,
    /// Without a border too, but one pixel narrower than the screen, so the
    /// system treats it like any other window. Measured in the original.
    Fixed,
}

impl Mode {
    fn wanted(options: &Options) -> Self {
        let on = |option| options.on(option);
        match (on(Opt::Fullscreen), on(Opt::Borderless), on(Opt::BorderlessFix)) {
            (false, ..) => Self::Windowed,
            (true, false, _) => Self::Fullscreen,
            (true, true, false) => Self::Borderless,
            (true, true, true) => Self::Fixed,
        }
    }

    /// Wayland lets no window choose its place or take over the screen, so
    /// all three fill the screen the same way there.
    fn apply(self, window: &Window, wayland: bool) {
        let monitor = window.current_monitor().or_else(|| window.primary_monitor());
        if let (Self::Fixed, false, Some(monitor)) = (self, wayland, &monitor) {
            let size = monitor.size();
            window.set_fullscreen(None);
            window.set_decorations(false);
            window.set_outer_position(monitor.position());
            _ = window.request_inner_size(PhysicalSize::new(size.width - 1, size.height));
            return;
        }
        window.set_decorations(true);
        // On Windows, a window that has the screen to itself can no longer be
        // drawn to, which closed the game. Filling the screen looks the same.
        let alone = self == Self::Fullscreen && !wayland && !cfg!(target_os = "windows");
        let alone = monitor.filter(|_| alone).and_then(|monitor| {
            let rate = monitor.refresh_rate_millihertz();
            let modes = monitor.video_modes().filter(|m| m.size() == monitor.size());
            modes.max_by_key(|m| (Some(m.refresh_rate_millihertz()) == rate, m.bit_depth()))
        });
        window.set_fullscreen(match alone {
            _ if self == Self::Windowed => None,
            Some(mode) => Some(Fullscreen::Exclusive(mode)),
            None => Some(Fullscreen::Borderless(None)),
        });
    }
}

/// The settings the window follows.
#[derive(Clone, Copy, PartialEq)]
struct Shown {
    mode: Mode,
    vsync: bool,
    size: (u32, u32),
    cursor: bool,
    locked: bool,
}

impl Shown {
    fn wanted(game: &Game) -> Self {
        let on = |option| game.profile.options.on(option);
        let locked = game.playing() && on(Opt::LockCursor);
        Self {
            mode: Mode::wanted(&game.profile.options),
            vsync: on(Opt::VSync),
            size: game.profile.window,
            cursor: !game.playing() || (on(Opt::ShowCursor) && !locked),
            locked,
        }
    }

    fn pace(self) -> wgpu::PresentMode {
        if self.vsync { wgpu::PresentMode::AutoVsync } else { wgpu::PresentMode::AutoNoVsync }
    }
}

/// Rounds a time to whole steps, and tells how much was left out.
fn whole_steps(time: f32, step: f32) -> (f32, f32) {
    let whole = (time / step).round() * step;
    (whole, time - whole)
}

impl App {
    /// Changes whatever about the window no longer matches the settings.
    fn follow_settings(&mut self) {
        let (Some(view), new) = (&mut self.view, Shown::wanted(&self.game)) else { return };
        let old = std::mem::replace(&mut self.shown, new);
        if new == old {
            return;
        }
        if new.mode != old.mode {
            new.mode.apply(&view.window, self.wayland);
        }
        if new.mode == Mode::Windowed && (new.size, new.mode) != (old.size, old.mode) {
            _ = view.window.request_inner_size(LogicalSize::new(new.size.0, new.size.1));
        }
        if new.vsync != old.vsync {
            view.config.present_mode = new.pace();
            view.surface.configure(&view.renderer.device, &view.config);
        }
        view.window.set_cursor_visible(new.cursor);
        if new.locked != old.locked {
            // Not every system can do both, or either.
            let grab = if new.locked {
                view.window
                    .set_cursor_grab(CursorGrabMode::Confined)
                    .or_else(|_| view.window.set_cursor_grab(CursorGrabMode::Locked))
            } else {
                view.window.set_cursor_grab(CursorGrabMode::None)
            };
            if let Err(e) = grab {
                eprintln!("Couldn't hold the cursor: {e}");
            }
        }
    }

    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<View, String> {
        let attributes = Window::default_attributes()
            .with_title("Tangent")
            .with_inner_size(LogicalSize::new(self.shown.size.0, self.shown.size.1));
        let window = event_loop.create_window(attributes).map_err(|e| e.to_string())?;
        let window = Arc::new(window);
        if self.shown.mode != Mode::Windowed {
            self.shown.mode.apply(&window, self.wayland);
        }
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle(
            Box::new(event_loop.owned_display_handle()),
        ));
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        let (renderer, adapter) = Renderer::new(&instance, Some(&surface))?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("The graphics card can't draw to this window.")?;
        config.format = renderer.format;
        config.present_mode = self.shown.pace();
        surface.configure(&renderer.device, &config);
        self.game.resize(config.width as f32 / config.height as f32);
        self.last = Instant::now();
        Ok(View { window, surface, config, renderer })
    }

    /// With Smooth Fix, time moves in whole pictures of the screen. What that
    /// is off by is kept for later, so the music stays in step.
    fn even_out(&mut self, dt: f32) -> f32 {
        let on = |option| self.game.profile.options.on(option);
        let monitor = self.view.as_ref().and_then(|v| v.window.current_monitor());
        let rate = monitor.and_then(|m| m.refresh_rate_millihertz()).unwrap_or(0);
        if !on(Opt::SmoothFix) || !on(Opt::VSync) || rate == 0 {
            self.owed = 0.0;
            return dt;
        }
        let (even, owed) = whole_steps(dt + self.owed, 1000.0 / rate as f32);
        self.owed = owed;
        even
    }

    fn redraw(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.1);
        self.last = now;
        if self.game.loading.is_some() {
            self.follow_settings();
            if self.game.load_more() && let Some(view) = &mut self.view {
                view.renderer.forget();
            }
        } else {
            let dt = self.even_out(dt);
            self.game.update(dt);
            self.follow_settings();
        }
        let Some(view) = &mut self.view else { return };

        use wgpu::CurrentSurfaceTexture::*;
        let frame = match view.surface.get_current_texture() {
            Success(frame) | Suboptimal(frame) => frame,
            Outdated | Lost => {
                view.surface.configure(&view.renderer.device, &view.config);
                return;
            }
            _ => return,
        };
        let target = frame.texture.create_view(&Default::default());
        let size = self.game.view();
        let Game {
            assets, menu, select, play, kit, shop, panel, popup, rewards, scene, fade, fade_time, profile, fps,
            loading, ..
        } = &mut self.game;
        let screens = Screens {
            menu,
            select,
            play: play.as_ref(),
            kit: kit.as_ref(),
            shop: shop.as_ref(),
            panel: panel.as_ref(),
            popup: popup.as_ref(),
            fps: profile.options.on(Opt::ShowFps).then_some(*fps),
            rewards,
            scene: *scene,
            fade: fade.map(|f| f.1),
            fade_time: *fade_time,
            loading: loading.as_ref().map(|l| l.done as f32 / Loading::PARTS as f32),
        };
        view.renderer.draw(&target, assets, size, |canvas| {
            Game::draw(&screens, canvas)
        });
        view.window.pre_present_notify();
        view.renderer.queue.present(frame);
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.view.is_none() {
            match self.open(event_loop) {
                Ok(view) => self.view = Some(view),
                Err(e) => {
                    self.error = Some(e);
                    event_loop.exit();
                }
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let mut quit = false;
        match event {
            WindowEvent::CloseRequested => quit = true,
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                if let Some(view) = &mut self.view {
                    (view.config.width, view.config.height) = (size.width, size.height);
                    view.surface.configure(&view.renderer.device, &view.config);
                    self.game.resize(size.width as f32 / size.height as f32);
                }
            }
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(view) = &self.view {
                    let height = self.game.view().1;
                    let unit = height / view.config.height as f32;
                    self.cursor = (position.x as f32 * unit, height - position.y as f32 * unit);
                    self.game.pointer(self.cursor.0, self.cursor.1);
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let (x, y) = self.cursor;
                quit = self.game.click(state == ElementState::Pressed, x, y);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let by = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y * 30.0,
                    MouseScrollDelta::PixelDelta(at) => at.y as f32 / 2.0,
                };
                if let (Some(panel), None) = (&mut self.game.panel, &self.game.popup) {
                    panel.scroll(-by);
                }
            }
            WindowEvent::ModifiersChanged(keys) => self.keys = keys.state(),
            WindowEvent::KeyboardInput { event, .. }
                if !event.repeat || self.game.typing() =>
            {
                let down = event.state == ElementState::Pressed;
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::F11) if down => {
                        self.game.profile.options.flip(Opt::Fullscreen);
                        self.game.with_panel(|panel, profile| panel.follow(profile));
                        self.game.profile.save();
                    }
                    PhysicalKey::Code(key) => {
                        let text = event.text.as_deref();
                        quit = self.game.key(key, text, self.keys.control_key(), down);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        if quit {
            event_loop.exit();
        }
    }

    /// Called however the game closes.
    fn exiting(&mut self, _: &ActiveEventLoop) {
        if self.view.is_some() {
            self.game.save();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(view) = &self.view else { return };
        // Waiting for the screen normally sets the pace. Not every system does
        // that, so never draw much faster than the screen can show.
        let monitor = view.window.current_monitor();
        let rate = monitor.and_then(|m| m.refresh_rate_millihertz()).unwrap_or(240_000);
        let profile = &self.game.profile;
        let time = if profile.options.on(Opt::UnlockFps) {
            1.0 / profile.fps as f64
        } else {
            0.95 * 1000.0 / rate.max(1000) as f64
        };
        let size = view.window.current_monitor().map(|m| m.size()).filter(|s| s.width > 0);
        self.game.screen = size.map(|s| (s.width, s.height));
        let next = self.last + Duration::from_secs_f64(time);
        if Instant::now() >= next {
            view.window.request_redraw();
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(next));
        }
    }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let game = PathBuf::from(args.next().ok_or("Usage: tangent-game <Geometry Dash folder>")?);
    let dir = resources(&game).ok_or_else(|| {
        format!("{} doesn't contain Geometry Dash's Resources folder.", game.display())
    })?;
    let options: Vec<String> = args.map(|a| a.to_string_lossy().into_owned()).collect();
    // Describes a built-in level without opening the game.
    if let [flag, number] = &options[..]
        && flag == "--level"
    {
        let number = number.parse().map_err(|_| "Usage: --level <number>")?;
        let level = level::Level::load(&dir, number)?;
        let end = level.objects.last().map_or(0.0, |o| o.x);
        let fades = level.objects.iter().filter(|o| o.color.is_some()).count();
        println!("{} objects, last at x = {end}, {fades} colour changes", level.objects.len());
        println!("background {:?}, ground {:?}", level.background, level.ground);
        return Ok(());
    }
    let assets = Loading::new(dir, Profile::load().quality).all()?;
    if options.first().is_some_and(|o| o == "--shot") {
        return shot::take(assets, &options[1..]);
    }

    let audio = Audio::open().map_err(|e| eprintln!("Playing without sound: {e}")).ok();
    let mut game = Game::new(assets, seed(), audio);
    game.menu_music();
    let mut app = App {
        shown: Shown::wanted(&game),
        game,
        view: None,
        last: Instant::now(),
        cursor: (0.0, 0.0),
        keys: ModifiersState::empty(),
        error: None,
        wayland: false,
        owed: 0.0,
    };
    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    #[cfg(target_os = "linux")]
    {
        app.wayland = winit::platform::wayland::EventLoopExtWayland::is_wayland(&event_loop);
    }
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    app.error.map_or(Ok(()), Err)
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
