use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use iced::advanced::graphics::text::{cosmic_text, font_system, to_attributes};
use iced::widget::{button, canvas, column, container, row, scrollable, space};
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Font, Length, Point, Shadow, Size, Theme,
    Vector,
};

use crate::backend::networking::lyrics_parse::{LyricLine, WordTiming, estimate_word_timings};
use crate::state::{App, Message, format_time};
use crate::theme::{Rgba, Tokens, UiMode};
use crate::ui::common::{
    ButtonKind, btn_style, c, panel_style, regular, scroll_style, txt, ui_regular, ui_weight,
};
use crate::ui::widgets::{
    anim_button, anim_pill_button, anim_segmented_toggle, AnimButtonKind,
};

pub fn scroll_id() -> iced::widget::Id {
    iced::widget::Id::new("aurora-lyrics-scroll")
}

pub fn scroll_to_task(ratio: f32) -> iced::Task<Message> {
    iced::widget::operation::snap_to::<Message>(
        scroll_id(),
        iced::widget::operation::RelativeOffset {
            x: None,
            y: Some(ratio).into(),
        },
    )
}

pub fn scroll_to_y_task(y: f32) -> iced::Task<Message> {
    iced::widget::operation::scroll_to::<Message>(
        scroll_id(),
        iced::widget::operation::AbsoluteOffset { x: None, y: Some(y.max(0.0)) },
    )
}

pub fn line_spacing(app: &App) -> f32 {
    let t = app.tokens;
    if app.settings.ui_mode == UiMode::Glass {
        t.lg() * 1.35 + t.s(0.625) * 2.0 + t.s(0.75)
    } else {
        t.xl() * 1.35 + t.s(0.375) * 2.0 + t.s(0.75)
    }
}

pub const LYRICS_TOP_SPACER: f32 = 300.0;
pub const LYRICS_CANVAS_EXTRA: f32 = 12.0;

pub fn lyric_font_size(app: &App) -> f32 {
    let t = app.tokens;
    if app.settings.ui_mode == UiMode::Glass {
        t.lg()
    } else {
        t.xl()
    }
}

fn lyric_row_pad_v(app: &App) -> f32 {
    let t = app.tokens;
    if app.settings.ui_mode == UiMode::Glass {
        t.s(0.625)
    } else {
        t.s(0.375)
    }
}

fn lyric_row_pad_h(app: &App) -> f32 {
    let t = app.tokens;
    if app.settings.ui_mode == UiMode::Glass {
        t.s(1.0)
    } else {
        t.s(0.75)
    }
}

fn lyric_avail_width(app: &App, font_size: f32) -> f32 {
    let glass = app.settings.ui_mode == UiMode::Glass;
    let avail_width: f32 = if app.full_mode_open {
        (app.window_size.width * 0.55 - 88.0).max(220.0)
    } else {
        (520.0_f32 - 96.0).max(220.0)
    };
    let char_width = font_size * if glass { 0.53 } else { 0.60 };
    let max_chars = ((avail_width / char_width).floor() as usize).max(12);
    let _ = max_chars;
    avail_width
}

fn romanized_line_for<'a>(app: &'a App, line_idx: usize, line: &'a LyricLine) -> Option<&'a str> {
    if app.settings.lyrics_display_mode == "romanized" && app.lyrics.romanized.is_some() {
        app.lyrics
            .romanized
            .as_ref()
            .and_then(|romanized| romanized.lines.get(line_idx))
            .map(String::as_str)
    } else {
        None
    }
}

pub fn lyric_display_text(app: &App, line_idx: usize, line: &LyricLine) -> String {
    romanized_line_for(app, line_idx, line)
        .unwrap_or(&line.text)
        .to_string()
}

/// Deterministic row heights matching `lyric_line` so auto-scroll centering
/// uses the real active-line geometry (including wrapped visual lines).
pub fn lyric_row_heights(app: &App, lines: &[LyricLine], active_line: i32) -> Vec<f32> {
    let font_size = lyric_font_size(app);
    let pad_v = lyric_row_pad_v(app);
    let base_h = font_size * 1.3 + 2.0 * pad_v;
    let line_height = font_size * 1.3;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let char_width = font_size * if glass { 0.53 } else { 0.60 };
    let avail_width = lyric_avail_width(app, font_size);
    let max_chars = ((avail_width / char_width).floor() as usize).max(12);
    lines
        .iter()
        .enumerate()
        .map(|(idx, line)| {
            if idx as i32 == active_line {
                let text = lyric_display_text(app, idx, line);
                let visual_lines = wrap_visual_lines(&text, max_chars).len().max(1);
                base_h.max(visual_lines as f32 * line_height + LYRICS_CANVAS_EXTRA)
            } else {
                base_h
            }
        })
        .collect()
}

pub fn centered_scroll_target(app: &App, active_index: usize, viewport_h: f32) -> f32 {
    let Some(parsed) = app.lyrics.parsed.as_ref() else {
        return 0.0;
    };
    let lines = &parsed.lines;
    if lines.is_empty() {
        return 0.0;
    }
    let active = (active_index.min(lines.len() - 1)) as i32;
    let heights = lyric_row_heights(app, lines, active);
    let spacing = app.tokens.s(0.75);
    let mut y = LYRICS_TOP_SPACER;
    for (idx, h) in heights.iter().enumerate() {
        if idx == active as usize {
            y += h * 0.5;
            break;
        }
        y += h + spacing;
    }
    let mut target = (y - viewport_h * 0.5).max(0.0);
    if app.lyrics_content_h > 0.0 && viewport_h > 0.0 {
        target = target.min((app.lyrics_content_h - viewport_h).max(0.0));
    }
    target
}

/// Estimated wrapped-line count for mobile lyrics, matching the centered word-wrap
/// layout closely enough to anchor the active row near the top.
pub fn mobile_visual_lines(text: &str, avail_width: f32, font_size: f32, mono: bool) -> usize {
    let char_w = font_size * if mono { 0.60 } else { 0.53 };
    let max_units = (avail_width / char_w).floor().max(8.0);
    let units: f32 = text.chars().map(|ch| if ch.is_ascii() { 1.0 } else { 1.85 }).sum();
    ((units / max_units).ceil() as usize).max(1)
}

/// Estimated row heights for mobile lyric rows, including wrapped lines and
/// optional Romaji sub-lines. Mirrors `lyrics_lines_element` font/padding sizes.
pub fn mobile_lyric_row_heights(
    lines: &[(&str, Option<&str>)],
    mode: UiMode,
    active: i32,
    screen_w: f32,
) -> Vec<f32> {
    let glass = mode == UiMode::Glass;
    let mono = !glass;
    let avail = (screen_w - 44.0 - 20.0).max(140.0);
    lines
        .iter()
        .enumerate()
        .map(|(index, (text, romanized))| {
            let is_active = index as i32 == active;
            let font_size = if is_active {
                if glass { 17.0 } else { 15.5 }
            } else if glass {
                15.0
            } else {
                13.5
            };
            let display = if text.trim().is_empty() { "♪" } else { text };
            let visual = mobile_visual_lines(display, avail, font_size, mono) as f32;
            let mut height = 22.0 + visual * font_size * 1.24;
            if let Some(rom) = romanized {
                if !rom.trim().is_empty() && rom.trim() != display.trim() {
                    let rom_size = if is_active {
                        if glass { 12.0 } else { 11.0 }
                    } else if glass {
                        11.2
                    } else {
                        10.2
                    };
                    let rom_lines = mobile_visual_lines(rom, avail, rom_size, mono) as f32;
                    height += 8.0 + rom_lines * rom_size * 1.24;
                }
            }
            height
        })
        .collect()
}

/// Scroll offset that puts the active row near the top of the viewport with a
/// small breathing margin, clamped to [0, max_scroll].
pub fn mobile_top_anchor_target(heights: &[f32], active: usize, viewport_h: f32) -> f32 {
    if heights.is_empty() || viewport_h <= 0.0 {
        return 0.0;
    }
    let active = active.min(heights.len() - 1);
    let before: f32 = heights.iter().take(active).sum();
    let total: f32 = heights.iter().sum();
    let max_scroll = (total - viewport_h).max(0.0);
    (before - 6.0).clamp(0.0, max_scroll)
}

