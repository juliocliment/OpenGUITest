//! Paints the window when there is no graphics card and Windows does its work with the processor. What the library uses reads each point of a texture
//! smoothed, also where there is only a colour, and there that is nearly all the time that a frame takes: 100 ms for a window of 2850 × 1575. The
//! letters are already in the points of the screen: they are read as they are, and what has only a colour is not read at all. Only the pictures are
//! smoothed, and the letters that are slanted or turned.

use eframe::egui::epaint::{Vertex, WHITE_UV, ClippedPrimitive, ClippedShape, ImageData, ImageDelta, Primitive};
use eframe::egui::{Context, FullOutput, PaintCallbackInfo, Plugin, Rect, Shape, TextureFilter, TextureId, TextureWrapMode};
use eframe::egui_wgpu::{Callback, CallbackResources, CallbackTrait, ScreenDescriptor};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use wgpu::util::DeviceExt;

const SHADER: &str = "
struct Point { @builtin(position) at: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) color: vec4<f32> };
@vertex fn corner(@location(0) at: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) color: vec4<f32>) -> Point { return Point(vec4<f32>(at, 0.0, 1.0), uv, color); }
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var smooth_: sampler;
@fragment fn exact(p: Point) -> @location(0) vec4<f32> { return p.color * textureLoad(image, vec2<i32>(p.uv * vec2<f32>(textureDimensions(image))), 0); }
@fragment fn flat_(p: Point) -> @location(0) vec4<f32> { return p.color; }
@fragment fn smoothed(p: Point) -> @location(0) vec4<f32> { return p.color * textureSample(image, smooth_, p.uv); }
";

/// Bytes of a corner: where it is, where it is in the texture, and its colour.
const CORNER: u64 = 20;

/// Makes the window be painted in this way from now on.
pub fn paint_with(ctx: &Context, format: wgpu::TextureFormat) {
    // The small discs of the library are pictures that have to be smoothed; without them it draws their shape.
    ctx.options_mut(|o| o.tessellation_options.prerasterized_discs = false);
    ctx.add_plugin(Plain { format, news: Default::default() });
}

/// What has changed in the textures and has not been taken yet: not all that is laid out gets painted.
type News = Arc<Mutex<Vec<Changes>>>;

/// Textures that are new or different, and those that are no longer used.
type Changes = (Vec<(TextureId, Vec<ImageDelta>)>, Vec<TextureId>);

struct Plain {
    format: wgpu::TextureFormat,
    news: News,
}

impl Plugin for Plain {
    fn debug_name(&self) -> &'static str {
        "plain"
    }

    /// The library is left with only one thing to paint, that is all of it.
    fn output_hook(&mut self, ctx: &Context, output: &mut FullOutput) {
        if !output.textures_delta.is_empty() {
            let own = &output.textures_delta;
            self.news.lock().unwrap().push((own.set.iter().map(|(id, all)| (*id, all.to_vec())).collect(), own.free.iter().copied().collect()));
        }
        let scale = output.pixels_per_point;
        let all = ctx.tessellate(std::mem::take(&mut output.shapes), scale);
        let whole = Rect::from_min_max(Default::default(), eframe::egui::pos2(1e5, 1e5));
        let frame = Frame { format: self.format, scale, all, news: self.news.clone(), ready: OnceLock::new() };
        output.shapes = vec![ClippedShape { clip_rect: whole, transform_after_tessellation: Default::default(), shape: Shape::Callback(Callback::new_paint_callback(whole, frame)) }];
    }
}

/// A window as it has to be seen.
struct Frame {
    format: wgpu::TextureFormat,
    scale: f32,
    all: Vec<ClippedPrimitive>,
    news: News,
    ready: OnceLock<Ready>,
}

struct Ready {
    corners: wgpu::Buffer,
    order: wgpu::Buffer,
    parts: Vec<Part>,
}

/// What has only a colour does not read any texture and, when nothing is seen through it, what was there either.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Solid,
    Flat,
    /// Letters, that are read as they are.
    Exact,
    Smoothed,
}

