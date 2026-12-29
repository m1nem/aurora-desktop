use iced::widget::{button, column, container, image, row, slider, space};
use iced::{
    Alignment, Background, Border, Color, ContentFit, Element, Fill, FillPortion, Length, Shadow,
    Vector,
};

use crate::state::{App, Message, RepeatMode, format_time};
use crate::theme::{Tokens, UiMode};
use crate::ui::common::{
    btn_style, ButtonKind, c, icon, input_style, regular, sans, sans_weight, slider_style, truncate, txt, weight,
};
use crate::icons;
use crate::ui::widgets::{anim_icon_button, anim_pill_button, AnimButtonKind};
use std::time::Duration;

fn cover<'a>(app: &App, t: Tokens, glass: bool, size: f32) -> Element<'a, Message> {
    let track_id = app.current.as_ref().map(|track| track.id.as_str());
    let handle = track_id.and_then(|id| app.thumbnails.get(id));
    let radius = 8.0_f32;
    let inner: Element<'a, Message> = if let Some(handle) = handle {
        image(handle.clone())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .content_fit(ContentFit::Cover)
            .border_radius(radius)
            .into()
    } else {
        container(icon(
            icons::MUSIC,
            size * 0.5,
            c(if glass { t.glass.accent } else { t.text_muted }),
        ))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .center_x(Length::Fixed(size))
        .center_y(Length::Fixed(size))
        .into()
    };
    if glass {
        container(inner)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(c(t.glass.input))),
                border: Border {
                    color: c(t.glass.border_strong),
                    width: 1.0,
                    radius: radius.into(),
                },
                shadow: Shadow {
                    color: c(t.glass.highlight),
                    offset: Vector::new(0.0, 1.0),
                    blur_radius: 0.0,
                },
                ..Default::default()
            })
            .into()
    } else {
        container(inner)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(c(t.input))),
                border: Border {
                    color: c(t.border),
                    width: 1.0,
                    radius: radius.into(),
                },
                ..Default::default()
            })
            .into()
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    match app.settings.ui_mode {
        UiMode::Glass => glass_dock(app),
        UiMode::Terminal => terminal_dock(app),
    }
}

