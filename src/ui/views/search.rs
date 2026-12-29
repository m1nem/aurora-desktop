use iced::widget::{button, column, container, image, row, scrollable, space, text_input};
use iced::{
    Alignment, Background, Border, Color, ContentFit, Element, Fill, Length, Shadow, Vector,
};

use crate::icons;
use crate::state::{App, ContextSource, DownloadStatus, ImportKind, Message, SearchMode, format_duration};
use crate::theme::Rgba;
use crate::theme::UiMode;
use crate::ui::common::{
    btn_style, ButtonKind, c, icon, input_style, panel_style, regular, scroll_style, txt,
    ui_regular, ui_weight,
};

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let ytdlp_enabled = app.settings.plugins.yt_dlp;

    let tab = |label: &'static str, icon_bytes: Option<&'static [u8]>, active: bool, msg: Message| -> Element<'static, Message> {
        let (fg, bg, border) = if active {
            if glass {
                (g.accent_contrast, g.accent, Color::TRANSPARENT)
            } else {
                (t.invert_text, t.invert_bg, c(t.border_bright))
            }
        } else if glass {
            (g.text_muted, g.row, c(g.border))
        } else {
            (t.text_muted, Rgba::rgba(0, 0, 0, 0.0), c(t.border))
        };
        let content: Element<'static, Message> = if let Some(bytes) = icon_bytes {
            row![
                icon(bytes, 14.0, c(if active { fg } else { fg })),
                txt(label, 11.0, fg, ui_weight(mode, iced::font::Weight::Semibold)),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
        } else {
            txt(label, 11.0, fg, ui_weight(mode, iced::font::Weight::Semibold))
        };
        button(content)
            .padding(if glass { [6, 14] } else { [4, 12] })
            .on_press(msg)
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(c(if active {
                        bg
                    } else if hovered && glass {
                        g.row_hover
                    } else if hovered && !glass {
                        t.hover
                    } else {
                        bg
                    }))),
                    text_color: c(if active {
                        fg
                    } else if hovered {
                        if glass { g.text_bright } else { t.text_bright }
                    } else {
                        fg
                    }),
                    border: Border {
                        color: border,
                        width: 1.0,
                        radius: if glass { 999.0.into() } else { 0.0.into() },
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            })
            .into()
    };

    let music_label = if glass { "Music Search" } else { "[ MUSIC SEARCH ]" };
    let ext_label = if glass {
        if ytdlp_enabled {
            "External · yt-dlp"
        } else {
            "External · yt-dlp (Off)"
        }
    } else if ytdlp_enabled {
        "[ EXTERNAL · yt-dlp ]"
    } else {
        "[ EXTERNAL · yt-dlp ] (OFF)"
    };
    let tabs = row![
        tab(
            music_label,
            if glass { Some(icons::SEARCH) } else { None },
            app.search_mode == SearchMode::Music,
            Message::SearchModeChanged(SearchMode::Music),
        ),
        tab(
            ext_label,
            if glass { Some(icons::GLOBE) } else { None },
            app.search_mode == SearchMode::External,
            Message::SearchModeChanged(SearchMode::External),
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let header = container(
        column![
            txt(
                "Search",
                if glass { 16.0 } else { 16.0 },
                if glass { g.text_bright } else { t.text_bright },
                ui_weight(mode, iced::font::Weight::Bold),
            ),
            txt(
                "YouTube Music search is always available. External search and MP3 download are an optional integration powered by yt-dlp and disabled by default.",
                if glass { 12.0 } else { 12.0 },
                if glass { g.text_muted } else { t.text_muted },
                ui_regular(mode),
            ),
            container(tabs)
                .padding(iced::Padding { top: 12.0, right: 0.0, bottom: 0.0, left: 0.0 })
                .width(Fill)
                .style(move |_| container::Style {
                    border: Border {
                        color: c(if glass { g.border } else { t.border }),
                        width: 0.0,
                        radius: 0.0.into(),
                    },
                    ..Default::default()
                }),
        ]
        .spacing(4)
        .width(Fill),
    )
    .padding(16)
    .width(Fill)
    .style(move |_| {
        let mut style = panel_style(t, mode, false);
        style.border.radius = if glass { 18.0.into() } else { 0.0.into() };
        style
    });

    let disabled_panel: Element<'_, Message> = container(
        column![
            txt(
                "YouTube Downloader (yt-dlp) is disabled.",
                if glass { 11.0 } else { 11.0 },
                if glass { crate::theme::hex("#fde68a") } else { crate::theme::hex("#fde68a") },
                ui_weight(mode, iced::font::Weight::Semibold),
            ),
            txt(
                "This optional external integration requires yt-dlp + ffmpeg and is intentionally disabled by default. Enabling it allows on-demand external searches and downloads; AuroraMP never downloads content without an explicit user action.",
                11.0,
                if glass { crate::theme::hex("#fef3c7") } else { crate::theme::hex("#fef3c7") },
                ui_regular(mode),
            ),
            row![
                button(txt(
                    if glass {
                        "Enable YouTube Downloader"
                    } else {
                        "[ Enable YouTube Downloader Plugin ]"
                    },
                    11.0,
                    crate::theme::hex("#fde68a"),
                    ui_weight(mode, iced::font::Weight::Semibold),
                ))
                .padding([6, 12])
                .on_press(Message::TogglePlugin(crate::state::PluginKind::YtDlp))
                .style(move |_, status| {
                    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(c(crate::theme::rgba_hex(
                            "#b45309", 0.0,
                        )))),
                        text_color: c(crate::theme::hex("#fde68a")),
                        border: Border {
                            color: c(crate::theme::hex(if hovered { "#fbbf24" } else { "#b45309" })),
                            width: 1.0,
                            radius: 999.0.into(),
                        },
                        shadow: Shadow::default(),
                        snap: true,
                    }
                }),
                button(txt(
                    if glass {
                        "Install Dependencies"
                    } else {
                        "[ INSTALL DEPENDENCIES ]"
                    },
                    11.0,
                    crate::theme::hex("#fde68a"),
                    ui_weight(mode, iced::font::Weight::Semibold),
                ))
                .padding([6, 12])
                .on_press(Message::OpenInstaller)
                .style(move |_, status| {
                    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(c(g.row))),
                        text_color: c(crate::theme::hex("#fde68a")),
                        border: Border {
                            color: c(crate::theme::hex(if hovered { "#fbbf24" } else { "#b45309" })),
                            width: 1.0,
                            radius: 999.0.into(),
                        },
                        shadow: Shadow::default(),
                        snap: true,
                    }
                }),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(4)
        .width(Fill),
    )
    .padding(16)
    .width(Fill)
    .style(move |_| container::Style {
        text_color: Some(c(crate::theme::hex("#fef3c7"))),
        background: Some(Background::Color(c(crate::theme::rgba_hex("#451a03", 0.20)))),
        border: Border {
            color: c(crate::theme::hex("#78350f")),
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    })
    .into();

    let external = app.search_mode == SearchMode::External;
    let can_search = !app.search_loading && !app.search_query.trim().is_empty();
    let placeholder = if external {
        "Search yt-dlp sources (external downloads)..."
    } else {
        "Search tracks and artists on YouTube Music..."
    };
    let input = text_input(placeholder, &app.search_query).id("aurora-search-input")
        .on_input(Message::SearchQueryChanged)
        .on_submit(Message::SearchSubmit)
        .padding(if glass {
            iced::Padding { top: 0.0, right: 16.0, bottom: 0.0, left: 40.0 }
        } else {
            iced::Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 12.0 }
        })
        .size(if glass { 13.0 } else { 14.0 })
        .font(ui_regular(mode))
        .style(input_style(t, mode, glass, !glass));

    let input_row: Element<'_, Message> = if glass {
        row![
            container(input).width(Fill),
            button(
                row![
                    icon(icons::SEARCH, 14.0, c(if can_search { g.accent_contrast } else { g.accent_contrast.with_alpha(0.6) })),
                    txt(
                        if app.search_loading { "Searching..." } else { "Search" },
                        12.0,
                        if can_search { g.accent_contrast } else { g.accent_contrast.with_alpha(0.6) },
                        ui_regular(mode),
                    ),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([10, 16])
            .on_press_maybe(if can_search { Some(Message::SearchSubmit) } else { None })
            .style(move |_, status| btn_style(t, mode, ButtonKind::Primary, status)),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Fill)
        .into()
    } else {
        row![
            txt(">", 14.0, t.border_bright, ui_weight(mode, iced::font::Weight::Bold)),
            container(input).width(Fill),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Fill)
        .into()
    };

    let input_stack: Element<'_, Message> = if glass {
        let bare_input = text_input(placeholder, &app.search_query)
            .id("aurora-search-input")
            .on_input(Message::SearchQueryChanged)
            .on_submit(Message::SearchSubmit)
            .padding(iced::Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 8.0 })
            .size(13.0)
            .font(ui_regular(mode))
            .style(move |_: &iced::Theme, _status| text_input::Style {
                background: Background::Color(Color::TRANSPARENT),
                border: Border {
                    color: c(g.border),
                    width: 0.0,
                    radius: 0.0.into(),
                },
                icon: c(g.text_muted),
                placeholder: c(g.text_muted),
                value: c(g.text_bright),
                selection: c(g.accent_soft),
            });
        let search_btn = button(
            row![
                icon(icons::SEARCH, 14.0, c(g.accent_contrast)),
                txt(
                    if app.search_loading { "Searching..." } else { "Search" },
                    12.0,
                    g.accent_contrast,
                    ui_regular(mode),
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([10, 16])
        .on_press_maybe(if can_search { Some(Message::SearchSubmit) } else { None })
        .style(move |_, status| btn_style(t, mode, ButtonKind::Primary, status));
        let icon_el: Element<'_, Message> = container(icon(icons::SEARCH, 16.0, c(g.text_muted)))
            .padding(iced::Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 14.0 })
            .into();
        let input_el: Element<'_, Message> = container(bare_input).width(Fill).into();
        let btn_el: Element<'_, Message> = container(search_btn)
            .padding(iced::Padding { top: 0.0, right: 4.0, bottom: 0.0, left: 0.0 })
            .into();
        container(
            row![icon_el, input_el, btn_el]
                .align_y(Alignment::Center)
                .width(Fill),
        )
        .width(Fill)
        .height(Length::Fixed(44.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(c(g.input))),
            border: Border {
                color: c(g.border),
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow {
                color: c(g.highlight),
                offset: Vector::new(0.0, 1.0),
                blur_radius: 0.0,
            },
            ..Default::default()
        })
        .into()
    } else {
        input_row
    };

    let mut action_left: Vec<Element<'_, Message>> = Vec::new();
    if !glass {
        action_left.push(
            button(txt(
                if app.search_loading {
                    "[ Searching... ]"
                } else if external {
                    "[ Search yt-dlp ]"
                } else {
                    "[ Search YouTube Music ]"
                },
                12.0,
                if can_search || app.search_loading { t.invert_text } else { t.text_muted },
                ui_regular(mode),
            ))
            .padding([6, 12])
            .on_press_maybe(if can_search { Some(Message::SearchSubmit) } else { None })
            .style(move |_, status| {
                if can_search || app.search_loading {
                    btn_style(t, mode, ButtonKind::Primary, status)
                } else {
                    btn_style(t, mode, ButtonKind::Subtle, status)
                }
            })
            .into(),
        );
    }
    if !app.search_query.is_empty() {
        action_left.push(
            button(txt(
                if glass { "× Clear" } else { "[ Clear ]" },
                if glass { 11.0 } else { 12.0 },
                if glass { g.text_muted } else { t.text_muted },
                ui_regular(mode),
            ))
            .padding(if glass { [6, 12] } else { [6, 12] })
            .on_press(Message::SearchClearQuery)
            .style(move |_, status| {
                if glass {
                    btn_style(t, mode, ButtonKind::Pill, status)
                } else {
                    btn_style(t, mode, ButtonKind::Ghost, status)
                }
            })
            .into(),
        );
    }
    let import_mp3 = button(txt(
        if glass { "Import MP3" } else { "[ + Import MP3 ]" },
        11.0,
        if glass { g.text } else { t.text_bright },
        ui_weight(mode, iced::font::Weight::Semibold),
    ))
    .padding(if glass { [6, 12] } else { [5, 10] })
    .on_press(Message::ImportRequested(ImportKind::Files))
    .style(move |_, status| {
        if glass {
            btn_style(t, mode, ButtonKind::Pill, status)
        } else {
            btn_style(t, mode, ButtonKind::Primary, status)
        }
    });
    let import_folder = button(txt(
        if glass { "Import Folder" } else { "[ + Folder ]" },
        11.0,
        if glass { g.text_muted } else { t.text_muted },
        ui_regular(mode),
    ))
    .padding(if glass { [6, 12] } else { [5, 10] })
    .on_press(Message::ImportRequested(ImportKind::Folder))
    .style(move |_, status| {
        if glass {
            btn_style(t, mode, ButtonKind::Pill, status)
        } else {
            btn_style(t, mode, ButtonKind::Subtle, status)
        }
    });

    let action_row = container(
        row![
            row(action_left).spacing(8).align_y(Alignment::Center),
            space().width(Fill),
            row![import_mp3, import_folder]
                .spacing(8)
                .align_y(Alignment::Center),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Fill),
    )
    .padding(iced::Padding { top: 10.0, right: 0.0, bottom: 0.0, left: 0.0 })
    .width(Fill)
    .style(move |_| container::Style {
        border: Border {
            color: c(if glass { g.border } else { t.border }),
            width: 0.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    });

    let mut bar_children: Vec<Element<'_, Message>> = vec![input_stack];
    if external {
        bar_children.push(txt(
            if glass {
                "External source mode queries youtube.com via yt-dlp on demand. Nothing is downloaded until you click Download."
            } else {
                "External source mode: queries youtube.com via yt-dlp on demand. Nothing is downloaded until you explicitly click [ Download ]."
            },
            11.0,
            if glass { g.text_muted } else { t.text_muted },
            ui_regular(mode),
        ));
    }
    bar_children.push(action_row.into());
    let search_bar = container(
        column(bar_children)
            .spacing(10)
            .width(Fill),
    )
    .padding(12)
    .width(Fill)
    .style(move |_| {
        let mut s = panel_style(t, mode, false);
        s.border.radius = 0.0.into();
        s
    });

    let mut error_widget: Option<Element<'_, Message>> = None;
    if let Some(error) = &app.search_error {
        let show_install = error.to_lowercase().contains("yt-dlp")
            || error.to_lowercase().contains("ffmpeg");
        let error_color = crate::theme::hex("#fca5a5");
        let mut items: Vec<Element<'_, Message>> = vec![txt(
            format!("Error: {error}"),
            12.0,
            error_color,
            ui_regular(mode),
        )];
        if show_install {
            items.push(
                button(txt(
                    if glass {
                        "Install Dependencies"
                    } else {
                        "[ INSTALL DEPENDENCIES ]"
                    },
                    11.0,
                    crate::theme::hex("#fee2e2"),
                    ui_regular(mode),
                ))
                .padding([5, 10])
                .on_press(Message::OpenInstaller)
                .style(move |_, status| btn_style(t, mode, ButtonKind::Pill, status))
                .into(),
            );
        }
        error_widget = Some(
            container(
                row(items)
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .width(Fill),
            )
            .padding(10)
            .width(Fill)
            .style(move |_| container::Style {
                text_color: Some(c(error_color)),
                background: Some(Background::Color(c(crate::theme::rgba_hex("#7f1d1d", 0.40)))),
                border: Border {
                    color: c(crate::theme::hex("#991b1b")),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                ..Default::default()
            })
            .into(),
        );
    }

    let results_panel = results_list(app);
    let mut content: Vec<Element<'_, Message>> = vec![header.into()];
    if external && !ytdlp_enabled {
        content.push(disabled_panel);
    } else {
        content.push(search_bar.into());
    }
    if let Some(error) = error_widget {
        content.push(error);
    }
    content.push(results_panel);

    column(content)
        .spacing(16)
        .width(Fill)
        .padding(iced::Padding {
            top: 0.0,
            right: 0.0,
            bottom: 24.0,
            left: 0.0,
        })
        .into()
}

