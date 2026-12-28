//! Pure-Rust port of `src/lib/visualizerReactivity.js` and the canvas drawing
//! in `src/components/FullModeVisualizer.tsx`.

use std::time::Instant;

use iced::widget::canvas::{self, LineCap, LineJoin, Path, Stroke};
use iced::{Color, Point, Rectangle, Renderer, Theme, mouse};

use crate::state::Message;

const BAND_KEYS: [usize; 4] = [0, 1, 2, 3];

#[derive(Debug, Clone)]
pub struct VisualizerReactivity {
    pub peaks: [f32; 4],
    pub fast: [f32; 4],
    pub slow: [f32; 4],
    pub energy: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub pulse: f32,
    pub beat_flash: f32,
    pub beat_strength: f32,
    pub beat_count: u32,
    pub wobble: f32,
    pub wobble_target: f32,
    pub phase: f32,
    pub time: f32,
    pub last_beat_at: f32,
}

impl Default for VisualizerReactivity {
    fn default() -> Self {
        Self {
            peaks: [0.05; 4],
            fast: [0.0; 4],
            slow: [0.0; 4],
            energy: 0.0,
            bass: 0.0,
            mid: 0.0,
            treble: 0.0,
            pulse: 0.0,
            beat_flash: 0.0,
            beat_strength: 0.0,
            beat_count: 0,
            wobble: 0.0,
            wobble_target: 0.0,
            phase: 0.0,
            time: 0.0,
            last_beat_at: -1.0,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct VisualizerState {
    pub reactivity: VisualizerReactivity,
    pub last_frame: Option<Instant>,
}

impl VisualizerState {
    pub fn reset(&mut self) {
        self.reactivity = VisualizerReactivity::default();
        self.last_frame = None;
    }

    pub fn tick(&mut self, raw: [f32; 4]) {
        let now = Instant::now();
        let dt_ms = self
            .last_frame
            .map(|last| now.duration_since(last).as_secs_f32() * 1000.0)
            .unwrap_or(16.0);
        self.last_frame = Some(now);
        self.reactivity.update(raw, dt_ms);
    }
}

fn clamp(value: f32, min: f32, max: f32) -> f32 {
    value.max(min).min(max)
}

fn approach(previous: f32, target: f32, seconds: f32, attack_tau: f32, release_tau: f32) -> f32 {
    let tau = if target > previous { attack_tau } else { release_tau };
    let factor = 1.0 - (-seconds / tau.max(0.0001)).exp();
    previous + (target - previous) * factor
}

fn hash01(value: f32) -> f32 {
    let raw = (value * 12.9898).sin() * 43758.5453;
    raw - raw.floor()
}

impl VisualizerReactivity {
    pub fn update(&mut self, raw: [f32; 4], dt_ms: f32) {
        let seconds = clamp(if dt_ms.is_finite() { dt_ms } else { 16.0 }, 1.0, 120.0) / 1000.0;
        self.time += seconds;

        for key in BAND_KEYS {
            let value = clamp(if raw[key].is_finite() { raw[key] } else { 0.0 }, 0.0, 1.5);
            let peak_decay = (-seconds / 4.5).exp();
            self.peaks[key] = (0.04_f32)
                .max(self.peaks[key] * peak_decay)
                .max(value * 1.12);
            let normalized = clamp(value / self.peaks[key], 0.0, 1.15);
            self.fast[key] = approach(self.fast[key], normalized, seconds, 0.022, 0.17);
            self.slow[key] = approach(self.slow[key], normalized, seconds, 0.7, 0.85);
        }

        let bass_transient = (self.fast[0] - self.slow[0] * 0.82).max(0.0)
            + (self.fast[3] - self.slow[3] * 0.88).max(0.0) * 0.25;
        self.pulse = bass_transient.max(self.pulse * (-seconds / 0.19).exp());

        if self.pulse > 0.16 && self.time - self.last_beat_at > 0.14 {
            self.last_beat_at = self.time;
            self.beat_count += 1;
            self.beat_strength = clamp(0.35 + self.pulse * 1.6, 0.0, 1.0);
            self.beat_flash = 1.0;
            self.wobble_target = hash01(self.beat_count as f32 * 1.37) * 2.0 - 1.0;
        }
        self.beat_flash = (self.beat_flash - seconds * 3.2).max(0.0);
        self.wobble += (self.wobble_target - self.wobble) * (1.0 - (-seconds / 0.16).exp());

        self.bass = clamp(self.fast[0] + self.pulse * 0.35, 0.0, 1.2);
        self.mid = clamp(self.fast[1], 0.0, 1.0);
        self.treble = clamp(self.fast[2], 0.0, 1.0);
        self.energy = clamp(
            self.bass * 0.58 + self.mid * 0.25 + self.treble * 0.12 + self.fast[3] * 0.05,
            0.0,
            1.2,
        );
        let phase_speed = 0.1 + self.energy * 1.5 + self.pulse * 0.9;
        self.phase += seconds * phase_speed;
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone)]
pub struct VisualizerProgram {
    pub reactivity: VisualizerReactivity,
    pub accent: Color,
    pub artwork: RectF,
    pub controls: RectF,
    pub glass: bool,
}

fn with_alpha(color: Color, alpha: f32) -> Color {
    Color { a: color.a * clamp(alpha, 0.0, 1.0), ..color }
}

impl VisualizerProgram {
    fn stroke_path(
        frame: &mut canvas::Frame,
        path: &Path,
        color: Color,
        width: f32,
        alpha: f32,
    ) {
        frame.stroke(
            path,
            Stroke::default()
                .with_color(with_alpha(color, alpha))
                .with_width(width.max(1.0))
                .with_line_cap(LineCap::Round)
                .with_line_join(LineJoin::Round),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_wave(
        &self,
        frame: &mut canvas::Frame,
        x: f32,
        y: f32,
        line_width: f32,
        amplitude: f32,
        phase: f32,
        alpha: f32,
        glow: f32,
    ) {
        if line_width <= 0.0 {
            return;
        }
        let make_path = || {
            Path::new(|builder| {
                for point in 0..=80 {
                    let ratio = point as f32 / 80.0;
                    let px = x + ratio * line_width;
                    let envelope = (std::f32::consts::PI * ratio).sin();
                    let py = y
                        + (ratio * std::f32::consts::PI * 4.0 + phase).sin()
                            * amplitude
                            * envelope;
                    if point == 0 {
                        builder.move_to(Point::new(px, py));
                    } else {
                        builder.line_to(Point::new(px, py));
                    }
                }
            })
        };
        let stroke_w = (1.2 + amplitude * 0.07).clamp(1.2, 4.0);
        if glow > 0.01 {
            let path = make_path();
            Self::stroke_path(
                frame,
                &path,
                self.accent,
                (stroke_w * 3.0).min(10.0),
                (alpha * 0.35).min(0.22),
            );
        }
        let path = make_path();
        Self::stroke_path(frame, &path, self.accent, stroke_w, alpha.min(0.62));
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_artwork_wave(
        &self,
        frame: &mut canvas::Frame,
        bounds: RectF,
        root: Rectangle,
        band: usize,
        level: f32,
        pulse: f32,
    ) {
        let right = bounds.x + bounds.w;
        let bottom = bounds.y + bounds.h;
        let available_padding = (bounds.x - 0.0)
            .min(root.width - right)
            .min(bounds.y - 0.0)
            .min(root.height - bottom)
            .min(400.0)
            .max(3.0)
            - 2.0;
        let reactive = &self.reactivity;
        let padding = available_padding.min(
            2.0 + reactive.bass * 4.0
                + pulse * 15.0
                + reactive.beat_flash * 3.0
                + reactive.wobble.abs() * pulse * 3.0,
        );
        let left = bounds.x - padding;
        let right = right + padding;
        let top = bounds.y - padding;
        let bottom = bottom + padding;
        let amplitude =
            1.2 + level * 7.0 + pulse * 11.0 + reactive.wobble.abs() * pulse * 4.0;
        let phase = reactive.phase * (0.7 + band as f32 * 0.35)
            + reactive.wobble * (band as f32 + 1.0) * 0.9;
        let line_width = 1.1 + level * 1.5 + pulse * 1.4;
        let alpha = (0.08 + level * 0.34 + pulse * 0.22).min(0.68);

        let build = || {
            Path::new(|builder| {
                for side in 0..4 {
                    let start = if side == 0 { 0 } else { 1 };
                    for point in start..=32 {
                        let ratio = point as f32 / 32.0;
                        let envelope = (std::f32::consts::PI * ratio).sin().powi(2);
                        let irregularity = (ratio * std::f32::consts::PI * 2.0 + phase * 0.5)
                            .sin()
                            * envelope
                            * pulse
                            * reactive.wobble
                            * 5.0;
                        let offset = (ratio * std::f32::consts::PI * 4.0 + phase).sin()
                            * envelope
                            * amplitude
                            + irregularity;
                        let mut x = left;
                        let mut y = top;
                        match side {
                            0 => {
                                x += ratio * (right - left);
                                y -= offset;
                            }
                            1 => {
                                x = right + offset;
                                y += ratio * (bottom - top);
                            }
                            2 => {
                                x = right - ratio * (right - left);
                                y = bottom + offset;
                            }
                            _ => {
                                x -= offset;
                                y = bottom - ratio * (bottom - top);
                            }
                        }
                        if side == 0 && point == 0 {
                            builder.move_to(Point::new(x, y));
                        } else {
                            builder.line_to(Point::new(x, y));
                        }
                    }
                }
                builder.close();
            })
        };
        let path = build();
        if band == 0 && pulse > 0.04 {
            Self::stroke_path(
                frame,
                &path,
                self.accent,
                line_width * 3.4,
                (alpha * 0.28).min(0.2),
            );
        }
        Self::stroke_path(frame, &path, self.accent, line_width, alpha);
    }
}

impl canvas::Program<Message> for VisualizerProgram
where
    Message: Clone,
{
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        {
            let frame = &mut frame;
            let dim = if self.glass { 0.55 } else { 1.0 };
            let reactive = &self.reactivity;
            let finite = |value: f32| if value.is_finite() { value.clamp(0.0, 1.3) } else { 0.0 };
            let pulse = finite(reactive.pulse).min(1.0);
            let beat = finite(reactive.beat_flash);
            let wobble = if reactive.wobble.is_finite() { reactive.wobble.clamp(-1.5, 1.5) } else { 0.0 };
            let phase_base = if reactive.phase.is_finite() { reactive.phase } else { 0.0 };
            let bands = [finite(reactive.bass), finite(reactive.mid), finite(reactive.treble)];

            for (band, value) in bands.iter().enumerate() {
                let level = value.min(1.2);
                let mut sanitized = self.clone();
                sanitized.reactivity.wobble = wobble;
                sanitized.reactivity.phase = phase_base;
                sanitized.draw_artwork_wave(frame, self.artwork, bounds, band, level * dim, pulse * dim);
            }

            if self.controls.w > 0.0 && self.controls.h > 0.0 {
                let x = self.controls.x + 8.0;
                let width = (self.controls.w - 16.0).clamp(0.0, bounds.width);
                let center_y = self.controls.y + self.controls.h / 2.0;
                for (band, value) in bands.iter().enumerate() {
                    let level = value.min(1.2);
                    let amplitude = (2.0 + level * 18.0 + pulse * 9.0 + beat * 2.0).clamp(0.0, 46.0);
                    let phase = phase_base * (0.8 + band as f32 * 0.25)
                        + wobble * (band as f32 - 1.0) * 0.7;
                    let alpha = (0.08 + level * 0.34 + pulse * 0.2) * dim;
                    let glow = if band == 0 { pulse } else { 0.0 };
                    self.draw_wave(
                        frame,
                        x,
                        center_y + (band as f32 - 1.0) * 12.0,
                        width,
                        amplitude,
                        phase,
                        alpha,
                        glow,
                    );
                }
            }
        }

        vec![frame.into_geometry()]
    }
}
