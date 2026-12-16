//! What each system can tell about the moment: the window in use, time since the
//! last input, what is playing, and whether the screen is locked.

use upto_core::filter::{Playing, Window};

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod imp;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod imp;
#[cfg(windows)]
#[path = "windows.rs"]
mod imp;

pub use imp::Platform;

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    /// `None` when no window is in use, such as on an empty desktop.
    pub window: Option<Window>,
    /// Other windows that can be seen, such as on a second screen, and that
    /// belong to an app that is playing something. Only Linux reports these.
    pub others: Vec<Window>,
    pub idle_ms: i64,
    pub playing: Vec<Playing>,
    pub locked: bool,
}
