use iced::widget::{button, column, container, row, scrollable, slider, space, text_input};
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Length, Shadow, Vector,
};

use crate::icons;
use crate::settings::{DEFAULT_DISCORD_APP_ID, EQUALIZER_BANDS, EQUALIZER_PRESETS};
use crate::state::{App, Message, PluginKind, Route};
use crate::theme::{ThemeId, UiMode, is_hex_color};
use crate::ui::common::{
    c, chunk_rows, icon, input_style, panel_style, regular, scroll_style, slider_style, ui_regular, ui_weight, weight,
};
use crate::ui::widgets::{
    anim_button, anim_pill_button, anim_toggle_switch, AnimButtonKind, AnimLook,
};

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;

    let mut sections: Vec<Element<'_, Message>> = Vec::new();

    // Header
    let header = container(
        column![
            row![
                crate::ui::common::logo_mark(t, t.s(1.25), t.border_bright),
                iced::widget::text("Settings")
                    .size(t.base())
                    .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Bold))
                    .color(c(if glass { g.text } else { t.text_bright })),
            ]
            .spacing(t.s(0.5))
            .align_y(Alignment::Center),
            iced::widget::text(
                "Configure appearance theme, Discord Rich Presence integration, and storage."
            )
            .size(t.xs())
            .font(ui_regular(app.settings.ui_mode))
            .color(c(if glass { g.text_muted } else { t.text_muted })),
        ]
        .spacing(4)
        .width(Fill),
    )
    .padding(t.s(1.0))
    .width(Fill)
    .style(move |_| panel_style(t, mode, false));
    sections.push(header.into());

    // Appearance & plugins
    let theme = app.settings.theme.preset();
    let swatches = row(theme
        .swatches
        .into_iter()
        .map(|color| {
            container(space())
                .width(40)
                .height(20)
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(
                        crate::theme::hex(color).r,
                        crate::theme::hex(color).g,
                        crate::theme::hex(color).b,
                    ))),
                    border: Border {
                        color: c(if glass { g.border } else { t.border }),
                        width: 1.0,
                        radius: 0.0.into(),
                    },
                    ..Default::default()
                })
                .into()
        })
        .collect::<Vec<Element<'_, Message>>>())
    .spacing(t.s(0.5));

    let ui_selector = ui_mode_selector(app);
    let theme_cards = theme_cards(app);

    let appearance_buttons = row![
        small_button(
            app,
            "settings-open-themes",
            if glass { "Open Themes" } else { "[ Open Themes ]" },
            Message::OpenMarketplaceThemes,
            true
        ),
        small_button(
            app,
            "settings-manage-plugins",
            if glass { "Manage Plugins" } else { "[ Manage Plugins ]" },
            Message::OpenMarketplacePlugins,
            false
        ),
        small_button(
            app,
            "settings-developer-docs",
            if glass { "Developer Docs" } else { "[ Developer Docs ]" },
            Message::Route(Route::Developers),
            false
        ),
    ]
    .spacing(t.s(0.5))
    .align_y(Alignment::Center);

    sections.push(
        section_shell(
            app,
            "Appearance & Plugins",
            Some(format!("Active: {}", theme.name)),
            column![
                swatches,
                divider(app),
                iced::widget::text("Interface Style")
                    .size(t.xs())
                    .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                    .color(c(if glass { g.text } else { t.text_bright })),
                ui_selector,
                iced::widget::text(
                    "Theme galleries, plugin toggles, player colors, font size and the raw custom CSS editor have moved to the Marketplace."
                )
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
                appearance_buttons,
                divider(app),
                iced::widget::text("Theme Gallery")
                    .size(t.sm())
                    .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                    .color(c(if glass { g.text } else { t.text_bright })),
                theme_cards,
            ]
            .spacing(t.s(0.75))
            .width(Fill)
            .into(),
        )
        .into(),
    );

    // Lyrics display
    let lyrics_options = row![
        option_button(
            app,
            "seg-lyrics-original",
            "Original lyrics",
            app.settings.lyrics_display_mode == "original",
            Message::SetLyricsMode("original".to_string())
        ),
        option_button(
            app,
            "seg-lyrics-romanized",
            "Romanized when supported",
            app.settings.lyrics_display_mode == "romanized",
            Message::SetLyricsMode("romanized".to_string())
        ),
    ]
    .spacing(t.s(0.5));
    sections.push(
        section_shell(
            app,
            "Lyrics Display",
            None,
            column![
                iced::widget::text(
                    "Choose the preferred lyrics script. Romanized lyrics are used only when Aurora can identify the language and produce a reliable local reading; otherwise the original lyrics remain visible."
                )
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
                row![
                    iced::widget::text("Display mode")
                        .size(t.xs())
                        .font(ui_regular(app.settings.ui_mode))
                        .color(c(if glass { g.text_muted } else { t.text_muted })),
                    lyrics_options,
                ]
                .spacing(t.s(0.75))
                .align_y(Alignment::Center),
            ]
            .spacing(t.s(0.75))
            .width(Fill)
            .into(),
        )
        .into(),
    );

    // Visualization
    let vis_control: Element<'_, Message> = if glass {
        row![
            iced::widget::text("Enable Full Mode audio visualization")
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(g.text)),
            space().width(Fill),
            anim_toggle_switch(
                app,
                "toggle-visualization",
                app.settings.visualization_enabled,
                Message::SetVisualization(!app.settings.visualization_enabled),
            ),
        ]
        .align_y(Alignment::Center)
        .width(Fill)
        .into()
    } else {
        row![
            anim_toggle_switch(
                app,
                "toggle-visualization",
                app.settings.visualization_enabled,
                Message::SetVisualization(!app.settings.visualization_enabled),
            ),
            iced::widget::text("Enable Full Mode audio visualization")
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(t.text_bright)),
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center)
        .into()
    };
    sections.push(
        section_shell(
            app,
            "Full Mode Visualization",
            None,
            column![
                iced::widget::text(
                    "Show audio-reactive waves around the artwork and controls in Full Mode. Bass transients intensify the effects, quiet passages slow and calm them, and the idle animation keeps moving gently while paused."
                )
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
                vis_control,
            ]
            .spacing(t.s(0.75))
            .width(Fill)
            .into(),
        )
        .into(),
    );

    // Title bar
    let titlebar_options = row![
        option_button(
            app,
            "seg-titlebar-custom",
            "Custom Aurora title bar",
            app.settings.title_bar_mode == "custom",
            Message::SetTitleBarMode("custom".to_string())
        ),
        option_button(
            app,
            "seg-titlebar-native",
            "Native system title bar",
            app.settings.title_bar_mode == "native",
            Message::SetTitleBarMode("native".to_string())
        ),
    ]
    .spacing(t.s(0.5));
    sections.push(
        section_shell(
            app,
            "Window Title Bar",
            None,
            column![
                iced::widget::text(
                    "Choose Aurora's custom terminal controls or the operating system's native title bar. The change applies immediately and is saved locally."
                )
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
                row![
                    iced::widget::text("Window controls")
                        .size(t.xs())
                        .font(ui_regular(app.settings.ui_mode))
                        .color(c(if glass { g.text_muted } else { t.text_muted })),
                    titlebar_options,
                ]
                .spacing(t.s(0.75))
                .align_y(Alignment::Center),
            ]
            .spacing(t.s(0.75))
            .width(Fill)
            .into(),
        )
        .into(),
    );

    // Audio output
    let active_name = app
        .audio_output
        .as_ref()
        .and_then(|o| o.active_device_name.clone())
        .map(|n| format!("Active: {n}"))
        .unwrap_or_else(|| {
            if app.audio_output_busy {
                "Checking...".to_string()
            } else {
                "No active output".to_string()
            }
        });
    let mut device_buttons: Vec<Element<'_, Message>> = vec![option_button(
        app,
        "device-default",
        "System default output",
        app.settings.audio_output_device_id.is_none(),
        Message::SelectAudioDevice("__default__".to_string()),
    )];
    if let Some(output) = &app.audio_output {
        for device in &output.devices {
            device_buttons.push(option_button(
                app,
                &format!("device-{}", device.id),
                &format!(
                    "{}{}",
                    device.name,
                    if device.is_default { " (default)" } else { "" }
                ),
                app.settings.audio_output_device_id.as_deref() == Some(device.id.as_str()),
                Message::SelectAudioDevice(device.id.clone()),
            ));
        }
    }
    let device_rows = chunk_rows(device_buttons, 2, t.s(0.5), false);
    let mut audio_body: Vec<Element<'_, Message>> = vec![
        iced::widget::text(
            "Choose the playback device used by the native audio engine. Switching preserves the current position and falls back safely if a device disconnects.",
        )
        .size(t.xs())
        .font(ui_regular(app.settings.ui_mode))
        .color(c(if glass { g.text_muted } else { t.text_muted }))
        .into(),
    ];
    audio_body.extend(device_rows);
    let msg_el: Element<'_, Message> = if let Some(msg) = &app.audio_output_message {
        iced::widget::text(msg.clone())
            .size(11.0)
            .font(ui_regular(app.settings.ui_mode))
            .color(Color::from_rgb8(253, 224, 71))
            .into()
    } else {
        space().width(0).into()
    };
    audio_body.push(
        row![
            small_button(
                app,
                "settings-refresh-devices",
                if glass {
                    if app.audio_output_busy { "Checking..." } else { "Refresh Devices" }
                } else if app.audio_output_busy {
                    "[ Checking... ]"
                } else {
                    "[ Refresh Devices ]"
                },
                Message::RefreshAudioDevices,
                false
            ),
            msg_el,
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center)
        .into(),
    );
    if let Some(error) = &app.audio_output_error {
        audio_body.push(
            iced::widget::text(format!("Audio device error: {error}"))
                .size(11.0)
                .font(ui_regular(app.settings.ui_mode))
                .color(Color::from_rgb8(252, 165, 165))
                .into(),
        );
    }
    sections.push(
        section_shell(
            app,
            "Audio Output",
            Some(active_name),
            column(audio_body).spacing(t.s(0.75)).width(Fill).into(),
        )
        .into(),
    );

    // Equalizer
    sections.push(equalizer_section(app));

    // Normalization
    let norm_control: Element<'_, Message> = if glass {
        row![
            iced::widget::text("Normalize track loudness")
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(g.text)),
            space().width(Fill),
            anim_toggle_switch(
                app,
                "toggle-normalization",
                app.settings.volume_normalization_enabled,
                Message::SetNormalization(!app.settings.volume_normalization_enabled),
            ),
        ]
        .align_y(Alignment::Center)
        .width(Fill)
        .into()
    } else {
        row![
            anim_toggle_switch(
                app,
                "toggle-normalization",
                app.settings.volume_normalization_enabled,
                Message::SetNormalization(!app.settings.volume_normalization_enabled),
            ),
            iced::widget::text("Normalize track loudness")
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(t.text_bright)),
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center)
        .into()
    };
    sections.push(
        section_shell(
            app,
            "Volume Normalization",
            None,
            column![
                iced::widget::text(
                    "Aurora analyzes decoded audio in the background and gently adjusts track loudness while preserving your master volume. A peak limiter helps prevent digital clipping; analysis is an RMS estimate, not ReplayGain or true-peak measurement."
                )
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
                norm_control,
            ]
            .spacing(t.s(0.75))
            .width(Fill)
            .into(),
        )
        .into(),
    );

    // Discord Rich Presence
    let discord_enabled = app.settings.discord_enabled;
    let discord_control: Element<'_, Message> = if glass {
        row![
            iced::widget::text("Discord Rich Presence")
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(g.text)),
            space().width(Fill),
            anim_toggle_switch(app, "toggle-discord", discord_enabled, Message::SetDiscordEnabled(!discord_enabled)),
        ]
        .align_y(Alignment::Center)
        .width(Fill)
        .into()
    } else {
        row![
            anim_toggle_switch(app, "toggle-discord", discord_enabled, Message::SetDiscordEnabled(!discord_enabled)),
            iced::widget::text("Discord Rich Presence")
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(t.text_bright)),
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center)
        .into()
    };
    let app_id_input = text_input(DEFAULT_DISCORD_APP_ID, &app.settings.discord_custom_app_id).id("aurora-discord-app-id")
        .on_input(Message::SetDiscordCustomAppId)
        .padding(iced::Padding { top: 8.0, right: 12.0, bottom: 8.0, left: 12.0 })
        .size(t.xs())
        .font(ui_regular(app.settings.ui_mode))
        .width(Fill)
        .style(input_style(t, mode, glass, !glass));
    let discord_status_label = if !discord_enabled {
        "Disabled".to_string()
    } else if app.discord_status.ready {
        "Connected".to_string()
    } else if app.discord_status.error.is_some() {
        "Discord offline".to_string()
    } else {
        "Connecting…".to_string()
    };
    let discord_status_line = if !discord_enabled {
        "Discord Rich Presence is disabled. Enable it to show your current track on Discord.".to_string()
    } else if app.discord_status.ready {
        app.discord_status
            .activity
            .clone()
            .map(|activity| format!("Discord IPC connected · {activity}"))
            .unwrap_or_else(|| "Discord IPC connected. Start a track to publish activity.".to_string())
    } else if let Some(error) = &app.discord_status.error {
        error.clone()
    } else {
        "Probing Discord IPC socket…".to_string()
    };
    let probe_discord = anim_pill_button(
        app,
        "settings-discord-recheck",
        if glass { "Re-check" } else { "[ RE-CHECK ]" },
        AnimButtonKind::Pill,
        false,
        true,
        Some(Message::DiscordProbe),
    );
    sections.push(
        section_shell(
            app,
            "Discord Rich Presence",
            Some(discord_status_label),
            column![
                discord_control,
                iced::widget::text(
                    "Show the current track, artist, live progress, and action buttons on your Discord profile."
                )
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
                iced::widget::text("Application ID")
                    .size(t.xs())
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted })),
                app_id_input,
                row![
                    iced::widget::text(discord_status_line)
                        .size(11.0)
                        .font(ui_regular(app.settings.ui_mode))
                        .color(c(if glass { g.text_muted } else { t.text_dim })),
                    space().width(Fill),
                    probe_discord,
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Fill),
            ]
            .spacing(t.s(0.75))
            .width(Fill)
            .into(),
        )
        .into(),
    );

    // yt-dlp plugin
    let ytdlp_control: Element<'_, Message> = if glass {
        row![
            iced::widget::text("YouTube Downloader (yt-dlp)")
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(g.text)),
            space().width(Fill),
            anim_toggle_switch(
                app,
                "toggle-ytdlp",
                app.settings.plugins.yt_dlp,
                Message::TogglePlugin(PluginKind::YtDlp),
            ),
        ]
        .align_y(Alignment::Center)
        .width(Fill)
        .into()
    } else {
        row![
            anim_toggle_switch(
                app,
                "toggle-ytdlp",
                app.settings.plugins.yt_dlp,
                Message::TogglePlugin(PluginKind::YtDlp),
            ),
            iced::widget::text("YouTube Downloader (yt-dlp)")
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(t.text_bright)),
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center)
        .into()
    };
    sections.push(
        section_shell(
            app,
            "YouTube Downloader Plugin",
            Some(if app.settings.plugins.yt_dlp {
                "Enabled".to_string()
            } else {
                "Disabled".to_string()
            }),
            column![
                iced::widget::text(
                    "Optional external integration for yt-dlp searches and MP3 downloads. Disabled by default; requires external yt-dlp and ffmpeg binaries."
                )
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
                ytdlp_control,
                {
                    let status_line = match &app.ytdlp_status {
                        Some(status) => format!(
                            "yt-dlp: {}   ·   ffmpeg: {}",
                            status
                                .version
                                .clone()
                                .map(|v| format!("{} ({})", v, status.source.clone().unwrap_or_else(|| "detected".to_string())))
                                .unwrap_or_else(|| if status.available { "Available".to_string() } else { "Missing".to_string() }),
                            status
                                .ffmpeg_version
                                .clone()
                                .map(|v| format!("{} ({})", v, status.ffmpeg_source.clone().unwrap_or_else(|| "detected".to_string())))
                                .unwrap_or_else(|| if status.ffmpeg_available { "Available".to_string() } else { "Missing".to_string() }),
                        ),
                        None => "Checking installed yt-dlp and ffmpeg binaries…".to_string(),
                    };
                    let check: Element<'_, Message> = anim_pill_button(
                        app,
                        "settings-ytdlp-recheck",
                        if glass { "Re-check" } else { "[ RE-CHECK ]" },
                        AnimButtonKind::Pill,
                        false,
                        true,
                        Some(Message::RefreshYtdlpStatus),
                    );
                    let install: Element<'_, Message> = anim_pill_button(
                        app,
                        "settings-ytdlp-install",
                        if glass { "Install Dependencies" } else { "[ INSTALL DEPENDENCIES ]" },
                        AnimButtonKind::Primary,
                        false,
                        true,
                        Some(Message::OpenInstaller),
                    );
                    let controls: Element<'_, Message> = row![
                        iced::widget::text(status_line)
                            .size(11.0)
                            .font(ui_regular(app.settings.ui_mode))
                            .color(c(if glass { g.text_muted } else { t.text_dim })),
                        space().width(Fill),
                        check,
                        install,
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .width(Fill)
                    .into();
                    controls
                },
            ]
            .spacing(t.s(0.75))
            .width(Fill)
            .into(),
        )
        .into(),
    );

    // First-launch setup
    sections.push(
        section_shell(
            app,
            "First-Launch Setup",
            None,
            column![
                iced::widget::text(
                    "Revisit the audio, equalizer, appearance, and library setup steps. Your current preferences will be shown and are changed only when you choose a new option."
                )
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
                small_button(
                    app,
                    "settings-open-setup",
                    if glass { "Open Setup" } else { "[ Open Setup ]" },
                    Message::OpenOnboarding,
                    false
                ),
            ]
            .spacing(t.s(0.75))
            .width(Fill)
            .into(),
        )
        .into(),
    );

    // Linux desktop integration
    let desktop_line = match &app.desktop_status {
        Some(st) => format!("Desktop entry: {}{} · audio/mpeg: {}", if st.desktop_file_exists { "installed" } else { "not installed" }, if st.is_default { " · default player" } else { "" }, st.default_mpeg.clone().unwrap_or_else(|| "system default".into())),
        None => "Checking desktop integration…".into(),
    };
    sections.push(section_shell(
        app,
        "Linux Desktop Integration",
        Some(if app.desktop_status.as_ref().map(|s| s.is_default).unwrap_or(false) { "Default player".to_string() } else { "Local".to_string() }),
        column![
            iced::widget::text(desktop_line).size(11.0).font(ui_regular(app.settings.ui_mode)).color(c(if glass { g.text_muted } else { t.text_dim })),
            row![
                small_button(app, "settings-register-desktop", if glass { "Register Desktop Entry" } else { "[ SET DEFAULT PLAYER ]" }, Message::SetDefaultPlayer, true),
                small_button(app, "settings-refresh-desktop", if glass { "Re-check" } else { "[ REFRESH ]" }, Message::RefreshDesktopStatus, false),
            ].spacing(8).align_y(Alignment::Center),
        ].spacing(t.s(0.75)).width(Fill).into(),
    ).into());

    // LAN Remote Control
    let remote_status = app.remote_server.status();
    let remote_badge = if remote_status.enabled {
        if remote_status.connected_clients > 0 {
            format!("{} connected", remote_status.connected_clients)
        } else {
            "Listening".to_string()
        }
    } else {
        "Off".to_string()
    };
    let remote_toggle = anim_toggle_switch(
        app,
        "toggle-lan-remote",
        remote_status.enabled,
        Message::ToggleLanRemote,
    );
    let remote_details: Element<'_, Message> = if remote_status.enabled {
        let address = remote_status
            .address
            .clone()
            .unwrap_or_else(|| "Unavailable".to_string());
        let hostname = if remote_status.hostname.trim().is_empty() {
            "AuroraMP".to_string()
        } else {
            remote_status.hostname.clone()
        };
        column![
            row![
                iced::widget::text("LAN Address")
                    .size(t.xs())
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted })),
                space().width(12),
                iced::widget::text(format!("{hostname} · {address}"))
                    .size(t.xs())
                    .font(weight(iced::font::Weight::Semibold))
                    .color(c(if glass { g.text_bright } else { t.text_bright })),
            ]
            .align_y(Alignment::Center),
            iced::widget::text(format!(
                "{} · Connected controllers: {}",
                if remote_status.connected_clients > 0 { "Controller active" } else { "Waiting for controller" },
                remote_status.connected_clients
            ))
            .size(11.0)
            .font(ui_regular(app.settings.ui_mode))
            .color(c(if remote_status.connected_clients > 0 {
                if glass { g.accent } else { t.border_bright }
            } else if glass {
                g.text_muted
            } else {
                t.text_muted
            })),
        ]
        .spacing(t.s(0.5))
        .width(Fill)
        .into()
    } else {
        iced::widget::text(
            "Enable LAN Remote to control AuroraMP from the Android app on the same Wi-Fi/router. Strict LAN-only peer filtering, no pairing PIN, no UPnP or cloud relay.",
        )
        .size(11.0)
        .font(ui_regular(app.settings.ui_mode))
        .color(c(if glass { g.text_muted } else { t.text_muted }))
        .into()
    };
    sections.push(
        section_shell(
            app,
            "LAN Remote Control",
            Some(remote_badge),
            column![
                row![
                    column![
                        iced::widget::text("Allow local-network remote control")
                            .size(t.xs())
                            .font(ui_regular(app.settings.ui_mode))
                            .color(c(if glass { g.text } else { t.text })),
                        iced::widget::text(
                            "Strictly loopback / RFC1918 / link-local / IPv6 ULA peers. PIN-free on your trusted LAN; disable anytime on public Wi-Fi."
                        )
                        .size(11.0)
                        .font(ui_regular(app.settings.ui_mode))
                        .color(c(if glass { g.text_muted } else { t.text_muted })),
                    ]
                    .spacing(3)
                    .width(Fill),
                    remote_toggle,
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .width(Fill),
                remote_details,
            ]
            .spacing(t.s(0.75))
            .width(Fill)
            .into(),
        )
        .into(),
    );

    // Storage & maintenance
    let cover_cache_stats = app.cover_cache_stats;
    let cover_cache_enabled = app.settings.save_album_cover_cache;
    let cover_cache_toggle = row![
        column![
            iced::widget::text("Save album cover cache")
                .size(t.xs())
                .font(weight(iced::font::Weight::Semibold))
                .color(c(if glass { g.text_bright } else { t.text_bright })),
            iced::widget::text(
                "Covers stay cached locally (JPEG thumbnails) so Library and Playlists show artwork immediately after restart until you clear them."
            )
            .size(11.0)
            .font(ui_regular(app.settings.ui_mode))
            .color(c(if glass { g.text_muted } else { t.text_muted })),
        ]
        .spacing(3)
        .width(Fill),
        anim_toggle_switch(
            app,
            "toggle-save-cover-cache",
            cover_cache_enabled,
            Message::SetSaveAlbumCoverCache(!cover_cache_enabled),
        ),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .width(Fill);
    let cover_cache_clear_row = row![
        iced::widget::text(format!(
            "Album cover cache: {}",
            crate::backend::storage::cover_cache::format_cover_cache_stats(cover_cache_stats)
        ))
        .size(t.xs())
        .font(ui_regular(app.settings.ui_mode))
        .color(c(if glass { g.text_muted } else { t.text_muted })),
        space().width(Fill),
        small_button(
            app,
            "settings-clear-cover-cache",
            if glass { "Clear album cover cache" } else { "[ Clear album cover cache ]" },
            Message::ClearAlbumCoverCache,
            false
        ),
    ]
    .spacing(t.s(0.5))
    .align_y(Alignment::Center)
    .width(Fill);
    sections.push(
        section_shell(
            app,
            "Storage & Maintenance",
            None,
            column![
                cover_cache_toggle,
                cover_cache_clear_row,
                row![
                    small_button(
                        app,
                        "settings-wipe-library",
                        if glass { "Wipe Library & Playlists" } else { "[ Wipe Library & Playlists ]" },
                        Message::ClearLibrary,
                        false
                    ),
                    small_button(
                        app,
                        "settings-reset-all",
                        if glass { "Reset All Settings" } else { "[ Reset All Settings ]" },
                        Message::ResetSettings,
                        false
                    ),
                ]
                .spacing(t.s(0.5))
                .align_y(Alignment::Center),
            ]
            .spacing(t.s(0.75))
            .width(Fill)
            .into(),
        )
        .into(),
    );

    scrollable(
        column(sections)
            .spacing(t.s(1.25))
            .width(Fill)
            .max_width(t.s(48.0)),
    )
    .id(iced::widget::Id::new("aurora-settings-scroll"))
    .height(Fill)
    .width(Fill)
    .style(scroll_style(t, mode))
    .into()
}

fn small_button<'a>(
    app: &'a App,
    id: &str,
    label: &'a str,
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

fn option_button<'a>(
    app: &'a App,
    id: &str,
    label: &str,
    selected: bool,
    msg: Message,
) -> Element<'a, Message> {
    let label = label.to_string();
    let mode = app.settings.ui_mode;
    let t = app.tokens;
    let glass = mode == UiMode::Glass;
    anim_button(
        app,
        id,
        AnimButtonKind::Pill,
        selected,
        true,
        iced::Padding {
            top: t.s(0.375),
            right: t.s(0.75),
            bottom: t.s(0.375),
            left: t.s(0.75),
        },
        Length::Shrink,
        Length::Shrink,
        if glass { 999.0 } else { 0.0 },
        Some(msg),
        move |look: AnimLook| {
            iced::widget::text(label)
                .size(t.xs())
                .font(if selected {
                    ui_weight(mode, iced::font::Weight::Semibold)
                } else {
                    ui_regular(mode)
                })
                .color(c(look.fg))
                .into()
        },
    )
}