pub const MOBILE_TWEEN_DURATION_SECS: f32 = 0.42;
pub const MOBILE_PROGRAMMATIC_SETTLE_MS: u64 = 220;
pub const MOBILE_SCROLL_EXPECTED_TOLERANCE: f32 = 72.0;
pub const POSITION_DRIFT_RESYNC_SECS: f64 = 0.15;

/// Position of a mobile programmatic lyrics tween at `elapsed_secs`.
pub fn mobile_tween_position(from: f32, to: f32, elapsed_secs: f32) -> f32 {
    let t = (elapsed_secs / MOBILE_TWEEN_DURATION_SECS).clamp(0.0, 1.0);
    from + (to - from) * crate::state::ease_out_cubic(t)
}

/// Decides whether an incoming scroll event is caused by our programmatic
/// tween rather than a real user drag. A real touch on the lyrics area always
/// yields immediately (even during a tween); otherwise scroll callbacks are
/// suppressed for the whole tween plus a short settle tail. This avoids the
/// old 180ms-window vs 420ms-tween race that killed continuous auto-follow.
pub fn scroll_is_programmatic(
    tween_active: bool,
    pointer_active: bool,
    since_programmatic_ms: Option<u64>,
) -> bool {
    if pointer_active {
        return false;
    }
    tween_active
        || since_programmatic_ms
            .map(|ms| ms < MOBILE_PROGRAMMATIC_SETTLE_MS)
            .unwrap_or(false)
}

/// Monotonic playback position interpolation from a wall-clock anchor.
pub fn interpolate_position_secs(
    anchor_pos_secs: f64,
    elapsed_secs: f64,
    playing: bool,
    duration_secs: f64,
) -> f64 {
    let raw = if playing {
        anchor_pos_secs + elapsed_secs.max(0.0)
    } else {
        anchor_pos_secs
    };
    let clamped = raw.max(0.0);
    if duration_secs > 0.0 {
        clamped.min(duration_secs)
    } else {
        clamped
    }
}

/// True when a reported audio poll differs enough from the local monotonic
/// clock that a hard resync is warranted.
pub fn needs_position_resync(predicted_secs: f64, reported_secs: f64) -> bool {
    (reported_secs - predicted_secs).abs() > POSITION_DRIFT_RESYNC_SECS
}

pub fn active_line_index(lines: &[LyricLine], position: f64) -> i32 {
    let mut active: i32 = -1;
    for (index, line) in lines.iter().enumerate() {
        if position + 0.04 >= line.time {
            active = index as i32;
        } else {
            break;
        }
    }
    active
}

fn vocal_ease(value: f32) -> f32 {
    let clamped = value.clamp(0.0, 1.0);
    let smooth = if clamped < 0.5 {
        2.0 * clamped * clamped
    } else {
        1.0 - (-2.0 * clamped + 2.0).powi(2) / 2.0
    };
    clamped * 0.55 + smooth * 0.45
}

fn alpha(rgba: Rgba, a: f32) -> Rgba {
    rgba.with_alpha((rgba.a * a).clamp(0.0, 1.0))
}

fn pill_style(t: Tokens, mode: UiMode) -> impl Fn(&Theme) -> container::Style {
    move |_| match mode {
        UiMode::Glass => container::Style {
            text_color: Some(c(t.glass.text_muted)),
            background: Some(Background::Color(c(t.glass.row))),
            border: Border {
                color: c(t.glass.border),
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        },
        UiMode::Terminal => container::Style {
            text_color: Some(c(t.text_dim)),
            background: Some(Background::Color(c(t.panel))),
            border: Border {
                color: c(t.border),
                width: 1.0,
                radius: 0.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        },
    }
}

fn badge<'a>(
    t: Tokens,
    mode: UiMode,
    value: impl Into<String>,
) -> Element<'a, Message> {
    let label = value.into();
    container(txt(label, t.s(0.625), if mode == UiMode::Glass { t.glass.text_muted } else { t.text_dim }, ui_regular(mode)))
        .padding(iced::Padding {
            top: t.s(0.125),
            right: if mode == UiMode::Glass { t.s(0.75) } else { t.s(0.5) },
            bottom: t.s(0.125),
            left: if mode == UiMode::Glass { t.s(0.75) } else { t.s(0.5) },
        })
        .style(pill_style(t, mode))
        .into()
}

fn small_button<'a>(
    app: &'a App,
    id: &str,
    label: impl Into<String>,
    msg: Message,
    primary: bool,
) -> Element<'a, Message> {
    anim_pill_button(
        app,
        id,
        label,
        if primary { AnimButtonKind::Primary } else { AnimButtonKind::Pill },
        false,
        true,
        Some(msg),
    )
}

