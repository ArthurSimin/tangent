#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod art;
mod install;
mod ui;

use gpui::{
    App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowDecorations, WindowOptions, px, size,
};

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(ui::WIDTH), px(ui::HEIGHT)), cx);
        let opened = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(bounds.size),
                is_resizable: false,
                app_id: Some("tangent".into()),
                titlebar: Some(TitlebarOptions {
                    title: Some("Tangent".into()),
                    ..Default::default()
                }),
                // On Linux the launcher has its own close button; other systems keep their title bar.
                window_decorations: Some(WindowDecorations::Client),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| ui::Launcher::new(window, cx)),
        );
        cx.spawn(async move |cx| {
            if let Err(error) = opened.await {
                eprintln!("Couldn't open the launcher window: {error:#}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}
