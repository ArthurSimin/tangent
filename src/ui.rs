//! The launcher's screens, laid out like the original's main menu and popups.

use crate::{
    art::{self, Art, Picture},
    install::{self, Install},
};
use gpui::{
    AnyElement, BoxShadow, Context, Decorations, Div, ElementId, FocusHandle, FontWeight, KeyDownEvent,
    MouseButton, MouseUpEvent, ObjectFit, PathPromptOptions, Rgba, Role, SharedString, Stateful, Window, div,
    img, linear_color_stop, linear_gradient, point, prelude::*, px, rgb, rgba,
};
use std::time::Instant;

pub const WIDTH: f32 = 860.0;
pub const HEIGHT: f32 = 560.0;
/// Window pixels per layout unit: like the game, the launcher is 320 units tall.
const UNIT: f32 = HEIGHT / 320.0;
const WIDE: f32 = WIDTH / UNIT;

/// The window's own outline, like an icon's: white around black. The corners have to stay small enough to
/// hide the square ones of what's inside.
const WHITE_LINE: f32 = 3.0;
const BLACK_LINE: f32 = 6.0;
const CORNER: f32 = 19.0;
/// Only Linux needs it, where the launcher has no title bar.
pub const FRAME: f32 = if cfg!(target_os = "linux") { WHITE_LINE + BLACK_LINE } else { 0.0 };

/// How far the ground reaches up, and the speeds of the original's main menu.
const GROUND: f32 = 90.0;
const GROUND_SPEED: f32 = 311.58;
const BACKGROUND_SPEED: f32 = GROUND_SPEED / 10.0;
const GROUND_TILE: f32 = 128.0;
const BACKGROUND_TILE: f32 = WIDE + 40.0;
const BLUE: [f32; 3] = [0.0, 0.4, 1.0];
const GROUND_BLUE: [f32; 3] = [0.0, 0.32, 0.8];

/// A held button grows to this size, bouncing.
const HELD: f32 = 1.26;
const HELD_TIME: f32 = 0.3;

const WHITE: u32 = 0xffffff;
const GOLD: u32 = 0xffd23c;

enum Screen {
    Setup,
    Home(Install),
}

pub struct Launcher {
    screen: Screen,
    found: Vec<Install>,
    selected: Option<usize>,
    error: Option<SharedString>,
    picking: bool,
    title: Option<Picture>,
    /// The pictures of the chosen installation. Without them, plain shapes
    /// take their place.
    art: Option<Art>,
    /// The folder and scale `art` was last read for.
    art_for: Option<(std::path::PathBuf, f32)>,
    /// The button held down, and since when.
    held: Option<(ElementId, Instant)>,
    /// Seconds the scenery has moved.
    time: f32,
    drawn: Instant,
    focus: FocusHandle,
}