fn divider<'a>(app: &App) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    container(space())
        .width(Fill)
        .height(1)
        .style(move |_| container::Style {
            background: Some(Background::Color(c(if glass {
                t.glass.border
            } else {
                t.border
            }))),
            ..Default::default()
        })
        .into()
}

fn section_shell<'a>(
    app: &'a App,
    title: &'a str,
    meta: Option<String>,
    body: Element<'a, Message>,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let meta_el: Element<'_, Message> = if let Some(meta) = meta {
        iced::widget::text(meta)
            .size(t.xs())
            .font(ui_regular(app.settings.ui_mode))
            .color(c(if glass { g.accent } else { t.text_muted }))
            .into()
    } else {
        space().width(0).into()
    };
    let header = row![
        iced::widget::text(title)
            .size(t.sm())
            .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
            .color(c(if glass { g.text } else { t.text_bright })),
        space().width(Fill),
        meta_el,
    ]
    .align_y(Alignment::Center)
    .width(Fill);

    let header = container(header)
        .padding(iced::Padding {
            top: 0.0,
            right: 0.0,
            bottom: if glass { t.s(0.25) } else { t.s(0.5) },
            left: 0.0,
        })
        .width(Fill);

    let mut section_children: Vec<Element<'_, Message>> = vec![header.into()];
    if !glass {
        section_children.push(
            container(space())
                .width(Fill)
                .height(1)
                .style(move |_| container::Style {
                    background: Some(Background::Color(c(t.border))),
                    ..Default::default()
                })
                .into(),
        );
    }
    section_children.push(body);

    container(column(section_children).spacing(t.s(0.75)).width(Fill))
        .padding(t.s(1.0))
        .width(Fill)
        .style(move |_| panel_style(t, mode, false))
        .into()
}

