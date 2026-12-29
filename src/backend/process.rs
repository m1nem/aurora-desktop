//! Helpers for launching external tools without flashing console windows.
//!
//! On Windows the app uses the GUI subsystem, but launching console programs
//! such as `yt-dlp.exe`, `ffmpeg.exe`, `winget.exe`, `python.exe`, or `reg.exe`
//! still allocates a visible console window unless `CREATE_NO_WINDOW` is set.
//! The flag also applies to console grandchildren (for example the `ffmpeg`
//! process spawned by `yt-dlp`), so those child tools stay hidden too.
//!
//! On every other platform these methods are no-ops.

/// Applies hidden, non-interactive console creation on Windows.
pub trait HideConsole {
    /// Prevents the spawned process from opening a console window on Windows.
    fn hide_console(&mut self) -> &mut Self;
}

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

impl HideConsole for std::process::Command {
    fn hide_console(&mut self) -> &mut Self {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            self.creation_flags(CREATE_NO_WINDOW)
        }
        #[cfg(not(windows))]
        {
            self
        }
    }
}

impl HideConsole for tokio::process::Command {
    fn hide_console(&mut self) -> &mut Self {
        #[cfg(windows)]
        {
            self.creation_flags(CREATE_NO_WINDOW)
        }
        #[cfg(not(windows))]
        {
            self
        }
    }
}
