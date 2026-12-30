use iced::widget::{button, column, container, row, scrollable, space};
use iced::{Alignment, Background, Border, Element, Fill, Length};

use crate::state::{App, Message};
use crate::theme::UiMode;
use crate::ui::common::{btn_style, ButtonKind, c, panel_style, regular, scroll_style, txt, ui_regular, ui_weight};
use crate::ui::widgets::{anim_pill_button, AnimButtonKind};

const CSS_VARS: [(&str, &str); 18] = [
    ("--term-bg", "Page and app background."),
    ("--term-bg-panel", "Panel and card background."),
    ("--term-bg-input", "Inputs, code blocks and inset surfaces."),
    ("--term-bg-hover", "Selected and hovered surfaces."),
    ("--term-border", "Default 1px border color."),
    ("--term-border-bright", "Accent border and active highlight."),
    ("--term-text", "Default body text."),
    ("--term-text-bright", "Headings and high-emphasis text."),
    ("--term-text-muted", "Secondary copy and descriptions."),
    ("--term-text-dim", "Tertiary labels and disabled text."),
    ("--term-invert-bg", "Inverted button background."),
    ("--term-invert-text", "Text on inverted surfaces."),
    ("--term-accent", "General accent color."),
    ("--term-danger", "Destructive and warning accent (red)."),
    ("--term-tag-bg", "Tag and capability chip background."),
    ("--term-selection-bg", "Text selection background."),
    ("--term-selection-text", "Text selection foreground."),
    ("--player-height", "Measured height of the fixed player."),
];

const CLASS_HOOKS: [(&str, &str); 5] = [
    (".app-main", "Main scroll area; already accounts for the fixed player."),
    (".player-shell", "Root container of the fixed bottom player."),
    (".glass", "Low-opacity panel surface used by legacy components."),
    (".glass-strong", "Stronger translucent surface variant."),
    ("[data-theme]", "Set on <html>; exposes the active theme id."),
];



const MANIFEST_FIELDS: [(&str, &str, &str); 10] = [
    ("schema", "number", "Manifest schema version; currently 1."),
    ("id", "string", "Lowercase slug matching the plugins/<id>/ folder name."),
    ("type", "builtin | declarative", "Built-in native entry or portable manifest-only plugin."),
    ("entry", "string", "builtin:<id> for native modules; empty or assets/ path for declarative plugins."),
    ("platforms", "string[]", "Subset of desktop, android. Desktop-only plugins are hidden on Android."),
    ("defaultEnabled", "boolean", "Initial state for declarative/community plugins."),
    ("capabilities", "string[]", "Discovery tags such as lyrics-lookup or yt-dlp."),
    ("settings", "object[]", "Declared safe settings with key, label, and kind."),
    ("actions", "object[]", "Declared actions with id, label, and kind."),
    ("assets", "string[]", "Optional relative paths under assets/; traversal and absolute paths are rejected."),
];

const MANIFEST_EXAMPLE: &str = r##"{
  "schema": 1,
  "id": "my-plugin",
  "name": "My Plugin",
  "version": "1.0.0",
  "author": "Your name",
  "description": "What the plugin adds on desktop and Android.",
  "type": "declarative",
  "entry": "",
  "platforms": ["desktop", "android"],
  "defaultEnabled": false,
  "capabilities": ["community"],
  "settings": [{"key": "feature", "label": "Enable feature", "kind": "toggle"}],
  "actions": [],
  "assets": []
}"##;

const PREFS_EXAMPLE: &str = r##"{
  "theme": "green",
  "plugins": {
    "lyricsOverlay": true,
    "equalizer": false
  },
  "communityPlugins": {
    "plg-0123456789abcdef0123456789abcdef": true
  },
  "customCss": ":root { --term-border-bright: #38bdf8; }",
  "playerCustomization": {
    "background": "#0a0e0a",
    "accentColor": "#22c55e",
    "fontSize": 16
  }
}"##;

const CSS_EXAMPLE: &str = r##"/* Accent override + custom player border */
:root {
  --term-accent: #f59e0b;
  --term-border-bright: var(--term-accent);
}

.player-shell {
  border-top-width: 2px;
  border-top-color: var(--term-accent);
}"##;