fn glass_dock(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let g = t.glass;
    let cover_size = t.s(2.75); // h-11 w-11

    let title = app
        .current
        .as_ref()
        .map(|track| track.title.clone())
        .unwrap_or_else(|| "No track loaded".to_string());
    let author = app
        .current
        .as_ref()
        .map(|track| track.author.clone())
        .unwrap_or_else(|| "Ready to play".to_string());

    let info = column![
        iced::widget::text(title)
            .size(13.0)
            .font(sans_weight(iced::font::Weight::Medium))
            .color(c(g.text))
            .wrapping(iced::widget::text::Wrapping::None),
        iced::widget::text(author)
            .size(11.0)
            .font(sans())
            .color(c(g.text_muted))
            .wrapping(iced::widget::text::Wrapping::None),
    ]
    .spacing(2)
    .width(Fill);

    let left = row![cover(app, t, true, cover_size), info]
        .spacing(t.s(0.75))
        .align_y(Alignment::Center)
        .width(Fill);

    let play_icon = if app.playback.is_playing {
        icons::PAUSE_FILLED
    } else {
        icons::PLAY_FILLED
    };
    let play_btn = anim_icon_button(
        app,
        "dock-play",
        play_icon,
        16.0,
        38.0,
        AnimButtonKind::Primary,
        false,
        true,
        Some(Message::PlayPause),
    );
    let (repeat_icon, _repeat_one) = icons::repeat_icon_for(app.repeat);
    let repeat_label = icons::repeat_tooltip_label(app.repeat);
    let repeat_button = anim_icon_button(
        app,
        "dock-repeat",
        repeat_icon,
        16.0,
        30.0,
        AnimButtonKind::Pill,
        app.repeat != RepeatMode::Off,
        true,
        Some(Message::CycleRepeat),
    );
    let repeat_control: Element<'_, Message> = iced::widget::tooltip(
        repeat_button,
        container(
            iced::widget::text(repeat_label)
                .size(10.0)
                .font(sans())
                .color(c(g.text)),
        )
        .padding([4, 8])
        .style(move |_| container::Style {
            background: Some(Background::Color(c(g.surface_solid))),
            border: Border {
                color: c(g.border_strong),
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }),
        iced::widget::tooltip::Position::Top,
    )
    .gap(6.0)
    .delay(Duration::from_millis(450))
    .into();

    let transport = row![
        anim_icon_button(
            app,
            "dock-shuffle",
            icons::SHUFFLE,
            14.0,
            30.0,
            AnimButtonKind::Pill,
            app.shuffle,
            true,
            Some(Message::ToggleShuffle),
        ),
        anim_icon_button(
            app,
            "dock-prev",
            icons::SKIP_BACK,
            16.0,
            30.0,
            AnimButtonKind::Pill,
            false,
            true,
            Some(Message::Previous),
        ),
        play_btn,
        anim_icon_button(
            app,
            "dock-next",
            icons::SKIP_FORWARD,
            16.0,
            30.0,
            AnimButtonKind::Pill,
            false,
            true,
            Some(Message::Next),
        ),
        repeat_control,
    ]
    .spacing(t.s(0.5))
    .align_y(Alignment::Center);

    let duration = if app.playback.duration > 0.0 {
        app.playback.duration
    } else {
        app.current.as_ref().map(|t| t.duration as f64).unwrap_or(0.0)
    };
    let total_label = if duration > 0.0 {
        format_time(duration)
    } else {
        "--:--".to_string()
    };
    let max_seek = duration.max(1.0) as f32;
    let value = (app.playback.position as f32).clamp(0.0, max_seek);
    let seek = slider(0.0..=max_seek, value, Message::SeekChanged)
        .step(0.1_f32)
        .on_release(Message::SeekCommit)
        .style(slider_style(t, UiMode::Glass))
        .width(Fill);

    let progress = row![
        iced::widget::text(format_time(app.playback.position))
            .size(10.0)
            .font(regular())
            .color(c(g.text_muted)),
        seek,
        iced::widget::text(total_label)
            .size(10.0)
            .font(regular())
            .color(c(g.text_muted)),
    ]
    .spacing(t.s(0.625))
    .align_y(Alignment::Center)
    .width(Fill);

    let progress = iced::widget::mouse_area(progress).on_scroll(Message::TimelineScrolled);
    let center: Element<'_, Message> = container(
        column![transport, progress]
            .spacing(t.s(0.375))
            .align_x(Alignment::Center)
            .width(Fill),
    )
    .max_width(t.s(36.0))
    .width(Fill)
    .into();

    let has_track = app.current.is_some();
    let lyrics_btn: Element<'_, Message> = if app.settings.plugins.lyrics_overlay {
        anim_icon_button(
            app,
            "dock-lyrics",
            icons::MIC,
            14.0,
            30.0,
            AnimButtonKind::Pill,
            app.lyrics.open,
            has_track,
            if has_track { Some(Message::OpenLyrics) } else { None },
        )
    } else {
        space().width(0).into()
    };
    let full_btn: Element<'_, Message> = anim_icon_button(
        app,
        "dock-full",
        icons::MAXIMIZE_2,
        14.0,
        30.0,
        AnimButtonKind::Pill,
        false,
        has_track,
        if has_track { Some(Message::OpenFullMode) } else { None },
    );

    let mute_icon = if app.volume > 0.0 {
        icons::VOLUME_2
    } else {
        icons::VOLUME_X
    };
    let volume_btn = anim_icon_button(
        app,
        "dock-mute",
        mute_icon,
        14.0,
        24.0,
        AnimButtonKind::Ghost,
        false,
        true,
        Some(Message::VolumeChanged(if app.volume > 0.0 { 0.0 } else { 0.8 })),
    );

    let volume_box = container(
        row![
            volume_btn,
            slider(0.0..=1.0, app.volume, Message::VolumeChanged)
                .step(0.01_f32)
                .style(slider_style(t, UiMode::Glass))
                .width(if app.window_size.width < 1160.0 { 52.0 } else { 116.0 }),
            container(
                iced::widget::text(format!("{}%", (app.volume * 100.0).round() as u32))
                    .size(10.0)
                    .font(regular())
                    .color(c(g.text_muted)),
            )
            .width(if app.window_size.width < 1160.0 { 24.0 } else { 32.0 })
            .align_x(Alignment::End),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding(iced::Padding {
        top: 6.0,
        right: if app.window_size.width < 1160.0 { 6.0 } else { 10.0 },
        bottom: 6.0,
        left: if app.window_size.width < 1160.0 { 5.0 } else { 8.0 },
    })
    .style(move |_| container::Style {
        background: Some(Background::Color(c(g.row))),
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
    });

    let compact_dock = app.window_size.width < 1160.0;
    let volume_el: Element<'_, Message> = if compact_dock {
        space().width(0).into()
    } else {
        iced::widget::mouse_area(volume_box).on_scroll(Message::VolumeScrolled).into()
    };
    let liked = app.current.as_ref().map(|tr| app.is_track_liked(&tr.id)).unwrap_or(false);
    let queue_btn = anim_icon_button(
        app,
        "dock-queue",
        icons::LIST_MUSIC,
        14.0,
        30.0,
        AnimButtonKind::Pill,
        app.queue_drawer_open,
        true,
        Some(Message::ToggleQueueDrawer),
    );
    let like_btn: Element<'_, Message> = if let Some(tr) = &app.current {
        anim_icon_button(
            app,
            "dock-like",
            icons::HEART,
            14.0,
            30.0,
            AnimButtonKind::Pill,
            liked,
            true,
            Some(Message::ToggleLikeTrack(tr.id.clone())),
        )
    } else {
        space().width(0).into()
    };
    let right = row![space().width(Fill), queue_btn, like_btn, lyrics_btn, full_btn, volume_el]
        .spacing(t.s(0.375))
        .align_y(Alignment::Center)
        .width(Fill);

    let inner_row = row![
        container(left).width(FillPortion(10)),
        container(center).width(FillPortion(13)),
        container(right).width(FillPortion(11)),
    ]
    .spacing(t.s(0.75))
    .align_y(Alignment::Center)
    .width(Fill);
    let inner = container(inner_row)
    .padding(iced::Padding {
        top: t.s(0.9),
        right: t.s(1.0),
        bottom: t.s(0.9),
        left: t.s(1.0),
    })
    .width(Fill)
    .style(move |_| container::Style {
        text_color: Some(c(g.text)),
        background: Some(Background::Color(c(g.surface_strong))),
        border: Border {
            color: c(g.border),
            width: 1.0,
            radius: 28.0.into(),
        },
        shadow: Shadow {
            color: c(g.shadow),
            offset: Vector::new(0.0, 10.0),
            blur_radius: 26.0,
        },
        snap: true,
    });

    container(inner)
        .padding(iced::Padding {
            top: 0.0,
            right: t.s(1.25),
            bottom: t.s(0.85),
            left: t.s(1.0),
        })
        .width(Fill)
        .into()
}