impl Launcher {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Keys only arrive when something has focus.
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut this = Self {
            screen: Screen::Setup,
            found: Vec::new(),
            selected: None,
            error: None,
            picking: false,
            title: None,
            art: None,
            art_for: None,
            held: None,
            time: 0.0,
            drawn: Instant::now(),
            focus,
        };
        if let Some(path) = install::config_file().and_then(|f| install::load(&f)) {
            match Install::open(&path) {
                Ok(install) => {
                    this.screen = Screen::Home(install);
                    return this;
                }
                Err(e) => this.error = Some(format!("Your saved folder stopped working. {e}").into()),
            }
        }
        this.scan();
        this
    }

    fn scan(&mut self) {
        self.found = install::detect();
        self.selected = (!self.found.is_empty()).then_some(0);
    }

    fn select(&mut self, install: Install) {
        let index = self.found.iter().position(|f| f.path == install.path);
        self.selected = Some(index.unwrap_or_else(|| {
            self.found.insert(0, install);
            0
        }));
        self.error = None;
    }

    fn browse(&mut self, cx: &mut Context<Self>) {
        if self.picking {
            return;
        }
        self.picking = true;
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Select Geometry Dash folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let answer = answer.await;
            this.update(cx, |this, cx| {
                this.picking = false;
                match answer {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.first() {
                            match Install::open(path) {
                                Ok(install) => this.select(install),
                                Err(e) => this.error = Some(e.into()),
                            }
                        }
                    }
                    Ok(Err(e)) => {
                        this.error = Some(format!("Couldn't open the folder picker: {e}").into())
                    }
                    Ok(Ok(None)) | Err(_) => {} // cancelled
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.selected.and_then(|i| self.found.get(i)).map(|i| &i.path) else {
            return;
        };
        // Check again: the folder may have changed since it was listed.
        let result = Install::open(path).and_then(|install| {
            let file = install::config_file().ok_or("Couldn't find your settings folder.")?;
            install::save(&file, &install.path)
                .map_err(|e| format!("Couldn't save your choice: {e}"))?;
            Ok(install)
        });
        match result {
            Ok(install) => {
                self.error = None;
                self.screen = Screen::Home(install);
            }
            Err(e) => self.error = Some(e.into()),
        }
        cx.notify();
    }

    fn play(&mut self, cx: &mut Context<Self>) {
        let Screen::Home(install) = &self.screen else { return };
        self.error = install::start_game(&install.path).err().map(Into::into);
        cx.notify();
    }

    fn change_folder(&mut self, cx: &mut Context<Self>) {
        let Screen::Home(current) = std::mem::replace(&mut self.screen, Screen::Setup) else {
            return;
        };
        self.scan();
        self.select(current);
        cx.notify();
    }

    /// Reads the pictures again when the folder or the screen's scale changes.
    fn load_art(&mut self, scale: f32) {
        let install = match &self.screen {
            Screen::Home(install) => Some(install),
            Screen::Setup => self.selected.and_then(|i| self.found.get(i)),
        };
        let wanted = install.map(|i| (i.resources.clone(), scale));
        if self.title.is_none() || self.art_for.as_ref().map(|a| a.1) != wanted.as_ref().map(|w| w.1) {
            self.title = art::title(292.0, scale);
        }
        if wanted == self.art_for {
            return;
        }
        self.art = wanted.as_ref().and_then(|(resources, scale)| {
            Art::load(resources, *scale).inspect_err(|e| eprintln!("{e}")).ok()
        });
        self.art_for = wanted;
    }

    fn sprite(&self, name: &str) -> Option<Picture> {
        self.art.as_ref()?.sprite(name)
    }

    /// A line of text in one of the game's fonts, `size` as in the game.
    fn text(&self, font: &str, text: &str, size: f32, most: f32) -> AnyElement {
        if let Some(picture) = self.art.as_ref().and_then(|a| a.text(font, text, size, most)) {
            return show(&picture, 1.0).into_any_element();
        }
        let (height, color) = match font {
            "bigFont" => (32.0, WHITE),
            "goldFont" => (28.0, GOLD),
            _ => (19.0, WHITE),
        };
        div()
            .flex_none()
            .max_w(units(most))
            .truncate()
            .text_size(units(height * size))
            .text_color(rgb(color))
            .when(font != "chatFont", |s| s.font_weight(FontWeight::BLACK))
            .child(text.to_owned())
            .into_any_element()
    }

    /// Longer text in the plain font, over several centred lines.
    fn note(&self, text: &str, size: f32, most: f32) -> Div {
        const LETTER: f32 = 9.6;
        let letters = (most / (LETTER * size)) as usize;
        let mut lines = vec![String::new()];
        for word in text.split_whitespace() {
            let line = lines.last_mut().unwrap();
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > letters {
                lines.push(word.to_owned());
            } else {
                if !line.is_empty() {
                    line.push(' ');
                }
                line.push_str(word);
            }
        }
        let lines = lines.iter().map(|l| self.text("chatFont", l, size, most));
        div().flex().flex_col().items_center().children(lines)
    }

    /// Something to press that swells while it's held and snaps back after.
    fn button(
        &self,
        id: &'static str,
        label: &'static str,
        (width, height): (f32, f32),
        face: impl Fn(f32) -> AnyElement,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let size = match &self.held {
            Some((held, since)) if *held == ElementId::from(id) => {
                1.0 + (HELD - 1.0) * bounce_out(since.elapsed().as_secs_f32() / HELD_TIME)
            }
            _ => 1.0,
        };
        let hold = cx.listener(move |this, _, _, cx| {
            this.held = Some((id.into(), Instant::now()));
            cx.notify();
        });
        focusable(id)
            .role(Role::Button)
            .aria_label(label)
            .relative()
            .flex_none()
            .w(units(width))
            .h(units(height))
            .on_mouse_down(MouseButton::Left, hold)
            .child(
                div()
                    .absolute()
                    .left(units(width * (1.0 - size) / 2.0))
                    .top(units(height * (1.0 - size) / 2.0))
                    .w(units(width * size))
                    .h(units(height * size))
                    .child(face(size)),
            )
    }

    /// A green button with words on it.
    fn wide_button(
        &self,
        id: &'static str,
        label: &'static str,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        const HEIGHT: f32 = 30.0;
        // The font leaves more room above its letters than below.
        const RAISE: f32 = 1.5;
        let art = self.art.as_ref();
        let back = art.and_then(|a| a.panel("GJ_button_01", width, HEIGHT));
        let words = art.and_then(|a| a.text("goldFont", label, 0.7, width - 16.0));
        let face = |size: f32| match (&back, &words) {
            (Some(back), Some(words)) => middle()
                .relative()
                .child(div().absolute().top_0().left_0().child(show(back, size)))
                .child(show(words, size).relative().top(units(-RAISE * size)))
                .into_any_element(),
            _ => middle()
                .rounded(units(6.0))
                .border_color(rgb(0x000000))
                .border_3()
                .shadow(outline())
                .bg(rgb(0x7ade2d))
                .text_size(units(14.0 * size))
                .text_color(rgb(WHITE))
                .font_weight(FontWeight::BLACK)
                .child(label)
                .into_any_element(),
        };
        self.button(id, label, (width, HEIGHT), face, cx)
    }

    /// A round button from a sprite, or a green circle with a sign.
    fn sprite_button(
        &self,
        id: &'static str,
        label: &'static str,
        name: &str,
        (side, sign): (f32, &'static str),
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let picture = self.sprite(name);
        let (width, height) = picture.as_ref().map_or((side, side), |p| (p.width, p.height));
        let face = |size: f32| match &picture {
            Some(picture) => show(picture, size).into_any_element(),
            None => middle()
                .rounded_full()
                .border_4()
                .border_color(rgb(0x000000))
                .bg(rgb(0x7ade2d))
                .text_size(units(side * 0.5 * size))
                .text_color(rgb(GOLD))
                .child(sign)
                .into_any_element(),
        };
        self.button(id, label, (width, height), face, cx)
    }

    fn scenery(&self) -> Div {
        let tiles = |name: &str, size: f32, color: [f32; 3], moved: f32, top: f32| {
            let picture = self.art.as_ref().and_then(|a| a.tile(name, size, color));
            let first = -(moved % size);
            let count = (WIDE / size).ceil() as usize + 1;
            picture.into_iter().flat_map(move |p| {
                (0..count).map(move |i| {
                    // Each tile reaches a little under the next, so no gap shows.
                    let left = units(first + i as f32 * size);
                    show(&p, 1.0).w(units(size + 0.6)).absolute().top(units(top)).left(left)
                })
            })
        };
        let top = 320.0 - GROUND;
        let (behind, below) = (self.time * BACKGROUND_SPEED, self.time * GROUND_SPEED);
        let shade = |angle: f32| {
            let dark = linear_gradient(
                angle,
                linear_color_stop(rgba(0x00000070), 0.0),
                linear_color_stop(rgba(0x00000000), 1.0),
            );
            div().absolute().top(units(top)).h(units(GROUND)).w(units(90.0)).bg(dark)
        };
        let line = |angle: f32| {
            let light = linear_gradient(
                angle,
                linear_color_stop(rgba(0xffffff00), 0.0),
                linear_color_stop(rgba(0xffffffff), 1.0),
            );
            div().absolute().top(units(top - 0.5)).h(units(1.0)).w(units(WIDE / 2.0)).bg(light)
        };
        div()
            .absolute()
            .size_full()
            .bg(linear_gradient(
                180.0,
                linear_color_stop(rgb(0x003a94), 0.0),
                linear_color_stop(rgb(0x0066ff), 1.0),
            ))
            .children(tiles("game_bg_01_001", BACKGROUND_TILE, BLUE, behind, 320.0 - BACKGROUND_TILE))
            .child(div().absolute().top(units(top)).w_full().h(units(GROUND)).bg(rgb(0x0047b3)))
            .children(tiles("groundSquare_01_001", GROUND_TILE, GROUND_BLUE, below, top))
            .child(shade(90.0).left_0())
            .child(shade(270.0).right_0())
            .child(line(90.0).left_0())
            .child(line(270.0).right_0())
    }

    /// The question where the game is, in a popup like the game's own.
    fn setup(&self, cx: &mut Context<Self>) -> Div {
        const SIZE: (f32, f32) = (370.0, 236.0);
        const ROW: (f32, f32) = (330.0, 42.0);
        let intro = if self.found.is_empty() {
            "We couldn't find it in your Steam libraries. Choose the folder that contains GeometryDash.exe."
        } else {
            "We found this in your Steam libraries. Use it, or choose another folder."
        };
        let row = |(i, install): (usize, &Install)| {
            let chosen = self.selected == Some(i);
            let mark = match self.sprite(if chosen { "GJ_checkOn_001" } else { "GJ_checkOff_001" }) {
                Some(mark) => show(&mark, 0.75).into_any_element(),
                None => div()
                    .size(units(18.0))
                    .rounded(units(4.0))
                    .border_2()
                    .border_color(rgb(0x000000))
                    .bg(rgb(if chosen { 0x7ade2d } else { 0x777777 }))
                    .into_any_element(),
            };
            focusable(("install", i))
                .role(Role::RadioButton)
                .aria_label(install.path.display().to_string())
                .flex_none()
                .w(units(ROW.0))
                .h(units(ROW.1))
                .flex()
                .items_center()
                .gap(units(8.0))
                .rounded(units(6.0))
                .bg(rgba(0x00000050))
                .hover(|s| s.bg(rgba(0x00000070)))
                .child(middle().flex_none().w(units(36.0)).child(mark))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(units(2.0))
                        .child(self.text("bigFont", "Geometry Dash", 0.45, 270.0))
                        .child(self.path(install, 270.0)),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected = Some(i);
                    this.error = None;
                    cx.notify();
                }))
        };
        let browse = if self.picking { "Choosing..." } else { "Choose folder" };
        let back = self.art.as_ref().and_then(|a| a.panel("GJ_square01", SIZE.0, SIZE.1));
        middle().absolute().bg(rgba(0x00000096)).child(
            div()
                .relative()
                .w(units(SIZE.0))
                .h(units(SIZE.1))
                .map(|s| match back {
                    Some(back) => s.child(show(&back, 1.0).absolute()),
                    None => s
                        .rounded(units(8.0))
                        .border_3()
                        .border_color(rgb(0x000000))
                        .shadow(outline())
                        .bg(rgb(0x995533)),
                })
                .child(
                    div()
                        .absolute()
                        .size_full()
                        .py(units(14.0))
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(self.text("goldFont", "Where is Geometry Dash?", 0.8, 330.0))
                        .child(self.note(intro, 0.6, 320.0).mt(units(5.0)))
                        .when(self.found.is_empty() && self.error.is_none(), |s| {
                            s.children(self.title.as_ref().map(|t| show(t, 0.8).mt(units(24.0))))
                        })
                        .child(
                            div()
                                .id("installs")
                                .mt(units(8.0))
                                .flex()
                                .flex_col()
                                .gap(units(4.0))
                                .max_h(units(ROW.1 * 2.0 + 4.0))
                                .overflow_y_scroll()
                                .children(self.found.iter().enumerate().map(row)),
                        )
                        .children(self.error.as_ref().map(|e| self.warning(e, 330.0).mt(units(6.0))))
                        .child(div().flex_1())
                        .child(
                            div()
                                .flex()
                                .gap(units(14.0))
                                .child(
                                    self.wide_button("browse", browse, 130.0, cx)
                                        .on_click(cx.listener(|this, _, _, cx| this.browse(cx))),
                                )
                                .when(self.selected.is_some(), |s| {
                                    s.child(
                                        self.wide_button("continue", "Use this", 100.0, cx)
                                            .on_click(cx.listener(|this, _, _, cx| this.confirm(cx))),
                                    )
                                }),
                        ),
                ),
        )
    }

    fn home(&self, install: &Install, cx: &mut Context<Self>) -> Div {
        let build = install.steam_build.as_ref().map(|b| format!("Steam build {b}"));
        let geode = if install.has_geode { "Geode installed" } else { "no Geode" };
        let facts = format!("{}, {geode}", build.as_deref().unwrap_or("Unknown build"));
        div()
            .absolute()
            .size_full()
            .children(self.title.as_ref().map(|t| at((WIDE - t.width) / 2.0, 26.0).child(show(t, 1.0))))
            .child(
                middle().absolute().top(units(95.0)).h(units(125.0)).child(
                    self.sprite_button("play", "Play", "GJ_playBtn_001", (100.0, "▶"), cx)
                        .on_click(cx.listener(|this, _, _, cx| this.play(cx))),
                ),
            )
            .children(self.error.as_ref().map(|e| {
                div().absolute().top(units(188.0)).w_full().flex().justify_center().child(self.warning(e, 360.0))
            }))
            .child(
                at(0.0, 320.0 - GROUND)
                    .w_full()
                    .h(units(GROUND))
                    .px(units(24.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(units(3.0))
                            .child(self.text("bigFont", "Geometry Dash", 0.5, 300.0))
                            .child(self.path(install, 300.0))
                            .child(self.text("chatFont", &facts, 0.6, 300.0))
                            .child(self.text("chatFont", "The first thirteen levels are playable so far.", 0.6, 300.0)),
                    )
                    .child(
                        self.wide_button("change", "Change folder", 124.0, cx)
                            .on_click(cx.listener(|this, _, _, cx| this.change_folder(cx))),
                    ),
            )
    }

    /// Where an installation is; the middle of a long one is left out.
    fn path(&self, install: &Install, most: f32) -> AnyElement {
        self.text("chatFont", &shorten(&install.path.display().to_string(), 62), 0.6, most)
    }

    fn warning(&self, text: &str, most: f32) -> Div {
        div()
            .px(units(10.0))
            .py(units(4.0))
            .rounded(units(5.0))
            .border_1()
            .border_color(rgb(0xff5a5a))
            .bg(rgba(0x000000c0))
            .child(self.note(text, 0.6, most - 20.0))
    }
}

