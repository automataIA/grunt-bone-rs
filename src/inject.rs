use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use arboard::Clipboard;
use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use tracing::info;
#[cfg(target_os = "linux")]
use tracing::warn;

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
    #[cfg(target_os = "linux")]
    if on_wayland() && !crate::inject_wayland::is_available() {
        warn!("Wayland compositor without virtual keyboard support: clipboard-only mode");
        return InjectMode::ClipboardOnly;
    }
    InjectMode::Paste
}

/// A Wayland session needs the native virtual keyboard backend: enigo reports
/// success there while the keystrokes are silently discarded.
#[cfg(target_os = "linux")]
fn on_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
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
    // Let the pasted text settle before submitting it.
    thread::sleep(Duration::from_millis(120));
    #[cfg(target_os = "linux")]
    if on_wayland() {
        return crate::inject_wayland::press_enter();
    }
    let mut enigo = Enigo::new(&Settings::default()).context("cannot initialize enigo")?;
    enigo.key(Key::Return, Direction::Click)?;
    Ok(())
}

/// Terminal emulators, by the last dot-separated segment of their `app_id`
/// (`com.system76.CosmicTerm` → `cosmicterm`), lowercased. In a terminal —
/// and in readline inside it — Ctrl+V is `quoted-insert`, which eats the
/// dictation instead of pasting it; there the paste shortcut is Ctrl+Shift+V.
#[cfg(any(target_os = "linux", test))]
const TERMINAL_APPS: &[&str] = &[
    "cosmicterm",
    "alacritty",
    "foot",
    "footclient",
    "kitty",
    "wezterm",
    "terminal",
    "gnome-terminal",
    "xfce4-terminal",
    "konsole",
    "ghostty",
    "terminator",
    "tilix",
    "xterm",
];

/// Extra terminal `app_id`s from the config, set once at daemon startup.
static EXTRA_TERMINAL_APPS: OnceLock<Vec<String>> = OnceLock::new();

/// Register `Config::terminal_apps`. Only the first call counts, so a
/// config reload needs a daemon restart to change the list.
pub fn set_terminal_apps(apps: Vec<String>) {
    let _ = EXTRA_TERMINAL_APPS.set(apps);
}

/// True when `app_id` belongs to a terminal emulator.
#[cfg(any(target_os = "linux", test))]
fn is_terminal(app_id: &str, extra: &[String]) -> bool {
    let id = app_id.to_lowercase();
    if extra.iter().any(|a| a.to_lowercase() == id) {
        return true;
    }
    let name = id.rsplit('.').next().unwrap_or(&id);
    TERMINAL_APPS.contains(&name)
}

/// Ctrl+Shift+V when the focused window is a terminal. A desktop that does
/// not report the focused app answers `None`, and we keep plain Ctrl+V.
#[cfg(target_os = "linux")]
fn paste_needs_shift() -> bool {
    let extra = EXTRA_TERMINAL_APPS.get().map(Vec::as_slice).unwrap_or(&[]);
    crate::toplevel::active_app_id().is_some_and(|app_id| {
        let terminal = is_terminal(&app_id, extra);
        info!(%app_id, terminal, "focused window");
        terminal
    })
}

fn send_paste_shortcut() -> Result<()> {
    #[cfg(target_os = "linux")]
    if on_wayland() {
        return crate::inject_wayland::paste_with(paste_needs_shift());
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminals_are_recognised_by_app_id() {
        let none: Vec<String> = Vec::new();
        assert!(is_terminal("com.system76.CosmicTerm", &none));
        assert!(is_terminal("Alacritty", &none));
        assert!(is_terminal("org.gnome.Terminal", &none));
        assert!(is_terminal("org.wezfurlong.wezterm", &none));
        assert!(is_terminal("foot", &none));
        // Not terminals: a plain Ctrl+V is what these want.
        assert!(!is_terminal("firefox", &none));
        assert!(!is_terminal("com.system76.CosmicEdit", &none));
        assert!(!is_terminal("", &none));
    }

    #[test]
    fn the_config_can_add_its_own() {
        let extra = vec!["com.example.MyShell".to_string()];
        assert!(is_terminal("com.example.myshell", &extra));
        assert!(!is_terminal("com.example.Other", &extra));
    }
}
