use iced::widget::{button, column, container, row, scrollable, space, text_input};
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Length, Shadow, Vector,
};

use crate::icons;
use crate::state::{App, MarketplaceTab, Message, PluginKind};
use crate::theme::{ThemeId, UiMode};
use crate::ui::common::{
    btn_style, ButtonKind, c, glass_toggle, icon, input_style, panel_style, scroll_style,
    terminal_toggle, txt, ui_regular, ui_weight,
};

struct PluginInfo {
    id: PluginKind,
    name: &'static str,
    version: &'static str,
    description: &'static str,
    capabilities: &'static [&'static str],
    icon_bytes: &'static [u8],
    configurable: bool,
}

const PLUGINS: [PluginInfo; 3] = [
    PluginInfo {
        id: PluginKind::LyricsOverlay,
        name: "Lyrics Overlay",
        version: "1.0.0",
        description: "Adds the lyrics panel to the player and looks up lyrics for the current track.",
        capabilities: &["lyrics-lookup", "player-panel"],
        icon_bytes: icons::MIC,
        configurable: false,
    },
    PluginInfo {
        id: PluginKind::YtDlp,
        name: "YouTube Downloader (yt-dlp)",
        version: "1.0.0",
        description: "Optional external integration for yt-dlp searches and MP3 downloads. Disabled by default; requires yt-dlp and ffmpeg.",
        capabilities: &["external-downloads", "yt-dlp", "local-library"],
        icon_bytes: icons::DOWNLOAD,
        configurable: true,
    },
    PluginInfo {
        id: PluginKind::Equalizer,
        name: "Equalizer",
        version: "0.1.0",
        description: "Configure Aurora's native 10-band equalizer, custom bands, and listening presets.",
        capabilities: &["audio-processing", "presets"],
        icon_bytes: icons::AUDIO_LINES,
        configurable: true,
    },
];

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let bright = if glass { g.text_bright } else { t.text_bright };
    let muted = if glass { g.text_muted } else { t.text_muted };
    let accent = if glass { g.accent } else { t.border_bright };

    let tab = |label: String, selected: bool, msg: Message| -> Element<'static, Message> {
        let fg = if selected {
            if glass { g.accent_contrast } else { t.invert_text }
        } else if glass {
            g.text_muted
        } else {
            t.text_muted
        };
        let bg = if selected {
            if glass { g.accent } else { t.invert_bg }
        } else if glass {
            g.row
        } else {
            t.panel
        };
        let border = if selected {
            if glass { Color::TRANSPARENT } else { c(t.border_bright) }
        } else if glass {
            c(g.border)
        } else {
            c(t.border)
        };
        button(txt(label, 11.0, fg, ui_weight(mode, iced::font::Weight::Semibold)))
            .padding(if glass { [6, 14] } else { [5, 12] })
            .on_press(msg)
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(c(if hovered && !selected && glass {
                        g.row_hover
                    } else {
                        bg
                    }))),
                    text_color: c(if hovered && !selected {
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

    let enabled_count = PLUGINS
        .iter()
        .filter(|plugin| match plugin.id {
            PluginKind::LyricsOverlay => app.settings.plugins.lyrics_overlay,
            PluginKind::YtDlp => app.settings.plugins.yt_dlp,
            PluginKind::Equalizer => app.settings.plugins.equalizer,
        })
        .count();

    let header = container(
        column![
            row![
                column![
                    txt("Marketplace", 18.0, bright, ui_weight(mode, iced::font::Weight::Bold)),
                    txt(
                        "Themes, plugins, community uploads, custom CSS, and the Equalizer settings panel.",
                        12.0,
                        muted,
                        ui_regular(mode),
                    ),
                ]
                .spacing(4)
                .width(Fill),
                txt(
                    format!("{enabled_count} of {} enabled", PLUGINS.len()),
                    11.0,
                    accent,
                    ui_regular(mode),
                ),
            ]
            .align_y(Alignment::Center)
            .width(Fill),
            container(
                row![
                    tab(
                        if glass { "Plugins".to_string() } else { "[ PLUGINS ]".to_string() },
                        app.marketplace_tab == MarketplaceTab::Plugins,
                        Message::MarketplaceTabChanged(MarketplaceTab::Plugins),
                    ),
                    tab(
                        if glass { "Themes".to_string() } else { "[ THEMES ]".to_string() },
                        app.marketplace_tab == MarketplaceTab::Themes,
                        Message::MarketplaceTabChanged(MarketplaceTab::Themes),
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding(iced::Padding { top: 10.0, right: 0.0, bottom: 0.0, left: 0.0 })
            .width(Fill),
        ]
        .spacing(4)
        .width(Fill),
    )
    .padding(16)
    .width(Fill)
    .style(move |_| {
        let mut s = panel_style(t, mode, false);
        if glass { s.border.radius = 18.0.into(); }
        s
    });

    let mut content: Vec<Element<'_, Message>> = vec![header.into()];

    if app.marketplace_tab == MarketplaceTab::Plugins {
        let yellow = crate::theme::hex("#fde68a");
        content.push(
            container(
                column![
                    txt("Enabled built-in modules", 11.0, bright, ui_weight(mode, iced::font::Weight::Semibold)),
                    txt(
                        "JAM Session is marked as WIP. It remains fully usable when enabled, including creating and joining rooms and Discord Listen Along links.",
                        11.0,
                        muted,
                        ui_regular(mode),
                    ),
                ]
                .spacing(4),
            )
            .padding(10)
            .width(Fill)
            .style(move |_| container::Style {
                text_color: Some(c(if glass { g.text } else { t.text })),
                background: Some(Background::Color(c(if glass {
                    g.surface_solid.mix(crate::theme::hex("#f59e0b"), 0.08)
                } else {
                    t.panel
                }))),
                border: Border {
                    color: c(crate::theme::hex("#78350f")),
                    width: 1.0,
                    radius: if glass { 14.0.into() } else { 0.0.into() },
                },
                ..Default::default()
            })
            .into(),
        );
        for plugin in &PLUGINS {
            let enabled = match plugin.id {
                PluginKind::LyricsOverlay => app.settings.plugins.lyrics_overlay,
                PluginKind::YtDlp => app.settings.plugins.yt_dlp,
                PluginKind::Equalizer => app.settings.plugins.equalizer,
            };
            let toggle: Element<'_, Message> = if glass {
                glass_toggle(enabled, Message::TogglePlugin(plugin.id), t)
            } else {
                terminal_toggle(enabled, Message::TogglePlugin(plugin.id), t)
            };
            let mut actions: Vec<Element<'_, Message>> = vec![toggle];
            if plugin.id == PluginKind::YtDlp {
                let status_text = match &app.ytdlp_status {
                    Some(status) if status.available => format!(
                        "yt-dlp: {}{}",
                        status.version.clone().unwrap_or_else(|| "available".to_string()),
                        if status.ffmpeg_available { " · ffmpeg ready" } else { " · ffmpeg missing" }
                    ),
                    Some(_) => "yt-dlp: Missing".to_string(),
                    None => "Checking dependencies…".to_string(),
                };
                actions.push(
                    txt(status_text, 10.0, muted, ui_regular(mode)),
                );
                actions.push(
                    button(txt(
                        if glass { "Dependencies" } else { "[ DEPENDENCIES ]" },
                        10.0,
                        if glass { g.text } else { t.text_bright },
                        ui_regular(mode),
                    ))
                    .padding([4, 8])
                    .on_press(Message::OpenInstaller)
                    .style(move |_, status| btn_style(t, mode, ButtonKind::Subtle, status))
                    .into(),
                );
            } else if plugin.configurable {
                actions.push(
                    button(txt(
                        if glass { "Settings" } else { "[ SETTINGS ]" },
                        10.0,
                        accent,
                        ui_regular(mode),
                    ))
                    .padding([4, 8])
                    .on_press(Message::OpenEqualizer)
                    .style(move |_, status| {
                        let mut s = btn_style(t, mode, ButtonKind::Subtle, status);
                        s.text_color = c(accent);
                        s
                    })
                    .into(),
                );
            }
            let mut cap_pills: Vec<Element<'_, Message>> = plugin
                .capabilities
                .iter()
                .map(|cap| {
                    container(txt(
                        format!("{cap}"),
                        10.0,
                        muted,
                        ui_regular(mode),
                    ))
                    .padding(if glass { [2, 7] } else { [1, 5] })
                    .style(move |_| container::Style {
                        text_color: Some(c(if glass { g.text_muted } else { t.text_dim })),
                        background: None,
                        border: Border {
                            color: c(if glass { g.border } else { t.border }),
                            width: 1.0,
                            radius: if glass { 999.0.into() } else { 0.0.into() },
                        },
                        ..Default::default()
                    })
                    .into()
                })
                .collect();
            cap_pills.push(
                container(txt(
                    if enabled { "Enabled" } else { "Disabled" },
                    10.0,
                    if enabled { accent } else { muted },
                    ui_regular(mode),
                ))
                .padding(if glass { [2, 7] } else { [1, 5] })
                .style(move |_| container::Style {
                    text_color: Some(c(if enabled { accent } else { if glass { g.text_muted } else { t.text_dim } })),
                    background: Some(Background::Color(c(if enabled && glass { g.accent_soft } else if glass { g.row } else { t.input }))),
                    border: Border {
                        color: c(if enabled { accent } else { if glass { g.border } else { t.border } }),
                        width: 1.0,
                        radius: if glass { 999.0.into() } else { 0.0.into() },
                    },
                    ..Default::default()
                })
                .into(),
            );
            let body = row![
                container(icon(plugin.icon_bytes, 18.0, c(accent)))
                    .width(40)
                    .height(40)
                    .center_x(Length::Fixed(40.0))
                    .center_y(Length::Fixed(40.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(c(if glass { g.accent_soft } else { t.tag_bg }))),
                        border: Border {
                            color: c(if glass { g.border } else { t.border }),
                            width: 1.0,
                            radius: 12.0.into(),
                        },
                        ..Default::default()
                    }),
                column![
                    row![
                        txt(plugin.name, 14.0, bright, ui_weight(mode, iced::font::Weight::Semibold)),
                        txt(format!("v{}", plugin.version), 10.0, muted, ui_regular(mode)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    txt(plugin.description, 12.0, muted, ui_regular(mode)),
                    row(cap_pills).spacing(6).align_y(Alignment::Center).wrap(),
                ]
                .spacing(6)
                .width(Fill),
                row(actions).spacing(8).align_y(Alignment::Center),
            ]
            .spacing(12)
            .align_y(Alignment::Start)
            .width(Fill);
            content.push(
                container(body)
                    .padding(16)
                    .width(Fill)
                    .style(move |_| {
                        let mut s = panel_style(t, mode, false);
                        if glass { s.border.radius = 18.0.into(); }
                        s
                    })
                    .into(),
            );
        }
        let jam_id_text = app
            .jam_session_id
            .clone()
            .unwrap_or_else(|| "No active session".to_string());
        let jam_status = format!(
            "{} · {} listener{}",
            jam_id_text,
            app.jam_listeners,
            if app.jam_listeners == 1 { "" } else { "s" }
        );
        let jam_input = text_input("jam-abc123", &app.jam_join_id).id("aurora-jam-code")
            .on_input(Message::JamJoinIdChanged)
            .on_submit(Message::JamJoin)
            .padding(if glass { [8, 12] } else { [6, 9] })
            .size(12.0)
            .font(ui_regular(mode))
            .style(input_style(t, mode, glass, !glass));
        let join_btn = button(txt(
            if glass { "Join" } else { "[ JOIN ]" },
            11.0,
            if glass { g.text } else { t.text_bright },
            ui_regular(mode),
        ))
        .padding([6, 10])
        .on_press(Message::JamJoin)
        .style(move |_, status| btn_style(t, mode, ButtonKind::Subtle, status));
        let create_or_leave = if app.jam_joined {
            button(txt(
                if glass { "Leave Jam" } else { "[ LEAVE JAM ]" },
                11.0,
                crate::theme::hex("#fca5a5"),
                ui_regular(mode),
            ))
            .padding([6, 10])
            .on_press(Message::JamLeave)
            .style(move |_, status| btn_style(t, mode, ButtonKind::Subtle, status))
        } else {
            button(txt(
                if glass { "Create Jam Session" } else { "[ CREATE JAM SESSION ]" },
                11.0,
                if glass { g.accent_contrast } else { t.text_bright },
                ui_weight(mode, iced::font::Weight::Semibold),
            ))
            .padding([6, 10])
            .on_press(Message::JamCreate)
            .style(move |_, status| btn_style(t, mode, ButtonKind::Primary, status))
        };
        let jam_notice: Element<'_, Message> = if let Some(notice) = &app.jam_notice {
            txt(notice.clone(), 11.0, muted, ui_regular(mode))
        } else {
            txt(
                "JAM Session is marked as WIP. Create a room or join an active in-process room ID; Discord Listen Along links use the active session ID when hosting.",
                11.0,
                muted,
                ui_regular(mode),
            )
        };
        content.push(
            container(
                column![
                    row![
                        txt("Jam Sessions", 14.0, bright, ui_weight(mode, iced::font::Weight::Semibold)),
                        txt("WIP", 10.0, crate::theme::hex("#fca5a5"), ui_regular(mode)),
                        space().width(Fill),
                        txt(jam_status, 11.0, accent, ui_regular(mode)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .width(Fill),
                    jam_notice,
                    row![
                        container(jam_input).width(Fill),
                        join_btn,
                        create_or_leave,
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .width(Fill),
                ]
                .spacing(8)
                .width(Fill),
            )
            .padding(16)
            .width(Fill)
            .style(move |_| {
                let mut s = panel_style(t, mode, false);
                if glass { s.border.radius = 18.0.into(); }
                s
            })
            .into(),
        );
        content.push(
            container(
                column![
                    row![
                        txt("Community Plugins", 14.0, bright, ui_weight(mode, iced::font::Weight::Semibold)),
                        space().width(Fill),
                        button(txt(
                            if glass { "Submit on Discord" } else { "[ SUBMIT ON DISCORD ]" },
                            10.0,
                            accent,
                            ui_regular(mode),
                        ))
                        .padding([5, 10])
                        .on_press(Message::OpenExternal("https://discord.gg/GTDb58kMGK".to_string()))
                        .style(move |_, status| btn_style(t, mode, ButtonKind::Subtle, status)),
                    ]
                    .align_y(Alignment::Center)
                    .width(Fill),
                    txt(
                        "Legacy HTML/JS iframe plugins from AuroraMP v1.7.0 are not executed in this native pure-Rust build. No plugin sandbox or WebKit DOM is present, so uploaded JavaScript plugins require conversion into native modules; built-in modules such as Lyrics Overlay, Equalizer, and YouTube Downloader run natively with real controls.",
                        12.0,
                        muted,
                        ui_regular(mode),
                    ),
                    txt(
                        "Installed legacy plugins: 0 · Native plugin boundary ready for declarative manifests",
                        11.0,
                        if glass { g.text_dim } else { t.text_dim },
                        ui_regular(mode),
                    ),
                ]
                .spacing(8)
                .width(Fill),
            )
            .padding(16)
            .width(Fill)
            .style(move |_| {
                let mut s = panel_style(t, mode, false);
                if glass { s.border.radius = 18.0.into(); }
                s
            })
            .into(),
        );
        let _ = yellow;
    } else {
        let mut cards: Vec<Element<'_, Message>> = Vec::new();
        for id in ThemeId::ALL {
            let preset = id.preset();
            let selected = app.settings.theme == id;
            let swatches = row(preset
                .swatches
                .into_iter()
                .map(move |color| {
                    container(space())
                        .width(26)
                        .height(18)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(c(crate::theme::hex(color)))),
                            border: Border {
                                color: c(crate::theme::hex(preset.accent)),
                                width: 1.0,
                                radius: 4.0.into(),
                            },
                            ..Default::default()
                        })
                        .into()
                })
                .collect::<Vec<Element<'_, Message>>>())
            .spacing(6);
            let card_body = column![
                row![
                    txt(preset.name, 14.0, bright, ui_weight(mode, iced::font::Weight::Semibold)),
                    space().width(Fill),
                    if selected {
                        txt("Active", 10.0, accent, ui_regular(mode))
                    } else {
                        txt("Select", 10.0, muted, ui_regular(mode))
                    },
                ]
                .align_y(Alignment::Center)
                .width(Fill),
                txt(preset.description, 11.0, muted, ui_regular(mode)),
                swatches,
                txt(
                    format!("{} · {}px base", format!("{:?}", preset.id).to_lowercase(), preset.font_size),
                    10.0,
                    if glass { g.text_dim } else { t.text_dim },
                    ui_regular(mode),
                ),
            ]
            .spacing(8)
            .width(Fill);
            cards.push(
                button(card_body)
                    .width(Fill)
                    .padding(14)
                    .on_press(Message::SetTheme(id))
                    .style(move |_, status| {
                        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                        if glass {
                            button::Style {
                                background: Some(Background::Color(c(if selected { g.accent_soft } else if hovered { g.row_hover } else { g.row }))),
                                text_color: c(g.text),
                                border: Border {
                                    color: c(if selected || hovered { g.accent } else { g.border }),
                                    width: 1.0,
                                    radius: 18.0.into(),
                                },
                                shadow: if selected {
                                    Shadow {
                                        color: c(g.accent_glow),
                                        offset: Vector::new(0.0, 0.0),
                                        blur_radius: 20.0,
                                    }
                                } else {
                                    Shadow {
                                        color: c(g.highlight),
                                        offset: Vector::new(0.0, 1.0),
                                        blur_radius: 0.0,
                                    }
                                },
                                snap: true,
                            }
                        } else {
                            button::Style {
                                background: Some(Background::Color(c(if selected { t.hover } else if hovered { t.input } else { t.panel }))),
                                text_color: c(t.text),
                                border: Border {
                                    color: c(if selected { t.border_bright } else { t.border }),
                                    width: 1.0,
                                    radius: 0.0.into(),
                                },
                                shadow: Shadow::default(),
                                snap: true,
                            }
                        }
                    })
                    .into(),
            );
        }
        let cards = crate::ui::common::chunk_rows(cards, 3, 12.0, false);
        content.push(column(cards).spacing(12).width(Fill).into());
        content.push(
            container(
                column![
                    txt("Custom CSS Editor", 14.0, bright, ui_weight(mode, iced::font::Weight::Semibold)),
                    txt(
                        "The v1.7.0 CSS editor targeted the WebKit DOM. Aurora's native iced renderer draws every widget itself, so arbitrary custom CSS cannot be applied. Existing custom CSS text is preserved in the v1.7.0 preferences schema, and theme presets above switch the full native token palette live.",
                        12.0,
                        muted,
                        ui_regular(mode),
                    ),
                    if app.settings.custom_css.trim().is_empty() {
                        txt("No saved custom CSS.", 11.0, if glass { g.text_dim } else { t.text_dim }, ui_regular(mode))
                    } else {
                        container(txt(app.settings.custom_css.clone(), 11.0, muted, ui_regular(mode)))
                            .padding(10)
                            .width(Fill)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(c(t.input))),
                                border: Border {
                                    color: c(if glass { g.border } else { t.border }),
                                    width: 1.0,
                                    radius: 8.0.into(),
                                },
                                ..Default::default()
                            })
                            .into()
                    },
                ]
                .spacing(8)
                .width(Fill),
            )
            .padding(16)
            .width(Fill)
            .style(move |_| {
                let mut s = panel_style(t, mode, false);
                if glass { s.border.radius = 18.0.into(); }
                s
            })
            .into(),
        );
    }

    scrollable(
        container(column(content).spacing(16).width(Fill))
            .width(Fill)
            .padding(iced::Padding { top: 0.0, right: 0.0, bottom: 24.0, left: 0.0 }),
    )
    .width(Fill)
    .height(Fill)
    .style(scroll_style(t, mode))
    .into()
}
