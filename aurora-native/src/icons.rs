//! Embedded SVG assets: canonical AuroraMP mark/tile and exact Lucide icon paths from v1.6.0.

pub const LOGO_TILE_SVG: &[u8] = include_bytes!("assets/icons/logo.svg");
pub const LOGO_MARK_SVG: &[u8] = include_bytes!("assets/icons/logo_mark.svg");

pub const ARROW_LEFT: &[u8] = include_bytes!("assets/icons/lucide/arrow-left.svg");
pub const ARROW_RIGHT: &[u8] = include_bytes!("assets/icons/lucide/arrow-right.svg");
pub const AUDIO_LINES: &[u8] = include_bytes!("assets/icons/lucide/audio-lines.svg");
pub const CHECK: &[u8] = include_bytes!("assets/icons/lucide/check.svg");
pub const COFFEE: &[u8] = include_bytes!("assets/icons/lucide/coffee.svg");
pub const EXTERNAL_LINK: &[u8] = include_bytes!("assets/icons/lucide/external-link.svg");
pub const FOLDER_OPEN: &[u8] = include_bytes!("assets/icons/lucide/folder-open.svg");
pub const GLOBE: &[u8] = include_bytes!("assets/icons/lucide/globe.svg");
pub const HOUSE: &[u8] = include_bytes!("assets/icons/lucide/house.svg");
pub const LIBRARY: &[u8] = include_bytes!("assets/icons/lucide/library.svg");
pub const LIST_MUSIC: &[u8] = include_bytes!("assets/icons/lucide/list-music.svg");
pub const MAXIMIZE_2: &[u8] = include_bytes!("assets/icons/lucide/maximize-2.svg");
pub const MIC: &[u8] = include_bytes!("assets/icons/lucide/mic.svg");
pub const MUSIC: &[u8] = include_bytes!("assets/icons/lucide/music.svg");
pub const PAUSE: &[u8] = include_bytes!("assets/icons/lucide/pause.svg");
pub const PAUSE_FILLED: &[u8] = include_bytes!("assets/icons/lucide/pause_filled.svg");
pub const PLAY_FILLED: &[u8] = include_bytes!("assets/icons/lucide/play_filled.svg");
pub const PLAY: &[u8] = include_bytes!("assets/icons/lucide/play.svg");
pub const PLUS: &[u8] = include_bytes!("assets/icons/lucide/plus.svg");
pub const REFRESH_CW: &[u8] = include_bytes!("assets/icons/lucide/refresh-cw.svg");
pub const REPEAT: &[u8] = include_bytes!("assets/icons/lucide/repeat.svg");
pub const ROTATE_CCW: &[u8] = include_bytes!("assets/icons/lucide/rotate-ccw.svg");
pub const SEARCH: &[u8] = include_bytes!("assets/icons/lucide/search.svg");
pub const SETTINGS: &[u8] = include_bytes!("assets/icons/lucide/settings.svg");
pub const SHUFFLE: &[u8] = include_bytes!("assets/icons/lucide/shuffle.svg");
pub const SKIP_BACK: &[u8] = include_bytes!("assets/icons/lucide/skip-back.svg");
pub const SKIP_FORWARD: &[u8] = include_bytes!("assets/icons/lucide/skip-forward.svg");
pub const SPARKLES: &[u8] = include_bytes!("assets/icons/lucide/sparkles.svg");
pub const STORE: &[u8] = include_bytes!("assets/icons/lucide/store.svg");
pub const TRASH: &[u8] = include_bytes!("assets/icons/lucide/trash.svg");
pub const UPLOAD: &[u8] = include_bytes!("assets/icons/lucide/upload.svg");
pub const VOLUME_2: &[u8] = include_bytes!("assets/icons/lucide/volume-2.svg");
pub const VOLUME_X: &[u8] = include_bytes!("assets/icons/lucide/volume-x.svg");
pub const X: &[u8] = include_bytes!("assets/icons/lucide/x.svg");

pub fn by_name(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "arrow-left" => ARROW_LEFT,
        "arrow-right" => ARROW_RIGHT,
        "audio-lines" => AUDIO_LINES,
        "check" => CHECK,
        "coffee" => COFFEE,
        "external-link" => EXTERNAL_LINK,
        "folder-open" => FOLDER_OPEN,
        "globe" => GLOBE,
        "house" => HOUSE,
        "library" => LIBRARY,
        "list-music" => LIST_MUSIC,
        "maximize-2" => MAXIMIZE_2,
        "mic" => MIC,
        "music" => MUSIC,
        "pause" => PAUSE,
        "pause_filled" => PAUSE_FILLED,
        "play_filled" => PLAY_FILLED,
        "play" => PLAY,
        "plus" => PLUS,
        "refresh-cw" => REFRESH_CW,
        "repeat" => REPEAT,
        "rotate-ccw" => ROTATE_CCW,
        "search" => SEARCH,
        "settings" => SETTINGS,
        "shuffle" => SHUFFLE,
        "skip-back" => SKIP_BACK,
        "skip-forward" => SKIP_FORWARD,
        "sparkles" => SPARKLES,
        "store" => STORE,
        "trash" => TRASH,
        "upload" => UPLOAD,
        "volume-2" => VOLUME_2,
        "volume-x" => VOLUME_X,
        "x" => X,
        _ => return None,
    })
}
