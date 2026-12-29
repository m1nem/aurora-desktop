//! Procedural glass backdrop for Windows.
//!
//! Samples of iced's full-window `image` widgets are pathologically slow on
//! Windows software rasterizers (the Microsoft Basic Render Driver used by
//! VMs), which turns glass mode animations into single-digit FPS. This module
//! draws the same aurora radial gradients directly in a small fragment shader
//! and approximates the blurred cover overlay from a cached 2x2 color swatch,
//! so the glass look is preserved without any full-surface texture sampling.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use iced::widget::image::Handle as ImageHandle;
use iced::widget::shader::{self, Pipeline, Primitive};
use iced::widget::shader::Viewport;
use iced::wgpu;
use iced::{Element, Length, mouse, Rectangle};

use crate::state::Message;
use crate::theme::{Rgba, Tokens};

const UNIFORM_FLOATS: usize = 68;
const AURORA_IMAGE_ASPECT: f32 = 1.5;

#[derive(Debug, Clone, Copy)]
pub struct RadialGlow {
    pub cx: f32,
    pub cy: f32,
    pub radius: f32,
    pub color: Rgba,
    pub falloff: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct BackdropParams {
    pub bg: Rgba,
    pub aurora: [Rgba; 3],
    pub aurora_weight: f32,
    pub cover: Option<([[f32; 4]; 4], f32)>,
    pub opacity: f32,
    pub radius: f32,
    pub mask: bool,
    pub glows: [Option<RadialGlow>; 2],
    pub linear_top: Option<(Rgba, f32)>,
}

impl BackdropParams {
    fn rgba_linear(rgba: Rgba) -> [f32; 4] {
        let color = rgba.into_color();
        [color.r, color.g, color.b, color.a]
    }

    fn uniforms(&self, bounds: &Rectangle, viewport: &Viewport) -> [f32; UNIFORM_FLOATS] {
        let mut data = [0.0f32; UNIFORM_FLOATS];
        data[0..4].copy_from_slice(&Self::rgba_linear(self.bg));
        for (index, layer) in self.aurora.iter().enumerate() {
            let start = 4 + index * 4;
            data[start..start + 4].copy_from_slice(&Self::rgba_linear(*layer));
        }
        let (cover_colors, cover_weight, cover_present) = match self.cover {
            Some((colors, weight)) => (colors, weight, 1.0),
            None => ([[0.0; 4]; 4], 0.0, 0.0),
        };
        for (index, color) in cover_colors.iter().enumerate() {
            let start = 16 + index * 4;
            data[start..start + 4].copy_from_slice(color);
        }
        let aspect = if bounds.width > 0.0 && bounds.height > 0.0 {
            bounds.width / bounds.height
        } else {
            AURORA_IMAGE_ASPECT
        };
        data[32..36].copy_from_slice(&[aspect, self.aurora_weight, cover_weight, cover_present]);
        let scale = viewport.scale_factor();
        data[36..40].copy_from_slice(&[
            self.radius * scale,
            self.opacity,
            if self.mask { 1.0 } else { 0.0 },
            0.0,
        ]);
        data[40..44].copy_from_slice(&[bounds.width * scale, bounds.height * scale, 0.0, 0.0]);
        for (index, glow) in self.glows.iter().enumerate() {
            let Some(glow) = glow else { continue };
            let geom_start = 44 + index * 8;
            data[geom_start..geom_start + 4]
                .copy_from_slice(&[glow.cx, glow.cy, glow.radius, glow.falloff]);
            data[geom_start + 4..geom_start + 8].copy_from_slice(&Self::rgba_linear(glow.color));
        }
        if let Some((top, end)) = self.linear_top {
            data[60..64].copy_from_slice(&Self::rgba_linear(top));
            data[64..68].copy_from_slice(&[1.0, end, 0.0, 0.0]);
        }
        data
    }
}

#[derive(Debug)]
pub struct BackdropPipeline {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
}

impl Pipeline for BackdropPipeline {
    fn new(
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("aurora glass backdrop uniform layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("aurora glass backdrop pipeline layout"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("aurora glass backdrop shader"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(SHADER)),
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("aurora glass backdrop pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        Self { layout, pipeline }
    }
}

struct BackdropSlot {
    buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl std::fmt::Debug for BackdropSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BackdropSlot")
    }
}

pub struct BackdropPrimitive {
    params: BackdropParams,
    slot: Mutex<Option<BackdropSlot>>,
}

impl std::fmt::Debug for BackdropPrimitive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BackdropPrimitive")
            .field("params", &self.params)
            .finish()
    }
}

impl BackdropPrimitive {
    fn new(params: BackdropParams) -> Self {
        Self {
            params,
            slot: Mutex::new(None),
        }
    }
}

