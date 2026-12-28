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
mod shot;
mod ui;

use assets::Assets;
use audio::Audio;
use kit::Kit;
use menu::Menu;
use play::{LEVELS, Play};
use profile::Profile;
use render::{Canvas, Renderer, view};
use rewards::{Item, Rewards};
use runner::Runner;
use select::Select;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use ui::{Action, Popup};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, ModifiersState, PhysicalKey},
    window::{Fullscreen, Window, WindowId},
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

fn load(dir: PathBuf) -> Result<Assets, String> {
    let mut assets = Assets::new(dir);
    // Texture 0 is the renderer's own white pixel.
    assets.reserve_white();
    for sheet in ["GJ_LaunchSheet", "GJ_GameSheet02", "GJ_GameSheet03", "GJ_GameSheet04", "GJ_GameSheet",
        "GJ_GameSheetGlow", "GJ_ShopSheet"] {
        assets.load_sheet(sheet)?;
    }
    for image in [
        "game_bg_01_001",
        "groundSquare_01_001",
        "square02b_001",
        "GJ_progressBar_001",
        "smallDot",
        "square01_001",
        "square04_001",
        "GJ_square01",
        "GJ_square05",
        "GJ_button_01",
        "GJ_button_04",
        "slidergroove",
        "sliderBar",
        "sliderthumb",
        "sliderthumbsel",
    ] {
        assets.load_image(image)?;
    }
    assets.load_image_hd("GJ_gradientBG")?;
    assets.load_image_low("square")?;
    assets.load_font("bigFont")?;
    assets.load_font("goldFont")?;
    assets.load_font("chatFont")?;
    assets.load_poses()?;
    Ok(assets)
}

#[derive(Clone, Copy, PartialEq)]
enum Scene {
    Menu,
    Select,
    Play,
    Kit,
}

struct Game {
    assets: Assets,
    menu: Menu,
    select: Select,
    play: Option<Play>,
    kit: Option<Kit>,
    profile: Profile,
    rewards: Rewards,
    /// A message in front of everything.
    popup: Option<Popup>,
    pointer: (f32, f32),
    audio: Option<Audio>,
    scene: Scene,
    /// The scene being faded to, and seconds since the fade began.
    fade: Option<(Scene, f32)>,
    /// The window's width over its height.
    shape: f32,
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
        menu.time = (seed % 8) as f32 * 5.0;
        Self {
            assets,
            menu,
            select: Select::new(size, 0),
            play: None,
            kit: None,
            popup: (!profile.accepted).then(|| Popup::notice(size)),
            profile,
            rewards,
            pointer: (0.0, 0.0),
            audio,
            scene: Scene::Menu,
            fade: None,
            shape,
        }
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
            let (next, middle, over) = (*next, *since >= FADE, *since >= FADE * 2.0);
            if middle && self.scene != next {
                self.enter(next);
            }
            if over {
                self.fade = None;
            }
        }
        if let Some(popup) = &mut self.popup {
            popup.update(dt);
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
        if let Some(kit) = self.kit.take() {
            self.profile = kit.profile;
        }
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
        self.scene = scene;
    }

    fn menu_music(&mut self) {
        if let Some(audio) = &mut self.audio
            && let Err(e) = audio.menu_music(self.assets.dir())
        {
            eprintln!("Playing without music: {e}");
        }
    }

    fn typing(&self) -> bool {
        self.kit.as_ref().is_some_and(Kit::typing)
    }

    /// Jumps, or lets go. Returns false while a menu is in the way.
    fn jump(&mut self, down: bool) -> bool {
        match &mut self.play {
            Some(play)
                if self.scene == Scene::Play && !play.in_menu() && self.popup.is_none() =>
            {
                play.press(down);
                true
            }
            _ => false,
        }
    }

    /// Returns true when the game should close.
    fn act(&mut self, action: Action) -> bool {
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
            Action::OpenKit => go(Scene::Kit),
            Action::SaveProfile => {
                if let Some(kit) = &self.kit {
                    self.profile = kit.profile.clone();
                    self.profile.save();
                }
            }
            Action::OpenLevels => go(Scene::Select),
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
        match self.scene {
            Scene::Kit => {
                if let Some(kit) = &mut self.kit {
                    kit.buttons.drag(&self.assets, x, y);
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
        if let Some(popup) = &mut self.popup {
            if down {
                popup.buttons.press(&self.assets, x, y);
                return false;
            }
            let action = popup.buttons.release();
            return self.act(action);
        }
        if self.jump(down) {
            return false;
        }
        let action = match (self.scene, down) {
            (_, true) if self.fade.is_some() => Action::Nothing,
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
            }
        }
        if let Some(popup) = screens.popup {
            popup.draw(canvas);
        }
        screens.rewards.draw(canvas);
        if let Some(since) = screens.fade {
            canvas.fill([0.0; 3], 1.0 - ((since - FADE).abs() / FADE).min(1.0));
        }
    }
}

/// Everything that can be drawn, apart from the assets it's drawn with.
struct Screens<'a> {
    menu: &'a Menu,
    select: &'a Select,
    play: Option<&'a Play>,
    kit: Option<&'a Kit>,
    popup: Option<&'a Popup>,
    rewards: &'a Rewards,
    scene: Scene,
    fade: Option<f32>,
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
}

impl App {
    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<View, String> {
        let attributes = Window::default_attributes()
            .with_title("Tangent")
            .with_inner_size(LogicalSize::new(1280.0, 720.0));
        let window = event_loop.create_window(attributes).map_err(|e| e.to_string())?;
        let window = Arc::new(window);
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
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&renderer.device, &config);
        self.game.resize(config.width as f32 / config.height as f32);
        self.last = Instant::now();
        Ok(View { window, surface, config, renderer })
    }

    fn redraw(&mut self) {
        let Some(view) = &mut self.view else { return };
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.1);
        self.last = now;
        self.game.update(dt);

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
        let Game { assets, menu, select, play, kit, popup, rewards, scene, fade, .. } = &mut self.game;
        let screens = Screens {
            menu,
            select,
            play: play.as_ref(),
            kit: kit.as_ref(),
            popup: popup.as_ref(),
            rewards,
            scene: *scene,
            fade: fade.map(|f| f.1),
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
            WindowEvent::ModifiersChanged(keys) => self.keys = keys.state(),
            WindowEvent::KeyboardInput { event, .. }
                if !event.repeat || self.game.typing() =>
            {
                let down = event.state == ElementState::Pressed;
                match (event.physical_key, &self.view) {
                    (PhysicalKey::Code(KeyCode::F11), Some(view)) if down => {
                        let full = view.window.fullscreen().is_none();
                        view.window
                            .set_fullscreen(full.then_some(Fullscreen::Borderless(None)));
                    }
                    (PhysicalKey::Code(key), _) => {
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
        let next = self.last + Duration::from_secs_f64(0.95 * 1000.0 / rate.max(1000) as f64);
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
    let assets = load(dir)?;
    if options.first().is_some_and(|o| o == "--shot") {
        return shot::take(assets, &options[1..]);
    }

    let audio = Audio::open().map_err(|e| eprintln!("Playing without sound: {e}")).ok();
    let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |t| t.subsec_nanos() / 1000);
    let mut game = Game::new(assets, seed, audio);
    game.menu_music();
    let mut app = App {
        game,
        view: None,
        last: Instant::now(),
        cursor: (0.0, 0.0),
        keys: ModifiersState::empty(),
        error: None,
    };
    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    app.error.map_or(Ok(()), Err)
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