/// What is painted at once: a part of the buffers, with its texture and the points of the screen where it is seen.
struct Part {
    way: Way,
    texture: TextureId,
    /// Left, top, width and height.
    seen: [u32; 4],
    order: std::ops::Range<u32>,
}

struct Kept {
    solid: wgpu::RenderPipeline,
    flat: wgpu::RenderPipeline,
    exact: wgpu::RenderPipeline,
    smoothed: wgpu::RenderPipeline,
    textures: HashMap<TextureId, Image>,
    /// Those that were still in the last frame.
    old: Vec<TextureId>,
}

struct Image {
    texture: wgpu::Texture,
    /// To be read as it is, and smoothed.
    exact: wgpu::BindGroup,
    smoothed: wgpu::BindGroup,
}

/// The points of the screen of a rectangle, as the library rounds them.
fn seen(r: &Rect, scale: f32, size: [u32; 2]) -> [u32; 4] {
    let point = |v: f32, most: u32| ((v * scale).round() as u32).min(most);
    let (left, top) = (point(r.min.x, size[0]), point(r.min.y, size[1]));
    [left, top, point(r.max.x, size[0]).saturating_sub(left), point(r.max.y, size[1]).saturating_sub(top)]
}

fn way(texture: TextureId, c: [&Vertex; 3]) -> Way {
    // The first texture is that of the letters, and it has a white point for what has only a colour.
    if texture != TextureId::default() {
        return Way::Smoothed;
    }
    if c.iter().all(|v| v.uv == WHITE_UV) {
        return if c.iter().all(|v| v.color.is_opaque()) { Way::Solid } else { Way::Flat };
    }
    // Upright, each side of a letter is one of its picture.
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    let pairs = [(0, 1), (0, 2), (1, 2)].map(|(a, b)| (c[a], c[b]));
    let upright = pairs.iter().any(|(a, b)| near(a.pos.x, b.pos.x) && a.uv.x == b.uv.x) && pairs.iter().any(|(a, b)| near(a.pos.y, b.pos.y) && a.uv.y == b.uv.y);
    if upright { Way::Exact } else { Way::Smoothed }
}

/// All the corners one after another, with their places from -1 to 1, the order in which they make triangles, and what each part is.
fn gathered(all: &[ClippedPrimitive], scale: f32, size: [u32; 2]) -> (Vec<u8>, Vec<u8>, Vec<Part>) {
    let (mut corners, mut order, mut parts) = (Vec::new(), Vec::new(), Vec::new());
    let (across, down) = (2.0 * scale / size[0].max(1) as f32, 2.0 * scale / size[1].max(1) as f32);
    for ClippedPrimitive { clip_rect, primitive } in all {
        let Primitive::Mesh(mesh) = primitive else { continue };
        let seen = seen(clip_rect, scale, size);
        if seen[2] == 0 || seen[3] == 0 || mesh.indices.is_empty() {
            continue;
        }
        let first = (corners.len() as u64 / CORNER) as u32;
        for v in &mesh.vertices {
            for n in [v.pos.x * across - 1.0, 1.0 - v.pos.y * down, v.uv.x, v.uv.y] {
                corners.extend_from_slice(&n.to_le_bytes());
            }
            corners.extend_from_slice(&v.color.to_array());
        }
        // In their order, that is what is over what.
        for t in mesh.indices.chunks_exact(3) {
            let corners = [t[0], t[1], t[2]].map(|i| &mesh.vertices[i as usize]);
            let way = way(mesh.texture_id, corners);
            t.iter().for_each(|i| order.extend_from_slice(&(first + i).to_le_bytes()));
            let to = (order.len() / 4) as u32;
            match parts.last_mut() {
                Some(Part { way: w, order, seen: s, texture }) if *w == way && *s == seen && *texture == mesh.texture_id && order.end + 3 == to => order.end = to,
                _ => parts.push(Part { way, texture: mesh.texture_id, seen, order: to - 3..to }),
            }
        }
    }
    (corners, order, parts)
}

