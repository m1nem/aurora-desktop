use iced::widget::{button, column, container, pick_list, row, scrollable, space, stack};
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Length, Shadow, Theme,
};
use serde_json::Value;

use crate::icons;
use crate::state::{App, Message};
use crate::theme::UiMode;
use crate::ui::common::{
    c, frosted_surface, icon, panel_style, regular, scroll_style, txt, ui_regular, ui_weight,
};
use crate::ui::widgets::{
    anim_button, anim_icon_button, anim_pill_button, AnimButtonKind,
};

fn source_label(source: Option<&str>) -> &'static str {
    match source {
        Some("env") => "Environment",
        Some("managed") => "Managed",
        Some("path") => "System PATH",
        Some("winget") => "WinGet",
        Some("homebrew") => "Homebrew",
        Some("system") => "System",
        Some("python-module") => "Python module",
        Some(_) => "Detected",
        None => "Missing",
    }
}

fn os_label(os: Option<&str>) -> &'static str {
    match os {
        Some("windows") => "Windows",
        Some("macos") => "macOS",
        Some("linux") => "Linux",
        Some(_) => "Unknown OS",
        None => "Unknown OS",
    }
}

fn method<'a>(plan: Option<&'a Value>, id: &str) -> Option<&'a Value> {
    plan?.get("methods")?.as_array()?.iter().find(|item| {
        item.get("id").and_then(Value::as_str) == Some(id)
    })
}