fn ui_mode_selector(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let g = t.glass;
    let modes = [
        (
            UiMode::Glass,
            "Liquid Glass",
            "Default · v1.7.0",
            "Translucent layered panes, soft aurora ambient glow, rounded geometry and a floating player dock.",
        ),
        (
            UiMode::Terminal,
            "Audio Terminal (Classic)",
            "Classic",
            "The original high-contrast monospace terminal interface, preserved intact.",
        ),
    ];
    let cards = row(modes
        .into_iter()
        .map(|(mode, title, badge, description)| {
            let selected = app.settings.ui_mode == mode;
            let preview = mode_preview(
                app,
                mode,
                app.settings.player_customization.background.as_str(),
                app.settings.player_customization.accent_color.as_str(),
            );
            let mode_badge: Element<'_, Message> = container(
                iced::widget::text(if selected { "Active" } else { badge })
                    .size(10.0)
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(if glass { g.accent } else { t.border_bright })),
            )
            .padding(iced::Padding { top: 2.0, right: 6.0, bottom: 2.0, left: 6.0 })
            .style(move |_: &iced::Theme| container::Style {
                background: Some(Background::Color(c(if glass {
                    g.accent_soft
                } else {
                    t.input
                }))),
                border: Border {
                    color: c(if glass { g.border_strong } else { t.border }),
                    width: 1.0,
                    radius: if glass { 999.0.into() } else { 0.0.into() },
                },
                ..Default::default()
            })
            .into();
            let body = column![
                preview,
                row![
                    iced::widget::text(title)
                        .size(t.xs())
                        .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                        .color(c(if glass { g.text } else { t.text })),
                    space().width(Fill),
                    mode_badge,
                ]
                .align_y(Alignment::Center)
                .width(Fill),
                iced::widget::text(description)
                    .size(11.0)
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted })),
            ]
            .spacing(t.s(0.5))
            .width(Fill);
            let mode_id = if mode == UiMode::Glass { "seg-ui-glass" } else { "seg-ui-terminal" };
            anim_button(
                app,
                mode_id,
                AnimButtonKind::Card,
                selected,
                true,
                t.s(0.75).into(),
                Fill,
                Length::Shrink,
                if glass { 18.0 } else { 0.0 },
                Some(Message::SetUiMode(mode)),
                move |_look| body.into(),
            )
        })
        .collect::<Vec<Element<'_, Message>>>())
    .spacing(t.s(0.75))
    .width(Fill);

    let animations_row = container(
        row![
            column![
                iced::widget::text("Animations")
                    .size(t.xs())
                    .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                    .color(c(if glass { g.text } else { t.text_bright })),
                iced::widget::text(
                    "Route transitions, lyric lift/scale pop, and smooth easing. Disable for immediate crisp state changes."
                )
                .size(11.0)
                .font(ui_regular(app.settings.ui_mode))
                .color(c(if glass { g.text_muted } else { t.text_muted })),
            ]
            .spacing(2)
            .width(Fill),
            if glass {
                anim_toggle_switch(app, "toggle-animations", app.settings.animations_enabled, Message::SetAnimations(!app.settings.animations_enabled))
            } else {
                anim_toggle_switch(app, "toggle-animations", app.settings.animations_enabled, Message::SetAnimations(!app.settings.animations_enabled))
            },
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center)
        .padding(iced::Padding { top: t.s(0.75), right: 0.0, bottom: 0.0, left: 0.0 })
        .width(Fill),
    );
    if !glass {
        return column![cards, animations_row].spacing(t.s(0.75)).width(Fill).into();
    }
    let effects_row = container(
        row![
            column![
                iced::widget::text("Glass Effects")
                    .size(t.xs())
                    .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                    .color(c(g.text)),
                iced::widget::text(
                    "Frosted blur on floating surfaces. Disable for reduced transparency or lower GPU usage."
                )
                .size(11.0)
                .font(ui_regular(app.settings.ui_mode))
                .color(c(g.text_muted)),
            ]
            .spacing(2)
            .width(Fill),
            anim_toggle_switch(
                app,
                "toggle-glass-effects",
                app.settings.glass_effects,
                Message::SetGlassEffects(!app.settings.glass_effects),
            ),
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center)
        .padding(iced::Padding {
            top: t.s(0.75),
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        })
        .width(Fill),
    );

    column![cards, effects_row, animations_row].spacing(t.s(0.75)).width(Fill).into()
}

