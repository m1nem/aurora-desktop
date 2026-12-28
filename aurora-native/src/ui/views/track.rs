use iced::widget::{button, column, container, row, space, scrollable};
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Length, Shadow,
};

use crate::icons;
use crate::state::{App, Message, format_time};
use crate::theme::{Rgba, UiMode};
use crate::ui::common::{
    btn_style, ButtonKind, c, icon, panel_style, regular, scroll_style, txt, ui_regular, ui_weight,
};
use crate::ui::widgets::track_art;

pub fn view<'a>(app: &'a App, id: &'a str) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let track = app
        .tracks
        .iter()
        .find(|track| track.id == id)
        .or_else(|| app.current.as_ref().filter(|track| track.id == id));
    let title = track
        .map(|track| track.title.clone())
        .unwrap_or_else(|| format!("Track: {}", urlencoding::decode(id).map(|v| v.to_string()).unwrap_or_else(|_| id.to_string())));
    let author = track
        .map(|track| track.author.clone())
        .unwrap_or_else(|| "External Discord Activity Reference".to_string());
    let bright = if glass { g.text_bright } else { t.text_bright };
    let muted = if glass { g.text_muted } else { t.text_muted };
    let dim = if glass { g.text_dim } else { t.text_dim };
    let accent = if glass { g.accent } else { t.border_bright };

    let header = container(
        column![
            txt("Track Details", 10.0, muted, ui_regular(mode)),
            txt(title.clone(), 16.0, bright, ui_weight(mode, iced::font::Weight::Bold)),
            txt(author.clone(), 12.0, muted, ui_regular(mode)),
        ]
        .spacing(2)
        .width(Fill),
    )
    .padding(16)
    .width(Fill)
    .style(move |_| {
        let mut s = panel_style(t, mode, false);
        if glass { s.border.radius = 18.0.into(); }
        s
    });

    let thumb: Element<'_, Message> = if let Some(track) = track {
        track_art(app, &track.id, 96.0, glass)
    } else {
        container(icon(icons::MUSIC, 32.0, c(muted)))
            .width(Length::Fixed(96.0))
            .height(Length::Fixed(96.0))
            .center_x(Length::Fixed(96.0))
            .center_y(Length::Fixed(96.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(c(t.input))),
                border: Border {
                    color: c(t.border),
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..Default::default()
            })
            .into()
    };

    let meta_row = |label: &'static str, value: String, value_color: Rgba, upper: bool| -> Element<'a, Message> {
        let text = if upper { value.to_uppercase() } else { value };
        container(
            row![
                txt(label, 12.0, muted, ui_regular(mode)),
                space().width(Fill),
                txt(text, 12.0, value_color, ui_weight(mode, iced::font::Weight::Semibold)),
            ]
            .align_y(Alignment::Center)
            .width(Fill),
        )
        .padding(iced::Padding {
            top: 0.0,
            right: 0.0,
            bottom: 6.0,
            left: 0.0,
        })
        .width(Fill)
        .style(move |_| container::Style {
            border: Border {
                color: c(if glass { g.border } else { t.border }),
                width: 0.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
    };

    let duration_label = track
        .and_then(|track| if track.duration > 0 { Some(format_time(track.duration as f64)) } else { None })
        .unwrap_or_else(|| "--:--".to_string());
    let source_label = track.map(|track| track.source.clone()).unwrap_or_else(|| "stream".to_string());

    let metadata_grid = column![
        meta_row("Track ID:", id.to_string(), bright, false),
        meta_row("Duration:", duration_label, bright, false),
        meta_row("Source:", source_label, accent, true),
    ]
    .width(Fill);

    let mut actions: Vec<Element<'a, Message>> = Vec::new();
    let play_content: Element<'a, Message> = row![
        txt("[", 12.0, if glass { g.accent_contrast } else { t.invert_text }, ui_regular(mode)),
        icon(
            icons::PLAY_FILLED,
            12.0,
            c(if track.is_some() && glass { g.accent_contrast } else if track.is_some() { t.invert_text } else { t.text_muted }),
        ),
        txt(
            "Play Track in AuroraMP ]",
            12.0,
            if track.is_some() && glass { g.accent_contrast } else if track.is_some() { t.invert_text } else { t.text_muted },
            ui_weight(mode, iced::font::Weight::Semibold),
        ),
    ]
    .spacing(4)
    .align_y(Alignment::Center)
    .into();
    let play_btn = button(play_content)
        .padding([8, 16])
        .on_press_maybe(track.map(|track| Message::PlayTrack(track.id.clone())))
        .style(move |_, status| {
            let mut s = btn_style(t, mode, ButtonKind::Primary, status);
            if track.is_none() {
                s.background = Some(Background::Color(c(t.invert_bg.with_alpha(0.4))));
            }
            s
        });
    actions.push(play_btn.into());
    actions.push(
        button(txt(
            if app.share_copied { "[ Copied! ]" } else { "[ Copy Share Link ]" },
            12.0,
            if app.share_copied { bright } else { muted },
            ui_regular(mode),
        ))
        .padding([8, 12])
        .on_press(Message::CopyShareLink)
        .style(move |_, status| btn_style(t, mode, ButtonKind::Subtle, status))
        .into(),
    );

    let mut card_children: Vec<Element<'a, Message>> = vec![
        row![
            container(thumb).align_y(Alignment::Start),
            container(metadata_grid).width(Fill).padding(iced::Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 16.0 }),
        ]
        .spacing(4)
        .align_y(Alignment::Start)
        .width(Fill)
        .into(),
        container(
            row(actions)
                .spacing(8)
                .align_y(Alignment::Center)
                .wrap(),
        )
        .padding(iced::Padding { top: 8.0, right: 0.0, bottom: 0.0, left: 0.0 })
        .into(),
    ];

    if track.is_none() {
        let amber = crate::theme::hex("#fde68a");
        card_children.push(
            container(txt(
                "Note: This track was opened from a Discord presence link. If it is not in your current local session, you can search for it using YouTube Search.",
                12.0,
                amber,
                ui_regular(mode),
            ))
            .padding(12)
            .width(Fill)
            .style(move |_| container::Style {
                text_color: Some(c(amber)),
                background: Some(Background::Color(c(crate::theme::rgba_hex("#451a03", 0.30)))),
                border: Border {
                    color: c(crate::theme::hex("#78350f")),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                ..Default::default()
            })
            .into(),
        );
    }

    let metadata_card = container(column(card_children).spacing(14).width(Fill))
        .padding(16)
        .width(Fill)
        .style(move |_| {
            let mut s = panel_style(t, mode, false);
            if glass { s.border.radius = 18.0.into(); }
            s
        });

    // Audio Quality Inspector
    let mut inspector_children: Vec<Element<'a, Message>> = vec![
        txt(
            "Audio Quality Inspector",
            14.0,
            bright,
            ui_weight(mode, iced::font::Weight::Semibold),
        ),
        txt(
            "Reads the local file's technical metadata. A lossless codec or high lossy bitrate does not prove the quality of the original source.",
            11.0,
            muted,
            ui_regular(mode),
        ),
    ];

    let has_file = track.and_then(|track| track.file_path.as_ref()).is_some();
    let inspect_disabled = !has_file || app.inspect_busy;
    let inspect_label = if app.inspect_busy {
        "[ Inspecting... ]"
    } else {
        "[ Inspect Local File ]"
    };
    inspector_children.push(
        button(txt(
            inspect_label,
            12.0,
            if inspect_disabled { dim } else { bright },
            ui_regular(mode),
        ))
        .padding([6, 12])
        .on_press_maybe(if inspect_disabled { None } else { Some(Message::InspectQuality) })
        .style(move |_, status| {
            let mut s = btn_style(t, mode, ButtonKind::Subtle, status);
            if inspect_disabled {
                s.background = None;
            }
            s
        })
        .into(),
    );
    if !has_file {
        inspector_children.push(txt(
            "No managed local audio file is available for this track.",
            12.0,
            crate::theme::hex("#fde68a"),
            ui_regular(mode),
        ));
    }

    if app.inspect_track_id.as_deref() == Some(id) {
        match &app.inspect_result {
            Some(Ok(info)) => {
                let lossless = match info.lossless_codec {
                    Some(true) => "Lossless codec",
                    Some(false) => "Lossy codec",
                    None => "Unknown",
                };
                let rows: Vec<(&'static str, String)> = vec![
                    ("Codec", info.codec.clone()),
                    ("Container", info.container.clone()),
                    ("Bitrate", info.bitrate_kbps.map(|v| format!("{v} kb/s")).unwrap_or_else(|| "Unavailable".to_string())),
                    ("Sample rate", info.sample_rate_hz.map(|v| format!("{v} Hz")).unwrap_or_else(|| "Unavailable".to_string())),
                    ("Bit depth", info.bit_depth.map(|v| format!("{v} bit")).unwrap_or_else(|| "Unavailable".to_string())),
                    ("Channels", info.channels.map(|v| v.to_string()).unwrap_or_else(|| "Unavailable".to_string())),
                    ("Duration", format_time(info.duration_seconds as f64)),
                    ("File size", format!("{:.2} MiB", info.file_size_bytes as f64 / 1024.0 / 1024.0)),
                    ("Codec class", lossless.to_string()),
                    ("Library source", track.map(|track| track.source.clone()).unwrap_or_else(|| "Unknown".to_string())),
                ];
                let mut grid: Vec<Element<'a, Message>> = Vec::new();
                for (label, value) in rows {
                    grid.push(
                        container(
                            row![
                                txt(label.to_string(), 11.0, muted, ui_regular(mode)),
                                space().width(Fill),
                                txt(value, 11.0, bright, ui_regular(mode)),
                            ]
                            .align_y(Alignment::Center)
                            .width(Fill),
                        )
                        .padding([4, 0])
                        .width(Fill)
                        .style(move |_| container::Style {
                            border: Border {
                                color: c(if glass { g.border } else { t.border }),
                                width: 0.0,
                                radius: 0.0.into(),
                            },
                            ..Default::default()
                        })
                        .into(),
                    );
                }
                inspector_children.push(column(grid).spacing(2).width(Fill).into());
                for note in &info.notes {
                    inspector_children.push(txt(
                        format!("• {note}"),
                        11.0,
                        muted,
                        ui_regular(mode),
                    ));
                }
                let album = track.and_then(|track| track.album.as_deref()).map(|a| format!(" — {a}")).unwrap_or_default();
                inspector_children.push(txt(
                    format!("Track metadata: {} — {}{}", title, author, album),
                    11.0,
                    dim,
                    ui_regular(mode),
                ));
            }
            Some(Err(error)) => {
                inspector_children.push(txt(
                    error.clone(),
                    12.0,
                    crate::theme::hex("#fca5a5"),
                    ui_regular(mode),
                ));
            }
            None => {}
        }
    }

    let inspector = container(column(inspector_children).spacing(10).width(Fill))
        .padding(16)
        .width(Fill)
        .style(move |_| {
            let mut s = panel_style(t, mode, false);
            if glass { s.border.radius = 18.0.into(); }
            s
        });

    let content = column![header, metadata_card, inspector]
        .spacing(16)
        .width(Fill)
        .max_width(672.0);
    scrollable(container(content).width(Fill).padding(iced::Padding { top: 0.0, right: 0.0, bottom: 24.0, left: 0.0 }))
        .width(Fill)
        .height(Fill)
        .style(scroll_style(t, mode))
        .into()
}
