//! A small sprite batcher on top of wgpu, plus the drawing helpers the
//! screens use. Layout is 320 units tall with y pointing up.

use crate::assets::{Assets, Frame, Image, PIXELS_PER_UNIT, TextureId};
use std::ops::Range;

pub const HEIGHT: f32 = 320.0;
/// There is always room for this much across; squarer windows see higher.
const MIN_WIDTH: f32 = 480.0;

/// Width and height of what is seen, in units.
pub type View = (f32, f32);

/// How much a window of this shape shows. Menus are laid out for `HEIGHT`;
/// when there is more, some parts stay at the top, some at the bottom and the
/// rest in the middle.
pub fn view(shape: f32) -> View {
    let height = HEIGHT.max(MIN_WIDTH / shape);
    (height * shape, height)
}
const FORMATS: [wgpu::TextureFormat; 2] =
    [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Rgba8Unorm];

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    position: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
    cover: f32,
}

#[derive(Clone, Copy)]
pub struct Look {
    pub scale: (f32, f32),
    /// Clockwise, in degrees.
    pub rotation: f32,
    pub color: [f32; 3],
    pub opacity: f32,
    pub additive: bool,
    /// Added as white light, as bright as the picture is at each point.
    pub white: bool,
}

pub const PLAIN: Look = Look {
    scale: (1.0, 1.0),
    rotation: 0.0,
    color: [1.0; 3],
    opacity: 1.0,
    additive: false,
    white: false,
};

impl Look {
    pub fn scaled(scale: f32) -> Self {
        Self { scale: (scale, scale), ..PLAIN }
    }
    pub fn tinted(color: [f32; 3]) -> Self {
        Self { color, ..PLAIN }
    }
    pub fn flip_x(mut self) -> Self {
        self.scale.0 = -self.scale.0;
        self
    }
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }
}

/// The renderer's own white pixel.
const WHITE: Frame =
    Frame { texture: 0, x: 0.0, y: 0.0, w: 1.0, h: 1.0, rotated: false, offset: (0.0, 0.0) };

/// Collects one frame's quads.
pub struct Canvas<'a> {
    pub assets: &'a Assets,
    pub width: f32,
    pub height: f32,
    /// Everything is shifted right by this much; used by the page slider.
    pub shift_x: f32,
    /// Everything is shifted up by this much; used where a view is higher than
    /// usual.
    pub lift: f32,
    /// How far above its place the whole screen is, on top of that.
    pub raise: f32,
    /// Everything is drawn this much larger, around the given point.
    pub zoom: (f32, f32, f32),
    /// How visible everything is, on top of each thing's own opacity.
    pub fade: f32,
    /// Only what is between these heights is seen. For things that are
    /// upright; the rest isn't cut.
    pub clip: Option<(f32, f32)>,
    /// How far everything has moved to the other side, as in a mirror: 0 is
    /// as usual, 1 fully mirrored. In between things keep their size and only
    /// change places.
    pub mirror: f32,
    /// What is drawn moves across together, around this point; without one,
    /// each picture goes by its own middle.
    pub anchor: Option<f32>,
    /// What is drawn moves across but doesn't turn around.
    pub unturned: bool,
    sizes: &'a [(f32, f32)],
    vertices: Vec<Vertex>,
    batches: Vec<(TextureId, Range<u32>)>,
}

