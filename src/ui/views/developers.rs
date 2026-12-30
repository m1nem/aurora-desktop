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

const HOST_API: [(&str, &str); 7] = [
    ("player.play()", "Resume the current track."),
    ("player.pause()", "Pause the current track."),
    ("player.next()", "Skip to the next playable track."),
    ("player.getCurrentTrack()", "Return a detached copy of the current track, or null."),
    ("ui.showToast(message)", "Show a short AuroraMP notification."),
    ("storage.getItem(key)", "Read a string scoped to this plugin."),
    ("storage.setItem(key, value)", "Write a string scoped to this plugin."),
];

const MANIFEST_FIELDS: [(&str, &str, &str); 8] = [
    ("id", "PluginId", "Stable key used by preferences and the settings store."),
    ("name", "string", "Human-readable name shown in the Marketplace."),
    ("version", "string", "Semver-style version for display."),
    ("author", "string", "Maintainer name."),
    ("description", "string", "One or two sentences describing the feature."),
    ("wip", "boolean", "Shows red WIP labels and banners; does not disable the feature."),
    ("defaultEnabled", "boolean", "Initial flag for new and legacy profiles."),
    ("capabilities", "string[]", "Discovery tags such as player-panel or discord-presence."),
];

const MANIFEST_EXAMPLE: &str = r##"{
  "id": "my-plugin",
  "name": "My Plugin",
  "version": "1.0.0",
  "author": "Your name",
  "description": "What the plugin adds to AuroraMP.",
  "wip": false,
  "defaultEnabled": false,
  "capabilities": ["player-panel"]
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

const JS_EXAMPLE: &str = r##"// Save this as now-playing-enhancer.js and upload it in Marketplace > Plugins.
function init(hostAPI) {
  const track = hostAPI.player.getCurrentTrack();
  const title = track ? track.title : 'nothing playing';
  hostAPI.storage.setItem('lastTrack', title);
  hostAPI.ui.showToast('Now Playing Enhancer loaded');
  return function cleanup() {
    hostAPI.ui.showToast('Now Playing Enhancer stopped');
  };
}

// CommonJS is also supported:
// module.exports = { init };"##;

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
            txt("Built-in plugins are registered at build time in src/lib/plugins.ts / the native module registry. Each plugin contributes a manifest and a boolean flag under preferences.plugins. Community plugins are uploaded at runtime instead; their per-user flags live under preferences.communityPlugins.", 12.0, muted, ui_regular(mode)),
            txt("A plugin can be WIP while still being usable. JAM is the reference implementation: it carries a red WIP badge, and its feature flag controls player/track buttons and room access.", 12.0, muted, ui_regular(mode)),
            txt("Create a plugin", 11.0, bright, ui_weight(mode, iced::font::Weight::Semibold)),
            txt("1. Add an id to PluginId and a manifest to PLUGIN_CATALOG.\n2. Set defaultEnabled and optional wip.\n3. Read the flag in settings.\n4. Render UI only when the flag is on.\n5. Add capability tags and a description.\n6. Persist plugin-owned data separately.", 12.0, muted, ui_regular(mode)),
        ],
    ));

    sections.push(section_shell(
        app,
        "Community JavaScript Plugins",
        vec![
            txt("Want to share or request a community .js plugin? Join discord.gg/GTDb58kMGK to submit your plugin for review and distribution. Local plugin files live in the AuroraMP XDG data directory under plugins/ and metadata is stored in the local SQLite plugins table.", 12.0, muted, ui_regular(mode)),
            code_block(app, JS_EXAMPLE, mono),
            txt("init(hostAPI) runs once when the plugin is enabled and enforces the restricted host API surface below. Usage of legacy iframe plugins in the native build:", 12.0, muted, ui_regular(mode)),
            container(txt(
                "The native pure-Rust build has no WebKit DOM or sandboxed iframe. Legacy HTML/JS community plugins are preserved on disk and documented here, but they are not executed until converted into native modules or a future sandboxed script runtime. No fake plugin toggles are shown.",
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
        "Host API & Security",
        vec![
            txt("Legacy community plugins run in an isolated iframe without allow-same-origin; native modules are compiled and audited Rust code. The documented host API below is the contract a future native script runtime must implement.", 12.0, muted, ui_regular(mode)),
            table(app, ("Method", "Behaviour"), HOST_API.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()),
            txt("Storage keys are automatically namespaced as aurora-plugin:<plugin-id>:<key>. Plugins cannot read another plugin's storage through the host API. The host returns a copy of the current track so plugins cannot mutate player state directly.", 11.0, muted, ui_regular(mode)),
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
