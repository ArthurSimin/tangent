use crate::install::{self, Install};
use gpui::{
    Context, Decorations, Div, FontWeight, KeyDownEvent, MouseButton, PathPromptOptions, Rgba,
    SharedString, Stateful, Window, div, linear_color_stop, linear_gradient, prelude::*, px, rgb,
};

/// The Nord palette, https://www.nordtheme.com
mod nord {
    pub const BASE: u32 = 0x2e3440;
    pub const RAISED: u32 = 0x3b4252;
    pub const HOVER: u32 = 0x434c5e;
    pub const LINE: u32 = 0x4c566a;
    pub const TEXT: u32 = 0xeceff4;
    pub const MUTED: u32 = 0xb4bccb; // dimmed snow storm, readable on BASE and RAISED
    pub const TEAL: u32 = 0x8fbcbb;
    pub const ICE: u32 = 0x88c0d0;
    pub const BLUE: u32 = 0x81a1c1;
    pub const DEEP: u32 = 0x5e81ac;
    pub const RED: u32 = 0xbf616a;
    pub const GREEN: u32 = 0xa3be8c;
}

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
}

impl Launcher {
    pub fn new() -> Self {
        let mut this = Self {
            screen: Screen::Setup,
            found: Vec::new(),
            selected: None,
            error: None,
            picking: false,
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

    fn setup(&self, cx: &mut Context<Self>) -> Div {
        let intro = if self.found.is_empty() {
            "We couldn't find it in your Steam libraries. Choose the folder that contains GeometryDash.exe."
        } else {
            "We found this in your Steam libraries. Use it, or choose another folder."
        };
        column()
            .child(heading("Where is Geometry Dash installed?"))
            .child(div().mt_2().text_color(rgb(nord::MUTED)).child(intro))
            .child(
                div()
                    .id("installs")
                    .mt_6()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .max_h(px(210.))
                    .overflow_y_scroll()
                    .children(self.found.iter().enumerate().map(|(i, install)| {
                        let selected = self.selected == Some(i);
                        focusable(("install", i))
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap_4()
                            .p_4()
                            .rounded_lg()
                            .bg(rgb(nord::RAISED))
                            .border_color(rgb(if selected { nord::ICE } else { nord::RAISED }))
                            .hover(|s| s.bg(rgb(nord::HOVER)))
                            .child(radio(selected))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(div().font_weight(FontWeight::MEDIUM).child("Geometry Dash"))
                                    .child(path_text(install)),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.selected = Some(i);
                                this.error = None;
                                cx.notify();
                            }))
                    })),
            )
            .children(self.error.clone().map(|error| {
                div()
                    .mt_4()
                    .px_4()
                    .py_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(nord::RED))
                    .text_sm()
                    .child(error)
            }))
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_3()
                    .child(
                        secondary("browse", if self.picking { "Choosing…" } else { "Choose folder…" })
                            .on_click(cx.listener(|this, _, _, cx| this.browse(cx))),
                    )
                    .when(self.selected.is_some(), |row| {
                        row.child(
                            primary("continue", "Use this folder")
                                .on_click(cx.listener(|this, _, _, cx| this.confirm(cx))),
                        )
                    }),
            )
    }

    fn home(&self, install: &Install, cx: &mut Context<Self>) -> Div {
        let build = install.steam_build.clone().unwrap_or_else(|| "Unknown".into());
        let geode = if install.has_geode { "Installed" } else { "Not installed" };
        column()
            .child(heading("Geometry Dash is linked"))
            .child(
                div()
                    .mt_2()
                    .text_color(rgb(nord::MUTED))
                    .child("The launcher only reads this folder. It never changes your game."),
            )
            .child(
                div()
                    .mt_6()
                    .p_5()
                    .rounded_lg()
                    .bg(rgb(nord::RAISED))
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_4()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(div().size_2().rounded_full().bg(rgb(nord::GREEN)))
                                            .child("Installation found"),
                                    )
                                    .child(path_text(install)),
                            )
                            .child(
                                secondary("change", "Change")
                                    .on_click(cx.listener(|this, _, _, cx| this.change_folder(cx))),
                            ),
                    )
                    .child(div().h(px(1.)).bg(rgb(nord::LINE)))
                    .child(
                        div()
                            .flex()
                            .gap_10()
                            .child(fact("Steam build", build))
                            .child(fact("Geode", geode.into())),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(nord::MUTED))
                            .child(self.error.clone().unwrap_or_else(|| "The first four levels are playable so far.".into())),
                    )
                    .child(
                        primary("play", "Play")
                            .px_10()
                            .py_3()
                            .on_click(cx.listener(|this, _, _, cx| this.play(cx))),
                    ),
            )
    }
}