fn mode_preview<'a>(app: &'a App, mode: UiMode, background: &str, accent: &str) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = mode == UiMode::Glass;
    let dark = crate::theme::is_dark(background);
    let bg = crate::theme::hex(background);
    let accent_rgba = crate::theme::hex(accent);
    let text = crate::theme::hex(if dark { "#f4f7fb" } else { "#111827" });
    let panel_hex = crate::theme::mix_hex(
        background,
        if dark { "#ffffff" } else { "#ffffff" },
        if dark { 0.10 } else { 0.78 },
    );
    let panel = crate::theme::hex(&panel_hex);
    let border = if dark {
        Color::from_rgba8(255, 255, 255, 0.22)
    } else {
        Color::from_rgba8(15, 23, 42, 0.16)
    };
    let titlebar = container(
        row![
            iced::widget::text("aurora")
                .size(8.0)
                .font(ui_regular(app.settings.ui_mode))
                .color(c(accent_rgba)),
            iced::widget::text(" / home")
                .size(8.0)
                .font(ui_regular(app.settings.ui_mode))
                .color(c(text)),
        ]
        .spacing(2),
    )
    .padding(iced::Padding { top: 4.0, right: 6.0, bottom: 4.0, left: 6.0 })
    .width(Fill)
    .style(move |_| container::Style {
        border: Border { color: border, width: 1.0, radius: 0.0.into() },
        ..Default::default()
    });
    let sidebar = container(
        column![
            container(space()).width(10).height(10).style(move |_| container::Style {
                background: Some(Background::Color(c(accent_rgba))),
                border: Border { color: Color::TRANSPARENT, width: 0.0, radius: if glass { 3.0.into() } else { 0.0.into() } },
                ..Default::default()
            }),
            container(space()).width(34).height(7).style(move |_| container::Style {
                background: Some(Background::Color(c(accent_rgba))),
                border: Border { color: Color::TRANSPARENT, width: 0.0, radius: if glass { 3.0.into() } else { 0.0.into() } },
                ..Default::default()
            }),
            container(space()).width(34).height(7).style(move |_| container::Style {
                background: Some(Background::Color(c(text).scale_alpha(0.3))),
                border: Border { color: Color::TRANSPARENT, width: 0.0, radius: if glass { 3.0.into() } else { 0.0.into() } },
                ..Default::default()
            }),
            container(space()).width(34).height(7).style(move |_| container::Style {
                background: Some(Background::Color(c(text).scale_alpha(0.3))),
                border: Border { color: Color::TRANSPARENT, width: 0.0, radius: if glass { 3.0.into() } else { 0.0.into() } },
                ..Default::default()
            }),
        ]
        .spacing(4),
    )
        .padding(4)
        .width(64)
        .height(Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c(panel))),
            border: Border {
                color: border,
                width: 1.0,
                radius: if glass { 8.0.into() } else { 0.0.into() },
            },
            ..Default::default()
        });
    let hero = container(
        column![
            container(space()).width(80).height(5).style(move |_| container::Style {
                background: Some(Background::Color(c(text).scale_alpha(0.7))),
                border: Border { color: Color::TRANSPARENT, width: 0.0, radius: if glass { 2.0.into() } else { 0.0.into() } },
                ..Default::default()
            }),
            container(space()).width(50).height(3).style(move |_| container::Style {
                background: Some(Background::Color(c(text).scale_alpha(0.35))),
                border: Border { color: Color::TRANSPARENT, width: 0.0, radius: if glass { 2.0.into() } else { 0.0.into() } },
                ..Default::default()
            }),
        ]
        .spacing(3),
    )
        .padding(6)
        .width(Fill)
        .height(32)
        .style(move |_| container::Style {
            background: Some(Background::Color(c(panel))),
            border: Border { color: border, width: 1.0, radius: if glass { 8.0.into() } else { 0.0.into() } },
            ..Default::default()
        });
    let dock = container(
        row![
            container(space()).width(7).height(7).style(move |_| container::Style {
                background: Some(Background::Color(c(accent_rgba))),
                border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 999.0.into() },
                ..Default::default()
            }),
            container(space()).width(30).height(3).style(move |_| container::Style {
                background: Some(Background::Color(c(text).scale_alpha(0.35))),
                border: Border { color: Color::TRANSPARENT, width: 0.0, radius: if glass { 2.0.into() } else { 0.0.into() } },
                ..Default::default()
            }),
            container(space()).width(7).height(7).style(move |_| container::Style {
                background: Some(Background::Color(c(accent_rgba))),
                border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 999.0.into() },
                ..Default::default()
            }),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .padding(4),
    )
    .width(Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(c(panel))),
        border: Border { color: border, width: 1.0, radius: if glass { 999.0.into() } else { 0.0.into() } },
        ..Default::default()
    });
    let main = column![hero, dock].spacing(5).padding(5).width(Fill);
    container(
        column![
            titlebar,
            row![sidebar, main].height(Fill).width(Fill),
        ]
        .width(Fill)
        .height(92),
    )
    .width(Fill)
    .height(92)
    .clip(true)
    .style(move |_| container::Style {
        background: Some(Background::Color(c(bg))),
        border: Border { color: border, width: 1.0, radius: if glass { 12.0.into() } else { 0.0.into() } },
        ..Default::default()
    })
    .into()
}

