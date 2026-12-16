//! Starting the recorder when the user logs in. Off until they turn it on.
//!
//! The system keeps this setting, not Upto: a file in `~/.config/autostart` on
//! Linux, a launch agent on macOS and a registry value on Windows.

use anyhow::{Context, Result};
use auto_launch::{AutoLaunch, AutoLaunchBuilder, WindowsEnableMode};

use crate::control::sibling;

/// Tells the window's program to start the recorder and quit, without a window.
pub const RECORD: &str = "--record";

/// The installers know this name: the Windows one removes the entry.
const NAME: &str = if cfg!(target_os = "macos") { "io.github.bete7512.upto" } else { "Upto" };

fn entry() -> Result<AutoLaunch> {
    // The recorder itself would open a console window on Windows.
    let (program, arg) = if cfg!(windows) { ("upto-app", RECORD) } else { ("upto", "run") };
    let path = sibling(program)?;
    let path = path.to_str().context("Upto is in a folder with an unusual name")?;
    let mut entry = AutoLaunchBuilder::new();
    entry.set_app_name(NAME).set_app_path(path).set_args(&[arg]);
    // For this user only, so it never needs an administrator.
    entry.set_windows_enable_mode(WindowsEnableMode::CurrentUser);
    Ok(entry.build()?)
}

pub fn is_on() -> Result<bool> {
    Ok(entry()?.is_enabled()?)
}

pub fn set(on: bool) -> Result<()> {
    let entry = entry()?;
    if on { entry.enable() } else { entry.disable() }.context("changing what starts when you log in")
}
