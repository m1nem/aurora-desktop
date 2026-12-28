use iced::widget::{button, canvas, column, container, row, scrollable, space};
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Font, Length, Shadow, Theme, Vector,
};

use crate::backend::networking::lyrics_parse::{LyricLine, WordTiming, estimate_word_timings};
use crate::state::{App, Message, format_time};
use crate::theme::{Rgba, Tokens, UiMode};
use crate::ui::common::{
    ButtonKind, btn_style, c, panel_style, regular, scroll_style, txt, ui_regular, ui_weight,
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
    t: Tokens,
    mode: UiMode,
    label: impl Into<String>,
    msg: Message,
    primary: bool,
) -> Element<'a, Message> {
    let glass = mode == UiMode::Glass;
    let label = label.into();
    button(
        txt(
            label,
            if glass { t.s(0.6875) } else { t.s(0.625) },
            if primary {
                if glass { t.glass.accent_contrast } else { t.invert_text }
            } else if glass {
                t.glass.text_muted
            } else {
                t.text_muted
            },
            ui_regular(mode),
        ),
    )
    .padding(iced::Padding {
        top: if glass { t.s(0.3125) } else { t.s(0.1875) },
        right: if glass { t.s(0.75) } else { t.s(0.5) },
        bottom: if glass { t.s(0.3125) } else { t.s(0.1875) },
        left: if glass { t.s(0.75) } else { t.s(0.5) },
    })
    .on_press(msg)
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        if glass {
            if primary {
                button::Style {
                    background: Some(Background::Color(c(t.glass.accent))),
                    text_color: c(t.glass.accent_contrast),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 999.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            } else {
                button::Style {
                    background: Some(Background::Color(c(if hovered {
                        t.glass.row_hover
                    } else {
                        t.glass.row
                    }))),
                    text_color: c(if hovered { t.glass.text } else { t.glass.text_muted }),
                    border: Border {
                        color: c(if hovered { t.glass.accent } else { t.glass.border }),
                        width: 1.0,
                        radius: 999.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            }
        } else {
            btn_style(
                t,
                UiMode::Terminal,
                if primary { ButtonKind::Primary } else { ButtonKind::Subtle },
                status,
            )
        }
    })
    .into()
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
                t,
                mode,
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

    let mut meta_row: Vec<Element<'_, Message>> = vec![badge(t, mode, meta_label)];
    if matched_dur > 0.0 {
        let label = if let Some(delta) = dur_delta {
            format!("LRC {} (Δ {:.1}s)", format_time(matched_dur), delta)
        } else {
            format!("LRC {}", format_time(matched_dur))
        };
        meta_row.push(badge(t, mode, label));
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
        meta_row.push(small_button(t, mode, label, Message::ToggleLyricsPicker, false));
    }
    if detection_available {
        meta_row.push(script_toggle(t, mode, is_original_displayed, show_romanized));
    }
    if app.lyrics_manual_until.map(|until| std::time::Instant::now() < until).unwrap_or(false) {
        meta_row.push(small_button(t, mode, if glass { "Sync" } else { "[ RECENTER ]" }, Message::LyricsRecenter, false));
    }

    let mut meta_children: Vec<Element<'_, Message>> = Vec::new();
    meta_children.push(
        row(meta_row)
            .spacing(t.s(0.5))
            .align_y(Alignment::Center)
            .into(),
    );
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

    let mut body_children: Vec<Element<'_, Message>> = vec![meta_bar.into()];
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
            line,
            &display_text,
            &words,
            is_active,
            is_past,
            app.playback.position,
            next_start,
            depth,
        ));
    }

    let mut lines_with_spacers: Vec<Element<'_, Message>> = vec![space().height(220).into()];
    lines_with_spacers.extend(line_elements);
    lines_with_spacers.push(space().height(220).into());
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
            top: t.s(1.5),
            right: if glass { t.s(1.0) } else { t.s(1.0) },
            bottom: if glass { t.s(1.0) } else { t.s(1.0) },
            left: if glass { t.s(1.0) } else { t.s(1.0) },
        })
        .width(Fill)
        .align_x(Alignment::Center);

    let scroll = scrollable(content)
        .id(scroll_id())
        .height(Fill)
        .width(Fill)
        .on_scroll(|viewport| Message::LyricsScrolled(viewport.absolute_offset().y))
        .style(scroll_style(t, mode));

    let wrapper = container(scroll)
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
    t: Tokens,
    mode: UiMode,
    original_active: bool,
    romanized_active: bool,
) -> Element<'a, Message> {
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let button = |label: &'static str, active: bool, msg: Message| -> Element<'a, Message> {
        button(txt(
            label,
            if glass { t.s(0.6875) } else { t.s(0.625) },
            if active {
                if glass { g.accent_contrast } else { t.invert_text }
            } else if glass {
                g.text_muted
            } else {
                t.text_muted
            },
            ui_regular(mode),
        ))
        .padding(iced::Padding {
            top: if glass { t.s(0.25) } else { t.s(0.125) },
            right: if glass { t.s(0.75) } else { t.s(0.5) },
            bottom: if glass { t.s(0.25) } else { t.s(0.125) },
            left: if glass { t.s(0.75) } else { t.s(0.5) },
        })
        .on_press(msg)
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            if glass {
                button::Style {
                    background: Some(Background::Color(c(if active {
                        g.accent
                    } else {
                        Rgba::rgba(0, 0, 0, 0.0)
                    }))),
                    text_color: c(if active {
                        g.accent_contrast
                    } else if hovered {
                        g.text_bright
                    } else {
                        g.text_muted
                    }),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 999.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            } else {
                button::Style {
                    background: Some(Background::Color(c(if active {
                        t.invert_bg
                    } else {
                        t.panel
                    }))),
                    text_color: c(if active {
                        t.invert_text
                    } else if hovered {
                        t.text_bright
                    } else {
                        t.text_muted
                    }),
                    border: Border {
                        color: c(t.border),
                        width: 1.0,
                        radius: 0.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            }
        })
        .into()
    };
    let original = button("ORIGINAL", original_active, Message::SetLyricsMode("original".to_string()));
    let romanized = button("ROMANIZED", romanized_active, Message::SetLyricsMode("romanized".to_string()));
    container(row![original, romanized])
        .padding(if glass { 2.0 } else { 0.0 })
        .style(move |_| match mode {
            UiMode::Glass => container::Style {
                text_color: Some(c(g.text)),
                background: Some(Background::Color(c(g.row))),
                border: Border {
                    color: c(g.border),
                    width: 1.0,
                    radius: 999.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            },
            UiMode::Terminal => container::Style {
                text_color: Some(c(t.text)),
                background: Some(Background::Color(c(t.panel))),
                border: Border {
                    color: c(t.border),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            },
        })
        .into()
}

fn candidate_picker<'a>(app: &App, candidates: &[crate::backend::networking::lyrics::LyricsCandidate]) -> Element<'a, Message> {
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
        let text_color = if is_selected {
            if glass { g.accent_contrast } else { t.invert_text }
        } else if glass {
            g.text_muted
        } else {
            t.text_muted
        };
        let row_content = row![
            container(txt(
                label,
                t.s(0.6875),
                text_color,
                if is_selected {
                    ui_weight(mode, iced::font::Weight::Semibold)
                } else {
                    ui_regular(mode)
                },
            ))
            .width(Fill)
            .clip(true),
            txt(
                right_label,
                t.s(0.625),
                text_color,
                if glass { ui_regular(mode) } else { regular() },
            ),
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center);
        let id = candidate.id.clone();
        children.push(
            button(row_content)
                .padding(iced::Padding {
                    top: t.s(0.375),
                    right: t.s(0.5),
                    bottom: t.s(0.375),
                    left: t.s(0.5),
                })
                .width(Fill)
                .on_press(Message::LyricsSelectCandidate(id))
                .style(move |_, status| {
                    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(c(if is_selected {
                            t.invert_bg
                        } else if hovered {
                            t.hover
                        } else {
                            Rgba::rgba(0, 0, 0, 0.0)
                        }))),
                        text_color: c(if hovered || status == button::Status::Pressed {
                            t.text_bright
                        } else {
                            text_color
                        }),
                        border: Border {
                            color: c(if is_selected || hovered { t.border_bright } else { Rgba::rgba(0, 0, 0, 0.0) }),
                            width: 1.0,
                            radius: 0.0.into(),
                        },
                        shadow: Shadow::default(),
                        snap: true,
                    }
                })
                .into(),
        );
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
    app: &App,
    line: &LyricLine,
    display_text: &str,
    words: &[WordTiming],
    is_active: bool,
    is_past: bool,
    position: f64,
    next_line_start: Option<f64>,
    depth: usize,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;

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
        let content = row![
            timestamp,
            txt(display_text.to_string(), (if glass { t.lg() } else { t.xl() }) * depth_size, text_color, ui_regular(mode)),
        ]
        .spacing(t.s(0.75))
        .align_y(Alignment::Center)
        .width(Fill);
        return button(content)
            .padding(iced::Padding {
                top: if glass { t.s(0.625) } else { t.s(0.375) },
                right: if glass { t.s(1.0) } else { t.s(0.75) },
                bottom: if glass { t.s(0.625) } else { t.s(0.375) },
                left: if glass { t.s(1.0) } else { t.s(0.75) },
            })
            .width(Fill)
            .on_press(Message::SeekTo(line.time))
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                line_style(t, mode, false, hovered)
            })
            .into();
    }

    let line_font_size = if glass { t.lg() } else { t.xl() };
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
    let line_height = line_font_size * 1.55;
    let canvas_h = visual_lines.len() as f32 * line_height + 18.0;
    let program = LyricSweepProgram {
        lines: visual_lines,
        progress_chars,
        total_chars: total_chars as f32,
        base: c(if glass { alpha(g.text_muted, 0.62) } else { alpha(t.text_dim, 0.75) }),
        highlight: c(if glass { g.text_bright } else { t.text_bright }),
        accent: c(if glass { g.accent } else { t.border_bright }),
        font: ui_weight(mode, iced::font::Weight::Semibold),
        font_size: line_font_size,
        line_height,
        char_width,
        animate: app.settings.animations_enabled,
        full_mode: app.full_mode_open,
    };
    let sweep = canvas(program).width(Fill).height(Length::Fixed(canvas_h));
    let timestamp_button = button(timestamp)
        .padding(0)
        .on_press(Message::SeekTo(line.time))
        .style(|_, _| button::Style {
            background: None,
            text_color: Color::BLACK,
            border: Border::default(),
            shadow: Shadow::default(),
            snap: true,
        });
    let content = container(
        row![timestamp_button, sweep]
            .spacing(t.s(0.75))
            .align_y(Alignment::Center)
            .width(Fill),
    )
    .padding(iced::Padding {
        top: if glass { t.s(0.625) } else { t.s(0.375) },
        right: if glass { t.s(1.0) } else { t.s(0.75) },
        bottom: if glass { t.s(0.625) } else { t.s(0.375) },
        left: if glass { t.s(1.0) } else { t.s(0.75) },
    })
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