fn theme_cards(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let g = t.glass;
    let mut rows: Vec<Element<'_, Message>> = Vec::new();
    for chunk in ThemeId::ALL.chunks(3) {
        let mut cells: Vec<Element<'_, Message>> = Vec::new();
        for theme in chunk {
            let preset = theme.preset();
            let selected = app.settings.theme == *theme;
            let swatches = row(preset
                .swatches
                .into_iter()
                .map(|color| {
                    let rgba = crate::theme::hex(color);
                    container(space())
                        .width(22)
                        .height(22)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(c(rgba))),
                            border: Border {
                                color: c(if glass { g.border } else { t.border }),
                                width: 1.0,
                                radius: if glass { 6.0.into() } else { 0.0.into() },
                            },
                            ..Default::default()
                        })
                        .into()
                })
                .collect::<Vec<Element<'_, Message>>>())
            .spacing(4);
            let active_indicator: Element<'_, Message> = if selected {
                iced::widget::text("Active")
                    .size(10.0)
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(if glass { g.accent } else { t.border_bright }))
                    .into()
            } else {
                iced::widget::text(format!("{}px base", preset.font_size))
                    .size(10.0)
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(if glass { g.text_muted } else { t.text_dim }))
                    .into()
            };
            let body = column![
                row![
                    iced::widget::text(preset.name)
                        .size(t.xs())
                        .font(ui_weight(app.settings.ui_mode, iced::font::Weight::Semibold))
                        .color(c(if glass { g.text } else { t.text_bright })),
                    space().width(Fill),
                    active_indicator,
                ]
                .align_y(Alignment::Center)
                .width(Fill),
                iced::widget::text(preset.description)
                    .size(10.0)
                    .font(ui_regular(app.settings.ui_mode))
                    .color(c(if glass { g.text_muted } else { t.text_muted })),
                swatches,
            ]
            .spacing(4)
            .width(Fill);
            let theme_id = format!("theme-card-{}", format!("{:?}", theme).to_lowercase());
            cells.push(anim_button(
                app,
                &theme_id,
                AnimButtonKind::Card,
                selected,
                true,
                t.s(0.75).into(),
                Fill,
                Length::Shrink,
                if glass { 16.0 } else { 0.0 },
                Some(Message::SetTheme(*theme)),
                move |_look| body.into(),
            ));
        }
        while cells.len() < 3 {
            cells.push(space().width(Fill).into());
        }
        rows.push(row(cells).spacing(t.s(0.75)).width(Fill).into());
    }
    column(rows).spacing(t.s(0.75)).width(Fill).into()
}

