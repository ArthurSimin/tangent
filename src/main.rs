#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod install;
mod ui;

use gpui::{
    App, AppContext, Bounds, TitlebarOptions, WindowBackgroundAppearance, WindowBounds,
    WindowDecorations, WindowOptions, px, size,
};

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(860.), px(560.)), cx);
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
                // Linux draws our own title bar; other systems keep the native one.
                window_decorations: Some(WindowDecorations::Client),
                window_background: if cfg!(target_os = "linux") {
                    WindowBackgroundAppearance::Transparent
                } else {
                    WindowBackgroundAppearance::Opaque
                },
                ..Default::default()
            },
            |_, cx| cx.new(|_| ui::Launcher::new()),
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