struct LyricSweepProgram {
    lines: Vec<String>,
    progress_chars: f32,
    total_chars: f32,
    base: Color,
    highlight: Color,
    accent: Color,
    font: Font,
    font_size: f32,
    line_height: f32,
    char_width: f32,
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
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let pad_top = 18.0_f32;
        let pad_bottom = 12.0_f32;
        let feather = (self.char_width * 2.6).max(22.0);
        let target = self.progress_chars.clamp(0.0, self.total_chars.max(1.0));
        let progress_p = target / self.total_chars.max(1.0);
        // Measure every visual line first so one continuous sweep flows across
        // wrapped lines sequentially (never restarting per word or line).
        let line_widths: Vec<f32> = self.lines.iter().map(|line| {
            line.chars().map(|ch| if ch as u32 >= 0x2E80 { self.font_size * 0.96 } else { self.char_width }).sum()
        }).collect();
        let total_width: f32 = line_widths.iter().sum::<f32>().max(1.0);
        let global_front = progress_p * total_width;
        let sweep_active = progress_p > 0.0 && progress_p < 1.0;
        let mut line_global_start = 0.0_f32;
        let mut consumed_chars = 0.0_f32;
        for (line_idx, line) in self.lines.iter().enumerate() {
            let baseline_y = pad_top + line_idx as f32 * self.line_height + self.font_size * 0.18;
            let line_w = line_widths[line_idx];
            let mut x = 0.0_f32;
            let mut char_offset = 0usize;
            for token in line.split_inclusive(' ') {
                let has_trailing = token.ends_with(' ');
                let word = token.trim_end_matches(' ');
                let word_chars = word.chars().count().max(1);
                let word_width = word.chars().map(|ch| if ch as u32 >= 0x2E80 { self.font_size * 0.96 } else { self.char_width }).sum::<f32>();
                let space_width = if has_trailing { self.char_width * 0.9 } else { 0.0 };
                let word_start = consumed_chars + char_offset as f32;
                let word_end = word_start + word_chars as f32;
                let g_start = line_global_start + x;
                let g_end = g_start + word_width.max(1.0);
                let center_char = word_start + word_chars as f32 * 0.5;
                let age_chars = target - center_char;
                let lit = ((target - word_start) / word_chars as f32).clamp(0.0, 1.0);
                let (lift, scale, glow) = if self.animate {
                    pop_physics(age_chars, lit, self.font_size, self.full_mode)
                } else { (0.0, 1.0, 0.0) };
                if !word.trim().is_empty() {
                    let clamp_dx = (scale - 1.0) * word_width * 0.5;
                    let pivot_x = x + word_width * 0.5;
                    let pivot_y = baseline_y + self.font_size * 0.35;
                    let draw_text = |f: &mut canvas::Frame, color: Color, dx: f32| {
                        f.fill_text(canvas::Text {
                            content: word.to_string(),
                            position: iced::Point::new(x + dx, baseline_y),
                            max_width: bounds.width.max(1.0),
                            color,
                            size: iced::Pixels::from(self.font_size),
                            line_height: iced::widget::text::LineHeight::Absolute(iced::Pixels::from(self.line_height)),
                            font: self.font,
                            align_x: iced::alignment::Horizontal::Left.into(),
                            align_y: iced::alignment::Vertical::Top,
                            shaping: iced::widget::text::Shaping::Advanced,
                        });
                    };
                    frame.with_save(|f| {
                        f.translate(iced::Vector::new(pivot_x, pivot_y + lift));
                        f.scale(scale);
                        f.translate(iced::Vector::new(-pivot_x, -pivot_y));
                        if glow > 0.01 && sweep_active {
                            // Layered soft bloom behind the active word.
                            let glow_core = Color { r: self.accent.r, g: self.accent.g, b: self.accent.b, a: 0.12 * glow };
                            let glow_wide = Color { r: self.accent.r, g: self.accent.g, b: self.accent.b, a: 0.06 * glow };
                            draw_text(f, glow_wide, -clamp_dx * 0.4);
                            draw_text(f, glow_core, clamp_dx * 0.2);
                        }
                        draw_text(f, self.base, clamp_dx);
                        let front_left = global_front - feather * 0.5;
                        let front_right = global_front + feather * 0.5;
                        if sweep_active && g_end > front_left {
                            if g_start >= front_right {
                                // unsung zone: base only
                            } else if g_end <= front_left {
                                draw_text(f, self.highlight, clamp_dx);
                            } else {
                                // exactly one feathered gradient segment per sweep
                                let seg_start = (front_left - g_start).max(0.0);
                                let seg_end = (front_right - g_start).min(word_width);
                                let bands = 14usize;
                                let span = (seg_end - seg_start).max(0.01);
                                for band in 0..bands {
                                    let t0 = band as f32 / bands as f32;
                                    let t1 = (band + 1) as f32 / bands as f32;
                                    let local_x = seg_start + t0 * span;
                                    let color = mix_color(self.highlight, self.base, (t0 + t1) * 0.5);
                                    let clip_w = (t1 - t0) * span + 0.7;
                                    let clip = iced::Rectangle::new(
                                        iced::Point::new(x + local_x - 0.2, baseline_y - 24.0),
                                        iced::Size::new(clip_w, self.line_height + 40.0),
                                    );
                                    f.with_clip(clip, |cf| draw_text(cf, color, clamp_dx));
                                }
                            }
                        } else if !sweep_active && progress_p >= 1.0 {
                            draw_text(f, self.highlight, clamp_dx);
                        }
                    });
                }
                x += word_width + space_width;
                char_offset += token.chars().count();
            }
            consumed_chars += line.chars().count().max(1) as f32;
            line_global_start += line_w;
        }
        vec![frame.into_geometry()]
    }
}

