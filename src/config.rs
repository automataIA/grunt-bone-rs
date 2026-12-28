use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

/// Silence tail the settings checkbox writes when auto-stop is enabled.
/// Any other value can still be set by hand in `config.toml`.
#[cfg(feature = "ui")]
pub const DEFAULT_AUTO_STOP_SILENCE_MS: u32 = 1500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DictationMode {
    /// Hold the hotkey to record, release to transcribe & paste.
    PushToTalk,
    /// Press once to start recording, press again to stop.
    Toggle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Global hotkey, e.g. "F8", "ctrl+alt+Space", "ctrl+shift+KeyD".
    /// Hold to dictate (push-to-talk); a quick tap locks hands-free.
    pub hotkey: String,
    pub mode: DictationMode,
    /// Global hotkey that re-pastes the last transcript.
    pub hotkey_paste_last: String,
    /// Global hotkey that captures a "Grunt": a voice note transcribed
    /// live and saved to the list instead of pasted.
    pub hotkey_grunt: String,
    /// Force clipboard-only delivery (no synthetic paste keystroke).
    pub clipboard_only: bool,
    /// Act on trailing spoken commands ("press enter", "a capo", …).
    pub voice_commands: bool,
    /// Drop hesitation sounds ("ehm", "um") and comma-fenced verbal tics
    /// from the transcript.
    pub remove_fillers: bool,
    /// Collapse an immediately stuttered word ("il il documento").
    pub collapse_repeats: bool,
    /// Keep only the corrected half of "martedì, anzi mercoledì". Off by
    /// default: those markers are ordinary connectives too, so a wrong
    /// cut deletes words that were meant to stay.
    pub self_correction: bool,
    /// Play short beeps when recording starts / stops / is cancelled.
    pub audio_cues: bool,
    /// Reduce steady microphone hiss by up to 9 dB before transcription.
    /// Opt-in because the cleaner can reduce ASR accuracy on already-clean audio.
    pub stationary_noise_reduction: bool,
    /// Exact CPAL input-device name. Empty uses the current system default.
    pub input_device: String,
    /// End a hands-free dictation by itself after this much silence.
    /// `0` disables it; values below 500 ms are ignored as too twitchy.
    /// Wayland has no push-to-talk (no `GlobalShortcuts` portal), so this
    /// is what turns the two-press toggle back into a single press.
    pub auto_stop_silence_ms: u32,
    /// Transcribe a long dictation while it is still being recorded:
    /// finished parts are cut at a pause and sent to the model early, so
    /// only the tail is left when the take ends. Off by default — it buys
    /// nothing under ~6 s and joins two transcripts instead of one.
    pub streaming_commit: bool,
    /// Extra `app_id`s to treat as terminals, where the paste shortcut is
    /// Ctrl+Shift+V (a bare Ctrl+V is `quoted-insert` there). The common
    /// emulators are already built in; this only covers the exotic ones.
    /// Read once at daemon startup.
    pub terminal_apps: Vec<String>,
    /// Keep the final text in the preview pill until Tab inserts it
    /// (Esc discards it). Where the pill cannot ask, it pastes directly.
    pub confirm_with_tab: bool,
    /// Personal dictionary: spoken form → written form, replaced
    /// case-insensitively on word boundaries after transcription
    /// (e.g. "parakeet" = "Parakeet TDT"). Kept last: TOML tables must
    /// follow plain values.
    pub dictionary: BTreeMap<String, String>,
}

impl Config {
    /// The transcript-cleanup passes this config asks for.
    pub fn cleanup_options(&self) -> crate::cleanup::Options {
        crate::cleanup::Options {
            remove_fillers: self.remove_fillers,
            collapse_repeats: self.collapse_repeats,
            self_correction: self.self_correction,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hotkey: "F8".to_string(),
            mode: DictationMode::PushToTalk,
            hotkey_paste_last: "shift+alt+Z".to_string(),
            hotkey_grunt: "F9".to_string(),
            clipboard_only: false,
            voice_commands: true,
            remove_fillers: true,
            collapse_repeats: true,
            self_correction: false,
            audio_cues: true,
            stationary_noise_reduction: false,
            input_device: String::new(),
            auto_stop_silence_ms: 0,
            streaming_commit: false,
            terminal_apps: Vec::new(),
            confirm_with_tab: true,
            dictionary: BTreeMap::new(),
        }
    }
}

/// Read-modify-write a single setting, keeping everything else as it is
/// on disk (the settings window may be open at the same time).
pub fn update(apply: impl FnOnce(&mut Config)) -> Result<()> {
    let mut config = load()?;
    apply(&mut config);
    save(&config)
}

pub fn config_path() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("", "", "grunt-bone")
        .context("cannot determine platform config directory")?;
    Ok(dirs.config_dir().join("config.toml"))
}

/// Write the config to its standard location.
pub fn save(config: &Config) -> Result<()> {
    let path = config_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, toml::to_string_pretty(config)?)
        .with_context(|| format!("cannot write {}", path.display()))
}

/// Load the config, creating a default file on first run.
pub fn load() -> Result<Config> {
    Ok(load_or_init()?.0)
}

/// Like [`load`], but also reports whether the config file was just
/// created (i.e. this is the first run).
pub fn load_or_init() -> Result<(Config, bool)> {
    let path = config_path()?;
    if !path.exists() {
        let config = Config::default();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, toml::to_string_pretty(&config)?)
            .with_context(|| format!("cannot write default config to {}", path.display()))?;
        tracing::info!(path = %path.display(), "created default config");
        return Ok((config, true));
    }
    let text =
        fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
    let config =
        toml::from_str(&text).with_context(|| format!("invalid config in {}", path.display()))?;
    Ok((config, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_roundtrips() {
        let config = Config::default();
        let text = toml::to_string_pretty(&config).unwrap();
        let parsed: Config = toml::from_str(&text).unwrap();
        assert_eq!(parsed.hotkey, config.hotkey);
        assert_eq!(parsed.mode, config.mode);
        assert_eq!(parsed.input_device, config.input_device);
        assert_eq!(
            parsed.stationary_noise_reduction,
            config.stationary_noise_reduction
        );
    }

    #[test]
    fn confirm_with_tab_defaults_on_and_keeps_false() {
        let old: Config = toml::from_str("clipboard_only = false").unwrap();
        assert!(old.confirm_with_tab);
        let off: Config = toml::from_str("confirm_with_tab = false").unwrap();
        assert!(!off.confirm_with_tab);
        let text = toml::to_string_pretty(&off).unwrap();
        assert!(!toml::from_str::<Config>(&text).unwrap().confirm_with_tab);
    }

    #[test]
    fn partial_config_uses_defaults() {
        let parsed: Config = toml::from_str("mode = \"toggle\"").unwrap();
        assert_eq!(parsed.mode, DictationMode::Toggle);
        assert_eq!(parsed.hotkey, Config::default().hotkey);
        assert!(parsed.input_device.is_empty());
        assert!(!parsed.stationary_noise_reduction);
    }
}