impl Render for Launcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.load_art(window.scale_factor() * UNIT);
        // The scenery rests while another window, such as the game, is in front.
        let now = Instant::now();
        if window.is_window_active() {
            self.time += (now - self.drawn).as_secs_f32().min(0.1);
            window.request_animation_frame();
        }
        self.drawn = now;
        let own_frame = matches!(window.window_decorations(), Decorations::Client { .. })
            && cfg!(target_os = "linux");
        let content = match &self.screen {
            Screen::Setup => self.setup(cx),
            Screen::Home(install) => self.home(install, cx),
        };
        let release = |this: &mut Self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>| {
            if this.held.take().is_some() {
                cx.notify();
            }
        };
        let inside = div()
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .overflow_hidden()
            .text_color(rgb(WHITE))
            .on_mouse_up(MouseButton::Left, cx.listener(release))
            .on_mouse_up_out(MouseButton::Left, cx.listener(release))
            .on_mouse_down(MouseButton::Left, move |_, window, _| {
                if own_frame {
                    window.start_window_move();
                }
            })
            .on_key_down(|event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                }
            })
            .child(self.scenery())
            .child(content)
            .when(own_frame, |s| {
                s.child(
                    at(7.0, 7.0).child(
                        self.sprite_button("close", "Close", "GJ_closeBtn_001", (32.0, "×"), cx)
                            .on_click(|_, window, _| window.remove_window()),
                    ),
                )
            });
        if FRAME == 0.0 {
            return inside;
        }
        // The black line lies over what's inside, to round its corners too.
        let line = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .rounded(px(CORNER - WHITE_LINE))
            .border(px(BLACK_LINE))
            .border_color(rgb(0x000000));
        let black = div()
            .relative()
            .size_full()
            .p(px(BLACK_LINE))
            .rounded(px(CORNER - WHITE_LINE))
            .bg(rgb(0x000000))
            .child(inside)
            .child(line);
        div().size_full().p(px(WHITE_LINE)).rounded(px(CORNER)).bg(rgb(WHITE)).child(black)
    }
}