fn terminal_dock(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let cover_size = t.s(2.25);

    let title = app
        .current
        .as_ref()
        .map(|track| track.title.clone())
        .unwrap_or_else(|| "<! NO_TRACK_LOADED >".to_string());
    let author = app
        .current
        .as_ref()
        .map(|track| track.author.clone())
        .unwrap_or_else(|| "Ready to play".to_string());

    let info = column![
        iced::widget::text(title)
            .size(t.xs())
            .font(weight(iced::font::Weight::Semibold))
            .color(c(t.text_bright))
            .wrapping(iced::widget::text::Wrapping::None),
        iced::widget::text(author)
            .size(11.0)
            .font(crate::ui::common::regular())
            .color(c(t.text_muted))
            .wrapping(iced::widget::text::Wrapping::None),
    ]
    .spacing(2)
    .width(Fill);

    let left = row![cover(app, t, false, cover_size), info]
        .spacing(t.s(0.75))
        .align_y(Alignment::Center)
        .width(Fill);

    let play_label = if app.playback.is_playing {
        "[ PAUSE ]"
    } else {
        "[ PLAY ]"
    };
    let repeat_label = match app.repeat {
        RepeatMode::Off => "[ REPEAT ]",
        RepeatMode::One => "[ REP: 1 ]",
        RepeatMode::All => "[ REP: ALL ]",
    };
    let play_btn = anim_pill_button(
        app,
        "dock-play",
        play_label,
        AnimButtonKind::Primary,
        false,
        true,
        Some(Message::PlayPause),
    );
    let transport = row![
        anim_pill_button(
            app,
            "dock-shuffle",
            "[ SHUF ]",
            AnimButtonKind::Segment,
            app.shuffle,
            true,
            Some(Message::ToggleShuffle),
        ),
        anim_pill_button(
            app,
            "dock-prev",
            "[ |<< ]",
            AnimButtonKind::Pill,
            false,
            true,
            Some(Message::Previous),
        ),
        play_btn,
        anim_pill_button(
            app,
            "dock-next",
            "[ >>| ]",
            AnimButtonKind::Pill,
            false,
            true,
            Some(Message::Next),
        ),
        anim_pill_button(
            app,
            "dock-repeat",
            repeat_label,
            AnimButtonKind::Segment,
            app.repeat != RepeatMode::Off,
            true,
            Some(Message::CycleRepeat),
        ),
    ]
    .spacing(t.s(0.5))
    .align_y(Alignment::Center);

    let duration = if app.playback.duration > 0.0 {
        app.playback.duration
    } else {
        app.current.as_ref().map(|t| t.duration as f64).unwrap_or(0.0)
    };
    let total_label = if duration > 0.0 {
        format_time(duration)
    } else {
        "--:--".to_string()
    };
    let max_seek = duration.max(1.0) as f32;
    let value = (app.playback.position as f32).clamp(0.0, max_seek);
    let pct = if duration > 0.0 {
        (app.playback.position / duration * 100.0).clamp(0.0, 100.0).round() as u32
    } else {
        0
    };
    let seek = slider(0.0..=max_seek, value, Message::SeekChanged)
        .step(0.1_f32)
        .on_release(Message::SeekCommit)
        .style(slider_style(t, UiMode::Terminal))
        .width(Fill);

    let progress = row![
        iced::widget::text(format!(
            "{} / {}",
            format_time(app.playback.position),
            total_label
        ))
        .size(11.0)
        .font(crate::ui::common::regular())
        .color(c(t.text_muted)),
        seek,
        iced::widget::text(format!("{pct}%"))
            .size(10.0)
            .font(crate::ui::common::regular())
            .color(c(t.text_dim)),
    ]
    .spacing(t.s(0.625))
    .align_y(Alignment::Center)
    .width(Fill);

    let progress = iced::widget::mouse_area(progress).on_scroll(Message::TimelineScrolled);
    let center = column![transport, progress]
        .spacing(t.s(0.375))
        .align_x(Alignment::Center)
        .width(Fill)
        .max_width(t.s(36.0));

    let has_track = app.current.is_some();
    let full_btn = anim_pill_button(
        app,
        "dock-full",
        "[ FULL ]",
        AnimButtonKind::Pill,
        false,
        has_track,
        if has_track { Some(Message::OpenFullMode) } else { None },
    );
    let lyrics_btn: Element<'_, Message> = if app.settings.plugins.lyrics_overlay {
        anim_pill_button(
            app,
            "dock-lyrics",
            "[ LYRICS ]",
            AnimButtonKind::Segment,
            app.lyrics.open,
            has_track,
            if has_track { Some(Message::OpenLyrics) } else { None },
        )
    } else {
        Element::from(space().width(0))
    };

    let vol_label = if app.volume > 0.0 { "VOL" } else { "MUTE" };
    let mute_btn = anim_pill_button(
        app,
        "dock-mute",
        vol_label,
        AnimButtonKind::Subtle,
        false,
        true,
        Some(Message::VolumeChanged(if app.volume > 0.0 { 0.0 } else { 0.8 })),
    );

    let volume_box = container(
        row![
            mute_btn,
            slider(0.0..=1.0, app.volume, Message::VolumeChanged)
                .step(0.01_f32)
                .style(slider_style(t, UiMode::Terminal))
                .width(82),
            container(
                iced::widget::text(format!("{}%", (app.volume * 100.0).round() as u32))
                    .size(10.0)
                    .font(regular())
                    .color(c(t.text_muted)),
            )
            .width(30)
            .align_x(Alignment::End),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .width(Length::Fixed(170.0))
    .padding(iced::Padding {
        top: t.s(0.25),
        right: 14.0,
        bottom: t.s(0.25),
        left: 8.0,
    })
    .style(move |_| container::Style {
        background: Some(Background::Color(c(t.input))),
        border: Border {
            color: c(t.border),
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    });

    let term_liked = app.current.as_ref().map(|tr| app.is_track_liked(&tr.id)).unwrap_or(false);
    let term_queue = anim_pill_button(
        app,
        "dock-queue",
        "[ Q ]",
        AnimButtonKind::Segment,
        app.queue_drawer_open,
        true,
        Some(Message::ToggleQueueDrawer),
    );
    let term_like: Element<'_, Message> = if let Some(tr) = app.current.clone() {
        anim_pill_button(
            app,
            "dock-like",
            if term_liked { "[ ♥ ]" } else { "[ ♡ ]" },
            AnimButtonKind::Segment,
            term_liked,
            true,
            Some(Message::ToggleLikeTrack(tr.id)),
        )
    } else {
        space().width(0).into()
    };
    let volume_box = iced::widget::mouse_area(volume_box).on_scroll(Message::VolumeScrolled);
    let right = row![space().width(Fill), term_queue, term_like, full_btn, lyrics_btn, volume_box]
        .spacing(t.s(0.375))
        .align_y(Alignment::Center)
        .width(Fill);

    let inner = row![
        container(left).width(FillPortion(10)),
        container(center).width(FillPortion(15)),
        container(right).width(FillPortion(10)),
    ]
    .spacing(t.s(0.625))
    .align_y(Alignment::Center)
    .padding(iced::Padding {
        top: 8.0,
        right: 16.0,
        bottom: 8.0,
        left: 12.0,
    })
    .width(Fill);

    container(inner)
        .width(Fill)
        .style(move |_| container::Style {
            text_color: Some(c(t.text)),
            background: Some(Background::Color(c(t.panel))),
            border: Border {
                color: c(t.border),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}