fn centered_card<'a>(
    t: Tokens,
    mode: UiMode,
    children: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let glass = mode == UiMode::Glass;
    container(
        container(column(children).spacing(t.s(0.25)).align_x(Alignment::Center))
            .padding(iced::Padding {
                top: t.s(0.75),
                right: t.s(1.0),
                bottom: t.s(0.75),
                left: t.s(1.0),
            })
            .style(move |_| {
                let mut style = panel_style(t, mode, false);
                style.border.radius = if glass { 16.0.into() } else { 0.0.into() };
                style
            }),
    )
    .width(Fill)
    .height(Fill)
    .center_x(Fill)
    .center_y(Fill)
    .style(move |_| container::Style {
        background: None,
        text_color: Some(c(if glass { t.glass.text_muted } else { t.text_muted })),
        border: Border::default(),
        shadow: Shadow::default(),
        snap: true,
    })
    .into()
}

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let lyrics = &app.lyrics;
    let current = app.current.as_ref();

    let lines: &[LyricLine] = lyrics
        .parsed
        .as_ref()
        .map(|parsed| parsed.lines.as_slice())
        .unwrap_or(&[]);
    let has_lyrics = !lyrics.raw.trim().is_empty() && !lines.is_empty();

    if lyrics.loading && !has_lyrics {
        let duration = app.playback.duration.max(current.map(|track| track.duration as f64).unwrap_or(0.0));
        let title = if glass { "Searching lyrics…" } else { "[ SEARCHING LRCLIB... ]" };
        let subtitle = if duration > 0.0 {
            format!("Matching LRC closest to {}", format_time(duration))
        } else {
            "Querying LRCLIB & fallback lyrics API".to_string()
        };
        return centered_card(
            t,
            mode,
            vec![
                txt(
                    title,
                    t.xs(),
                    if glass { g.accent } else { t.border_bright },
                    ui_weight(mode, iced::font::Weight::Semibold),
                ),
                txt(subtitle, t.s(0.6875), if glass { g.text_dim } else { t.text_dim }, ui_regular(mode)),
            ],
        );
    }

    if !has_lyrics {
        let title = if glass { "No lyrics available" } else { "<! NO_LYRICS_AVAILABLE >" };
        let mut children: Vec<Element<'_, Message>> = vec![
            txt(
                title,
                t.xs(),
                if glass { g.text_bright } else { t.text_bright },
                ui_weight(mode, iced::font::Weight::Semibold),
            ),
            txt(
                "No synced .lrc or plain lyrics found on LRCLIB or fallback API.",
                t.s(0.6875),
                if glass { g.text_dim } else { t.text_dim },
                ui_regular(mode),
            ),
        ];
        if current.is_some() {
            children.push(small_button(
                app,
                "lyrics-retry-search",
                if glass { "Retry search" } else { "[ RETRY SEARCH ]" },
                Message::LyricsRetry,
                false,
            ));
        }
        return centered_card(t, mode, children);
    }

    let parsed = lyrics.parsed.as_ref().expect("parsed lyrics present");
    let is_estimated = parsed.is_estimated;
    let active_detection = lyrics.detection.as_ref();
    let detection_available = active_detection.map(|d| d.available).unwrap_or(false);
    let show_romanized = app.settings.lyrics_display_mode == "romanized"
        && lyrics.romanized.is_some();
    let is_original_displayed = !show_romanized;
    let active_line = active_line_index(lines, app.playback.position);

    let result = lyrics.result.as_ref();
    let selected = result.and_then(|res| {
        lyrics
            .selected_candidate
            .as_ref()
            .and_then(|id| res.candidates.iter().find(|candidate| &candidate.id == id))
            .or_else(|| res.candidates.first())
    });
    let all_candidates = result.map(|res| res.candidates.as_slice()).unwrap_or(&[]);
    let source = selected
        .map(|candidate| candidate.source.as_str())
        .unwrap_or("lrclib");
    let matched_dur = selected
        .map(|candidate| {
            if candidate.duration > 0.0 {
                candidate.duration
            } else {
                candidate.last_timestamp.unwrap_or(0.0)
            }
        })
        .unwrap_or(0.0);
    let dur_delta = selected.and_then(|candidate| {
        candidate.duration_diff.filter(|value| value.is_finite())
    });

    let meta_label = if show_romanized {
        "ROMANIZED • ESTIMATED SYNC".to_string()
    } else if source == "lyrics.ovh" {
        "FALLBACK API • PLAIN".to_string()
    } else if is_estimated {
        "PLAIN • ESTIMATED SYNC".to_string()
    } else {
        "LRCLIB • WORD & LETTER SYNC".to_string()
    };

    let mut meta_badges: Vec<Element<'_, Message>> = vec![badge(t, mode, meta_label)];
    if matched_dur > 0.0 {
        let label = if let Some(delta) = dur_delta {
            format!("LRC {} (Δ {:.1}s)", format_time(matched_dur), delta)
        } else {
            format!("LRC {}", format_time(matched_dur))
        };
        meta_badges.push(badge(t, mode, label));
    }
    if all_candidates.len() > 1 {
        let label = if glass {
            if lyrics.picker_open {
                "Hide matches".to_string()
            } else {
                format!("{} matches", all_candidates.len())
            }
        } else if lyrics.picker_open {
            "[ HIDE MATCHES ]".to_string()
        } else {
            format!("[ {} MATCHES ]", all_candidates.len())
        };
        meta_badges.push(small_button(app, "lyrics-toggle-picker", label, Message::ToggleLyricsPicker, false));
    }
    let mut meta_controls: Vec<Element<'_, Message>> = Vec::new();
    if detection_available {
        meta_controls.push(script_toggle(app, is_original_displayed, show_romanized));
    }
    if app.lyrics_manual_until.map(|until| std::time::Instant::now() < until).unwrap_or(false) {
        meta_controls.push(small_button(app, "lyrics-recenter", if glass { "Sync" } else { "[ RECENTER ]" }, Message::LyricsRecenter, false));
    }

    let mut meta_children: Vec<Element<'_, Message>> = Vec::new();
    meta_children.push(
        container(
            row(meta_badges)
                .spacing(t.s(0.5))
                .align_y(Alignment::Center)
                .wrap(),
        )
        .width(Fill)
        .align_x(Alignment::Center)
        .into(),
    );
    if !meta_controls.is_empty() {
        meta_children.push(
            container(
                row(meta_controls)
                    .spacing(t.s(0.5))
                    .align_y(Alignment::Center)
                    .padding(iced::Padding { top: t.s(0.125), right: 0.0, bottom: 0.0, left: 0.0 }),
            )
            .width(Fill)
            .align_x(Alignment::Center)
            .into(),
        );
    }
    if let Some(detection) = active_detection {
        for warning in &detection.warnings {
            meta_children.push(
                container(txt(
                    warning.clone(),
                    t.s(0.625),
                    if glass { g.text_muted } else { t.text_muted },
                    ui_regular(mode),
                ))
                .padding(iced::Padding {
                    top: t.s(0.125),
                    right: if glass { t.s(0.75) } else { t.s(0.5) },
                    bottom: t.s(0.125),
                    left: if glass { t.s(0.75) } else { t.s(0.5) },
                })
                .style(pill_style(t, mode))
                .into(),
            );
        }
    }
    if let Some(error) = &lyrics.romanization_error {
        meta_children.push(
            container(txt(
                error.clone(),
                t.s(0.625),
                if glass { g.text_muted } else { t.text_muted },
                ui_regular(mode),
            ))
            .padding(iced::Padding {
                top: t.s(0.125),
                right: t.s(0.75),
                bottom: t.s(0.125),
                left: t.s(0.75),
            })
            .style(pill_style(t, mode))
            .into(),
        );
    }
    if show_romanized
        && lyrics
            .romanized
            .as_ref()
            .map(|romanized| romanized.incomplete_japanese)
            .unwrap_or(false)
    {
        meta_children.push(
            container(txt(
                "Some Kanji readings were unavailable; those characters remain unchanged.",
                t.s(0.625),
                if glass { g.text_muted } else { t.text_muted },
                ui_regular(mode),
            ))
            .padding(iced::Padding {
                top: t.s(0.125),
                right: t.s(0.75),
                bottom: t.s(0.125),
                left: t.s(0.75),
            })
            .style(pill_style(t, mode))
            .into(),
        );
    }

    let meta_bar = container(
        column(meta_children)
            .spacing(t.s(0.375))
            .align_x(Alignment::Center),
    )
    .width(Fill)
    .align_x(Alignment::Center);

    let mut body_children: Vec<Element<'_, Message>> = Vec::new();
    if lyrics.picker_open && all_candidates.len() > 1 {
        body_children.push(candidate_picker(app, all_candidates));
    }

    let mut line_elements: Vec<Element<'_, Message>> = Vec::new();
    for (line_idx, line) in lines.iter().enumerate() {
        let romanized_line = if show_romanized {
            lyrics
                .romanized
                .as_ref()
                .and_then(|romanized| romanized.lines.get(line_idx))
                .map(String::as_str)
        } else {
            None
        };
        let display_text = romanized_line.unwrap_or(&line.text).to_string();
        let words: Vec<WordTiming> = if show_romanized && romanized_line.is_some() {
            estimate_word_timings(&display_text, line.time, line.end_time)
        } else {
            line.words.clone()
        };
        let is_active = line_idx as i32 == active_line;
        let is_past = active_line != -1 && (line_idx as i32) < active_line;
        let next_start = lines.get(line_idx + 1).map(|next| next.time);
        let depth = if active_line < 0 { 0 } else { (line_idx as i32 - active_line).unsigned_abs() as usize };
        line_elements.push(lyric_line(
            app,
            line_idx,
            line,
            &display_text,
            &words,
            is_active,
            is_past,
            app.playback.position,
            next_start,
            depth,
            show_romanized,
        ));
    }

    let mut lines_with_spacers: Vec<Element<'_, Message>> = vec![space().height(LYRICS_TOP_SPACER).into()];
    lines_with_spacers.extend(line_elements);
    lines_with_spacers.push(space().height(LYRICS_TOP_SPACER).into());
    let lines_column = column(lines_with_spacers)
        .spacing(if glass { t.s(0.75) } else { t.s(0.75) })
        .padding(iced::Padding {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        })
        .width(Fill);

    let max_width = 672.0_f32;
    body_children.push(
        container(lines_column)
            .max_width(max_width)
            .width(Fill)
            .into(),
    );

    let content = column(body_children)
        .spacing(if glass { t.s(1.1) } else { t.s(1.25) })
        .padding(iced::Padding {
            top: 0.0,
            right: t.s(1.0),
            bottom: 0.0,
            left: t.s(1.0),
        })
        .width(Fill)
        .align_x(Alignment::Center);

    let scroll = scrollable(content)
        .id(scroll_id())
        .height(Fill)
        .width(Fill)
        .on_scroll(|viewport| Message::LyricsScrolled {
            y: viewport.absolute_offset().y,
            viewport_h: viewport.bounds().height,
            content_h: viewport.content_bounds().height,
        })
        .style(scroll_style(t, mode));

    let wrapper = container(
        column![
            meta_bar,
            container(scroll)
                .height(Fill)
                .width(Fill)
                .padding(iced::Padding {
                    top: t.s(0.25),
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                }),
        ]
        .spacing(0)
        .height(Fill)
        .width(Fill),
    )
    .height(Fill)
    .width(Fill)
    .style(move |_| container::Style {
        background: None,
        text_color: Some(c(if glass { g.text } else { t.text })),
        border: Border::default(),
        shadow: Shadow::default(),
        snap: true,
    });
    wrapper.into()
}

fn script_toggle<'a>(
    app: &'a App,
    original_active: bool,
    romanized_active: bool,
) -> Element<'a, Message> {
    anim_segmented_toggle(
        app,
        "lyrics-script",
        "ORIGINAL",
        original_active,
        Message::SetLyricsMode("original".to_string()),
        "ROMANIZED",
        romanized_active,
        Message::SetLyricsMode("romanized".to_string()),
    )
}

