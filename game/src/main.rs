#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod audio;
mod level;
mod menu;
mod particles;
mod physics;
mod play;
mod render;
mod runner;
mod scenery;
mod select;
mod shot;
mod ui;

use assets::Assets;
use audio::Audio;
use menu::Menu;
use play::Play;
use render::{Canvas, HEIGHT, Renderer};
use runner::Runner;
use select::Select;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use ui::Action;
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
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
        "GJ_GameSheetGlow", "icons/player_01", "icons/ship_01"] {
        assets.load_sheet(sheet)?;
    }
    for image in [
        "game_bg_01_001",
        "groundSquare_01_001",
        "square02b_001",
        "GJ_progressBar_001",
        "smallDot",
    ] {
        assets.load_image(image)?;
    }
    assets.load_image_hd("GJ_gradientBG")?;
    assets.load_font("bigFont")?;
    assets.load_font("goldFont")?;
    Ok(assets)
}

#[derive(Clone, Copy, PartialEq)]
enum Scene {
    Menu,
    Select,
    Play,
}

struct Game {
    assets: Assets,
    menu: Menu,
    select: Select,
    play: Option<Play>,
    audio: Option<Audio>,
    scene: Scene,
    /// The scene being faded to, and seconds since the fade began.
    fade: Option<(Scene, f32)>,
    /// The window's width over its height.
    shape: f32,
}

impl Game {
    fn new(assets: Assets, seed: u32, audio: Option<Audio>) -> Self {
        let runner = Runner::new(assets.dir(), seed);
        let shape = 16.0 / 9.0;
        let width = HEIGHT * shape;
        let mut menu = Menu::new(width, Some(runner));
        menu.time = (seed % 8) as f32 * 5.0;
        Self {
            assets,
            menu,
            select: Select::new(width, 0),
            play: None,
            audio,
            scene: Scene::Menu,
            fade: None,
            shape,
        }
    }

    fn resize(&mut self, shape: f32) {
        self.shape = shape;
        self.menu.resize(HEIGHT * shape);
        self.select.resize(HEIGHT * shape);
        if let Some(play) = &mut self.play {
            play.resize(shape);
        }
    }

    /// The size of the view on the current screen, in units.
    fn view(&self) -> (f32, f32) {
        match &self.play {
            Some(play) if self.scene == Scene::Play => play.view(),
            _ => (HEIGHT * self.shape, HEIGHT),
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
        match self.scene {
            Scene::Menu => {
                self.menu.update(dt, HEIGHT * self.shape);
                if let Some(runner) = &mut self.menu.runner {
                    runner.load(&mut self.assets);
                }
            }
            Scene::Select => self.select.update(dt),
            Scene::Play => {
                if let Some(play) = &mut self.play {
                    play.update(&self.assets, dt, self.audio.as_mut());
                }
            }
        }
    }

    /// Switches scenes while the screen is black.
    fn enter(&mut self, scene: Scene) {
        if scene == Scene::Play {
            match Play::new(&self.assets, self.shape, self.audio.is_some()) {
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
        } else if let Some(play) = self.play.take() {
            self.select.progress = play.progress;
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

    /// Jumps, or lets go. Returns false while a menu is in the way.
    fn jump(&mut self, down: bool) -> bool {
        match &mut self.play {
            Some(play) if self.scene == Scene::Play && !play.in_menu() => {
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
        }
        false
    }

    fn pointer(&mut self, x: f32, y: f32) {
        match self.scene {
            Scene::Menu => self.menu.buttons.drag(&self.assets, x, y),
            Scene::Select => self.select.pointer(&self.assets, x, y, HEIGHT * self.shape),
            Scene::Play => {
                if let Some(play) = &mut self.play {
                    play.buttons.drag(&self.assets, x, y);
                }
            }
        }
    }

    fn click(&mut self, down: bool, x: f32, y: f32) -> bool {
        if self.jump(down) {
            return false;
        }
        let action = match (self.scene, down) {
            (_, true) if self.fade.is_some() => Action::Nothing,
            (Scene::Menu, true) => {
                self.menu.buttons.press(&self.assets, x, y);
                Action::Nothing
            }
            (Scene::Select, true) => {
                self.select.press(&self.assets, x, y);
                Action::Nothing
            }
            (Scene::Menu, false) => self.menu.buttons.release(),
            (Scene::Select, false) => self.select.release(),
            (Scene::Play, _) => match &mut self.play {
                Some(play) if down => {
                    play.buttons.press(&self.assets, x, y);
                    Action::Nothing
                }
                Some(play) => play.buttons.release(),
                None => Action::Nothing,
            },
        };
        self.act(action)
    }

    fn key(&mut self, key: KeyCode, down: bool) -> bool {
        if matches!(key, KeyCode::Space | KeyCode::ArrowUp | KeyCode::KeyW) && self.jump(down) {
            return false;
        }
        if !down {
            return false;
        }
        if let (Scene::Play, Some(play)) = (self.scene, &mut self.play) {
            let action = match key {
                KeyCode::Escape if play.in_menu() && !play.paused() => Action::OpenLevels,
                KeyCode::Escape => {
                    play.set_paused(!play.paused(), self.audio.as_mut());
                    Action::Nothing
                }
                KeyCode::Space | KeyCode::Enter if play.paused() => Action::Resume,
                KeyCode::Space | KeyCode::Enter if play.in_menu() => Action::Retry,
                _ => Action::Nothing,
            };
            return self.act(action);
        }
        let action = match (self.scene, key) {
            (Scene::Menu, KeyCode::Escape) => Action::Quit,
            (Scene::Menu, KeyCode::Space | KeyCode::Enter) => Action::OpenLevels,
            (Scene::Select, KeyCode::Escape) => Action::OpenMenu,
            (Scene::Select, KeyCode::Space | KeyCode::Enter) if self.select.page() == 0 => {
                Action::PlayLevel
            }
            (Scene::Select, KeyCode::ArrowLeft | KeyCode::KeyA) => Action::PreviousPage,
            (Scene::Select, KeyCode::ArrowRight | KeyCode::KeyD) => Action::NextPage,
            _ => Action::Nothing,
        };
        self.act(action)
    }

    fn draw(
        menu: &Menu,
        select: &Select,
        play: Option<&Play>,
        scene: Scene,
        fade: Option<f32>,
        canvas: &mut Canvas,
    ) {
        match scene {
            Scene::Menu => menu.draw(canvas),
            Scene::Select => select.draw(canvas),
            Scene::Play => {
                if let Some(play) = play {
                    play.draw(canvas);
                }
            }
        }
        if let Some(since) = fade {
            canvas.fill([0.0; 3], 1.0 - ((since - FADE).abs() / FADE).min(1.0));
        }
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
        let Game { assets, menu, select, play, scene, fade, .. } = &mut self.game;
        view.renderer.draw(&target, assets, size, |canvas| {
            Game::draw(menu, select, play.as_ref(), *scene, fade.map(|f| f.1), canvas)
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
            WindowEvent::KeyboardInput { event, .. }
                if !event.repeat =>
            {
                let down = event.state == ElementState::Pressed;
                match (event.physical_key, &self.view) {
                    (PhysicalKey::Code(KeyCode::F11), Some(view)) if down => {
                        let full = view.window.fullscreen().is_none();
                        view.window
                            .set_fullscreen(full.then_some(Fullscreen::Borderless(None)));
                    }
                    (PhysicalKey::Code(key), _) => quit = self.game.key(key, down),
                    _ => {}
                }
            }
            _ => {}
        }
        if quit {
            event_loop.exit();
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