fn equalizer_section(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let enabled = app.settings.equalizer_enabled;
    let preset_name = app.settings.selected_preset_name();

    let header_control: Element<'_, Message> = if glass {
        row![
            anim_toggle_switch(app, "toggle-equalizer", enabled, Message::SetEqualizerEnabled(!enabled)),
            iced::widget::text("Enable real-time equalizer")
                .size(t.xs())
                .font(ui_regular(app.settings.ui_mode))
                .color(c(g.text)),
            space().width(Fill),
            iced::widget::text(format!(
                "{} · Active profile: {}",
                if enabled { "DSP enabled" } else { "Bypassed" },
                preset_name
            ))
            .size(11.0)
            .font(ui_regular(app.settings.ui_mode))
            .color(c(g.text_muted)),
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center)
        .width(Fill)
        .into()
    } else {
        row![
            anim_toggle_switch(app, "toggle-equalizer", enabled, Message::SetEqualizerEnabled(!enabled)),
            iced::widget::text("Enable real-time equalizer")
                .size(11.0)
                .font(ui_regular(app.settings.ui_mode))
                .color(c(t.text_bright)),
            space().width(Fill),
            iced::widget::text(format!(
                "{} · Active profile: {}",
                if enabled { "DSP enabled" } else { "Bypassed" },
                preset_name
            ))
            .size(10.0)
            .font(ui_regular(app.settings.ui_mode))
            .color(c(t.text_dim)),
        ]
        .spacing(t.s(0.5))
        .align_y(Alignment::Center)
        .width(Fill)
        .into()
    };

    let mut preset_children: Vec<Element<'_, Message>> = Vec::new();
    for (id, name, _) in EQUALIZER_PRESETS {
        let selected = app.settings.equalizer_preset == id;
        preset_children.push(option_button(
            app,
            &format!("eq-preset-{id}"),
            name,
            selected,
            Message::SetEqualizerPreset(id.to_string()),
        ));
    }
    let preset_rows = chunk_rows(preset_children, 4, t.s(0.375), false);
    let reset = small_button(
        app,
        "settings-eq-reset",
        if glass { "Reset to Flat" } else { "[ RESET TO FLAT ]" },
        Message::ResetEqualizer,
        false,
    );
    let open_modal = small_button(
        app,
        "settings-eq-open",
        if glass { "Open Equalizer Modal" } else { "[ OPEN EQUALIZER MODAL ]" },
        Message::OpenEqualizer,
        false,
    );

    let mut band_rows: Vec<Element<'_, Message>> = Vec::new();
    for row_idx in 0..5 {
        let mut cells: Vec<Element<'_, Message>> = Vec::new();
        for col in 0..2 {
            let band = row_idx + col * 5;
            let (label, _freq) = EQUALIZER_BANDS[band];
            let gain = app.settings.equalizer_gains.get(band).copied().unwrap_or(0.0);
            let value_text = format!("{}{:.1} dB", if gain > 0.0 { "+" } else { "" }, gain);
            let slider = slider(-12.0..=12.0, gain, move |v| Message::SetEqualizerGain(band, v))
                .step(0.5_f32)
                .style(slider_style(t, mode))
                .width(Fill);
            let cell = row![
                container(
                    iced::widget::text(label)
                        .size(11.0)
                        .font(ui_regular(app.settings.ui_mode))
                        .color(c(if glass { g.text_muted } else { t.text_muted }))
                )
                .width(Length::Fixed(t.s(4.5))),
                slider,
                container(
                    iced::widget::text(value_text)
                        .size(11.0)
                        .font(ui_regular(app.settings.ui_mode))
                        .color(c(if glass { g.text } else { t.text_bright }))
                )
                .width(Length::Fixed(t.s(4.5)))
                .align_x(Alignment::End),
            ]
            .spacing(t.s(0.5))
            .align_y(Alignment::Center)
            .width(Fill);
            cells.push(cell.into());
        }
        band_rows.push(row(cells).spacing(t.s(1.25)).width(Fill).into());
    }

    let body = column![
        header_control,
        iced::widget::text(
            "Presets immediately update the native 10-band DSP. Moving any band switches the active profile to Custom."
        )
        .size(10.0)
        .font(ui_regular(app.settings.ui_mode))
        .color(c(if glass { g.text_muted } else { t.text_muted })),
        divider(app),
        column(preset_rows).spacing(t.s(0.375)).width(Fill),
        row![reset, open_modal].spacing(t.s(0.5)),
        column(band_rows).spacing(t.s(0.75)).width(Fill),
    ]
    .spacing(t.s(0.75))
    .width(Fill);

    section_shell(app, "Equalizer", Some("10-band DSP".to_string()), body.into())
}

#[allow(dead_code)]
fn _accent_to_rgba(value: &str) -> crate::theme::Rgba {
    if is_hex_color(value) {
        crate::theme::hex(value)
    } else {
        crate::theme::hex("#22c55e")
    }
}