fn table<'a>(
    app: &'a App,
    headers: (&'static str, &'static str),
    rows: Vec<(String, String)>,
) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let g = t.glass;
    let cell = |value: String, strong: bool, w: Option<f32>| -> Element<'a, Message> {
        let color = if strong {
            if glass { g.accent } else { t.border_bright }
        } else if glass {
            g.text_muted
        } else {
            t.text_muted
        };
        let element = txt(value, 11.0, color, ui_regular(app.settings.ui_mode));
        if let Some(width) = w {
            container(element).width(Length::Fixed(width)).into()
        } else {
            element
        }
    };
    let header = container(
        row![
            cell(headers.0.to_string(), false, Some(180.0)),
            cell(headers.1.to_string(), false, None),
        ]
        .spacing(8)
        .width(Fill),
    )
    .padding([7, 10])
    .width(Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(c(t.input))),
        border: Border {
            color: c(if glass { g.border } else { t.border }),
            width: 0.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    });
    let mut list: Vec<Element<'a, Message>> = vec![header.into()];
    for (left, right) in rows {
        list.push(
            container(
                row![
                    cell(left, true, Some(180.0)),
                    cell(right, false, None),
                ]
                .spacing(8)
                .align_y(Alignment::Start)
                .width(Fill),
            )
            .padding([6, 10])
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
    container(column(list).width(Fill))
        .width(Fill)
        .style(move |_| container::Style {
            border: Border {
                color: c(if glass { g.border } else { t.border }),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn code_block<'a>(app: &'a App, code: &'static str, mono: bool) -> Element<'a, Message> {
    let t = app.tokens;
    let glass = app.settings.ui_mode == UiMode::Glass;
    let g = t.glass;
    container(txt(
        code,
        11.0,
        if glass { g.text_bright } else { t.text_bright },
        if mono { regular() } else { ui_regular(app.settings.ui_mode) },
    ))
    .padding(12)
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
}

fn section_shell<'a>(
    app: &'a App,
    title: &'static str,
    children: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let header = container(txt(
        title,
        14.0,
        if glass { g.text_bright } else { t.text_bright },
        ui_weight(mode, iced::font::Weight::Semibold),
    ))
    .padding(iced::Padding {
        top: 0.0,
        right: 0.0,
        bottom: 8.0,
        left: 0.0,
    })
    .width(Fill);
    let mut body: Vec<Element<'a, Message>> = vec![header.into()];
    if !glass {
        body.push(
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
    body.extend(children);
    container(column(body).spacing(10).width(Fill))
        .padding(16)
        .width(Fill)
        .style(move |_| {
            let mut s = panel_style(t, mode, false);
            if glass { s.border.radius = 18.0.into(); }
            s
        })
        .into()
}

pub fn view(app: &App) -> Element<'_, Message> {
    let t = app.tokens;
    let mode = app.settings.ui_mode;
    let glass = mode == UiMode::Glass;
    let g = t.glass;
    let bright = if glass { g.text_bright } else { t.text_bright };
    let muted = if glass { g.text_muted } else { t.text_muted };
    let dim = if glass { g.text_dim } else { t.text_dim };
    let accent = if glass { g.accent } else { t.border_bright };
    let mono = !glass;

    let open_marketplace = anim_pill_button(
        app,
        "developers-open-marketplace",
        if glass { "Open Marketplace" } else { "[ OPEN MARKETPLACE ]" },
        AnimButtonKind::Primary,
        false,
        true,
        Some(Message::OpenMarketplacePlugins),
    );

    let nav_labels = [
        if glass { "Css" } else { "[ CSS ]" },
        if glass { "Classes" } else { "[ CLASSES ]" },
        if glass { "Plugins" } else { "[ PLUGINS ]" },
        if glass { "Community Plugins" } else { "[ COMMUNITY PLUGINS ]" },
        if glass { "Host Api" } else { "[ HOST API ]" },
        if glass { "Manifest" } else { "[ MANIFEST ]" },
        if glass { "Api" } else { "[ API ]" },
    ];
    let nav = row(nav_labels
        .iter()
        .map(|label| {
            container(txt(
                *label,
                10.0,
                muted,
                ui_regular(mode),
            ))
            .padding(if glass { [4, 10] } else { [3, 6] })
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
            .into()
        })
        .collect::<Vec<Element<'_, Message>>>())
    .spacing(8)
    .wrap();

    let header = container(
        column![
            row![
                column![
                    txt("AuroraMP / Developer Docs", 10.0, dim, ui_regular(mode)),
                    txt("Extend AuroraMP", 18.0, bright, ui_weight(mode, iced::font::Weight::Bold)),
                    txt(
                        "Write custom CSS against the terminal design tokens, register a compile-time plugin manifest, or upload a community JavaScript plugin that runs against the restricted host API.",
                        12.0,
                        muted,
                        ui_regular(mode),
                    ),
                ]
                .spacing(4)
                .width(Fill),
                open_marketplace,
            ]
            .spacing(12)
            .align_y(Alignment::Start)
            .width(Fill),
            container(nav)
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

    let mut sections: Vec<Element<'_, Message>> = vec![header.into()];

    sections.push(section_shell(
        app,
        "Custom CSS",
        vec![
            txt(
                "Open Marketplace → Themes → Custom CSS Editor and write standard CSS. The string is stored in localStorage and in your profile. Native iced rendering does not execute WebKit CSS, so v1.7.0 custom CSS is preserved but requires native theme token equivalents for visual changes.",
                12.0,
                muted,
                ui_regular(mode),
            ),
            code_block(app, CSS_EXAMPLE, mono),
            table(app, ("Variable", "Purpose"), CSS_VARS.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()),
        ],
    ));

    sections.push(section_shell(
        app,
        "Classes & Theme Hooks",
        vec![
            txt("The layout is intentionally terminal-like. Prefer the CSS variables above and the stable hooks below. Components use Tailwind utilities internally, so generic utility names are not a public API.", 12.0, muted, ui_regular(mode)),
            table(app, ("Hook", "Scope"), CLASS_HOOKS.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()),
            txt("Theme ids currently include green, cool, amber, crimson, violet and paper. Target them with [data-theme=\"amber\"] in the v1.7.0 WebKit build; native themes use the matching ThemeId enum.", 11.0, dim, ui_regular(mode)),
        ],
    ));

    sections.push(section_shell(
        app,
        "Plugin System",
        vec![
            txt("Bundled modules and reviewed community plugins use one build-time registry: plugins/<id>/plugin.json is scanned and validated by build.rs and embedded into both desktop and Android. Dropping an approved manifest folder into plugins/ is enough for it to appear in Marketplace → Plugins after a rebuild.", 12.0, muted, ui_regular(mode)),
            txt("Declarative plugins are portable metadata/settings across desktop and Android. Code-based modules use type=builtin with an audited entry implemented in Rust; desktop-only integrations such as Discord Rich Presence declare platforms [desktop] and are filtered out on Android. Runtime dependencies for yt-dlp live inside Marketplace → Plugins → yt-dlp.", 12.0, muted, ui_regular(mode)),
            txt("Repository guide: plugins/README.md contains the schema, template, test commands, and review checklist.", 11.0, dim, ui_regular(mode)),
        ],
    ));

    sections.push(section_shell(
        app,
        "Community Plugin Submissions",
        vec![
            txt("Community members create a plugin manifest on PC and submit the folder on Discord (discord.gg/GTDb58kMGK). The maintainer audits every submission manually, drops approved folders into plugins/<id>/, and rebuilds desktop + Android.", 12.0, muted, ui_regular(mode)),
            container(txt(
                "The native pure-Rust renderer has no WebKit DOM, iframe sandbox, Node, Deno or Wasmtime runtime. Legacy HTML/JS iframe plugins from the WebView build are not executed; convert them into a declarative manifest or an audited Rust built-in entry. Native .so/.dll plugins are not supported.",
                12.0,
                crate::theme::hex("#fecaca"),
                ui_regular(mode),
            ))
            .padding(12)
            .width(Fill)
            .style(move |_| container::Style {
                text_color: Some(c(crate::theme::hex("#fecaca"))),
                background: Some(Background::Color(c(crate::theme::rgba_hex("#7f1d1d", 0.20)))),
                border: Border {
                    color: c(crate::theme::hex("#7f1d1d")),
                    width: 1.0,
                    radius: if glass { 12.0.into() } else { 0.0.into() },
                },
                ..Default::default()
            })
            .into(),
        ],
    ));

    sections.push(section_shell(
        app,
        "Plugin Safety & Tests",
        vec![
            txt("Manifest validation rejects invalid IDs, missing fields, folder/id mismatches, duplicate entries, unknown built-in entries, and unsafe asset paths (absolute paths, .. traversal, backslashes, drive prefixes). Settings and actions use safe keys and are persisted locally; declarative enable flags live under communityPlugins.", 12.0, muted, ui_regular(mode)),
            txt("Run cargo test --lib plugins::tests before submitting. Platform filtering is verified by host tests so desktop-only plugins never expose broken controls on Android.", 11.0, muted, ui_regular(mode)),
        ],
    ));

    sections.push(section_shell(
        app,
        "Built-in Manifest Schema",
        vec![
            code_block(app, MANIFEST_EXAMPLE, mono),
            table(app, ("Field", "Type / Notes"), MANIFEST_FIELDS.iter().map(|(f, t, n)| (f.to_string(), format!("{t} — {n}"))).collect()),
        ],
    ));

    sections.push(section_shell(
        app,
        "Local Preferences Schema",
        vec![
            txt("AuroraMP Desktop runs 100% locally with no online account system. Theme, plugin flags, custom CSS, and player customization are persisted in local storage and synchronized with the local SQLite database.", 12.0, muted, ui_regular(mode)),
            code_block(app, PREFS_EXAMPLE, mono),
        ],
    ));

    let content = container(column(sections).spacing(16).width(Fill))
        .width(Fill)
        .max_width(1024.0)
        .padding(iced::Padding { top: 0.0, right: 0.0, bottom: 24.0, left: 0.0 });

    scrollable(container(content).width(Fill).center_x(Fill))
        .id(iced::widget::Id::new("aurora-developers-scroll"))
        .width(Fill)
        .height(Fill)
        .style(scroll_style(t, mode))
        .into()
}