fn candidate_picker<'a>(app: &'a App, candidates: &[crate::backend::networking::lyrics::LyricsCandidate]) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let selected_id = app.lyrics.selected_candidate.as_deref();
    let mut children: Vec<Element<'_, Message>> = Vec::new();
    let duration = app.playback.duration;
    let header_left = txt(
        "LRCLIB CANDIDATES (SORTED BY CLOSEST LENGTH)",
        t.s(0.625),
        if glass { g.text_dim } else { t.text_dim },
        ui_regular(mode),
    );
    let header: Element<'_, Message> = if duration > 0.0 {
        row![
            header_left,
            space().width(Fill),
            txt(
                format!("TRACK: {}", format_time(duration)),
                t.s(0.625),
                if glass { g.text_dim } else { t.text_dim },
                ui_regular(mode),
            ),
        ]
        .align_y(Alignment::Center)
        .into()
    } else {
        header_left
    };
    children.push(
        container(header)
            .padding(iced::Padding {
                top: t.s(0.25),
                right: t.s(0.5),
                bottom: t.s(0.25),
                left: t.s(0.5),
            })
            .width(Fill)
            .style(move |_| container::Style {
                border: Border {
                    color: c(t.border),
                    width: 0.0,
                    radius: 0.0.into(),
                },
                ..Default::default()
            })
            .into(),
    );
    for candidate in candidates.iter().take(8) {
        let is_selected = selected_id == Some(candidate.id.as_str());
        let mut label = String::new();
        if !candidate.artist_name.is_empty() {
            label.push_str(&candidate.artist_name);
            label.push_str(" — ");
        }
        label.push_str(&candidate.track_name);
        if let Some(album) = candidate.album_name.as_ref().filter(|value| !value.trim().is_empty()) {
            label.push_str(&format!(" ({album})"));
        }
        let c_dur = if candidate.duration > 0.0 {
            candidate.duration
        } else {
            candidate.last_timestamp.unwrap_or(0.0)
        };
        let kind = if candidate.synced_lyrics.is_some() { "LRC" } else { "TXT" };
        let right_label = if glass {
            format!(
                "{kind} {}{}",
                if c_dur > 0.0 { format_time(c_dur) } else { "--:--".to_string() },
                candidate
                    .duration_diff
                    .filter(|value| value.is_finite())
                    .map(|delta| format!(" Δ{:.1}s", delta))
                    .unwrap_or_default()
            )
        } else {
            format!(
                "[{kind}] {}{}",
                if c_dur > 0.0 { format_time(c_dur) } else { "--:--".to_string() },
                candidate
                    .duration_diff
                    .filter(|value| value.is_finite())
                    .map(|delta| format!(" Δ{:.1}s", delta))
                    .unwrap_or_default()
            )
        };
        let id = candidate.id.clone();
        children.push(anim_button(
            app,
            &format!("lyrics-candidate-{id}"),
            AnimButtonKind::Segment,
            is_selected,
            true,
            iced::Padding {
                top: t.s(0.375),
                right: t.s(0.5),
                bottom: t.s(0.375),
                left: t.s(0.5),
            },
            Fill,
            Length::Shrink,
            if glass { 10.0 } else { 0.0 },
            Some(Message::LyricsSelectCandidate(id)),
            move |look| {
                row![
                    container(txt(
                        label.clone(),
                        t.s(0.6875),
                        look.fg,
                        if is_selected {
                            ui_weight(mode, iced::font::Weight::Semibold)
                        } else {
                            ui_regular(mode)
                        },
                    ))
                    .width(Fill)
                    .clip(true),
                    txt(
                        right_label.clone(),
                        t.s(0.625),
                        look.fg.with_alpha(0.82),
                        if glass { ui_regular(mode) } else { regular() },
                    ),
                ]
                .spacing(t.s(0.5))
                .align_y(Alignment::Center)
                .into()
            },
        ));
    }
    let card = container(column(children).spacing(t.s(0.25)).width(Fill))
        .padding(if glass { t.s(0.625) } else { t.s(0.5) })
        .max_width(672.0)
        .width(Fill)
        .style(move |_| {
            let mut style = panel_style(t, mode, false);
            style.border.radius = if glass { 16.0.into() } else { 0.0.into() };
            style
        });
    container(card)
        .width(Fill)
        .align_x(Alignment::Center)
        .into()
}

fn line_style(
    t: Tokens,
    mode: UiMode,
    active: bool,
    glass_hover: bool,
) -> button::Style {
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    if glass {
        let accent_soft = g.accent_soft;
        let transparent_accent = Color {
            a: 0.0,
            ..c(g.accent_soft)
        };
        button::Style {
            background: Some(if active {
                Background::Gradient(iced::Gradient::Linear(
                    iced::gradient::Linear::new(0.0).add_stops([
                        iced::gradient::ColorStop {
                            offset: 0.0,
                            color: c(accent_soft),
                        },
                        iced::gradient::ColorStop {
                            offset: 1.0,
                            color: transparent_accent,
                        },
                    ]),
                ))
            } else if glass_hover {
                Background::Color(c(g.row))
            } else {
                Background::Color(Color::TRANSPARENT)
            }),
            text_color: c(if active { g.text_bright } else { g.text }),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 16.0.into(),
            },
            shadow: if active {
                Shadow {
                    color: c(g.accent_glow),
                    offset: Vector::new(0.0, 0.0),
                    blur_radius: 26.0,
                }
            } else {
                Shadow::default()
            },
            snap: true,
        }
    } else {
        button::Style {
            background: Some(Background::Color(c(if active {
                t.panel
            } else if glass_hover {
                t.panel
            } else {
                Rgba::rgba(0, 0, 0, 0.0)
            }))),
            text_color: c(if active { t.border_bright } else { t.text }),
            border: Border {
                color: c(if active { t.border_bright } else { Rgba::rgba(0, 0, 0, 0.0) }),
                width: 1.0,
                radius: 2.0.into(),
            },
            shadow: if active {
                Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
                    offset: Vector::new(0.0, 0.0),
                    blur_radius: 24.0,
                }
            } else {
                Shadow::default()
            },
            snap: true,
        }
    }
}