fn search_thumb<'a>(app: &App, item_id: &str, w: f32, h: f32, glass: bool, radius: f32) -> Element<'a, Message> {
    let t = app.tokens;
    let g = t.glass;
    let inner: Element<'a, Message> = if let Some(handle) = app.thumbnails.get(item_id) {
        image(handle.clone())
            .width(Length::Fixed(w))
            .height(Length::Fixed(h))
            .content_fit(ContentFit::Cover)
            .border_radius(radius)
            .into()
    } else {
        container(icon(
            icons::MUSIC,
            h * 0.45,
            c(if glass { g.accent } else { t.text_muted }),
        ))
        .width(Length::Fixed(w))
        .height(Length::Fixed(h))
        .center_x(Length::Fixed(w))
        .center_y(Length::Fixed(h))
        .into()
    };
    container(inner)
        .width(Length::Fixed(w))
        .height(Length::Fixed(h))
        .clip(true)
        .style(move |_| container::Style {
            text_color: Some(c(if glass { g.text } else { t.text })),
            background: Some(Background::Color(c(if glass { g.input } else { t.input }))),
            border: Border {
                color: c(if glass { g.border } else { t.border }),
                width: 1.0,
                radius: radius.into(),
            },
            ..Default::default()
        })
        .into()
}

fn results_list(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;

    let results = app.search_results.as_deref();
    let count = results.map(|list| list.len()).unwrap_or(0);
    let yellow = crate::theme::hex("#fde68a");
    let title_color = if glass { g.text_bright } else { t.text_bright };
    let muted = if glass { g.text_muted } else { t.text_muted };

    let mut header_children: Vec<Element<'_, Message>> = vec![row![
        txt(
            if results.is_some() { "Search Results" } else { "Results" },
            if glass { 14.0 } else { 14.0 },
            title_color,
            ui_weight(mode, iced::font::Weight::Semibold),
        ),
        if results.is_some() {
            container(txt(
                if glass {
                    format!("{} track{}", count, if count == 1 { "" } else { "s" })
                } else {
                    format!("({} track{})", count, if count == 1 { "" } else { "s" })
                },
                10.0,
                if glass { g.text } else { t.text_muted },
                ui_regular(mode),
            ))
            .padding(if glass { [3, 9] } else { [2, 6] })
            .style(move |_| container::Style {
                text_color: Some(c(if glass { g.text } else { t.text_muted })),
                background: if glass { Some(Background::Color(c(g.row))) } else { None },
                border: Border {
                    color: c(if glass { g.border } else { t.border }),
                    width: 1.0,
                    radius: if glass { 999.0.into() } else { 0.0.into() },
                },
                ..Default::default()
            })
            .into()
        } else {
            Element::from(space().width(0))
        },
        space().width(Fill),
        if results.is_some() && count > 0 {
            button(txt(
                if glass { "Clear" } else { "[ Clear ]" },
                11.0,
                if glass { g.text_muted } else { t.text_muted },
                ui_regular(mode),
            ))
            .padding([4, 8])
            .on_press(Message::SearchClearResults)
            .style(move |_, status| {
                if glass {
                    btn_style(t, mode, ButtonKind::Pill, status)
                } else {
                    btn_style(t, mode, ButtonKind::Subtle, status)
                }
            })
            .into()
        } else {
            Element::from(space().width(0))
        },
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Fill)
    .into()];
    if let Some(notice) = &app.search_notice {
        let show_install = notice.to_lowercase().contains("yt-dlp")
            || notice.to_lowercase().contains("ffmpeg");
        let mut notice_items: Vec<Element<'_, Message>> = vec![txt(
            notice.clone(),
            11.0,
            yellow,
            ui_regular(mode),
        )
        .into()];
        if show_install {
            notice_items.push(
                button(txt(
                    if glass {
                        "Install Dependencies"
                    } else {
                        "[ INSTALL DEPENDENCIES ]"
                    },
                    10.0,
                    yellow,
                    ui_regular(mode),
                ))
                .padding([3, 8])
                .on_press(Message::OpenInstaller)
                .style(move |_, status| btn_style(t, mode, ButtonKind::Subtle, status))
                .into(),
            );
        }
        notice_items.push(
            button(txt("Dismiss", 10.0, yellow, ui_regular(mode)))
                .padding([3, 8])
                .on_press(Message::SearchDismissNotice)
                .style(move |_, status| btn_style(t, mode, ButtonKind::Ghost, status))
                .into(),
        );
        header_children.push(
            container(
                row(notice_items)
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .width(Fill),
            )
            .padding([8, 10])
            .width(Fill)
            .style(move |_| container::Style {
                text_color: Some(c(yellow)),
                background: Some(Background::Color(c(crate::theme::rgba_hex("#451a03", 0.25)))),
                border: Border {
                    color: c(crate::theme::hex("#78350f")),
                    width: 1.0,
                    radius: if glass { 10.0.into() } else { 0.0.into() },
                },
                ..Default::default()
            })
            .into(),
        );
    }

    let header = container(column(header_children).spacing(8).width(Fill))
        .padding(iced::Padding {
            top: 0.0,
            right: 0.0,
            bottom: 10.0,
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
        });

    let mut rows: Vec<Element<'_, Message>> = Vec::new();
    match results {
        None => {
            let empty: Element<'_, Message> = if glass {
                column![
                    icon(icons::SEARCH, 24.0, c(g.accent)),
                    txt(
                        "No tracks found yet",
                        14.0,
                        title_color,
                        ui_weight(mode, iced::font::Weight::Semibold),
                    ),
                    txt(
                        "Search YouTube online or import local MP3 files to start playback.",
                        12.0,
                        muted,
                        ui_regular(mode),
                    ),
                ]
                .spacing(8)
                .align_x(Alignment::Center)
                .into()
            } else {
                column![
                    txt("No tracks found. Type to search or import.", 12.0, title_color, ui_regular(mode)),
                    txt(
                        "Search YouTube online or import local MP3 files to start playback.",
                        12.0,
                        muted,
                        ui_regular(mode),
                    ),
                ]
                .spacing(6)
                .align_x(Alignment::Start)
                .into()
            };
            rows.push(
                container(empty)
                    .width(Fill)
                    .padding(if glass { [48, 20] } else { [20, 20] })
                    .center_x(Fill)
                    .style(move |_| container::Style {
                        text_color: Some(c(title_color)),
                        background: None,
                        border: Border {
                            color: c(if glass { g.border } else { Rgba::rgba(0, 0, 0, 0.0) }),
                            width: if glass { 1.0 } else { 0.0 },
                            radius: if glass { 16.0.into() } else { 0.0.into() },
                        },
                        ..Default::default()
                    })
                    .into(),
            );
        }
        Some(list) => {
            for (idx, item) in list.iter().enumerate() {
                rows.push(result_row(app, item, idx, list.len()));
            }
        }
    }

    let body = container(
        column![
            header,
            column(rows).spacing(8).width(Fill),
        ]
        .spacing(0)
        .width(Fill),
    )
    .padding(16)
    .width(Fill)
    .style(move |_| panel_style(t, mode, false));

    body.into()
}

