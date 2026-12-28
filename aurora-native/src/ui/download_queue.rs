use iced::widget::{button, column, container, image, row, scrollable, space};
use iced::{
    Alignment, Background, Border, Color, ContentFit, Element, Fill, Length, Shadow, Vector,
};

use crate::icons;
use crate::state::{App, DownloadStatus, Message, QueueStatus};
use crate::theme::UiMode;
use crate::ui::common::{
    btn_style, ButtonKind, c, icon, regular, scroll_style, txt, ui_regular, ui_weight,
};

pub fn overlay(app: &App) -> Option<Element<'_, Message>> {
    if app.download_selected.is_empty() {
        return None;
    }
    Some(view(app))
}

fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let ytdlp_enabled = app.settings.plugins.yt_dlp;

    let completed = app
        .download_selected
        .iter()
        .filter(|item| {
            app.download_jobs
                .get(&item.id)
                .map(|job| job.status == DownloadStatus::Completed)
                .unwrap_or(false)
        })
        .count();
    let failed = app
        .download_selected
        .iter()
        .filter(|item| {
            app.download_jobs
                .get(&item.id)
                .map(|job| job.status == DownloadStatus::Failed)
                .unwrap_or(false)
        })
        .count();
    let pending = app
        .download_selected
        .iter()
        .filter(|item| {
            matches!(
                app.download_jobs.get(&item.id).map(|job| job.status),
                None | Some(DownloadStatus::Pending) | Some(DownloadStatus::Downloading)
            )
        })
        .count();
    let can_start = app.download_selected.iter().any(|item| {
        let status = app
            .download_jobs
            .get(&item.id)
            .map(|job| job.status)
            .unwrap_or(DownloadStatus::Pending);
        status != DownloadStatus::Completed && status != DownloadStatus::Downloading
    });
    let retry_failed = failed > 0 && pending == 0;
    let primary_label = if retry_failed {
        "Retry Failed"
    } else if can_start {
        if app.queue_status == QueueStatus::Completed {
            "Download Remaining"
        } else {
            "Download All"
        }
    } else {
        "All Downloaded"
    };

    let current_title = app
        .download_current_id
        .as_ref()
        .and_then(|id| app.download_selected.iter().find(|item| &item.id == id))
        .map(|item| item.title.clone());
    let status_line = if app.download_queue_running {
        current_title
            .map(|title| format!("Downloading: {title}"))
            .unwrap_or_else(|| "Another download is in progress.".to_string())
    } else if app.download_busy {
        "Another download is in progress.".to_string()
    } else if app.queue_status == QueueStatus::Cancelled {
        "Queue paused. Pending songs are still selected.".to_string()
    } else if app.queue_status == QueueStatus::Completed && failed > 0 {
        "Some downloads failed. Retry them or remove them from the selection.".to_string()
    } else if app.queue_status == QueueStatus::Completed {
        "Queue complete.".to_string()
    } else {
        "Selection order is the download order.".to_string()
    };

    let bright = if glass { g.text_bright } else { t.text_bright };
    let muted = if glass { g.text_muted } else { t.text_muted };
    let dim = if glass { g.text_dim } else { t.text_dim };
    let yellow = crate::theme::hex("#fde68a");
    let red = crate::theme::hex("#fca5a5");

    let header_left = column![
        row![
            txt(
                format!(
                    "{} {} selected",
                    app.download_selected.len(),
                    if app.download_selected.len() == 1 { "song" } else { "songs" }
                ),
                12.0,
                bright,
                ui_weight(mode, iced::font::Weight::Bold),
            ),
            txt(
                format!("{completed} complete · {failed} failed · {pending} pending"),
                12.0,
                muted,
                ui_regular(mode),
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
        container(txt(status_line, 11.0, muted, ui_regular(mode)))
            .width(Fill)
            .clip(true),
    ]
    .spacing(4)
    .width(Fill);

    let review = button(txt(
        if glass {
            if app.download_queue_expanded { "Hide List" } else { "Review" }
        } else if app.download_queue_expanded {
            "[ Hide List ]"
        } else {
            "[ Review ]"
        },
        11.0,
        muted,
        ui_regular(mode),
    ))
    .padding([4, 8])
    .on_press(Message::ToggleDownloadQueue)
    .style(move |_, status| btn_style(t, mode, ButtonKind::Subtle, status));

    let action_btn: Element<'_, Message> = if app.download_queue_running {
        button(txt(
            if glass { "Cancel Pending" } else { "[ Cancel Pending ]" },
            11.0,
            yellow,
            ui_regular(mode),
        ))
        .padding([4, 8])
        .on_press(Message::CancelDownloadQueue)
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: if hovered {
                    Some(Background::Color(c(crate::theme::rgba_hex("#451a03", 0.40))))
                } else {
                    None
                },
                text_color: c(yellow),
                border: Border {
                    color: c(crate::theme::hex(if hovered { "#f59e0b" } else { "#b45309" })),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
    } else {
        let enabled = !app.download_busy && can_start && ytdlp_enabled;
        let label = if glass {
            primary_label.to_string()
        } else {
            format!("[ {primary_label} ]")
        };
        button(txt(
            label,
            if glass { 11.0 } else { 11.0 },
            if enabled {
                t.invert_text
            } else {
                t.invert_text.with_alpha(0.4)
            },
            ui_weight(mode, iced::font::Weight::Semibold),
        ))
        .padding(if glass { [4, 10] } else { [4, 10] })
        .on_press_maybe(if enabled {
            Some(Message::RunDownloadQueue(retry_failed))
        } else {
            None
        })
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(c(if enabled {
                    if hovered {
                        if glass { g.accent.with_alpha(0.85) } else { t.invert_bg.with_alpha(0.85) }
                    } else {
                        t.invert_bg
                    }
                } else {
                    t.invert_bg.with_alpha(0.4)
                }))),
                text_color: c(if enabled {
                    t.invert_text
                } else {
                    if glass { t.invert_text.with_alpha(0.4) } else { t.invert_text.with_alpha(0.4) }
                }),
                border: Border {
                    color: c(if enabled {
                        if glass { crate::theme::Rgba::rgba(0, 0, 0, 0.0) } else { t.border_bright }
                    } else {
                        t.border
                    }),
                    width: if glass && enabled { 0.0 } else { 1.0 },
                    radius: if glass { 999.0.into() } else { 0.0.into() },
                },
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
    };

    let clear = button(txt(
        if glass { "Clear All" } else { "[ Clear All ]" },
        11.0,
        if app.download_busy { red.with_alpha(0.4) } else { red },
        ui_regular(mode),
    ))
    .padding([4, 8])
    .on_press_maybe(if app.download_busy { None } else { Some(Message::ClearDownloadSelection) })
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: if hovered && !app.download_busy {
                Some(Background::Color(c(crate::theme::rgba_hex("#7f1d1d", 0.40))))
            } else {
                None
            },
            text_color: c(if app.download_busy { red.with_alpha(0.4) } else { red }),
            border: Border {
                color: c(crate::theme::hex("#7f1d1d")),
                width: 1.0,
                radius: 0.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    });

    let header = container(
        row![
            header_left,
            row![review, action_btn, clear]
                .spacing(6)
                .align_y(Alignment::Center),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Fill),
    )
    .padding([8, 12])
    .width(Fill);

    let mut children: Vec<Element<'_, Message>> = vec![header.into()];
    if !ytdlp_enabled {
        children.push(
            container(txt(
                "Enable the YouTube Downloader (yt-dlp) plugin in Marketplace to start downloads.",
                11.0,
                yellow,
                ui_regular(mode),
            ))
            .padding([6, 12])
            .width(Fill)
            .style(move |_| container::Style {
                text_color: Some(c(yellow)),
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

    if app.download_queue_expanded {
        let mut list: Vec<Element<'_, Message>> = Vec::new();
        for (index, item) in app.download_selected.iter().enumerate() {
            let job = app.download_jobs.get(&item.id);
            let status = job.map(|j| j.status).unwrap_or(DownloadStatus::Pending);
            let error = job.and_then(|j| j.error.as_deref());
            let thumb: Element<'_, Message> = if let Some(handle) = app.thumbnails.get(&item.id) {
                image(handle.clone())
                    .width(Length::Fixed(48.0))
                    .height(Length::Fixed(32.0))
                    .content_fit(ContentFit::Cover)
                    .into()
            } else {
                container(icon(icons::MUSIC, 14.0, c(muted)))
                    .width(Length::Fixed(48.0))
                    .height(Length::Fixed(32.0))
                    .center_x(Length::Fixed(48.0))
                    .center_y(Length::Fixed(32.0))
                    .into()
            };
            let thumb = container(thumb)
                .width(Length::Fixed(48.0))
                .height(Length::Fixed(32.0))
                .clip(true)
                .style(move |_| container::Style {
                    text_color: Some(c(muted)),
                    background: Some(Background::Color(c(t.input))),
                    border: Border {
                        color: c(if glass { g.border } else { t.border }),
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                });
            let remove = button(txt(
                if glass { "Remove" } else { "[ Remove ]" },
                11.0,
                if app.download_busy { muted.with_alpha(0.4) } else { muted },
                ui_regular(mode),
            ))
            .padding([4, 8])
            .on_press_maybe(if app.download_busy {
                None
            } else {
                Some(Message::RemoveDownloadSelection(item.id.clone()))
            })
            .style(move |_, status| btn_style(t, mode, ButtonKind::Subtle, status));
            list.push(
                container(
                    row![
                        container(txt(
                            format!("{}.", index + 1),
                            11.0,
                            dim,
                            if glass { ui_regular(mode) } else { regular() },
                        ))
                        .width(20)
                        .align_x(Alignment::End),
                        thumb,
                        column![
                            container(txt(
                                item.title.clone(),
                                12.0,
                                bright,
                                ui_regular(mode),
                            ))
                            .width(Fill)
                            .clip(true),
                            container(txt(
                                format!(
                                    "{} · {}{}",
                                    item.author,
                                    status.as_str(),
                                    error.map(|e| format!(": {e}")).unwrap_or_default()
                                ),
                                10.0,
                                muted,
                                ui_regular(mode),
                            ))
                            .width(Fill)
                            .clip(true),
                        ]
                        .spacing(2)
                        .width(Fill),
                        remove,
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .width(Fill),
                )
                .padding([8, 12])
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
        children.push(
            container(
                scrollable(column(list).width(Fill))
                    .height(Length::Fixed(180.0))
                    .width(Fill)
                    .style(scroll_style(t, mode)),
            )
            .width(Fill)
            .height(Length::Fixed(180.0))
            .style(move |_| container::Style {
                border: Border {
                    color: c(if glass { g.border } else { t.border }),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                ..Default::default()
            })
            .into(),
        );
    }

    let panel = container(column(children).width(Fill))
        .width(Fill)
        .max_width(896.0)
        .style(move |_| {
            if glass {
                container::Style {
                    text_color: Some(c(g.text)),
                    background: Some(Background::Color(c(g.surface_strong))),
                    border: Border {
                        color: c(g.border_strong),
                        width: 1.0,
                        radius: 16.0.into(),
                    },
                    shadow: Shadow {
                        color: c(g.shadow),
                        offset: Vector::new(0.0, 14.0),
                        blur_radius: 36.0,
                    },
                    snap: true,
                }
            } else {
                container::Style {
                    text_color: Some(c(t.text)),
                    background: Some(Background::Color(c(t.panel))),
                    border: Border {
                        color: c(t.border_bright),
                        width: 1.0,
                        radius: 0.0.into(),
                    },
                    shadow: Shadow {
                        color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
                        offset: Vector::new(0.0, 10.0),
                        blur_radius: 24.0,
                    },
                    snap: true,
                }
            }
        });

    container(
        container(panel)
            .width(Fill)
            .padding(iced::Padding {
                top: 0.0,
                right: 8.0,
                bottom: 96.0,
                left: 8.0,
            }),
    )
    .width(Fill)
    .height(Fill)
    .align_y(Alignment::End)
    .into()
}