fn lyric_line<'a>(
    app: &'a App,
    line_idx: usize,
    line: &LyricLine,
    display_text: &str,
    words: &[WordTiming],
    is_active: bool,
    is_past: bool,
    position: f64,
    next_line_start: Option<f64>,
    depth: usize,
    show_romanized: bool,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let line_font_size = lyric_font_size(app);
    let row_pad_v = lyric_row_pad_v(app);
    let row_pad_h = lyric_row_pad_h(app);
    let base_row_h = line_font_size * 1.3 + 2.0 * row_pad_v;

    let timestamp_color = if is_active {
        if glass { g.accent } else { t.border_bright }
    } else if glass {
        alpha(g.text_dim, 0.60)
    } else {
        alpha(t.text_dim, 0.60)
    };
    let timestamp = txt(
        format_time(line.time),
        t.s(0.625),
        timestamp_color,
        if glass { ui_weight(mode, iced::font::Weight::Semibold) } else { regular() },
    );

    if !is_active {
        let depth_factor = match depth { 0 | 1 => 1.0, 2 => 0.82, 3 => 0.68, _ => 0.55 };
        let text_color = if is_past {
            if glass { alpha(g.text_dim, 0.70 * depth_factor) } else { alpha(t.text_muted, 0.55 * depth_factor) }
        } else if glass {
            alpha(g.text_muted, 0.85 * depth_factor)
        } else {
            alpha(t.text_dim, 0.75 * depth_factor)
        };
        let depth_size = match depth { 0 | 1 => 1.0, 2 => 0.97, _ => 0.94 };
        let line_id = format!(
            "lyric-line-{}-{}",
            app.current.as_ref().map(|track| track.id.as_str()).unwrap_or(""),
            line_idx
        );
        let timestamp_text = format_time(line.time);
        let display_owned = display_text.to_string();
        return anim_button(
            app,
            &line_id,
            AnimButtonKind::Ghost,
            false,
            true,
            iced::Padding {
                top: 0.0,
                right: row_pad_h,
                bottom: 0.0,
                left: row_pad_h,
            },
            Fill,
            Length::Fixed(base_row_h),
            if glass { 16.0 } else { 2.0 },
            Some(Message::SeekTo(line.time)),
            move |look| {
                row![
                    txt(
                        timestamp_text.clone(),
                        t.s(0.625),
                        timestamp_color.mix(look.fg, 0.35 * look.hover),
                        if glass { ui_weight(mode, iced::font::Weight::Semibold) } else { regular() },
                    ),
                    txt(
                        display_owned.clone(),
                        line_font_size * depth_size,
                        text_color.mix(look.fg, 0.3 * look.hover),
                        ui_regular(mode),
                    ),
                ]
                .spacing(t.s(0.75))
                .align_y(Alignment::Center)
                .width(Fill)
                .into()
            },
        );
    }

    let span_end = if line.end_time > line.time + 0.08 {
        line.end_time
    } else {
        next_line_start.unwrap_or(line.time + 6.0)
    };
    let span = (span_end - line.time).clamp(0.8, 12.0).max(0.8);
    let line_progress = ((position - line.time) / span).clamp(0.0, 1.0) as f32;
    let total_chars: usize = words
        .iter()
        .map(|w| w.text.chars().count() + w.trailing_space.chars().count())
        .sum::<usize>()
        .max(display_text.chars().count())
        .max(1);
    let progress_chars: f32 = if words.is_empty() {
        line_progress * total_chars as f32
    } else {
        let mut acc = 0usize;
        let mut result = total_chars as f32;
        for word in words {
            let wc = word.text.chars().count();
            let trail = word.trailing_space.chars().count();
            let dur = (word.end - word.start).max(0.03);
            if position < word.start {
                result = acc as f32;
                break;
            }
            if position <= word.end {
                let f = ((position - word.start) / dur).clamp(0.0, 1.0) as f32;
                result = acc as f32 + f * wc as f32;
                break;
            }
            acc += wc + trail;
        }
        result.min(total_chars as f32)
    };

    let avail_width: f32 = if app.full_mode_open {
        (app.window_size.width * 0.55 - 88.0).max(220.0)
    } else {
        (520.0_f32 - 96.0).max(220.0)
    };
    let char_width = line_font_size * if glass { 0.53 } else { 0.60 };
    let max_chars = ((avail_width / char_width).floor() as usize).max(12);
    let visual_lines = wrap_visual_lines(display_text, max_chars);
    let line_height = line_font_size * 1.3;
    let line_font = ui_weight(mode, iced::font::Weight::Semibold);
    let track_id = app
        .current
        .as_ref()
        .map(|track| track.id.as_str())
        .unwrap_or("");
    let shaped_lines: Vec<Arc<ShapedLine>> = visual_lines
        .iter()
        .map(|line| {
            shaped_line_cached(
                line,
                line_font,
                line_font_size,
                line_height,
                track_id,
                line_idx,
                avail_width.to_bits(),
                show_romanized,
            )
        })
        .collect();
    let canvas_h = visual_lines.len() as f32 * line_height + LYRICS_CANVAS_EXTRA;
    let active_row_h = base_row_h.max(canvas_h);
    let program = LyricSweepProgram {
        shaped_lines,
        progress_chars,
        total_chars: total_chars as f32,
        base: c(if glass { alpha(g.text_muted, 0.62) } else { alpha(t.text_dim, 0.75) }),
        highlight: c(if glass { g.text_bright } else { t.text_bright }),
        accent: c(if glass { g.accent } else { t.border_bright }),
        font_size: line_font_size,
        line_height,
        animate: app.settings.animations_enabled,
        full_mode: app.full_mode_open,
    };
    let sweep = canvas(program).width(Fill).height(Length::Fixed(canvas_h));
    let line_id = format!(
        "lyric-line-{}-{}",
        app.current.as_ref().map(|track| track.id.as_str()).unwrap_or(""),
        line_idx
    );
    let timestamp_text = format_time(line.time);
    let timestamp_button = anim_button(
        app,
        &format!("{line_id}-time"),
        AnimButtonKind::Ghost,
        false,
        true,
        iced::Padding::ZERO,
        Length::Shrink,
        Length::Shrink,
        if glass { 8.0 } else { 0.0 },
        Some(Message::SeekTo(line.time)),
        move |look| {
            txt(
                timestamp_text.clone(),
                t.s(0.625),
                timestamp_color.mix(look.fg, 0.4 * look.hover),
                if glass { ui_weight(mode, iced::font::Weight::Semibold) } else { regular() },
            )
        },
    );
    let content = container(
        row![timestamp_button, sweep]
            .spacing(t.s(0.75))
            .align_y(Alignment::Center)
            .width(Fill),
    )
    .padding(iced::Padding {
        top: 0.0,
        right: row_pad_h,
        bottom: 0.0,
        left: row_pad_h,
    })
    .height(Length::Fixed(active_row_h))
    .align_y(Alignment::Center)
    .width(Fill)
    .style(move |_| {
        let style = line_style(t, mode, true, false);
        container::Style {
            text_color: Some(style.text_color),
            background: style.background,
            border: style.border,
            shadow: style.shadow,
            snap: style.snap,
        }
    });
    iced::widget::mouse_area(content).on_press(Message::SeekTo(line.time)).into()
}

/// Pre-computes shaped glyph layouts off the UI thread for every lyric line
/// (prioritizing the active line and upcoming lines) so a line transition never
/// triggers synchronous cosmic-text shaping or outline extraction in `view()`.
pub fn schedule_lyrics_layout_prewarm(app: &App) {
    let Some(parsed) = app.lyrics.parsed.as_ref() else {
        return;
    };
    let lines = &parsed.lines;
    if lines.is_empty() {
        return;
    }
    let track_id = app
        .current
        .as_ref()
        .map(|track| track.id.clone())
        .unwrap_or_default();
    let mode = app.settings.ui_mode;
    let font_size = lyric_font_size(app);
    let line_height = font_size * 1.3;
    let font = ui_weight(mode, iced::font::Weight::Semibold);
    let glass = mode == UiMode::Glass;
    let char_width = font_size * if glass { 0.53 } else { 0.60 };
    let show_romanized = app.settings.lyrics_display_mode == "romanized"
        && app.lyrics.romanized.is_some();
    let active = active_line_index(lines, app.playback.position).max(0) as usize;
    let n = lines.len();
    let mut entries: Vec<(String, usize, u32, bool)> = Vec::new();
    for full_mode in [true, false] {
        let avail_width: f32 = if full_mode {
            (app.window_size.width * 0.55 - 88.0).max(220.0)
        } else {
            (520.0_f32 - 96.0).max(220.0)
        };
        let max_chars = ((avail_width / char_width).floor() as usize).max(12);
        let width_bits = avail_width.to_bits();
        for offset in 0..n {
            let idx = (active + offset) % n;
            let line = &lines[idx];
            let text = if show_romanized {
                app.lyrics
                    .romanized
                    .as_ref()
                    .and_then(|romanized| romanized.lines.get(idx))
                    .cloned()
                    .unwrap_or_else(|| line.text.clone())
            } else {
                line.text.clone()
            };
            for visual in wrap_visual_lines(&text, max_chars) {
                entries.push((visual, idx, width_bits, show_romanized));
            }
        }
    }
    let generation = PREWARM_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    let _ = std::thread::Builder::new()
        .name("aurora-lyrics-prewarm".to_string())
        .spawn(move || {
            for (text, line_idx, width_bits, romanized) in entries {
                if PREWARM_GENERATION.load(std::sync::atomic::Ordering::Relaxed) != generation {
                    break;
                }
                let _ = shaped_line_cached(
                    &text,
                    font,
                    font_size,
                    line_height,
                    &track_id,
                    line_idx,
                    width_bits,
                    romanized,
                );
            }
        });
}