impl Render for Launcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let own_frame = matches!(window.window_decorations(), Decorations::Client { .. })
            && cfg!(target_os = "linux");
        let content = match &self.screen {
            Screen::Setup => self.setup(cx),
            Screen::Home(install) => self.home(install, cx),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(rgb(nord::BASE))
            .text_color(rgb(nord::TEXT))
            .on_key_down(|event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                }
            })
            .when(own_frame, |s| {
                s.rounded_xl()
                    .border_1()
                    .border_color(rgb(nord::LINE))
                    .child(titlebar())
            })
            .child(div().flex_1().min_h_0().flex().child(art()).child(content))
    }
}

fn titlebar() -> Div {
    div()
        .h(px(40.))
        .flex_none()
        .flex()
        .items_center()
        .pl_4()
        .pr_2()
        .border_b_1()
        .border_color(rgb(nord::RAISED))
        .child(
            div()
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .text_sm()
                .text_color(rgb(nord::MUTED))
                .child("Tangent")
                .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move()),
        )
        .child(window_button("minimize", "–", nord::HOVER).on_click(|_, w, _| w.minimize_window()))
        .child(window_button("close", "×", nord::RED).on_click(|_, w, _| w.remove_window()))
}

fn window_button(id: &'static str, label: &'static str, hover: u32) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .hover(move |s| s.bg(rgb(hover)))
        .child(label)
}

/// Side panel: an original skyline of blocks with a cube mid-jump.
fn art() -> Div {
    let block = |x: f32, height: f32, color: u32| {
        div().absolute().bottom_0().left(px(x)).w(px(56.)).h(px(height)).bg(rgb(color))
    };
    div()
        .relative()
        .w(px(224.))
        .h_full()
        .flex_none()
        .overflow_hidden()
        .bg(linear_gradient(
            180.,
            linear_color_stop(rgb(nord::RAISED), 0.),
            linear_color_stop(rgb(nord::DEEP), 1.),
        ))
        .child(block(0., 56., nord::BLUE))
        .child(block(56., 112., nord::DEEP))
        .child(block(112., 56., nord::BLUE))
        .child(block(168., 168., nord::DEEP))
        .child(
            div()
                .absolute()
                .left(px(68.))
                .bottom(px(196.))
                .size(px(56.))
                .rounded_md()
                .bg(rgb(nord::ICE))
                .border_4()
                .border_color(rgb(nord::TEXT))
                .flex()
                .items_center()
                .justify_center()
                .child(div().size(px(18.)).bg(rgb(nord::BASE))),
        )
        .children([(20., 176., 14.), (38., 200., 10.), (52., 222., 6.)].map(|(x, y, s)| {
            div().absolute().left(px(x)).bottom(px(y)).size(px(s)).bg(rgb(nord::TEAL))
        }))
}

fn column() -> Div {
    div().flex_1().min_w_0().h_full().flex().flex_col().p_8()
}

fn heading(text: &'static str) -> Div {
    div().text_2xl().font_weight(FontWeight::SEMIBOLD).child(text)
}

fn path_text(install: &Install) -> Div {
    div()
        .mt_1()
        .text_sm()
        .text_color(rgb(nord::MUTED))
        .child(install.path.display().to_string())
}

fn fact(label: &'static str, value: String) -> Div {
    div()
        .child(div().text_sm().text_color(rgb(nord::MUTED)).child(label))
        .child(div().mt_1().child(value))
}

fn radio(selected: bool) -> Div {
    let color: Rgba = rgb(if selected { nord::ICE } else { nord::MUTED });
    div()
        .size(px(18.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_2()
        .border_color(color)
        .when(selected, |s| s.child(div().size_2().rounded_full().bg(color)))
}

/// A clickable box that can be reached with Tab and shows a ring when it is.
fn focusable(id: impl Into<gpui::ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .tab_index(0)
        .cursor_pointer()
        .border_2()
        .focus_visible(|s| s.border_color(rgb(nord::TEXT)))
}

fn button(id: &'static str, label: &'static str, color: u32) -> Stateful<Div> {
    focusable(id)
        .px_5()
        .py_2()
        .rounded_lg()
        .bg(rgb(color))
        .border_color(rgb(color))
        .font_weight(FontWeight::MEDIUM)
        .child(label)
}

fn primary(id: &'static str, label: &'static str) -> Stateful<Div> {
    button(id, label, nord::ICE)
        .text_color(rgb(nord::BASE))
        .hover(|s| s.bg(rgb(nord::TEAL)))
}

fn secondary(id: &'static str, label: &'static str) -> Stateful<Div> {
    button(id, label, nord::HOVER).hover(|s| s.bg(rgb(nord::LINE)))
}