fn str_field<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn commands(method: &Value) -> Vec<String> {
    method
        .get("commands")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let inst = &app.installer;

    let backdrop = button(space())
        .width(Fill)
        .height(Fill)
        .on_press_maybe(if inst.busy { None } else { Some(Message::CloseInstaller) })
        .style(move |_, _| button::Style {
            background: Some(Background::Color(c(if glass {
                g.scrim
            } else {
                t.bg.mix(crate::theme::Rgba::rgb(0, 0, 0), 0.55).with_alpha(0.58)
            }))),
            text_color: Color::TRANSPARENT,
            border: Border::default(),
            shadow: Shadow::default(),
            snap: true,
        });

    let close_btn: Element<'_, Message> = if glass {
        anim_icon_button(
            app,
            "installer-close",
            icons::X,
            16.0,
            32.0,
            AnimButtonKind::Pill,
            false,
            !inst.busy,
            if inst.busy { None } else { Some(Message::CloseInstaller) },
        )
    } else {
        anim_pill_button(
            app,
            "installer-close",
            "[ CLOSE ]",
            AnimButtonKind::Subtle,
            false,
            !inst.busy,
            if inst.busy { None } else { Some(Message::CloseInstaller) },
        )
    };

    let eyebrow = txt(
        if glass {
            "YouTube Downloader · Dependencies"
        } else {
            "AuroraMP / Marketplace / Plugins / yt-dlp"
        },
        if glass { 11.0 } else { 10.0 },
        if glass { g.text_muted } else { t.text_dim },
        ui_regular(mode),
    );
    let title = row![
        icon(
            icons::PACKAGE,
            16.0,
            c(if glass { g.text } else { t.text_bright })
        ),
        txt(
            "Install Dependencies",
            if glass { 16.0 } else { 14.0 },
            if glass { g.text } else { t.text_bright },
            ui_weight(mode, iced::font::Weight::Semibold),
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    let header = container(
        row![
            column![eyebrow, title].spacing(3).width(Fill),
            close_btn,
        ]
        .align_y(Alignment::Start)
        .width(Fill),
    )
    .padding(if glass { [16, 24] } else { [12, 16] })
    .width(Fill)
    .style(move |_| container::Style {
        text_color: Some(c(if glass { g.text } else { t.text })),
        border: Border {
            color: c(if glass { crate::theme::Rgba::rgba(0, 0, 0, 0.0) } else { t.border }),
            width: if glass { 0.0 } else { 1.0 },
            radius: 0.0.into(),
        },
        ..Default::default()
    });

    let mut body: Vec<Element<'_, Message>> = Vec::new();

    let ytdlp_ready = inst.status.as_ref().map(|s| s.available).unwrap_or(false);
    let ffmpeg_ready = inst
        .status
        .as_ref()
        .map(|s| s.ffmpeg_available)
        .unwrap_or(false);
    let os = inst.plan.as_ref().and_then(|plan| str_field(plan, "os"));
    let arch = inst
        .plan
        .as_ref()
        .and_then(|plan| str_field(plan, "arch"))
        .unwrap_or("…");
    let recommended_id = inst
        .plan
        .as_ref()
        .and_then(|plan| str_field(plan, "recommended"))
        .unwrap_or("managed");
    let recommended_label = inst
        .plan
        .as_ref()
        .and_then(|plan| method(Some(plan), recommended_id))
        .and_then(|item| str_field(item, "label"))
        .unwrap_or(recommended_id);

    let pill = |label: String, color: crate::theme::Rgba, bg_state: Option<bool>| -> Element<'static, Message> {
        container(txt(label, 10.0, color, ui_regular(mode)))
            .padding(if glass { [4, 10] } else { [3, 8] })
            .style(move |_| container::Style {
                text_color: Some(c(color)),
                background: if glass && bg_state.is_some() {
                    Some(Background::Color(c(crate::theme::Rgba::rgba(
                        16,
                        185,
                        129,
                        if bg_state.unwrap_or(false) { 0.15 } else { 0.15 },
                    ))))
                } else {
                    None
                },
                border: Border {
                    color: c(if glass {
                        crate::theme::Rgba::rgba(0, 0, 0, 0.0)
                    } else if bg_state.is_some() {
                        color.with_alpha(0.5)
                    } else {
                        t.border
                    }),
                    width: if glass && bg_state.is_some() { 0.0 } else { 1.0 },
                    radius: if glass { 999.0.into() } else { 0.0.into() },
                },
                ..Default::default()
            })
            .into()
    };

    let mut pills: Vec<Element<'_, Message>> = Vec::new();
    pills.push(
        container(txt(
            format!("{} · {}", os_label(os), arch),
            if glass { 11.0 } else { 10.0 },
            if glass { g.text_muted } else { t.text_muted },
            ui_regular(mode),
        ))
        .padding(if glass { [4, 10] } else { [3, 8] })
        .style(move |_| container::Style {
            text_color: Some(c(if glass { g.text_muted } else { t.text_muted })),
            background: if glass { Some(Background::Color(c(g.row))) } else { None },
            border: Border {
                color: c(if glass { g.border } else { t.border }),
                width: 1.0,
                radius: if glass { 999.0.into() } else { 0.0.into() },
            },
            ..Default::default()
        })
        .into(),
    );
    if inst.plan.is_some() {
        let rec_color = if glass { g.accent } else { t.border_bright };
        pills.push(
            container(txt(
                format!("Recommended: {recommended_label}"),
                if glass { 11.0 } else { 10.0 },
                rec_color,
                ui_regular(mode),
            ))
            .padding(if glass { [4, 10] } else { [3, 8] })
            .style(move |_| container::Style {
                text_color: Some(c(rec_color)),
                background: if glass { Some(Background::Color(c(g.row))) } else { None },
                border: Border {
                    color: c(if glass { g.border } else { t.border_bright }),
                    width: 1.0,
                    radius: if glass { 999.0.into() } else { 0.0.into() },
                },
                ..Default::default()
            })
            .into(),
        );
    }
    let good = if glass { g.accent } else { crate::theme::hex("#6ee7b7") };
    let bad = if glass { crate::theme::hex("#fca5a5") } else { crate::theme::hex("#f87171") };
    let yt_text = match (&inst.status, ytdlp_ready) {
        (Some(status), true) => format!(
            "yt-dlp: {}{}",
            source_label(status.source.as_deref()),
            status
                .version
                .as_ref()
                .map(|v| format!(" · {v}"))
                .unwrap_or_default()
        ),
        _ => "yt-dlp: Missing".to_string(),
    };
    let ff_text = match (&inst.status, ffmpeg_ready) {
        (Some(status), true) => format!(
            "ffmpeg: {}{}",
            source_label(status.ffmpeg_source.as_deref()),
            status
                .ffmpeg_version
                .as_ref()
                .map(|v| format!(" · {v}"))
                .unwrap_or_default()
        ),
        _ => "ffmpeg: Missing".to_string(),
    };
    pills.push(pill(yt_text, if ytdlp_ready { good } else { bad }, Some(ytdlp_ready)));
    pills.push(pill(ff_text, if ffmpeg_ready { good } else { bad }, Some(ffmpeg_ready)));
    body.push(
        row(pills)
            .spacing(8)
            .align_y(Alignment::Center)
            .wrap()
            .into(),
    );
    if inst.plan.as_ref().and_then(|plan| plan.get("flatpak")).and_then(Value::as_bool).unwrap_or(false) {
        body.push(txt(
            "Running inside Flatpak: system package managers are hidden; dependencies install into Aurora's writable app data bin folder (Managed app-local).",
            11.0,
            if glass { g.accent } else { t.border_bright },
            ui_regular(mode),
        ));
    }

    if inst.loading && inst.plan.is_none() {
        body.push(
            column![
                container(space())
                    .width(Length::Fixed(280.0))
                    .height(Length::Fixed(14.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(c(if glass { g.row } else { t.panel }))),
                        border: Border { radius: 8.0.into(), ..Default::default() },
                        ..Default::default()
                    }),
                container(space())
                    .width(Length::Fixed(200.0))
                    .height(Length::Fixed(14.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(c(if glass { g.row } else { t.panel }))),
                        border: Border { radius: 8.0.into(), ..Default::default() },
                        ..Default::default()
                    }),
            ]
            .spacing(8)
            .into(),
        );
    }

    if let Some(plan) = inst.plan.as_ref() {
        let method_items: Vec<&Value> = plan
            .get("methods")
            .and_then(Value::as_array)
            .map(|list| list.iter().collect())
            .unwrap_or_default();
        let mut label_to_id = std::collections::HashMap::new();
        let mut options: Vec<String> = Vec::new();
        let mut selected_label: Option<String> = None;
        for item in &method_items {
            let id = str_field(item, "id").unwrap_or("");
            let label = str_field(item, "label").unwrap_or(id);
            let recommended = item
                .get("recommended")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let available = item
                .get("available")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let text = format!(
                "{label}{}{}",
                if recommended { " (Recommended)" } else { "" },
                if !available && id != "pip" { " (Unavailable)" } else { "" }
            );
            label_to_id.insert(text.clone(), id.to_string());
            if id == inst.method {
                selected_label = Some(text.clone());
            }
            options.push(text);
        }
        let pick = pick_list(options, selected_label, move |value: String| {
            let matched = label_to_id
                .get(&value)
                .cloned()
                .unwrap_or_else(|| "managed".to_string());
            Message::InstallerMethodChanged(matched)
        })
        .padding(if glass {
            iced::Padding { top: 10.0, right: 16.0, bottom: 10.0, left: 16.0 }
        } else {
            iced::Padding { top: 8.0, right: 12.0, bottom: 8.0, left: 12.0 }
        })
        .text_size(if glass { 13.0 } else { 12.0 })
        .font(ui_regular(mode))
        .style(move |_: &Theme, _status| pick_list::Style {
            text_color: c(if glass { g.text_bright } else { t.text_bright }),
            placeholder_color: c(t.text_muted),
            handle_color: c(t.text_muted),
            background: Background::Color(c(if glass { g.input } else { t.input })),
            border: Border {
                color: c(if glass { g.border } else { t.border }),
                width: 1.0,
                radius: if glass { 999.0.into() } else { 0.0.into() },
            },
        });
        body.push(
            column![
                txt(
                    if glass { "Installation method" } else { "INSTALLATION METHOD" },
                    if glass { 11.0 } else { 10.0 },
                    if glass { g.text_muted } else { t.text_dim },
                    ui_regular(mode),
                ),
                pick,
            ]
            .spacing(6)
            .width(Fill)
            .into(),
        );

        let selected = method(Some(plan), &inst.method).or_else(|| method_items.first().copied());
        if let Some(selected) = selected {
            let description = str_field(selected, "description").unwrap_or("");
            let installs: Vec<String> = selected
                .get("installs")
                .and_then(Value::as_array)
                .map(|list| {
                    list.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let bin_dir = str_field(plan, "binDir").unwrap_or("");
            let cmds = commands(selected);
            let mut info_children: Vec<Element<'_, Message>> = Vec::new();
            info_children.push(txt(
                description,
                if glass { 12.0 } else { 11.0 },
                if glass { g.text_muted } else { t.text_muted },
                ui_regular(mode),
            ));
            let mut install_pills: Vec<Element<'_, Message>> = Vec::new();
            for item in installs {
                install_pills.push(
                    container(txt(
                        item,
                        if glass { 10.0 } else { 10.0 },
                        if glass { g.text } else { t.text },
                        ui_regular(mode),
                    ))
                    .padding(if glass { [2, 8] } else { [2, 6] })
                    .style(move |_| container::Style {
                        text_color: Some(c(if glass { g.text } else { t.text })),
                        background: if glass { Some(Background::Color(c(g.row))) } else { None },
                        border: Border {
                            color: c(if glass { g.border } else { t.border }),
                            width: 1.0,
                            radius: if glass { 999.0.into() } else { 0.0.into() },
                        },
                        ..Default::default()
                    })
                    .into(),
                );
            }
            install_pills.push(txt(
                format!("Destination: {bin_dir}"),
                10.0,
                if glass { g.text_dim } else { t.text_dim },
                ui_regular(mode),
            ));
            info_children.push(
                row(install_pills)
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .wrap()
                    .into(),
            );
            info_children.push(txt(
                if glass { "Will run" } else { "COMMANDS:" },
                10.0,
                if glass { g.text_dim } else { t.text_dim },
                ui_regular(mode),
            ));
            for command in cmds {
                info_children.push(
                    container(txt(
                        command,
                        10.0,
                        if glass { t.border_bright } else { t.border_bright },
                        if glass { ui_regular(mode) } else { regular() },
                    ))
                    .width(Fill)
                    .padding([4, 8])
                    .style(move |_| container::Style {
                        text_color: Some(c(t.border_bright)),
                        background: Some(Background::Color(c(t.input))),
                        border: Border {
                            color: c(if glass { g.border } else { t.border }),
                            width: 1.0,
                            radius: if glass { 8.0.into() } else { 2.0.into() },
                        },
                        ..Default::default()
                    })
                    .into(),
                );
            }
            let info_box = container(column(info_children).spacing(8).width(Fill))
                .width(Fill)
                .padding(if glass { 12.0 } else { 12.0 })
                .style(move |_| container::Style {
                    text_color: Some(c(if glass { g.text_muted } else { t.text_muted })),
                    background: Some(Background::Color(c(if glass {
                        g.surface_solid.mix(g.accent, 0.14)
                    } else {
                        t.input
                    }))),
                    border: Border {
                        color: c(if glass { g.border } else { t.border }),
                        width: 1.0,
                        radius: if glass { 14.0.into() } else { 0.0.into() },
                    },
                    ..Default::default()
                });
            body.push(info_box.into());
        }

        if let Some(error) = &inst.error {
            let error_color = if glass {
                crate::theme::hex("#fecaca")
            } else {
                crate::theme::hex("#fca5a5")
            };
            let mut error_children: Vec<Element<'_, Message>> = vec![
                row![
                    icon(icons::TRIANGLE_ALERT, 14.0, c(error_color)),
                    txt(
                        error.clone(),
                        if glass { 11.0 } else { 11.0 },
                        error_color,
                        ui_regular(mode),
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Start)
                .into(),
            ];
            let cmds = method(Some(plan), &inst.method)
                .map(commands)
                .unwrap_or_default();
            if !cmds.is_empty() {
                let label = if glass {
                    if inst.copied { "Copied" } else { "Copy manual commands" }
                } else if inst.copied {
                    "[ COPIED ]"
                } else {
                    "[ COPY MANUAL COMMANDS ]"
                };
                let copy_icon = if inst.copied { icons::CHECK } else { icons::COPY };
                let copy_btn: Element<'_, Message> = anim_button(
                    app,
                    "installer-copy-commands",
                    if glass { AnimButtonKind::Pill } else { AnimButtonKind::Subtle },
                    false,
                    true,
                    if glass {
                        iced::Padding { top: 6.0, right: 12.0, bottom: 6.0, left: 12.0 }
                    } else {
                        iced::Padding { top: 4.0, right: 8.0, bottom: 4.0, left: 8.0 }
                    },
                    Length::Shrink,
                    Length::Shrink,
                    if glass { 999.0 } else { 0.0 },
                    Some(Message::InstallerCopyCommands),
                    move |look| {
                        row![
                            icon(copy_icon, 12.0, c(look.fg)),
                            txt(
                                label,
                                if glass { 11.0 } else { 10.0 },
                                look.fg,
                                ui_regular(mode),
                            ),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center)
                        .into()
                    },
                );
                error_children.push(copy_btn.into());
            }
            body.push(
                container(column(error_children).spacing(8).width(Fill))
                    .padding(12)
                    .width(Fill)
                    .style(move |_| container::Style {
                        text_color: Some(c(error_color)),
                        background: Some(Background::Color(c(if glass {
                            g.surface_solid.mix(crate::theme::hex("#ef4444"), 0.14)
                        } else {
                            crate::theme::Rgba::rgba(239, 68, 68, 0.10)
                        }))),
                        border: Border {
                            color: c(crate::theme::Rgba::rgba(239, 68, 68, 0.40)),
                            width: 1.0,
                            radius: 12.0.into(),
                        },
                        ..Default::default()
                    })
                    .into(),
            );
        }

        let mut log_children: Vec<Element<'_, Message>> = vec![row![
            txt(
                if glass { "Progress log" } else { "PROGRESS LOG" },
                if glass { 11.0 } else { 10.0 },
                if glass { g.text_muted } else { t.text_dim },
                ui_regular(mode),
            ),
            space().width(Fill),
            if inst.logs.is_empty() {
                Element::from(space().width(0))
            } else {
                anim_pill_button(
                    app,
                    "installer-clear-logs",
                    if glass { "Clear" } else { "[ CLEAR ]" },
                    AnimButtonKind::Ghost,
                    false,
                    true,
                    Some(Message::InstallerClearLogs),
                ).into()
            },
        ]
        .align_y(Alignment::Center)
        .width(Fill)
        .into()];
        let log_text = if !inst.logs.is_empty() {
            inst.logs.join("\n")
        } else if glass {
            "Installation output will appear here.".to_string()
        } else {
            "[ READY ] Select a method and run Install Dependencies.".to_string()
        };
        log_children.push(
            container(
                scrollable(
                    container(txt(
                        log_text,
                        if glass { 10.0 } else { 10.0 },
                        if glass { g.text_muted } else { t.text_muted },
                        if glass { ui_regular(mode) } else { regular() },
                    ))
                    .width(Fill)
                    .padding(12),
                )
                .height(Length::Fixed(150.0))
                .width(Fill)
                .style(scroll_style(t, mode)),
            )
            .width(Fill)
            .height(Length::Fixed(160.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(c(t.input))),
                border: Border {
                    color: c(if glass { g.border } else { t.border }),
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..Default::default()
            })
            .into(),
        );
        body.push(column(log_children).spacing(6).width(Fill).into());
    } else if let Some(error) = &inst.error {
        body.push(
            container(txt(
                error.clone(),
                11.0,
                crate::theme::hex("#fca5a5"),
                ui_regular(mode),
            ))
            .padding(12)
            .width(Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(c(crate::theme::Rgba::rgba(239, 68, 68, 0.10)))),
                border: Border {
                    color: c(crate::theme::Rgba::rgba(239, 68, 68, 0.40)),
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..Default::default()
            })
            .into(),
        );
    }

    let body_container = container(
        scrollable(column(body).spacing(16).width(Fill))
            .height(Fill)
            .width(Fill)
            .style(scroll_style(t, mode)),
    )
    .width(Fill)
    .height(Length::Fixed((app.window_size.height - 274.0).clamp(360.0, 590.0)))
    .padding(if glass { [20, 24] } else { [16, 16] });

    let recheck: Element<'_, Message> = anim_button(
        app,
        "installer-recheck",
        if glass { AnimButtonKind::Pill } else { AnimButtonKind::Subtle },
        false,
        !(inst.loading || inst.busy),
        if glass {
            iced::Padding { top: 8.0, right: 14.0, bottom: 8.0, left: 14.0 }
        } else {
            iced::Padding { top: 6.0, right: 12.0, bottom: 6.0, left: 12.0 }
        },
        Length::Shrink,
        Length::Shrink,
        if glass { 999.0 } else { 0.0 },
        if inst.loading || inst.busy {
            None
        } else {
            Some(Message::InstallerRefresh)
        },
        move |look| {
            row![
                icon(icons::REFRESH_CW, if glass { 14.0 } else { 12.0 }, c(look.fg)),
                txt(
                    if glass { "Re-check" } else { "[ RE-CHECK ]" },
                    if glass { 12.0 } else { 11.0 },
                    look.fg,
                    ui_regular(mode),
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
        },
    );

    let close_footer = anim_pill_button(
        app,
        "installer-close-footer",
        if glass { "Close" } else { "[ CLOSE ]" },
        AnimButtonKind::Pill,
        false,
        !inst.busy,
        if inst.busy { None } else { Some(Message::CloseInstaller) },
    );

    let can_install = !inst.busy
        && !inst.loading
        && inst.plan.is_some()
        && method(inst.plan.as_ref(), &inst.method).is_some();
    let install_btn: Element<'_, Message> = anim_button(
        app,
        "installer-install",
        AnimButtonKind::Primary,
        false,
        can_install,
        if glass {
            iced::Padding { top: 8.0, right: 14.0, bottom: 8.0, left: 14.0 }
        } else {
            iced::Padding { top: 6.0, right: 12.0, bottom: 6.0, left: 12.0 }
        },
        Length::Shrink,
        Length::Shrink,
        if glass { 999.0 } else { 0.0 },
        if can_install {
            Some(Message::InstallerInstall)
        } else {
            None
        },
        move |look| {
            row![
                icon(
                    if inst.busy { icons::REFRESH_CW } else { icons::DOWNLOAD },
                    if glass { 14.0 } else { 12.0 },
                    c(look.fg),
                ),
                txt(
                    if inst.busy {
                        if glass { "Installing…" } else { "[ INSTALLING... ]" }
                    } else if glass {
                        "Install Dependencies"
                    } else {
                        "[ INSTALL DEPENDENCIES ]"
                    },
                    if glass { 12.0 } else { 11.0 },
                    look.fg,
                    ui_regular(mode),
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
        },
    );

    let footer = container(
        row![
            recheck,
            space().width(Fill),
            close_footer,
            install_btn,
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Fill),
    )
    .padding(if glass { [14, 24] } else { [12, 16] })
    .width(Fill)
    .style(move |_| container::Style {
        text_color: Some(c(if glass { g.text } else { t.text })),
        border: Border {
            color: c(if glass { crate::theme::Rgba::rgba(0, 0, 0, 0.0) } else { t.border }),
            width: if glass { 0.0 } else { 1.0 },
            radius: 0.0.into(),
        },
        ..Default::default()
    });

    let dialog_body = column![header, body_container, footer].width(Fill);
    let dialog = container(frosted_surface(app, dialog_body.into(), 24.0, iced::Padding::ZERO))
        .width(Fill)
        .max_width(672.0);

    let dialog_layer: Element<'_, Message> = container(
        container(dialog)
            .width(Fill)
            .height(Fill)
            .center_x(Fill)
            .padding(iced::Padding {
                top: 40.0,
                right: 16.0,
                bottom: 16.0,
                left: 16.0,
            }),
    )
    .width(Fill)
    .height(Fill)
    .into();

    stack(vec![backdrop.into(), dialog_layer]).into()
}