fn wrap_visual_lines(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut count = 0usize;
    for word in text.split(' ') {
        let wlen = word.chars().count();
        if count > 0 && count + 1 + wlen > max_chars {
            lines.push(std::mem::take(&mut current));
            count = 0;
        }
        if count > 0 {
            current.push(' ');
            count += 1;
        }
        if wlen > max_chars && count == 0 {
            for ch in word.chars() {
                if count >= max_chars {
                    lines.push(std::mem::take(&mut current));
                    count = 0;
                }
                current.push(ch);
                count += 1;
            }
        } else {
            current.push_str(word);
            count += wlen;
        }
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}

fn shy_is_non_space(ch: char) -> bool { !ch.is_whitespace() }

struct ShapedGlyph {
    path: canvas::Path,
    left: f32,
    width: f32,
    baseline_y: f32,
}

struct ShapedLine {
    width: f32,
    glyphs: Vec<ShapedGlyph>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct ShapeKey {
    text: String,
    size_bits: u32,
    line_height_bits: u32,
    font: String,
    track_id: String,
    line_idx: usize,
    width_bits: u32,
    romanized: bool,
}

static SHAPE_CACHE: OnceLock<Mutex<HashMap<ShapeKey, Arc<ShapedLine>>>> = OnceLock::new();
static PREWARM_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn shaped_line_cached(
    text: &str,
    font: Font,
    font_size: f32,
    line_height: f32,
    track_id: &str,
    line_idx: usize,
    width_bits: u32,
    romanized: bool,
) -> Arc<ShapedLine> {
    let key = ShapeKey {
        text: text.to_string(),
        size_bits: font_size.to_bits(),
        line_height_bits: line_height.to_bits(),
        font: format!("{:?}", font),
        track_id: track_id.to_string(),
        line_idx,
        width_bits,
        romanized,
    };
    let cache = SHAPE_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(hit) = guard.get(&key) {
            return Arc::clone(hit);
        }
    }
    let shape_started = std::time::Instant::now();
    let shaped = Arc::new(shape_line(text, font, font_size, line_height));
    if std::env::var_os("AURORA_DEBUG_PERF").is_some() {
        log::info!(
            "perf lyric_shape_miss chars={} glyphs={} us={}",
            text.chars().count(),
            shaped.glyphs.len(),
            shape_started.elapsed().as_micros()
        );
    }
    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= 2048 {
            guard.clear();
        }
        guard.insert(key, Arc::clone(&shaped));
    }
    shaped
}

fn shape_line(text: &str, font: Font, font_size: f32, line_height: f32) -> ShapedLine {
    let mut glyphs = Vec::new();
    let mut width = 0.0_f32;
    let Ok(mut font_system_guard) = font_system().write() else {
        return ShapedLine { width: 1.0, glyphs };
    };
    let fs = font_system_guard.raw();
    let attrs = to_attributes(font);
    let mut buffer = cosmic_text::Buffer::new(fs, cosmic_text::Metrics::new(font_size, line_height));
    buffer.set_size(fs, Some(100000.0), Some(line_height * 4.0));
    buffer.set_wrap(fs, cosmic_text::Wrap::None);
    buffer.set_text(fs, text, &attrs, cosmic_text::Shaping::Advanced, None);
    let mut swash = cosmic_text::SwashCache::new();
    for run in buffer.layout_runs() {
        width = width.max(run.line_w);
        for glyph in run.glyphs.iter() {
            let slice = text.get(glyph.start..glyph.end).unwrap_or("");
            if slice.chars().all(char::is_whitespace) {
                continue;
            }
            let physical = glyph.physical((0.0, 0.0), 1.0);
            let origin_x = glyph.x + glyph.x_offset;
            let origin_y = run.line_y + glyph.y_offset;
            let offset = Vector::new(origin_x, origin_y);
            let path = if let Some(commands) = swash.get_outline_commands(fs, physical.cache_key) {
                Some(canvas::Path::new(|p| {
                    use cosmic_text::Command;
                    for command in commands {
                        match command {
                            Command::MoveTo(point) => {
                                p.move_to(Point::new(point.x, -point.y) + offset);
                            }
                            Command::LineTo(point) => {
                                p.line_to(Point::new(point.x, -point.y) + offset);
                            }
                            Command::CurveTo(a, b, to) => {
                                p.bezier_curve_to(
                                    Point::new(a.x, -a.y) + offset,
                                    Point::new(b.x, -b.y) + offset,
                                    Point::new(to.x, -to.y) + offset,
                                );
                            }
                            Command::QuadTo(control, to) => {
                                p.quadratic_curve_to(
                                    Point::new(control.x, -control.y) + offset,
                                    Point::new(to.x, -to.y) + offset,
                                );
                            }
                            Command::Close => p.close(),
                        }
                    }
                }))
            } else {
                None
            };
            let path = path.or_else(|| {
                (glyph.w > 0.5).then(|| {
                    canvas::Path::rectangle(
                        Point::new(origin_x, origin_y - font_size * 0.55),
                        Size::new(glyph.w, font_size * 0.55),
                    )
                })
            });
            if let Some(path) = path {
                glyphs.push(ShapedGlyph {
                    path,
                    left: origin_x,
                    width: glyph.w.max(1.0),
                    baseline_y: origin_y,
                });
            }
        }
    }
    ShapedLine {
        width: width.max(1.0),
        glyphs,
    }
}

struct MobileSweepProgram {
    shaped_lines: Vec<Arc<ShapedLine>>,
    line_widths: Vec<f32>,
    progress: f32,
    base: Color,
    highlight: Color,
    font_size: f32,
    line_height: f32,
    feather: f32,
    animate: bool,
}

impl canvas::Program<Message> for MobileSweepProgram {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let progress = self.progress.clamp(0.0, 1.0);
        let total_width = self.line_widths.iter().sum::<f32>().max(1.0);
        let front_x = sweep_front_x(progress, total_width);
        let active = self.animate && progress > 0.0 && progress < 1.0;
        struct Item<'a> {
            path: &'a canvas::Path,
            local_cx: f32,
            baseline_y: f32,
            offset_x: f32,
            line_top: f32,
            color: Color,
            lift: f32,
            scale: f32,
        }
        let mut items: Vec<Item<'_>> = Vec::new();
        let mut line_global = 0.0_f32;
        for (line_idx, line) in self.shaped_lines.iter().enumerate() {
            let line_w = self.line_widths.get(line_idx).copied().unwrap_or(line.width);
            let offset_x = ((bounds.width - line_w) * 0.5).max(0.0);
            let line_top = 2.0 + line_idx as f32 * self.line_height;
            for glyph in &line.glyphs {
                let local_cx = glyph.left + glyph.width * 0.5;
                let cx = line_global + offset_x + local_cx;
                let mix = sweep_color_mix(front_x, cx, self.feather);
                let wave_radius = (self.font_size * 0.95).max(12.0);
                let max_lift = self.font_size * 0.24;
                let completion = if active { 1.0 - smoothstep(0.92, 1.0, progress) } else { 0.0 };
                let (lift, scale, glow) = glyph_wave(cx, front_x, wave_radius, max_lift, completion);
                let lit = if active { mix.max(glow * 0.92) } else { mix };
                let _ = glow;
                items.push(Item {
                    path: &glyph.path,
                    local_cx,
                    baseline_y: glyph.baseline_y,
                    offset_x,
                    line_top,
                    color: mix_color(self.base, self.highlight, lit),
                    lift,
                    scale,
                });
            }
            line_global += line_w.max(1.0);
        }
        for item in &items {
            frame.with_save(|f| {
                f.translate(Vector::new(item.offset_x, item.line_top));
                f.with_save(|g| {
                    g.translate(Vector::new(item.local_cx, item.baseline_y + item.lift));
                    g.scale(item.scale);
                    g.translate(Vector::new(-item.local_cx, -item.baseline_y));
                    g.fill(item.path, item.color);
                });
            });
        }
        vec![frame.into_geometry()]
    }
}

