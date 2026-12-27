//! Renders one screen to a PNG without a window, for comparing with the original:
//! `--shot out.png 1271x715 menu R,G,B BACKGROUND GROUND`, `--shot out.png 1271x715 page N` or
//! `--shot out.png 1280x720 play INPUTS STEP SECONDS` (a file of steps to press and let go at).
//! `--shot - 1280x720 film INPUTS FRAMES` writes every frame as raw RGBA to standard output;
//! FRAMES is a file with the number of steps to play before each one.

use crate::{
    assets::Assets,
    menu::Menu,
    play::Play,
    render::{HEIGHT, Renderer},
    select::Select,
};

pub fn take(mut assets: Assets, options: &[String]) -> Result<(), String> {
    const USAGE: &str = "Usage: --shot <file> <W>x<H> (menu <R,G,B> <bg> <ground> | page <N> | play <inputs file> <step> <seconds after>)";
    let words: Vec<&str> = options.iter().map(String::as_str).collect();
    let [file, size, screen, rest @ ..] = &words[..] else { return Err(USAGE.into()) };
    let number = |s: &str| s.trim().parse::<f32>().map_err(|_| USAGE.to_owned());
    let (w, h) = size.split_once('x').ok_or(USAGE)?;
    let (w, h) = (number(w)? as u32, number(h)? as u32);
    let width = HEIGHT * w as f32 / h as f32;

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
    let view = texture.create_view(&Default::default());
    match (*screen, rest) {
        ("menu", [color, background, ground]) => {
            let c = color.split(',').map(number).collect::<Result<Vec<_>, _>>()?;
            let [r, g, b] = c[..] else { return Err(USAGE.into()) };
            let mut menu = Menu::new(width, None);
            let color = [r / 255.0, g / 255.0, b / 255.0];
            menu.pinned = Some((color, number(background)?, number(ground)?));
            renderer.draw(&view, &mut assets, (width, HEIGHT), |canvas| menu.draw(canvas));
        }
        ("page", [page]) => {
            let select = Select::new(width, number(page)? as i32);
            renderer.draw(&view, &mut assets, (width, HEIGHT), |canvas| select.draw(canvas));
        }
        ("play", [inputs, until, after]) => {
            let inputs = std::fs::read_to_string(inputs).map_err(|e| e.to_string())?;
            let inputs: Vec<u32> =
                inputs.split_whitespace().filter_map(|w| w.parse().ok()).collect();
            let mut play = Play::new(&assets, w as f32 / h as f32, true)?;
            play.replay(&assets, &inputs, number(until)? as u32, number(after)?);
            println!("{}", play.state());
            renderer.draw(&view, &mut assets, play.view(), |canvas| play.draw(canvas));
        }
        ("film", [inputs, frames]) => {
            let list = |file: &str| -> Result<Vec<u32>, String> {
                let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
                Ok(text.split_whitespace().filter_map(|w| w.parse().ok()).collect())
            };
            let (inputs, frames) = (list(inputs)?, list(frames)?);
            let mut play = Play::new(&assets, w as f32 / h as f32, true)?;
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
