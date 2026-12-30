use iced::widget::{column, container, row, scrollable, space, text_input};
use iced::{Alignment, Background, Border, Color, Element, Fill, Length, Shadow, Vector};

use crate::icons;
use crate::plugins::{self, PluginPlatform};
use crate::settings::DEFAULT_DISCORD_APP_ID;
use crate::state::{App, MarketplaceTab, Message};
use crate::theme::{ThemeId, UiMode};
use crate::ui::common::{
    c, icon, input_style, panel_style, scroll_style, txt, ui_regular, ui_weight,
};
use crate::ui::widgets::{anim_button, anim_pill_button, anim_toggle_switch, AnimButtonKind};

fn plugin_icon(entry: &str) -> &'static [u8] {
    match entry {
        "builtin:yt-dlp" => icons::DOWNLOAD,
        "builtin:discord" => icons::GLOBE,
        "builtin:lyrics-overlay" => icons::MIC,
        "builtin:equalizer" => icons::AUDIO_LINES,
        _ => icons::STORE,
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let bright = if glass { g.text_bright } else { t.text_bright };
    let muted = if glass { g.text_muted } else { t.text_muted };
    let accent = if glass { g.accent } else { t.border_bright };

    let tab = |id: &'static str, label: String, selected: bool, msg: Message| -> Element<'_, Message> {
        anim_pill_button(
            app,
            id,
            label,
            AnimButtonKind::Segment,
            selected,
            true,
            Some(msg),
        )
    };

    let desktop_plugins = plugins::for_platform(PluginPlatform::Desktop);
    let enabled_count = desktop_plugins
        .iter()
        .filter(|plugin| app.manifest_plugin_enabled(plugin))
        .count();

    let header = container(
        column![
            row![
                column![
                    txt("Marketplace", 18.0, bright, ui_weight(mode, iced::font::Weight::Bold)),
                    txt(
                        "Themes, verified plugins, community manifests, and configuration for bundled modules.",
                        12.0,
                        muted,
                        ui_regular(mode),
                    ),
                ]
                .spacing(4)
                .width(Fill),
                txt(
                    format!("{enabled_count} of {} enabled", desktop_plugins.len()),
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
                        "marketplace-tab-plugins",
                        if glass { "Plugins".to_string() } else { "[ PLUGINS ]".to_string() },
                        app.marketplace_tab == MarketplaceTab::Plugins,
                        Message::MarketplaceTabChanged(MarketplaceTab::Plugins),
                    ),
                    tab(
                        "marketplace-tab-themes",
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
        for plugin in &desktop_plugins {
            let enabled = app.manifest_plugin_enabled(plugin);
            let toggle: Element<'_, Message> = anim_toggle_switch(
                app,
                &format!("marketplace-toggle-{}", plugin.id),
                enabled,
                Message::ToggleManifestPlugin(plugin.id.clone()),
            );
            let mut meta_pills: Vec<Element<'_, Message>> = plugin
                .capabilities
                .iter()
                .map(|cap| {
                    container(txt(cap.clone(), 10.0, muted, ui_regular(mode)))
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
            let platform_label = if plugin.desktop_only() {
                "Desktop only".to_string()
            } else {
                plugin
                    .platforms
                    .iter()
                    .map(|platform| platform.label())
                    .collect::<Vec<_>>()
                    .join(" + ")
            };
            meta_pills.push(
                container(txt(
                    format!("{platform_label} · {}", if enabled { "Enabled" } else { "Disabled" }),
                    10.0,
                    if enabled { accent } else { muted },
                    ui_regular(mode),
                ))
                .padding(if glass { [2, 7] } else { [1, 5] })
                .style(move |_| container::Style {
                    text_color: Some(c(if enabled { accent } else if glass { g.text_muted } else { t.text_dim })),
                    background: Some(Background::Color(c(if enabled && glass { g.accent_soft } else if glass { g.row } else { t.input }))),
                    border: Border {
                        color: c(if enabled { accent } else if glass { g.border } else { t.border }),
                        width: 1.0,
                        radius: if glass { 999.0.into() } else { 0.0.into() },
                    },
                    ..Default::default()
                })
                .into(),
            );

            let mut actions: Vec<Element<'_, Message>> = vec![toggle];
            match plugin.entry.as_str() {
                "builtin:equalizer" => {
                    actions.push(anim_pill_button(
                        app,
                        "marketplace-equalizer-settings",
                        if glass { "Settings" } else { "[ SETTINGS ]" },
                        AnimButtonKind::Subtle,
                        false,
                        true,
                        Some(Message::OpenEqualizer),
                    ));
                }
                _ => {}
            }

            let mut details: Vec<Element<'_, Message>> = vec![
                row![
                    txt(plugin.name.clone(), 14.0, bright, ui_weight(mode, iced::font::Weight::Semibold)),
                    txt(format!("v{}", plugin.version), 10.0, muted, ui_regular(mode)),
                    txt(format!("by {}", plugin.author), 10.0, muted, ui_regular(mode)),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
                txt(plugin.description.clone(), 12.0, muted, ui_regular(mode)),
                row(meta_pills).spacing(6).align_y(Alignment::Center).wrap().into(),
            ];

            if plugin.entry == "builtin:yt-dlp" {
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
                let deps_row = row![
                    iced::widget::text(status_line)
                        .size(11.0)
                        .font(ui_regular(mode))
                        .color(c(if glass { g.text_muted } else { t.text_dim })),
                    space().width(Fill),
                    anim_pill_button(
                        app,
                        "marketplace-ytdlp-recheck",
                        if glass { "Re-check" } else { "[ RE-CHECK ]" },
                        AnimButtonKind::Pill,
                        false,
                        true,
                        Some(Message::RefreshYtdlpStatus),
                    ),
                    anim_pill_button(
                        app,
                        "marketplace-ytdlp-install",
                        if glass { "Install dependencies" } else { "[ INSTALL DEPENDENCIES ]" },
                        AnimButtonKind::Primary,
                        false,
                        true,
                        Some(Message::OpenInstaller),
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Fill);
                details.push(
                    container(deps_row)
                        .padding(if glass { [8, 10] } else { [6, 8] })
                        .width(Fill)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(c(if glass { g.row } else { t.input }))),
                            border: Border {
                                color: c(if glass { g.border } else { t.border }),
                                width: 1.0,
                                radius: if glass { 12.0.into() } else { 0.0.into() },
                            },
                            ..Default::default()
                        })
                        .into(),
                );
            } else if plugin.entry == "builtin:discord" {
                let discord_enabled = app.settings.discord_enabled;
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
                let app_id_input = text_input(DEFAULT_DISCORD_APP_ID, &app.settings.discord_custom_app_id)
                    .id("aurora-discord-app-id")
                    .on_input(Message::SetDiscordCustomAppId)
                    .padding(iced::Padding { top: 8.0, right: 12.0, bottom: 8.0, left: 12.0 })
                    .size(t.xs())
                    .font(ui_regular(mode))
                    .width(Fill)
                    .style(input_style(t, mode, glass, !glass));
                details.push(
                    container(
                        column![
                            iced::widget::text("Discord Rich Presence")
                                .size(t.xs())
                                .font(ui_weight(mode, iced::font::Weight::Semibold))
                                .color(c(if glass { g.text } else { t.text_bright })),
                            iced::widget::text(
                                "Show the current track, artist, live progress, and action buttons on your Discord profile."
                            )
                            .size(t.xs())
                            .font(ui_regular(mode))
                            .color(c(if glass { g.text_muted } else { t.text_muted })),
                            iced::widget::text("Application ID")
                                .size(t.xs())
                                .font(ui_regular(mode))
                                .color(c(if glass { g.text_muted } else { t.text_muted })),
                            app_id_input,
                            row![
                                iced::widget::text(discord_status_line)
                                    .size(11.0)
                                    .font(ui_regular(mode))
                                    .color(c(if glass { g.text_muted } else { t.text_dim })),
                                space().width(Fill),
                                iced::widget::text(discord_status_label)
                                    .size(10.0)
                                    .font(ui_regular(mode))
                                    .color(c(accent)),
                                anim_pill_button(
                                    app,
                                    "marketplace-discord-recheck",
                                    if glass { "Re-check" } else { "[ RE-CHECK ]" },
                                    AnimButtonKind::Pill,
                                    false,
                                    true,
                                    Some(Message::DiscordProbe),
                                ),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center)
                            .width(Fill),
                        ]
                        .spacing(t.s(0.75))
                        .width(Fill),
                    )
                    .padding(t.s(0.75))
                    .width(Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(c(if glass { g.row.with_alpha(0.55) } else { t.input }))),
                        border: Border {
                            color: c(if glass { g.border } else { t.border }),
                            width: 1.0,
                            radius: if glass { 14.0.into() } else { 0.0.into() },
                        },
                        ..Default::default()
                    })
                    .into(),
                );
            } else if plugin.plugin_type == plugins::PluginType::Declarative {
                if !plugin.settings.is_empty() {
                    let labels = plugin
                        .settings
                        .iter()
                        .map(|setting| setting.label.clone())
                        .collect::<Vec<_>>()
                        .join(" · ");
                    details.push(
                        txt(format!("Declared settings: {labels}"), 11.0, muted, ui_regular(mode)),
                    );
                }
                details.push(txt(
                    "Manifest-only community plugin. Enable state is stored locally; native behaviour requires an audited built-in entry.",
                    10.5,
                    if glass { g.text_dim } else { t.text_dim },
                    ui_regular(mode),
                ));
            }

            let body = row![
                container(icon(plugin_icon(&plugin.entry), 18.0, c(accent)))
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
                column(details).spacing(6).width(Fill),
                column(actions).spacing(8).align_x(Alignment::End),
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
        let join_btn = anim_pill_button(
            app,
            "marketplace-jam-join",
            if glass { "Join" } else { "[ JOIN ]" },
            AnimButtonKind::Subtle,
            false,
            true,
            Some(Message::JamJoin),
        );
        let create_or_leave = if app.jam_joined {
            anim_pill_button(
                app,
                "marketplace-jam-leave",
                if glass { "Leave Jam" } else { "[ LEAVE JAM ]" },
                AnimButtonKind::Danger,
                false,
                true,
                Some(Message::JamLeave),
            )
        } else {
            anim_pill_button(
                app,
                "marketplace-jam-create",
                if glass { "Create Jam Session" } else { "[ CREATE JAM SESSION ]" },
                AnimButtonKind::Primary,
                false,
                true,
                Some(Message::JamCreate),
            )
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
                        anim_pill_button(
                            app,
                            "marketplace-submit-discord",
                            if glass { "Submit on Discord" } else { "[ SUBMIT ON DISCORD ]" },
                            AnimButtonKind::Subtle,
                            false,
                            true,
                            Some(Message::OpenExternal("https://discord.gg/GTDb58kMGK".to_string())),
                        ),
                    ]
                    .align_y(Alignment::Center)
                    .width(Fill),
                    txt(
                        "Community members submit plugins on Discord for manual review. Approved plugins are added under plugins/<id>/plugin.json in the repository, then embedded automatically on the next desktop + Android rebuild. Declarative manifests are portable metadata/settings; native code must be audited and registered as a built-in entry. React/HTML/JS iframe plugins from the old WebView build are not executed in the native renderer.",
                        12.0,
                        muted,
                        ui_regular(mode),
                    ),
                    txt(
                        format!(
                            "Registered this build: {} plugins · see plugins/README.md for the schema and submission checklist",
                            plugins::all().len()
                        ),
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
            let theme_id = format!("theme-card-{}", format!("{:?}", id).to_lowercase());
            cards.push(anim_button(
                app,
                &theme_id,
                AnimButtonKind::Card,
                selected,
                true,
                14.0.into(),
                Fill,
                Length::Shrink,
                if glass { 18.0 } else { 0.0 },
                Some(Message::SetTheme(id)),
                move |_look| card_body.into(),
            ));
        }
        let cards = crate::ui::common::chunk_rows(cards, 3, 12.0, false);
        content.push(column(cards).spacing(12).width(Fill).into());
        content.push(
            container(
                column![
                    txt("Custom CSS Editor", 14.0, bright, ui_weight(mode, iced::font::Weight::Semibold)),
                    txt(
                        "The legacy WebView CSS editor targeted the WebKit DOM. Aurora's native iced renderer draws every widget itself, so arbitrary custom CSS cannot be applied. Existing custom CSS text is preserved in the preferences schema, and theme presets above switch the full native token palette live.",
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
    .id(iced::widget::Id::new("aurora-marketplace-scroll"))
    .width(Fill)
    .height(Fill)
    .style(scroll_style(t, mode))
    .into()
}