/// Cached, continuous canvas sweep for mobile lyric lines. The active line is
/// shaped once per (text, size, width) and only recolored per frame, avoiding
/// per-character widget/string churn at native refresh rate.
pub fn mobile_swept_line<'a>(
    value: &str,
    size: f32,
    font: Font,
    base: Rgba,
    lit: Rgba,
    progress: f32,
    track_id: &str,
    line_idx: usize,
    romanized: bool,
    glass: bool,
    max_width: f32,
    animate: bool,
) -> Element<'a, Message> {
    let line_height = size * 1.24;
    let char_factor = if glass { 0.53 } else { 0.60 };
    let max_chars = ((max_width / (size * char_factor)).floor() as usize).max(8);
    let visual_lines = wrap_visual_lines(value, max_chars);
    let width_bits = max_width.to_bits();
    let shaped_lines: Vec<Arc<ShapedLine>> = visual_lines
        .iter()
        .enumerate()
        .map(|(visual_idx, line)| {
            shaped_line_cached(
                line,
                font,
                size,
                line_height,
                track_id,
                line_idx.wrapping_mul(17).wrapping_add(visual_idx),
                width_bits,
                romanized,
            )
        })
        .collect();
    let line_widths: Vec<f32> = shaped_lines
        .iter()
        .map(|line| line.width.max(1.0))
        .collect();
    let canvas_h = visual_lines.len() as f32 * line_height + 6.0;
    let feather = if glass { size * 0.75 } else { size * 0.55 };
    let program = MobileSweepProgram {
        shaped_lines,
        line_widths,
        progress,
        base: c(base),
        highlight: c(lit),
        font_size: size,
        line_height,
        feather,
        animate,
    };
    canvas(program)
        .width(Fill)
        .height(Length::Fixed(canvas_h))
        .into()
}

struct LyricSweepProgram {
    shaped_lines: Vec<Arc<ShapedLine>>,
    progress_chars: f32,
    total_chars: f32,
    base: Color,
    highlight: Color,
    accent: Color,
    font_size: f32,
    line_height: f32,
    animate: bool,
    full_mode: bool,
}

impl canvas::Program<Message> for LyricSweepProgram {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let draw_started = std::time::Instant::now();
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let pad_top = 10.0_f32;
        let progress = (self.progress_chars / self.total_chars.max(1.0)).clamp(0.0, 1.0);
        let total_width: f32 = self.shaped_lines.iter().map(|line| line.width.max(1.0)).sum::<f32>().max(1.0);
        let front_x = sweep_front_x(progress, total_width);
        let feather = (self.font_size * 1.05).max(14.0);
        let wave_radius = (self.font_size * 0.95).max(12.0);
        let active = progress > 0.0 && progress < 1.0;
        let completion = if active { 1.0 - smoothstep(0.92, 1.0, progress) } else { 0.0 };
        let max_lift = if self.full_mode { self.font_size * 0.36 } else { self.font_size * 0.24 };
        let crest_gate = if self.animate { completion } else { 0.0 };

        struct RenderGlyph<'a> {
            path: &'a canvas::Path,
            cx: f32,
            baseline_y: f32,
            color: Color,
            lift: f32,
            scale: f32,
            glow: f32,
        }

        let mut items: Vec<RenderGlyph<'_>> = Vec::new();
        let mut line_global = 0.0_f32;
        for (line_idx, line) in self.shaped_lines.iter().enumerate() {
            let line_top = pad_top + line_idx as f32 * self.line_height;
            for glyph in &line.glyphs {
                let cx = line_global + glyph.left + glyph.width * 0.5;
                let baseline_y = line_top + glyph.baseline_y;
                let color_mix = sweep_color_mix(front_x, cx, feather);
                let (lift, scale, glow) = glyph_wave(cx, front_x, wave_radius, max_lift, crest_gate);
                let lit_mix = if self.animate && active {
                    color_mix.max(glow * 0.92)
                } else {
                    color_mix
                };
                items.push(RenderGlyph {
                    path: &glyph.path,
                    cx,
                    baseline_y,
                    color: mix_color(self.base, self.highlight, lit_mix),
                    lift,
                    scale,
                    glow,
                });
            }
            line_global += line.width.max(1.0);
        }

        // Soft accent bloom behind only the crest glyphs (never duplicate text).
        if self.animate && active {
            for item in &items {
                if item.glow <= 0.02 {
                    continue;
                }
                let cy = item.baseline_y - self.font_size * 0.40 + item.lift;
                for ring in 0..8 {
                    let radius = self.font_size * (0.22 + ring as f32 * 0.07) * item.scale;
                    let alpha = self.accent.a * item.glow * (0.040 / (1.0 + ring as f32 * 0.20));
                    let color = Color { a: alpha.clamp(0.0, 1.0), ..self.accent };
                    frame.fill(&canvas::Path::circle(Point::new(item.cx, cy), radius.max(0.5)), color);
                }
            }
        }

        // Every glyph is drawn exactly once at its shaped position; only the
        // glyph under the front receives lift/scale, anchored at its baseline.
        for item in &items {
            frame.with_save(|f| {
                f.translate(Vector::new(item.cx, item.baseline_y + item.lift));
                f.scale(item.scale);
                f.translate(Vector::new(-item.cx, -item.baseline_y));
                f.fill(item.path, item.color);
            });
        }

        let geometry = vec![frame.into_geometry()];
        let elapsed_us = draw_started.elapsed().as_micros() as u64;
        crate::perf_record_canvas_draw(elapsed_us);
        if std::env::var_os("AURORA_DEBUG_PERF").is_some() && elapsed_us >= 1000 {
            log::info!(
                "perf lyric_canvas_draw us={} glyphs={} lines={}",
                elapsed_us,
                items.len(),
                self.shaped_lines.len()
            );
        }
        geometry
    }
}