impl Kept {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Kept {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("plain"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let way = |name: &str, over: bool| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(name),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader, entry_point: Some("corner"), compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: CORNER, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Unorm8x4] })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader, entry_point: Some(name), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: over.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview_mask: None, cache: None,
        });
        Kept { solid: way("flat_", false), flat: way("flat_", true), exact: way("exact", true), smoothed: way("smoothed", true), textures: HashMap::new(), old: vec![] }
    }

    fn take(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, news: Vec<Changes>) {
        for id in std::mem::take(&mut self.old) {
            self.textures.remove(&id);
        }
        for (new, gone) in news {
            for (id, all) in &new {
                all.iter().for_each(|d| self.change(device, queue, *id, d));
            }
            // They may still be seen in this frame.
            self.old.extend(gone);
        }
    }

    fn change(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, id: TextureId, delta: &ImageDelta) {
        let ImageData::Color(image) = &delta.image;
        let size = wgpu::Extent3d { width: image.width() as u32, height: image.height() as u32, depth_or_array_layers: 1 };
        if size.width == 0 || size.height == 0 {
            return;
        }
        if delta.pos.is_none() {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("plain"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            let filter = |f| if f == TextureFilter::Nearest { wgpu::FilterMode::Nearest } else { wgpu::FilterMode::Linear };
            let wrap = match delta.options.wrap_mode {
                TextureWrapMode::ClampToEdge => wgpu::AddressMode::ClampToEdge,
                TextureWrapMode::Repeat => wgpu::AddressMode::Repeat,
                TextureWrapMode::MirroredRepeat => wgpu::AddressMode::MirrorRepeat,
            };
            let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: filter(delta.options.magnification), min_filter: filter(delta.options.minification), address_mode_u: wrap, address_mode_v: wrap, ..Default::default()
            });
            let entries = [
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            ];
            let group = |way: &wgpu::RenderPipeline, entries: &[wgpu::BindGroupEntry]| device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("plain"), layout: &way.get_bind_group_layout(0), entries });
            let (exact, smoothed) = (group(&self.exact, &entries[..1]), group(&self.smoothed, &entries));
            self.textures.insert(id, Image { texture, exact, smoothed });
        }
        let Some(own) = self.textures.get(&id) else { return };
        let [x, y] = delta.pos.unwrap_or_default().map(|p| p as u32);
        let points: Vec<u8> = image.pixels().iter().flat_map(|p| p.to_array()).collect();
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &own.texture, mip_level: 0, origin: wgpu::Origin3d { x, y, z: 0 }, aspect: wgpu::TextureAspect::All }, &points,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * size.width), rows_per_image: None }, size,
        );
    }
}