fn result_row<'a>(app: &'a App, item: &crate::backend::models::track::SearchResult, idx: usize, _total: usize) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let ytdlp_enabled = app.settings.plugins.yt_dlp;
    let selected = app.download_selected.iter().any(|entry| entry.id == item.id);
    let job = app.download_jobs.get(&item.id);
    let status = job.map(|j| j.status).unwrap_or(DownloadStatus::Pending);
    let is_downloading = app.downloading_id.as_deref() == Some(item.id.as_str());
    let busy = app.download_busy;

    let title_color = if glass { g.text_bright } else { t.text_bright };
    let muted = if glass { g.text_muted } else { t.text_muted };

    let info = row![
        container(txt(
            format!("{:02}", idx + 1),
            if glass { 11.0 } else { 11.0 },
            if glass { g.text_dim } else { t.text_dim },
            if glass { ui_regular(mode) } else { regular() },
        ))
        .width(32)
        .align_x(Alignment::End),
        search_thumb(app, &item.id, 36.0, 36.0, glass, 0.0),
        column![
            txt(
                item.title.clone(),
                12.0,
                title_color,
                ui_weight(mode, iced::font::Weight::Semibold),
            ),
            txt(
                format!(
                    "{}{}",
                    item.author,
                    item.album
                        .as_deref()
                        .map(|album| format!(" — {album}"))
                        .unwrap_or_default()
                ),
                11.0,
                muted,
                ui_regular(mode),
            ),
        ]
        .spacing(2)
        .width(Fill),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Fill);

    let info_wrap: Element<'_, Message> = container(info).width(Fill).clip(true).into();

    let duration = txt(
        format_duration(item.duration),
        11.0,
        muted,
        if glass { ui_regular(mode) } else { regular() },
    );
    let duration_wrap: Element<'_, Message> = container(duration).width(56).align_x(Alignment::End).into();

    let label = if is_downloading || status == DownloadStatus::Downloading {
        if glass { "Downloading..." } else { "[ Downloading... ]" }
    } else if !ytdlp_enabled {
        if glass { "Downloader Off" } else { "[ Downloader Off ]" }
    } else if selected && status == DownloadStatus::Completed {
        if glass { "Downloaded" } else { "[ Downloaded ]" }
    } else {
        if glass { "Download" } else { "[ Download ]" }
    };
    let can_download = ytdlp_enabled && !busy && !is_downloading && status != DownloadStatus::Completed;
    let download_btn = button(row![
        icon(icons::DOWNLOAD, if glass { 12.0 } else { 12.0 }, c(if can_download { if glass { g.text_bright } else { t.text_bright } } else { muted })),
        txt(
            label,
            if glass { 11.0 } else { 11.0 },
            if can_download { title_color } else { muted },
            ui_regular(mode),
        ),
    ]
    .spacing(5)
    .align_y(Alignment::Center))
    .padding(if glass { [5, 10] } else { [4, 8] })
    .on_press_maybe(if can_download {
        Some(Message::DownloadSingle(item.id.clone()))
    } else {
        None
    })
    .style(move |_, status| {
        if glass {
            let mut style = btn_style(t, mode, ButtonKind::Subtle, status);
            style.border.radius = 999.0.into();
            style
        } else {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: if hovered && can_download {
                    Some(Background::Color(c(t.hover)))
                } else {
                    None
                },
                text_color: c(if can_download { t.text_bright } else { t.text_muted }),
                border: Border {
                    color: c(if hovered && can_download { t.border_bright } else { t.border }),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        }
    });

    let inner_mark: Element<'_, Message> = if selected {
        icon(icons::CHECK, 10.0, c(if glass { g.accent } else { t.border_bright }))
    } else {
        iced::widget::space().width(Length::Fixed(10.0)).height(Length::Fixed(10.0)).into()
    };
    let toggle_msg = if selected {
        Message::RemoveDownloadSelection(item.id.clone())
    } else {
        Message::AddDownloadSelection(item.clone())
    };
    let inner_box = container(inner_mark)
        .width(14)
        .height(14)
        .padding(2)
        .center_x(14)
        .center_y(14)
        .style(move |_| container::Style {
            text_color: Some(c(if glass { g.text_bright } else { t.text_bright })),
            background: Some(Background::Color(c(if selected {
                if glass { g.accent_soft } else { t.tag_bg }
            } else {
                if glass { g.row } else { t.panel }
            }))),
            border: Border {
                color: c(if selected {
                    if glass { g.accent } else { t.border_bright }
                } else {
                    if glass { g.text_muted } else { t.text_muted }
                }),
                width: 1.0,
                radius: 2.0.into(),
            },
            ..Default::default()
        });
    let outer_box = container(inner_box)
        .width(14)
        .height(14)
        .center_x(14)
        .center_y(14);
    let checkbox_btn = button(outer_box)
        .width(24)
        .height(24)
        .padding(5)
        .on_press(toggle_msg)
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(c(if glass { g.row } else { t.panel }))),
                text_color: c(if glass { g.text_bright } else { t.text_bright }),
                border: Border {
                    color: c(if hovered {
                        if glass { g.accent } else { t.border_bright }
                    } else {
                        if glass { g.border } else { t.border }
                    }),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        });
    let checkbox_wrap: Element<'_, Message> = container(checkbox_btn).width(24).center_x(24).into();
    let row_body = row![
        info_wrap,
        duration_wrap,
        download_btn,
        checkbox_wrap,
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Fill);

    let row = container(row_body).width(Fill).padding(10).style(move |_| { let mut s = panel_style(t, mode, false); s.border.radius = if glass { 16.0.into() } else { 0.0.into() }; s.background = if glass { Some(Background::Color(c(g.row))) } else { Some(Background::Color(c(t.panel))) }; s });
    iced::widget::mouse_area(row).on_right_press(Message::OpenContextMenu { track_id: item.id.clone(), source: ContextSource::Search, playlist_id: None }).into()
}
