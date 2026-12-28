//! Embedded SVG assets and Lucide-style symbolic icons.

pub const LOGO_SVG: &[u8] = include_bytes!("assets/icons/logo.svg");

fn icon(body: &'static str) -> &'static [u8] {
    // Each icon is wrapped in a fixed 24x24 stroke viewBox. The returned bytes
    // are leaked once, which is acceptable for a fixed compile-time icon set.
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"##
    );
    Box::leak(svg.into_boxed_str()).as_bytes()
}

use std::sync::OnceLock;

static ICONS: OnceLock<Icons> = OnceLock::new();

struct Icons {
    play: &'static [u8],
    pause: &'static [u8],
    prev: &'static [u8],
    next: &'static [u8],
    shuffle: &'static [u8],
    repeat: &'static [u8],
    repeat_one: &'static [u8],
    volume: &'static [u8],
    mute: &'static [u8],
    home: &'static [u8],
    search: &'static [u8],
    library: &'static [u8],
    playlists: &'static [u8],
    settings: &'static [u8],
    palette: &'static [u8],
    folder: &'static [u8],
    refresh: &'static [u8],
    minimize: &'static [u8],
    maximize: &'static [u8],
    restore: &'static [u8],
    close: &'static [u8],
    music: &'static [u8],
    glass: &'static [u8],
    terminal: &'static [u8],
}

fn icons() -> &'static Icons {
    ICONS.get_or_init(|| Icons {
        play: icon(r##"<polygon points="6 3 20 12 6 21 6 3" fill="#ffffff" stroke="none"/>"##),
        pause: icon(r##"<rect x="6" y="4" width="4" height="16" rx="1" fill="#ffffff" stroke="none"/><rect x="14" y="4" width="4" height="16" rx="1" fill="#ffffff" stroke="none"/>"##),
        prev: icon(r##"<polygon points="19 20 9 12 19 4 19 20" fill="#ffffff" stroke="none"/><line x1="5" y1="19" x2="5" y2="5"/>"##),
        next: icon(r##"<polygon points="5 4 15 12 5 20 5 4" fill="#ffffff" stroke="none"/><line x1="19" y1="5" x2="19" y2="19"/>"##),
        shuffle: icon(r##"<polyline points="16 3 21 3 21 8"/><line x1="4" y1="20" x2="21" y2="3"/><polyline points="21 16 21 21 16 21"/><line x1="15" y1="15" x2="21" y2="21"/><line x1="4" y1="4" x2="9" y2="9"/>"##),
        repeat: icon(r##"<polyline points="17 1 21 5 17 9"/><path d="M3 11V9a4 4 0 0 1 4-4h14"/><polyline points="7 23 3 19 7 15"/><path d="M21 13v2a4 4 0 0 1-4 4H3"/>"##),
        repeat_one: icon(r##"<polyline points="17 1 21 5 17 9"/><path d="M3 11V9a4 4 0 0 1 4-4h14"/><polyline points="7 23 3 19 7 15"/><path d="M21 13v2a4 4 0 0 1-4 4H3"/><path d="M11 10h1v4"/>"##),
        volume: icon(r##"<polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" fill="#ffffff" stroke="none"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14"/>"##),
        mute: icon(r##"<polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" fill="#ffffff" stroke="none"/><line x1="22" y1="9" x2="16" y2="15"/><line x1="16" y1="9" x2="22" y2="15"/>"##),
        home: icon(r##"<path d="M3 9l9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><polyline points="9 22 9 12 15 12 15 22"/>"##),
        search: icon(r##"<circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/>"##),
        library: icon(r##"<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>"##),
        playlists: icon(r##"<line x1="8" y1="6" x2="21" y2="6"/><line x1="8" y1="12" x2="21" y2="12"/><line x1="8" y1="18" x2="21" y2="18"/><line x1="3" y1="6" x2="3.01" y2="6"/><line x1="3" y1="12" x2="3.01" y2="12"/><line x1="3" y1="18" x2="3.01" y2="18"/>"##),
        settings: icon(r##"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>"##),
        palette: icon(r##"<circle cx="13.5" cy="6.5" r=".5" fill="#ffffff"/><circle cx="17.5" cy="10.5" r=".5" fill="#ffffff"/><circle cx="8.5" cy="7.5" r=".5" fill="#ffffff"/><circle cx="6.5" cy="12.5" r=".5" fill="#ffffff"/><path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.93 0 1.5-.6 1.5-1.5 0-.4-.15-.76-.4-1.05-.27-.3-.42-.68-.42-1.1 0-.83.67-1.5 1.5-1.5H16c3.31 0 6-2.69 6-6 0-4.96-4.49-9-10-9z"/>"##),
        folder: icon(r##"<path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>"##),
        refresh: icon(r##"<polyline points="23 4 23 10 17 10"/><polyline points="1 20 1 14 7 14"/><path d="M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15"/>"##),
        minimize: icon(r##"<line x1="5" y1="12" x2="19" y2="12"/>"##),
        maximize: icon(r##"<rect x="5" y="5" width="14" height="14" rx="1"/>"##),
        restore: icon(r##"<rect x="8" y="8" width="12" height="12" rx="1"/><path d="M4 16V4h12"/>"##),
        close: icon(r##"<line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/>"##),
        music: icon(r##"<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>"##),
        glass: icon(r##"<path d="M12 2l8 5v10l-8 5-8-5V7z"/><path d="M12 22V12"/><path d="M4 7l8 5 8-5"/>"##),
        terminal: icon(r##"<polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/>"##),
    })
}

macro_rules! icon_getters {
    ($($name:ident),* $(,)?) => {
        $(
            pub fn $name() -> &'static [u8] {
                icons().$name
            }
        )*
    };
}

icon_getters!(
    play, pause, prev, next, shuffle, repeat, repeat_one, volume, mute, home, search,
    library, playlists, settings, palette, folder, refresh, minimize, maximize, restore,
    close, music, glass, terminal,
);
