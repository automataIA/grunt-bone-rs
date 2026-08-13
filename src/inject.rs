use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use arboard::Clipboard;
use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use tracing::{info, warn};

/// How text is delivered to the focused application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InjectMode {
    /// Copy to clipboard and simulate the paste shortcut, then restore
    /// the previous clipboard contents.
    Paste,
    /// Copy to clipboard only (no synthetic key events). Fallback for
    /// native Wayland where key simulation is unreliable.
    ClipboardOnly,
}

/// Pick the best supported mode for the current environment.
pub fn detect_mode() -> InjectMode {
    if cfg!(target_os = "linux")
        && std::env::var_os("WAYLAND_DISPLAY").is_some()
        && std::env::var_os("DISPLAY").is_none()
    {
        warn!("native Wayland session: falling back to clipboard-only mode");
        InjectMode::ClipboardOnly
    } else {
        InjectMode::Paste
    }
}

/// Deliver `text` to the focused application.
pub fn inject(text: &str, mode: InjectMode) -> Result<()> {
    if text.is_empty() {
        return Ok(());
    }
    let mut clipboard = Clipboard::new().context("cannot open clipboard")?;
    let previous = clipboard.get_text().ok();

    clipboard
        .set_text(text.to_string())
        .context("cannot write clipboard")?;

    match mode {
        InjectMode::ClipboardOnly => {
            info!("text copied to clipboard (paste manually)");
            Ok(())
        }
        InjectMode::Paste => {
            // Give the clipboard a moment to settle before pasting.
            thread::sleep(Duration::from_millis(50));
            send_paste_shortcut()?;
            // Restore the user's clipboard after the target app has read it.
            if let Some(prev) = previous {
                thread::sleep(Duration::from_millis(200));
                let _ = clipboard.set_text(prev);
            }
            Ok(())
        }
    }
}

/// Press Enter in the focused application (used by the "press enter"
/// voice command to send the message you just dictated).
pub fn press_enter() -> Result<()> {
    let mut enigo = Enigo::new(&Settings::default()).context("cannot initialize enigo")?;
    // Let the pasted text settle before submitting it.
    thread::sleep(Duration::from_millis(120));
    enigo.key(Key::Return, Direction::Click)?;
    Ok(())
}

fn send_paste_shortcut() -> Result<()> {
    let mut enigo = Enigo::new(&Settings::default()).context("cannot initialize enigo")?;
    #[cfg(target_os = "macos")]
    let modifier = Key::Meta;
    #[cfg(not(target_os = "macos"))]
    let modifier = Key::Control;

    enigo.key(modifier, Direction::Press)?;
    enigo.key(Key::Unicode('v'), Direction::Click)?;
    enigo.key(modifier, Direction::Release)?;
    Ok(())
}