fn mix_color(a: Color, b: Color, t: f32) -> Color {
    let k = t.clamp(0.0, 1.0);
    Color {
        r: a.r + (b.r - a.r) * k,
        g: a.g + (b.g - a.g) * k,
        b: a.b + (b.b - a.b) * k,
        a: a.a + (b.a - a.a) * k,
    }
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() < f32::EPSILON {
        return if x < edge0 { 0.0 } else { 1.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn sweep_front_x(progress: f32, total_width: f32) -> f32 {
    progress.clamp(0.0, 1.0) * total_width.max(0.0)
}

/// Continuous single-front color factor: 0 = dim ahead, 1 = lit passed.
pub fn sweep_color_mix(front_x: f32, glyph_cx: f32, feather: f32) -> f32 {
    if feather <= 0.0 {
        return if glyph_cx <= front_x { 1.0 } else { 0.0 };
    }
    let raw = ((front_x + feather * 0.5 - glyph_cx) / feather).clamp(0.0, 1.0);
    smoothstep(0.0, 1.0, raw)
}

/// Highlights exactly the letter(s) currently under the moving sweep front.
/// Returns `(lift_px, scale, glow)`. Lift is negative (upward); scale is
/// anchored at the shaped glyph center/baseline by the caller.
pub fn glyph_wave(
    glyph_cx: f32,
    front_x: f32,
    wave_radius: f32,
    max_lift_px: f32,
    crest_gate: f32,
) -> (f32, f32, f32) {
    if crest_gate <= 0.0 || wave_radius <= 0.0 || max_lift_px <= 0.0 {
        return (0.0, 1.0, 0.0);
    }
    let d = (glyph_cx - front_x) / wave_radius;
    let w = (-1.8 * d * d).exp() * crest_gate.clamp(0.0, 1.0);
    (-w * max_lift_px, 1.0 + 0.14 * w, w)
}

pub fn sweep_gradient_count(progress: f32) -> usize {
    if progress <= 0.0 || progress >= 1.0 { 0 } else { 1 }
}

#[cfg(test)]
mod sweep_tests {
    use super::*;

    #[test]
    fn single_gradient_front_only_mid_line() {
        assert_eq!(sweep_gradient_count(0.0), 0);
        for i in 1..100 { assert_eq!(sweep_gradient_count(i as f32 / 100.0), 1); }
        assert_eq!(sweep_gradient_count(1.0), 0);
    }

    #[test]
    fn sweep_zones_are_exclusive_and_monotonic_across_wrapped_lines() {
        let feather = 24.0;
        let front = 120.0;
        assert_eq!(sweep_color_mix(front, front - feather * 0.5 - 1.0, feather), 1.0);
        assert_eq!(sweep_color_mix(front, front + feather * 0.5 + 1.0, feather), 0.0);
        let mid = sweep_color_mix(front, front, feather);
        assert!(mid > 0.0 && mid < 1.0);
        // A glyph can only be in one zone; values rise monotonically as the
        // glyph moves from ahead of the front to behind it.
        let mut last = -1.0;
        for i in 0..=24 {
            // Walk from ahead of the front to behind it: lit factor rises.
            let cx = 148.0 - i as f32 * 2.0;
            let mix = sweep_color_mix(front, cx, feather);
            assert!(mix >= last);
            last = mix;
        }
        // Wrapped lines share one global front across their widths.
        let widths = [200.0_f32, 180.0_f32];
        let total: f32 = widths.iter().sum();
        assert_eq!(sweep_front_x(0.0, total), 0.0);
        assert!((sweep_front_x(0.5, total) - 190.0).abs() < 0.001);
        assert!((sweep_front_x(1.0, total) - total).abs() < 0.001);
        let line2_cx = widths[0] + 10.0;
        assert_eq!(sweep_color_mix(sweep_front_x(0.5, total), line2_cx, feather), 0.0);
        assert_eq!(sweep_color_mix(sweep_front_x(1.0, total), line2_cx, feather), 1.0);
    }

    #[test]
    fn glyph_wave_peaks_only_at_front_and_returns_to_rest_baseline() {
        let (lift, scale, glow) = glyph_wave(100.0, 100.0, 20.0, 8.0, 1.0);
        assert!((lift + 8.0).abs() < 0.001, "peak lift: {lift}");
        assert!((scale - 1.14).abs() < 0.001, "peak overshoot: {scale}");
        assert!((glow - 1.0).abs() < 0.001);
        let (ahead_lift, ahead_scale, ahead_glow) = glyph_wave(160.0, 100.0, 20.0, 8.0, 1.0);
        assert!(ahead_lift.abs() < 0.01);
        assert!(ahead_scale < 1.001);
        assert!(ahead_glow < 0.001);
        let (behind_lift, behind_scale, behind_glow) = glyph_wave(40.0, 100.0, 20.0, 8.0, 1.0);
        assert!(behind_lift.abs() < 0.01);
        assert!(behind_scale < 1.001);
        assert!(behind_glow < 0.001);
        // Only a tight cluster (~2-3 glyphs) is lifted, never the whole word.
        let (near_lift, _, _) = glyph_wave(112.0, 100.0, 20.0, 8.0, 1.0);
        assert!(near_lift < -4.0 && near_lift > -8.0);
        let (far_lift, _, _) = glyph_wave(140.0, 100.0, 20.0, 8.0, 1.0);
        assert!(far_lift > -1.0);
        // Completion fades crest and glow cleanly to zero.
        let (end_lift, end_scale, end_glow) = glyph_wave(100.0, 100.0, 20.0, 8.0, 0.0);
        assert_eq!((end_lift, end_scale, end_glow), (0.0, 1.0, 0.0));
        let (drawer_lift, drawer_scale, _) = glyph_wave(0.0, 0.0, 20.0, 20.0 * 0.24, 1.0);
        assert!((drawer_lift + 4.8).abs() < 0.001);
        assert!((drawer_scale - 1.14).abs() < 0.001);
    }

    #[test]
    fn animations_off_settles_glyphs_instantly_but_keeps_highlight_zones() {
        let animate = false;
        let (lift, scale, glow) = glyph_wave(100.0, 100.0, 20.0, 8.0, if animate { 1.0 } else { 0.0 });
        assert_eq!((lift, scale, glow), (0.0, 1.0, 0.0));
        // Color zones still track playback without any particle/wave motion.
        assert_eq!(sweep_color_mix(120.0, 90.0, 24.0), 1.0);
        assert_eq!(sweep_color_mix(120.0, 150.0, 24.0), 0.0);
    }
}


#[cfg(test)]
mod mobile_anchor_tests {
    use super::*;
    use crate::backend::networking::lyrics_parse::LyricLine;

    #[test]
    fn active_line_index_tracks_timestamps_and_tolerance() {
        let lines = vec![
            LyricLine { id: "0".into(), time: 0.0, end_time: 5.0, text: "zero".into(), words: vec![], is_instrumental: false },
            LyricLine { id: "1".into(), time: 5.0, end_time: 10.0, text: "five".into(), words: vec![], is_instrumental: false },
            LyricLine { id: "2".into(), time: 10.0, end_time: 15.0, text: "ten".into(), words: vec![], is_instrumental: false },
        ];
        assert_eq!(active_line_index(&lines, -1.0), -1);
        assert_eq!(active_line_index(&lines, 0.0), 0);
        assert_eq!(active_line_index(&lines, 4.90), 0);
        assert_eq!(active_line_index(&lines, 5.0), 1);
        assert_eq!(active_line_index(&lines, 9.95), 1);
        assert_eq!(active_line_index(&lines, 10.04), 2);
        assert_eq!(active_line_index(&lines, 99.0), 2);
    }

    #[test]
    fn mobile_anchor_puts_active_line_near_top_and_clamps() {
        let heights = vec![48.0, 48.0, 70.0, 48.0, 48.0, 48.0, 48.0, 48.0, 48.0, 48.0];
        let first = mobile_top_anchor_target(&heights, 0, 260.0);
        assert_eq!(first, 0.0);
        let middle = mobile_top_anchor_target(&heights, 3, 260.0);
        // 3 rows before active (144) - 6px breathing room = 138
        assert!((middle - 160.0).abs() < 0.01, "target={middle}");
        let total: f32 = heights.iter().sum();
        let max_scroll = total - 260.0;
        let last = mobile_top_anchor_target(&heights, 9, 260.0);
        assert!((last - max_scroll).abs() < 0.01, "last={last} max={max_scroll}");
        assert!(last >= 0.0);
    }

    #[test]
    fn mobile_heights_count_wrapped_lines_and_romaji() {
        let short = mobile_lyric_row_heights(&[("short", None)], UiMode::Glass, -1, 360.0);
        let long_text = "this is a much longer lyric line that definitely wraps onto multiple visual rows on a phone screen";
        let long = mobile_lyric_row_heights(&[("short", None), (long_text, Some("romaji subline that is also fairly long and wraps maybe"))], UiMode::Glass, 1, 360.0);
        assert!(long[0] < long[1]);
        assert!(short[0] >= 34.0);
        assert!(long[1] > long[0]);
        let active_more = mobile_lyric_row_heights(&[("short", None)], UiMode::Glass, 0, 360.0);
        let inactive_more = mobile_lyric_row_heights(&[("short", None)], UiMode::Glass, -1, 360.0);
        assert!(active_more[0] >= inactive_more[0]);
    }
}


#[cfg(test)]
mod mobile_scroll_tests {
    use super::*;

    #[test]
    fn monotonic_position_interpolates_and_clamps() {
        assert!((interpolate_position_secs(10.0, 0.0, true, 100.0) - 10.0).abs() < 1e-9);
        assert!((interpolate_position_secs(10.0, 0.25, true, 100.0) - 10.25).abs() < 1e-9);
        assert!((interpolate_position_secs(10.0, 500.0, true, 100.0) - 100.0).abs() < 1e-9);
        assert!((interpolate_position_secs(10.0, 5.0, false, 100.0) - 10.0).abs() < 1e-9);
        assert!(needs_position_resync(10.0, 10.20));
        assert!(!needs_position_resync(10.0, 10.10));
    }

    #[test]
    fn programmatic_tween_progress_never_triggers_manual_cooldown() {
        // Simulate scroll callbacks arriving throughout a fast 420ms tween
        // (including large per-frame deltas) plus a short settle tail with no
        // pointer down: every callback must be classified programmatic.
        for step in 0..=30 {
            let elapsed = step as f32 * (MOBILE_TWEEN_DURATION_SECS / 26.0);
            let tween_active = elapsed < MOBILE_TWEEN_DURATION_SECS;
            let since = if tween_active { 20 } else { 40 };
            assert!(
                scroll_is_programmatic(tween_active, false, Some(since)),
                "tween callback at {elapsed}s misclassified as manual"
            );
        }
        // Settle-tail callback after the tween is still suppressed briefly.
        assert!(scroll_is_programmatic(false, false, Some(120)));
        assert!(!scroll_is_programmatic(false, false, Some(260)));
        // Sanity: the tween math still advances monotonically.
        assert!(mobile_tween_position(100.0, 420.0, 0.05) < mobile_tween_position(100.0, 420.0, 0.20));
    }

    #[test]
    fn real_pointer_drag_during_tween_is_immediately_manual() {
        assert!(!scroll_is_programmatic(true, true, Some(10)));
        assert!(!scroll_is_programmatic(false, true, Some(10)));
        assert!(scroll_is_programmatic(true, false, Some(10)));
    }
}