impl Primitive for BackdropPrimitive {
    type Pipeline = BackdropPipeline;

    fn prepare(
        &self,
        pipeline: &mut Self::Pipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let data = self.params.uniforms(bounds, viewport);
        let mut guard = self.slot.lock().unwrap_or_else(|error| error.into_inner());
        if guard.is_none() {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("aurora glass backdrop uniforms"),
                size: (UNIFORM_FLOATS * std::mem::size_of::<f32>()) as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("aurora glass backdrop uniforms"),
                layout: &pipeline.layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            });
            *guard = Some(BackdropSlot { buffer, bind_group });
        }
        let slot = guard.as_ref().expect("backdrop slot was just created");
        let bytes: Vec<u8> = data.iter().flat_map(|value| value.to_ne_bytes()).collect();
        queue.write_buffer(&slot.buffer, 0, &bytes);
    }

    fn draw(
        &self,
        pipeline: &Self::Pipeline,
        render_pass: &mut wgpu::RenderPass<'_>,
    ) -> bool {
        let guard = self.slot.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(slot) = guard.as_ref() {
            render_pass.set_pipeline(&pipeline.pipeline);
            render_pass.set_bind_group(0, &slot.bind_group, &[]);
            render_pass.draw(0..3, 0..1);
            true
        } else {
            false
        }
    }
}

pub struct BackdropProgram {
    params: BackdropParams,
}

impl shader::Program<Message> for BackdropProgram {
    type State = ();
    type Primitive = BackdropPrimitive;

    fn draw(
        &self,
        _state: &Self::State,
        _cursor: mouse::Cursor,
        _bounds: Rectangle,
    ) -> Self::Primitive {
        BackdropPrimitive::new(self.params)
    }
}