fn units(size: f32) -> gpui::Pixels {
    px(size * UNIT)
}

fn at(left: f32, top: f32) -> Div {
    div().absolute().left(units(left)).top(units(top))
}

fn middle() -> Div {
    div().size_full().flex().items_center().justify_center()
}

fn show(picture: &Picture, size: f32) -> gpui::Img {
    img(picture.image.clone())
        .flex_none()
        .object_fit(ObjectFit::Fill)
        .w(units(picture.width * size))
        .h(units(picture.height * size))
}

fn bounce_out(t: f32) -> f32 {
    const N: f32 = 7.5625;
    let t = t.clamp(0.0, 1.0) * 2.75;
    let (t, rest) = match t {
        t if t < 1.0 => (t, 0.0),
        t if t < 2.0 => (t - 1.5, 0.75),
        t if t < 2.5 => (t - 2.25, 0.9375),
        t => (t - 2.625, 0.984_375),
    };
    N * (t / 2.75).powi(2) + rest
}

fn shorten(text: &str, most: usize) -> String {
    let letters: Vec<char> = text.chars().collect();
    if letters.len() <= most {
        return text.to_owned();
    }
    let half = (most - 3) / 2;
    let end = |part: &[char]| part.iter().collect::<String>();
    format!("{}...{}", end(&letters[..half]), end(&letters[letters.len() - half..]))
}

fn ring(color: Rgba, wide: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: color.into(),
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(wide),
        inset: false,
    }]
}

/// The white line around the game's buttons and popups.
fn outline() -> Vec<BoxShadow> {
    ring(rgb(WHITE), 2.0)
}

/// A clickable box that can be reached with Tab and shows a ring when it is.
fn focusable(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .tab_index(0)
        .cursor_pointer()
        .rounded(units(6.0))
        // Pressing something doesn't drag the window.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .focus_visible(|s| s.shadow(ring(rgba(0xffffff70), 4.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_folders_lose_their_middle() {
        assert_eq!(shorten("/games/gd", 20), "/games/gd");
        assert_eq!(shorten("/abcdefghijklmnopqrstuvwxyz", 13), "/abcd...vwxyz");
    }

    #[test]
    fn the_outline_covers_the_square_corners() {
        // How far a round corner cuts into the square one, along each side.
        let cut = (CORNER - WHITE_LINE) * (1.0 - 0.5f32.sqrt());
        assert!(cut < BLACK_LINE);
    }

    #[test]
    fn buttons_settle_at_full_size() {
        assert_eq!(bounce_out(0.0), 0.0);
        assert!((bounce_out(1.0) - 1.0).abs() < 1e-5);
    }
}