impl Canvas<'_> {
    /// How much higher than usual the view is, in halves: from now on things
    /// go to the bottom with 0, the middle with 1 and the top with 2.
    pub fn stick(&mut self, halves: f32) {
        self.lift = (self.height - HEIGHT) / 2.0 * halves + self.raise;
    }

    /// Where something at `x` is while the view is being mirrored.
    pub fn across(&self, x: f32) -> f32 {
        x + (self.width - 2.0 * x) * self.mirror
    }

    pub fn sprite(&mut self, name: &str, x: f32, y: f32, look: Look) {
        if let Some(frame) = self.assets.frame(name) {
            self.frame(frame, x, y, look);
        }
    }

    pub fn frame(&mut self, f: Frame, x: f32, y: f32, look: Look) {
        let (w, h) = (f.w / PIXELS_PER_UNIT, f.h / PIXELS_PER_UNIT);
        let (dx, dy) = (f.offset.0 / PIXELS_PER_UNIT, f.offset.1 / PIXELS_PER_UNIT);
        let (sin, cos) = (-look.rotation.to_radians()).sin_cos();
        let place = |cx: f32, cy: f32| {
            let (px, py) = ((dx + cx * w) * look.scale.0, (dy + cy * h) * look.scale.1);
            (x + px * cos - py * sin, y + px * sin + py * cos)
        };
        let corners = [place(-0.5, 0.5), place(0.5, 0.5), place(0.5, -0.5), place(-0.5, -0.5)];
        self.quad(f, corners, look);
    }

    /// Draws `f` with its top-left, top-right, bottom-right and bottom-left
    /// corners at the given points.
    fn quad(&mut self, f: Frame, mut corners: [(f32, f32); 4], look: Look) {
        if self.mirror > 0.0 {
            let middle = self.anchor.unwrap_or(corners.iter().map(|c| c.0).sum::<f32>() / 4.0);
            let (to, side) = (self.across(middle), if self.mirror < 0.5 || self.unturned { 1.0 } else { -1.0 });
            for corner in &mut corners {
                corner.0 = to + (corner.0 - middle) * side;
            }
        }
        // Shares of the picture cut off at the top and bottom.
        let mut cut = (0.0, 0.0);
        if let Some((low, high)) = self.clip {
            let (top, bottom) = (corners[0].1 + self.lift, corners[3].1 + self.lift);
            if top <= low || bottom >= high || top <= bottom {
                return;
            }
            cut = (((top - high) / (top - bottom)).max(0.0), ((low - bottom) / (top - bottom)).max(0.0));
            let (above, below) = (cut.0 * (top - bottom), cut.1 * (top - bottom));
            for (corner, dy) in corners.iter_mut().zip([-above, -above, below, below]) {
                corner.1 += dy;
            }
        }
        let (tw, th) = self.sizes[f.texture];
        let (w, h) = if f.rotated { (f.h, f.w) } else { (f.w, f.h) };
        let (l, t, r, b) = (f.x / tw, f.y / th, (f.x + w) / tw, (f.y + h) / th);
        // Sheets store rotated sprites turned 90° clockwise.
        let uv = if f.rotated {
            [[r, t], [r, b], [l, b], [l, t]]
        } else {
            [[l, t], [r, t], [r, b], [l, b]]
        };
        let [a, b, c, d] = uv;
        let part = |from: [f32; 2], to: [f32; 2], k: f32| {
            [from[0] + (to[0] - from[0]) * k, from[1] + (to[1] - from[1]) * k]
        };
        let uv = [part(a, d, cut.0), part(b, c, cut.0), part(c, b, cut.1), part(d, a, cut.1)];
        let [red, green, blue] = look.color;
        let start = self.vertices.len() as u32;
        for i in [0, 1, 2, 0, 2, 3] {
            let (zoom, zx, zy) = self.zoom;
            let (x, y) = (corners[i].0, corners[i].1 + self.lift);
            let (x, y) = (zx + (x - zx) * zoom, zy + (y - zy) * zoom);
            self.vertices.push(Vertex {
                position: [
                    (x + self.shift_x) / self.width * 2.0 - 1.0,
                    y / self.height * 2.0 - 1.0,
                ],
                uv: uv[i],
                color: [red, green, blue, look.opacity * self.fade],
                cover: if look.white { -1.0 } else if look.additive { 0.0 } else { 1.0 },
            });
        }
        match self.batches.last_mut() {
            Some((texture, range)) if *texture == f.texture => range.end += 6,
            _ => self.batches.push((f.texture, start..start + 6)),
        }
    }

    /// Stretches a sprite over a rectangle given by its bottom-left corner.
    pub fn stretch(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32, look: Look) {
        if let Some(f) = self.assets.frame(name) {
            self.quad(f, [(x, y + h), (x + w, y + h), (x + w, y), (x, y)], look);
        }
    }

    /// Stretches a sprite over a centred rectangle, keeping its corners
    /// (a third of the sprite each) at `corner` units.
    pub fn panel(&mut self, name: &str, x: f32, y: f32, size: (f32, f32), corner: f32, look: Look) {
        let Some(f) = self.assets.frame(name) else { return };
        let corner = corner.min(size.0 / 2.0).min(size.1 / 2.0);
        let xs = [x - size.0 / 2.0, x - size.0 / 2.0 + corner, x + size.0 / 2.0 - corner, x + size.0 / 2.0];
        let ys = [y + size.1 / 2.0, y + size.1 / 2.0 - corner, y - size.1 / 2.0 + corner, y - size.1 / 2.0];
        // A middle narrower than its picture shows only part of it; squeezed
        // together, it would blur into its surroundings.
        let cuts = |from: f32, whole: f32, middle: f32| {
            let third = whole / 3.0;
            let kept = (third * middle / corner.max(0.01)).clamp(1.0, third);
            [(from, third), (from + (whole - kept) / 2.0, kept), (from + third * 2.0, third)]
        };
        let across = cuts(f.x, f.w, xs[2] - xs[1]);
        let down = cuts(f.y, f.h, ys[1] - ys[2]);
        for row in 0..3 {
            for col in 0..3 {
                let ((x, w), (y, h)) = (across[col], down[row]);
                let part = Frame { x, y, w, h, ..f };
                let (l, r, t, b) = (xs[col], xs[col + 1], ys[row], ys[row + 1]);
                self.quad(part, [(l, t), (r, t), (r, b), (l, b)], look);
            }
        }
    }

    /// Repeats a sprite sideways at a height of `h`, cutting off the last one.
    pub fn tile(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32, look: Look) {
        let Some(f) = self.assets.frame(name) else { return };
        let step = f.w / f.h * h;
        let mut done = 0.0;
        while done < w {
            let part = (w - done).min(step);
            let shown = Frame { w: f.w * part / step, ..f };
            let (l, r) = (x + done, x + done + part);
            self.quad(shown, [(l, y + h), (r, y + h), (r, y), (l, y)], look);
            done += step;
        }
    }

    /// Fills a four-cornered shape with part of a sprite; `along` is where it
    /// starts and ends, from 0 at the sprite's bottom to 1 at its top. The
    /// corners go left and right at the start, then right and left at the end.
    pub fn strip(&mut self, name: &str, corners: [(f32, f32); 4], along: (f32, f32), look: Look) {
        let Some(f) = self.assets.frame(name) else { return };
        let part = Frame { y: f.y + f.h * (1.0 - along.1), h: f.h * (along.1 - along.0), ..f };
        let [a, b, c, d] = corners;
        self.quad(part, [d, c, b, a], look);
    }

    /// Draws the left part of a sprite centred on (x, y), slightly inset.
    pub fn progress(&mut self, name: &str, x: f32, y: f32, part: f32, color: [f32; 3]) {
        let Some(f) = self.assets.frame(name) else { return };
        const INSET: f32 = 0.985;
        let full = f.w / PIXELS_PER_UNIT;
        let shown = Frame { w: f.w * part, ..f };
        let left = x - full * INSET / 2.0 + full * INSET * part / 2.0;
        let look = Look { scale: (INSET, 0.85), ..Look::tinted(color) };
        self.frame(shown, left, y, look);
    }

    /// Draws a line of text centred on (x, y).
    pub fn text(&mut self, font: &str, text: &str, x: f32, y: f32, scale: f32, look: Look) {
        for (frame, gx, gy) in self.assets.layout(font, text).0 {
            let look = Look { scale: (scale, scale), ..look };
            self.frame(frame, x + gx * scale, y + gy * scale, look);
        }
    }

    /// Fills a four-cornered shape with one colour.
    pub fn shape(&mut self, corners: [(f32, f32); 4], look: Look) {
        self.quad(WHITE, corners, look);
    }

    /// Fills the whole view with one colour.
    pub fn fill(&mut self, color: [f32; 3], opacity: f32) {
        let (w, h, s, l) = (self.width, self.height, self.shift_x, self.lift);
        self.quad(
            WHITE,
            [(-s, h - l), (w - s, h - l), (w - s, -l), (-s, -l)],
            Look::tinted(color).opacity(opacity),
        );
    }
}

pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    textures: Vec<wgpu::BindGroup>,
    sizes: Vec<(f32, f32)>,
    vertices: wgpu::Buffer,
}

impl Renderer {
    /// Sets up drawing for `surface`, or for off-screen use without one.
    pub fn new(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<(Self, wgpu::Adapter), String> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: surface,
            ..Default::default()
        }))
        .map_err(|e| format!("No usable graphics card: {e}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .map_err(|e| format!("Couldn't open the graphics card: {e}"))?;

        // The original blends colours without gamma correction, so avoid sRGB formats.
        let format = match surface {
            None => wgpu::TextureFormat::Rgba8Unorm,
            Some(surface) => surface
                .get_capabilities(&adapter)
                .formats
                .into_iter()
                .find(|f| FORMATS.contains(f))
                .ok_or("The display doesn't support a plain 8-bit colour format.")?,
        };

        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sprites"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32
                    ],
                })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let vertices = vertex_buffer(&device, 4096);
        let mut this = Self {
            device,
            queue,
            format,
            pipeline,
            layout,
            sampler,
            textures: Vec::new(),
            sizes: Vec::new(),
            vertices,
        };
        this.upload(Image { width: 1, height: 1, zoom: 1.0, rgba: vec![255; 4] });
        Ok((this, adapter))
    }

    fn upload(&mut self, image: Image) {
        let (mut w, mut h) = (image.width, image.height);
        self.sizes.push((w as f32 * image.zoom, h as f32 * image.zoom));
        let mut pixels = image.rgba;
        for p in pixels.chunks_exact_mut(4) {
            let a = p[3] as u32;
            for c in &mut p[..3] {
                *c = ((*c as u32 * a + 127) / 255) as u8;
            }
        }
        let levels = (w.max(h).ilog2() + 1).min(4);
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        for level in 0..levels {
            if level > 0 {
                pixels = halve(&pixels, w, h);
                (w, h) = ((w / 2).max(1), (h / 2).max(1));
            }
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: None,
                },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
        }
        let view = texture.create_view(&Default::default());
        self.textures.push(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        }));
    }

    /// Lets go of every picture but the white pixel, before others come.
    pub fn forget(&mut self) {
        self.textures.truncate(1);
        self.sizes.truncate(1);
    }

    pub fn draw(
        &mut self,
        target: &wgpu::TextureView,
        assets: &mut Assets,
        (width, height): (f32, f32),
        paint: impl FnOnce(&mut Canvas),
    ) {
        for image in std::mem::take(&mut assets.pending) {
            self.upload(image);
        }
        let mut canvas = Canvas {
            assets,
            width,
            height,
            shift_x: 0.0,
            lift: 0.0,
            raise: 0.0,
            zoom: (1.0, 0.0, 0.0),
            fade: 1.0,
            clip: None,
            mirror: 0.0,
            anchor: None,
            unturned: false,
            sizes: &self.sizes,
            vertices: Vec::new(),
            batches: Vec::new(),
        };
        paint(&mut canvas);
        let Canvas { vertices, batches, .. } = canvas;

        let bytes: &[u8] = bytemuck::cast_slice(&vertices);
        if bytes.len() as u64 > self.vertices.size() {
            self.vertices = vertex_buffer(&self.device, vertices.len().next_power_of_two());
        }
        self.queue.write_buffer(&self.vertices, 0, bytes);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            for (texture, range) in batches {
                pass.set_bind_group(0, &self.textures[texture], &[]);
                pass.draw(range, 0..1);
            }
        }
        self.queue.submit([encoder.finish()]);
    }
}

fn vertex_buffer(device: &wgpu::Device, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sprites"),
        size: (count * size_of::<Vertex>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Averages each 2×2 block, for the smaller mip levels.
fn halve(pixels: &[u8], w: u32, h: u32) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut out = Vec::with_capacity(nw * nh * 4);
    for y in 0..nh {
        let (y0, y1) = (y * 2, (y * 2 + 1).min(h - 1));
        for x in 0..nw {
            let (x0, x1) = (x * 2, (x * 2 + 1).min(w - 1));
            for c in 0..4 {
                let at = |x: usize, y: usize| pixels[(y * w + x) * 4 + c] as u32;
                out.push(((at(x0, y0) + at(x1, y0) + at(x0, y1) + at(x1, y1) + 2) / 4) as u8);
            }
        }
    }
    out
}