impl CallbackTrait for Frame {
    fn prepare(&self, device: &wgpu::Device, queue: &wgpu::Queue, screen: &ScreenDescriptor, _: &mut wgpu::CommandEncoder, kept: &mut CallbackResources) -> Vec<wgpu::CommandBuffer> {
        kept.entry::<Kept>().or_insert_with(|| Kept::new(device, self.format)).take(device, queue, std::mem::take(&mut *self.news.lock().unwrap()));
        let (corners, order, parts) = gathered(&self.all, self.scale, screen.size_in_pixels);
        if !parts.is_empty() {
            let buffer = |contents: &[u8], usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("plain"), contents, usage });
            let _ = self.ready.set(Ready { corners: buffer(&corners, wgpu::BufferUsages::VERTEX), order: buffer(&order, wgpu::BufferUsages::INDEX), parts });
        }
        vec![]
    }

    fn paint(&self, info: PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, kept: &CallbackResources) {
        let (Some(ready), Some(kept)) = (self.ready.get(), kept.get::<Kept>()) else { return };
        let [wide, high] = info.screen_size_px;
        pass.set_viewport(0.0, 0.0, wide as f32, high as f32, 0.0, 1.0);
        pass.set_vertex_buffer(0, ready.corners.slice(..));
        pass.set_index_buffer(ready.order.slice(..), wgpu::IndexFormat::Uint32);
        let mut last = None;
        for p in &ready.parts {
            let image = kept.textures.get(&p.texture);
            let (pipeline, group) = match p.way {
                Way::Solid => (&kept.solid, None),
                Way::Flat => (&kept.flat, None),
                Way::Exact => (&kept.exact, image.map(|i| &i.exact)),
                Way::Smoothed => (&kept.smoothed, image.map(|i| &i.smoothed)),
            };
            if group.is_none() && matches!(p.way, Way::Exact | Way::Smoothed) {
                continue;
            }
            if last != Some(p.way) {
                pass.set_pipeline(pipeline);
                last = Some(p.way);
            }
            if let Some(g) = group {
                pass.set_bind_group(0, g, &[]);
            }
            let [x, y, w, h] = p.seen;
            pass.set_scissor_rect(x, y, w, h);
            pass.draw_indexed(p.order.clone(), 0, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Color32, Mesh, pos2};

    #[test]
    fn each_thing_is_painted_in_the_cheapest_way() {
        let v = |x: f32, y: f32, u: f32, w: f32, color: Color32| Vertex { pos: pos2(x, y), uv: pos2(u, w), color };
        let of = |texture, c: [Vertex; 3]| way(texture, [&c[0], &c[1], &c[2]]);
        let (own, white, half) = (TextureId::default(), Color32::WHITE, Color32::from_black_alpha(90));
        assert_eq!(of(own, [v(0.0, 0.0, 0.0, 0.0, white), v(9.0, 1.0, 0.0, 0.0, white), v(3.0, 7.0, 0.0, 0.0, white)]), Way::Solid);
        // With its edge fading out.
        assert_eq!(of(own, [v(0.0, 0.0, 0.0, 0.0, white), v(9.0, 1.0, 0.0, 0.0, half), v(3.0, 7.0, 0.0, 0.0, white)]), Way::Flat);
        assert_eq!(of(own, [v(0.0, 0.0, 0.1, 0.1, white), v(9.0, 0.0, 0.2, 0.1, white), v(0.0, 9.0, 0.1, 0.2, white)]), Way::Exact);
        // Slanted, and turned.
        assert_eq!(of(own, [v(2.0, 0.0, 0.1, 0.1, white), v(11.0, 0.0, 0.2, 0.1, white), v(0.0, 9.0, 0.1, 0.2, white)]), Way::Smoothed);
        assert_eq!(of(own, [v(0.0, 9.0, 0.1, 0.1, white), v(0.0, 0.0, 0.2, 0.1, white), v(9.0, 9.0, 0.1, 0.2, white)]), Way::Smoothed);
        assert_eq!(of(TextureId::Managed(4), [v(0.0, 0.0, 0.0, 0.0, white), v(9.0, 0.0, 1.0, 0.0, white), v(0.0, 9.0, 0.0, 1.0, white)]), Way::Smoothed);
    }

    #[test]
    fn only_what_is_seen_is_gathered() {
        let mesh = |x: f32| {
            let mut m = Mesh::default();
            m.add_colored_rect(Rect::from_min_max(pos2(x, 0.0), pos2(x + 50.0, 100.0)), Color32::RED);
            Primitive::Mesh(m)
        };
        let clip = |l: f32, r: f32| Rect::from_min_max(pos2(l, -5.0), pos2(r, 1e5));
        let all = [ClippedPrimitive { clip_rect: clip(0.0, 40.3), primitive: mesh(0.0) }, ClippedPrimitive { clip_rect: clip(20.0, 20.0), primitive: mesh(0.0) }, ClippedPrimitive { clip_rect: clip(50.0, 500.0), primitive: mesh(50.0) }];
        let (corners, order, parts) = gathered(&all, 1.5, [150, 150]);
        // The second one has no room to be seen.
        assert_eq!((corners.len(), order.len(), parts.len()), (8 * CORNER as usize, 12 * 4, 2));
        assert_eq!((parts[0].seen, parts[1].seen), ([0, 0, 60, 150], [75, 0, 75, 150]));
        assert_eq!((parts[0].order.clone(), parts[1].order.clone()), (0..6, 6..12));
        // The first corner is that of the window, and the second part begins with the fifth.
        let number = |b: &[u8]| f32::from_le_bytes(b.try_into().unwrap());
        assert_eq!((number(&corners[0..4]), number(&corners[4..8]), &corners[16..20]), (-1.0, 1.0, &[255, 0, 0, 255][..]));
        assert!(order[24..].chunks(4).all(|i| i[0] >= 4));
    }
}