pub fn shader_backdrop<'a>(params: BackdropParams) -> Element<'a, Message> {
    shader::Shader::new(BackdropProgram { params })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Returns the four quadrant averages of a blurred cover handle, ordered
/// top-left, top-right, bottom-left, bottom-right as straight RGBA.
pub fn cover_swatches(handle: &ImageHandle) -> Option<[[f32; 4]; 4]> {
    let iced::widget::image::Handle::Rgba {
        width,
        height,
        pixels,
        ..
    } = handle
    else {
        return None;
    };
    if *width == 0 || *height == 0 {
        return None;
    }
    let expected = (*width as usize) * (*height as usize) * 4;
    if pixels.len() != expected {
        return None;
    }

    type Key = (usize, u32, u32);
    static CACHE: OnceLock<Mutex<HashMap<Key, [[f32; 4]; 4]>>> = OnceLock::new();
    let key = (pixels.as_ptr() as usize, *width, *height);
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(swatch) = cache
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(&key)
        .copied()
    {
        return Some(swatch);
    }

    let mut sums = [[0.0f64; 4]; 4];
    let mut counts = [0u32; 4];
    let half_w = width / 2;
    let half_h = height / 2;
    for y in 0..*height {
        for x in 0..*width {
            let quadrant = (usize::from(y >= half_h) << 1) | usize::from(x >= half_w);
            let index = ((y * *width + x) * 4) as usize;
            sums[quadrant][0] += pixels[index] as f64;
            sums[quadrant][1] += pixels[index + 1] as f64;
            sums[quadrant][2] += pixels[index + 2] as f64;
            sums[quadrant][3] += pixels[index + 3] as f64;
            counts[quadrant] += 1;
        }
    }

    let mut swatch = [[0.0f32; 4]; 4];
    for quadrant in 0..4 {
        let count = counts[quadrant].max(1) as f64;
        swatch[quadrant] = [
            (sums[quadrant][0] / count / 255.0) as f32,
            (sums[quadrant][1] / count / 255.0) as f32,
            (sums[quadrant][2] / count / 255.0) as f32,
            (sums[quadrant][3] / count / 255.0) as f32,
        ];
    }
    let mut guard = cache.lock().unwrap_or_else(|error| error.into_inner());
    if guard.len() > 32 {
        guard.clear();
    }
    guard.insert(key, swatch);
    Some(swatch)
}

fn aurora_layers(tokens: Tokens) -> [Rgba; 3] {
    [
        tokens.glass.aurora_1,
        tokens.glass.aurora_2,
        tokens.glass.aurora_3,
    ]
}

pub fn main_backdrop_params(tokens: Tokens, cover: Option<&ImageHandle>) -> BackdropParams {
    BackdropParams {
        bg: tokens.bg,
        aurora: aurora_layers(tokens),
        aurora_weight: 1.0,
        cover: cover
            .and_then(cover_swatches)
            .map(|colors| (colors, 0.16)),
        opacity: 1.0,
        radius: 0.0,
        mask: false,
        glows: [None, None],
        linear_top: None,
    }
}

/// Replaces the full-mode main-pane iced gradient quad, whose per-pixel
/// `random()` noise loop is costly on software rasterizers, with a cheap
/// procedural vertical accent wash.
pub fn main_gradient_params(tokens: Tokens) -> BackdropParams {
    let accent = tokens.glass.accent;
    let top = tokens
        .bg
        .mix(accent, if tokens.dark { 0.22 } else { 0.06 });
    BackdropParams {
        bg: tokens.bg,
        aurora: aurora_layers(tokens),
        aurora_weight: 0.0,
        cover: None,
        opacity: 1.0,
        radius: 0.0,
        mask: false,
        glows: [None, None],
        linear_top: Some((top, 0.64)),
    }
}

pub fn full_backdrop_params(tokens: Tokens, cover: Option<&ImageHandle>) -> BackdropParams {
    BackdropParams {
        bg: tokens.bg,
        aurora: aurora_layers(tokens),
        aurora_weight: 0.35,
        cover: cover
            .and_then(cover_swatches)
            .map(|colors| (colors, 0.22)),
        opacity: 1.0,
        radius: 0.0,
        mask: false,
        glows: [None, None],
        linear_top: None,
    }
}

pub fn header_aura_params(tokens: Tokens, cover: Option<&ImageHandle>) -> BackdropParams {
    if let Some(colors) = cover.and_then(cover_swatches) {
        BackdropParams {
            bg: Rgba::rgba(0, 0, 0, 0.0),
            aurora: aurora_layers(tokens),
            aurora_weight: 0.0,
            cover: Some((colors, 1.0)),
            opacity: if tokens.dark { 0.78 } else { 0.50 },
            radius: 0.0,
            mask: false,
            glows: [None, None],
            linear_top: None,
        }
    } else {
        BackdropParams {
            bg: tokens.bg,
            aurora: aurora_layers(tokens),
            aurora_weight: 1.0,
            cover: None,
            opacity: if tokens.dark { 0.88 } else { 0.72 },
            radius: 0.0,
            mask: false,
            glows: [None, None],
            linear_top: None,
        }
    }
}

pub fn modal_backdrop_params(
    tokens: Tokens,
    cover: Option<&ImageHandle>,
    radius: f32,
) -> BackdropParams {
    BackdropParams {
        bg: tokens.bg,
        aurora: aurora_layers(tokens),
        aurora_weight: 1.0,
        cover: cover
            .and_then(cover_swatches)
            .map(|colors| (colors, if tokens.dark { 0.42 } else { 0.18 })),
        opacity: 1.0,
        radius,
        mask: true,
        glows: [None, None],
        linear_top: None,
    }
}

/// Approximates the full-mode stacked-circle stage glow with two procedural
/// radial falloffs; the stacked canvas draws 60 large translucent circles,
/// which is prohibitively expensive on software rasterizers.
pub fn stage_glow_params(tokens: Tokens) -> BackdropParams {
    let glass = tokens.glass;
    let glow = glass.accent_glow.with_alpha(glass.accent_glow.a * 0.842);
    let second = glass.aurora_2.with_alpha(glass.aurora_2.a * 0.293);
    BackdropParams {
        bg: Rgba::rgba(0, 0, 0, 0.0),
        aurora: aurora_layers(tokens),
        aurora_weight: 0.0,
        cover: None,
        opacity: 1.0,
        radius: 0.0,
        mask: false,
        glows: [
            Some(RadialGlow {
                cx: 0.50,
                cy: 0.45,
                radius: 0.68,
                color: glow,
                falloff: 2.5,
            }),
            Some(RadialGlow {
                cx: 0.72,
                cy: 0.22,
                radius: 0.42,
                color: second,
                falloff: 2.7,
            }),
        ],
        linear_top: None,
    }
}

const SHADER: &str = r#"
struct Globals {
    bg: vec4<f32>,
    a1: vec4<f32>,
    a2: vec4<f32>,
    a3: vec4<f32>,
    c00: vec4<f32>,
    c10: vec4<f32>,
    c01: vec4<f32>,
    c11: vec4<f32>,
    params: vec4<f32>,
    extra: vec4<f32>,
    size: vec4<f32>,
    g1: vec4<f32>,
    g1_color: vec4<f32>,
    g2: vec4<f32>,
    g2_color: vec4<f32>,
    lin_color: vec4<f32>,
    lin_params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Globals;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VsOut {
    var corners = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let p = corners[index];
    var out: VsOut;
    out.position = vec4<f32>(p, 0.0, 1.0);
    out.uv = p * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5, 0.5);
    return out;
}

fn cover_coord(uv: vec2<f32>, target_aspect: f32, source_aspect: f32) -> vec2<f32> {
    if (target_aspect > source_aspect) {
        let scale = source_aspect / target_aspect;
        return vec2<f32>(uv.x, 0.5 + (uv.y - 0.5) * scale);
    }
    let scale = target_aspect / source_aspect;
    return vec2<f32>(0.5 + (uv.x - 0.5) * scale, uv.y);
}

fn apply_layer(rgb: vec3<f32>, alpha: f32, color: vec4<f32>, x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32, stop: f32, weight: f32) -> vec4<f32> {
    let dx = (x - cx) / rx;
    let dy = (y - cy) / ry;
    let dist = sqrt(dx * dx + dy * dy);
    let t = clamp(1.0 - dist / stop, 0.0, 1.0);
    let la = t * color.a * weight;
    return vec4<f32>(color.rgb * la + rgb * (1.0 - la), la + alpha * (1.0 - la));
}

fn apply_glow(rgb: vec3<f32>, alpha: f32, uv: vec2<f32>, aspect: f32, geom: vec4<f32>, color: vec4<f32>) -> vec4<f32> {
    if (geom.z <= 0.0) {
        return vec4<f32>(rgb, alpha);
    }
    let d = length((uv - geom.xy) * vec2<f32>(aspect, 1.0));
    let radius = geom.z * min(aspect, 1.0);
    let t = clamp(1.0 - d / max(radius, 0.0001), 0.0, 1.0);
    let la = pow(t, max(geom.w, 0.1)) * color.a;
    return vec4<f32>(color.rgb * la + rgb * (1.0 - la), la + alpha * (1.0 - la));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = clamp(in.uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let aspect = u.params.x;
    let aurora_weight = u.params.y;
    let cover_weight = u.params.z;
    let cover_present = u.params.w;

    let bg_a = u.bg.a;
    var rgb = u.bg.rgb * bg_a;
    var alpha = bg_a;

    if (aurora_weight > 0.0) {
        let auv = cover_coord(uv, aspect, 1.5);
        var state = vec4<f32>(rgb, alpha);
        state = apply_layer(state.rgb, state.a, u.a1, auv.x, auv.y, 0.16, 0.10, 0.60, 0.55, 0.64, aurora_weight);
        state = apply_layer(state.rgb, state.a, u.a2, auv.x, auv.y, 0.86, 0.18, 0.56, 0.52, 0.66, aurora_weight);
        state = apply_layer(state.rgb, state.a, u.a3, auv.x, auv.y, 0.54, 1.02, 0.72, 0.58, 0.72, aurora_weight);
        rgb = state.rgb;
        alpha = state.a;
    }

    if (cover_present > 0.5) {
        let cuv = clamp(cover_coord(uv, aspect, 1.0), vec2<f32>(0.0), vec2<f32>(1.0));
        let top = mix(u.c00, u.c10, cuv.x);
        let bottom = mix(u.c01, u.c11, cuv.x);
        let cover = mix(top, bottom, cuv.y);
        let w = cover.a * cover_weight;
        rgb = cover.rgb * w + rgb * (1.0 - w);
        alpha = w + alpha * (1.0 - w);
    }

    if (u.g1.z > 0.0) {
        let state = apply_glow(rgb, alpha, uv, aspect, u.g1, u.g1_color);
        rgb = state.rgb;
        alpha = state.a;
    }
    if (u.g2.z > 0.0) {
        let state = apply_glow(rgb, alpha, uv, aspect, u.g2, u.g2_color);
        rgb = state.rgb;
        alpha = state.a;
    }

    if (u.lin_params.x > 0.0) {
        let y = clamp(uv.y / max(u.lin_params.y, 0.0001), 0.0, 1.0);
        let t = clamp(1.0 - pow(y, 1.3), 0.0, 1.0);
        let la = t * u.lin_color.a;
        rgb = u.lin_color.rgb * la + rgb * (1.0 - la);
        alpha = la + alpha * (1.0 - la);
    }

    if (u.extra.z > 0.5) {
        let size = u.size.xy;
        let p = (in.uv - vec2<f32>(0.5, 0.5)) * size;
        let half = size * 0.5;
        let r = min(u.extra.x, min(half.x, half.y));
        let q = abs(p) - half + vec2<f32>(r, r);
        let dist = min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0, 0.0))) - r;
        let mask = clamp(0.5 - dist, 0.0, 1.0);
        rgb *= mask;
        alpha *= mask;
    }

    let out_alpha = alpha * u.extra.y;
    return vec4<f32>(rgb * u.extra.y, out_alpha);
}
"#;