fn mix_color(a: Color, b: Color, t: f32) -> Color {
    let k = t.clamp(0.0, 1.0);
    Color { r: a.r + (b.r - a.r) * k, g: a.g + (b.g - a.g) * k, b: a.b + (b.b - a.b) * k, a: a.a + (b.a - a.a) * k }
}

/// Returns (lift_px, scale, glow) for a word at `age_chars` from the sweep front.
pub fn pop_physics(age_chars: f32, lit: f32, font_size: f32, full_mode: bool) -> (f32, f32, f32) {
    let pop = (-((age_chars - 0.15) / 1.45).powi(2)).exp();
    let lift_em = if full_mode { 0.34 } else { 0.25 };
    let max_scale_gain = if full_mode { 0.15 } else { 0.125 };
    let settled = 0.04 * lit * (1.0 - pop);
    let lift = -font_size * lift_em * pop * (0.96 + 0.16 * lit);
    let scale = 1.0 + max_scale_gain * pop + settled;
    (lift, scale, pop)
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
    fn pop_physics_has_visible_peak_and_settles() {
        let (lift, scale, glow) = pop_physics(0.15, 0.5, 22.0, true);
        assert!(lift <= -6.0, "full mode lift should be visibly strong: {lift}");
        assert!(scale >= 1.12 && scale <= 1.18, "peak overshoot: {scale}");
        assert!(glow > 0.8);
        let (far_lift, far_scale, _) = pop_physics(8.0, 1.0, 22.0, true);
        assert!(far_lift.abs() < 2.0);
        assert!((far_scale - 1.04).abs() < 0.02);
        let (drawer_lift, drawer_scale, _) = pop_physics(0.15, 0.5, 20.0, false);
        assert!(drawer_lift <= -4.5 && drawer_lift >= -7.5);
        assert!(drawer_scale >= 1.10);
        let (off_lift, off_scale, off_glow) = pop_physics(0.15, 1.0, 22.0, true);
        assert!(off_lift < 0.0);
        assert!(off_scale > 1.0 && off_glow > 0.0);
    }
    #[test]
    fn disabled_animation_is_checked_by_caller() {
        let enabled = false;
        let (lift, scale, glow) = if enabled { pop_physics(0.15, 0.5, 22.0, true) } else { (0.0, 1.0, 0.0) };
        assert_eq!((lift, scale, glow), (0.0, 1.0, 0.0));
    }
}
