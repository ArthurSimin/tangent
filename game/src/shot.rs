//! Renders one screen to a PNG without a window, for comparing with the original:
//! `--shot out.png 1271x715 menu R,G,B BACKGROUND GROUND`, `--shot out.png 1271x715 page N` or
//! `--shot out.png 1280x720 play INPUTS STEP SECONDS` (a file of steps to press and let go at).
//! `--shot - 1280x720 film INPUTS FRAMES` writes every frame as raw RGBA to standard output;
//! FRAMES is a file with the number of steps to play before each one.

use crate::{
    assets::Assets,
    icons,
    kit::Kit,
    menu::Menu,
    play::{self, Play},
    profile::Profile,
    render::{Renderer, view as view_of},
    rewards::Rewards,
    select::Select,
    settings::{Panel, Window},
    shop::Shop,
    runner::Runner,
    ui::{Action, Popup},
};

pub fn take(mut assets: Assets, options: &[String]) -> Result<(), String> {
    const USAGE: &str = "Usage: --shot <file> <W>x<H> (menu <R,G,B> <bg> <ground> | page <N> | play <inputs file> <step> <seconds after>)";
    let words: Vec<&str> = options.iter().map(String::as_str).collect();
    let [file, size, screen, rest @ ..] = &words[..] else { return Err(USAGE.into()) };
    let parse = |s: &str| s.trim().parse::<f32>().map_err(|_| USAGE.to_owned());
    let (w, h) = size.split_once('x').ok_or(USAGE)?;
    let (w, h) = (parse(w)? as u32, parse(h)? as u32);
    let shown = view_of(w as f32 / h as f32);

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let (mut renderer, _) = Renderer::new(&instance, None)?;
    let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
    let texture = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: renderer.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    // Which level `play` and `film` use.
    let number = std::env::var("TANGENT_LEVEL").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
    let view = texture.create_view(&Default::default());
    let mut profile = Profile::load();
    let rewards = Rewards::load();
    rewards.check_profile(&mut profile);
    icons::load_own(&mut assets, &mut profile);
    play::load_effects(&mut assets, &profile);
    match (*screen, rest) {
        ("menu", [color, background, ground]) => {
            let c = color.split(',').map(parse).collect::<Result<Vec<_>, _>>()?;
            let [r, g, b] = c[..] else { return Err(USAGE.into()) };
            let mut menu = Menu::new(shown, None);
            let color = [r / 255.0, g / 255.0, b / 255.0];
            menu.pinned = Some((color, parse(background)?, parse(ground)?));
            renderer.draw(&view, &mut assets, shown, |canvas| menu.draw(canvas));
        }
        // One kind of menu character, by number.
        ("runner", [kind]) => {
            let mut runner = Runner::new(&assets, 7)?;
            runner.show(parse(kind)? as usize);
            for _ in 0..60 {
                runner.update(1.0 / 60.0, shown.0);
            }
            runner.load(&mut assets);
            let menu = Menu::new(shown, Some(runner));
            renderer.draw(&view, &mut assets, shown, |canvas| menu.draw(canvas));
        }
        ("page", [page]) => {
            let select = Select::new(shown, parse(page)? as i32);
            renderer.draw(&view, &mut assets, shown, |canvas| select.draw(canvas));
        }
        // Taps at points of the picture, one after another.
        ("kit", taps) => {
            let mut kit = Kit::new(&assets, &profile, shown);
            let mut popup = None;
            let unit = shown.1 / h as f32;
            for tap in taps {
                let (x, y) = tap.split_once(',').ok_or(USAGE)?;
                let (x, y) = (parse(x)? * unit, shown.1 - parse(y)? * unit);
                kit.press(&assets, x, y);
                match kit.release(x, y, &rewards) {
                    Action::Explain(item) => {
                        item.load(&mut assets);
                        popup = rewards.unlock(item).map(|u| Popup::unlock(shown, item, u));
                    }
                    Action::Locked => println!("locked"),
                    _ => {}
                }
            }
            for _ in 0..60 {
                kit.update(&mut assets, 1.0 / 60.0);
            }
            renderer.draw(&view, &mut assets, shown, |canvas| {
                kit.draw(canvas, &rewards);
                if let Some(popup) = &mut popup {
                    popup.update(1.0);
                    popup.draw(canvas);
                }
            });
        }
        // Orbs to spend, then taps at points of the picture, `wait` followed by
        // seconds, or `poke` with how often to tap the keeper and read on.
        ("shop", [orbs, steps @ ..]) => {
            let mut rewards = rewards;
            let mut shop = Shop::new(&assets, shown, parse(orbs)? as u32, 7);
            let unit = shown.1 / h as f32;
            let wait = |shop: &mut Shop, assets: &mut Assets, seconds: f32| {
                (0..(seconds * 60.0).round() as u32).for_each(|_| shop.update(assets, 1.0 / 60.0));
            };
            wait(&mut shop, &mut assets, 2.0);
            for step in steps {
                let (first, second) = step.split_once([',', ':']).ok_or(USAGE)?;
                if first == "wait" {
                    wait(&mut shop, &mut assets, parse(second)?);
                    continue;
                }
                let (times, x, y) = if first == "poke" {
                    (parse(second)? as u32, shown.0 / 2.0 + 100.0, 220.0)
                } else {
                    (1, parse(first)? * unit, shown.1 - parse(second)? * unit)
                };
                for _ in 0..times {
                    shop.press(&assets, x, y);
                    let action = shop.release(&profile.name, &mut rewards);
                    shop.show_gift_if_new(&mut assets);
                    if times > 1 {
                        wait(&mut shop, &mut assets, 1.1);
                    }
                    if action != Action::Nothing {
                        println!("{action:?}");
                    }
                }
            }
            renderer.draw(&view, &mut assets, shown, |canvas| shop.draw(canvas, &rewards));
        }
        // One of the windows over the menu, and how many times to turn its page.
        ("loading", [part]) => {
            let part = parse(part)?;
            renderer.draw(&view, &mut assets, shown, |canvas| crate::menu::draw_loading(canvas, part));
        }
        ("panel", [name, turns]) => {
            let menu = Menu::new(shown, None);
            let window = match *name {
                "options" => Window::Options,
                "video" => Window::Video,
                "advanced" => Window::Advanced,
                "achievements" => Window::Achievements,
                "stats" => Window::Stats,
                _ => Window::Settings,
            };
            let first = if matches!(window, Window::Achievements | Window::Stats) { window } else { Window::Settings };
            let mut panel = Panel::new(first, shown, &profile, &rewards);
            panel.open(window, &profile);
            for i in 0..parse(turns)? as usize {
                if window == Window::Options { panel.tab(i + 1, &profile) } else { panel.turn(1, &profile) }
            }
            panel.load(&mut assets);
            panel.update(1.0);
            renderer.draw(&view, &mut assets, shown, |canvas| {
                menu.draw(canvas);
                panel.draw(canvas);
            });
        }
        ("popup", [name]) => {
            let menu = Menu::new(shown, None);
            let mut popup = match *name {
                "quit" => Popup::quit(shown),
                "notice" => Popup::notice(shown),
                _ => Popup::locked(shown),
            };
            popup.update(1.0);
            renderer.draw(&view, &mut assets, shown, |canvas| {
                menu.draw(canvas);
                popup.draw(canvas);
            });
        }
        ("pause", [inputs, until, practice]) => {
            let inputs = std::fs::read_to_string(inputs).map_err(|e| e.to_string())?;
            let inputs: Vec<u32> =
                inputs.split_whitespace().filter_map(|w| w.parse().ok()).collect();
            let mut play = Play::new(&assets, number, &profile, w as f32 / h as f32, false)?;
            if *practice == "1" {
                play.toggle_practice(&assets, None);
            }
            play.replay(&assets, &inputs, parse(until)? as u32, 0.0);
            play.place_checkpoint();
            play.set_paused(*practice != "2", None);
            renderer.draw(&view, &mut assets, play.view(), |canvas| play.draw(canvas));
        }
        ("play", [inputs, until, after]) => {
            let inputs = std::fs::read_to_string(inputs).map_err(|e| e.to_string())?;
            let inputs: Vec<u32> =
                inputs.split_whitespace().filter_map(|w| w.parse().ok()).collect();
            let mut play = Play::new(&assets, number, &profile, w as f32 / h as f32, true)?;
            play.replay(&assets, &inputs, parse(until)? as u32, parse(after)?);
            println!("{}", play.state());
            renderer.draw(&view, &mut assets, play.view(), |canvas| play.draw(canvas));
        }
        ("film", [inputs, frames]) => {
            let list = |file: &str| -> Result<Vec<u32>, String> {
                let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
                Ok(text.split_whitespace().filter_map(|w| w.parse().ok()).collect())
            };
            let (inputs, frames) = (list(inputs)?, list(frames)?);
            let mut play = Play::new(&assets, number, &profile, w as f32 / h as f32, true)?;
            let mut out = std::io::BufWriter::new(std::io::stdout().lock());
            let mut tick = 0;
            for steps in frames {
                play.film(&assets, &inputs, tick, steps);
                tick += steps;
                renderer.draw(&view, &mut assets, play.view(), |canvas| play.draw(canvas));
                let pixels = read(&renderer, &texture, w, h)?;
                std::io::Write::write_all(&mut out, &pixels).map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
        _ => return Err(USAGE.into()),
    }

    let pixels = read(&renderer, &texture, w, h)?;
    image::save_buffer(file, &pixels, w, h, image::ColorType::Rgba8).map_err(|e| e.to_string())
}

/// Copies a drawn frame back from the graphics card.
fn read(renderer: &Renderer, texture: &wgpu::Texture, w: u32, h: u32) -> Result<Vec<u8>, String> {
    let stride = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = renderer.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (stride * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = renderer.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    renderer.queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    renderer
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| e.to_string())?;
    let mapped = buffer.slice(..).get_mapped_range().map_err(|e| e.to_string())?;
    let mut pixels: Vec<u8> = mapped
        .chunks(stride as usize)
        .flat_map(|row| row[..w as usize * 4].iter().copied())
        .collect();
    pixels.chunks_exact_mut(4).for_each(|p| p[3] = 255);
    Ok(pixels)
}
