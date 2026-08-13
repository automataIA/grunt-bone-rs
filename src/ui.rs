//! Minimal GPUI settings window (feature `ui`).
//!
//! Runs as its own process (`grunt-bone-rs ui`) so its event loop never
//! conflicts with the daemon's tao/gtk loop. The daemon watches the
//! config file and applies saved changes within a second.

use anyhow::Result;
use std::collections::BTreeMap;

use gpui::prelude::FluentBuilder;
use gpui::{
    AppContext, Application, AssetSource, Bounds, Context, Entity, FocusHandle, InteractiveElement,
    IntoElement, KeyDownEvent, Keystroke, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, TitlebarOptions, Window, WindowBounds, WindowOptions, div,
    px, size,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::checkbox::Checkbox;
use gpui_component::input::{Input, InputState};
use gpui_component::{ActiveTheme, Root, Theme, h_flex, v_flex};

use crate::config::{self, Config, DictationMode};
use crate::models;
use crate::ts;

use anyhow::anyhow;
use rust_embed::RustEmbed;
use std::borrow::Cow;

/// Embeds only the Lucide SVG icons the UI actually uses. gpui-component
/// does not bundle its icons, so without an asset source the `Icon` element
/// renders empty. Registered on each GPUI `Application` via `with_assets`.
#[derive(RustEmbed)]
#[folder = "assets"]
#[include = "icons/*.svg"]
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path.is_empty() {
            return Ok(None);
        }
        Self::get(path)
            .map(|f| Some(f.data))
            .ok_or_else(|| anyhow!("could not find asset at path \"{path}\""))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(Self::iter()
            .filter_map(|p| p.starts_with(path).then(|| p.into()))
            .collect())
    }
}

/// WSLg advertises a Wayland socket that gpui cannot always use
/// (panics with NoCompositor); force the X11 backend there.
/// Must be called before `Application::new`.
pub(crate) fn force_x11_under_wsl() {
    if cfg!(target_os = "linux")
        && std::fs::read_to_string("/proc/version")
            .is_ok_and(|v| v.to_lowercase().contains("microsoft"))
    {
        // SAFETY: called before Application::new spawns any thread that
        // could read the environment concurrently.
        unsafe { std::env::remove_var("WAYLAND_DISPLAY") };
    }
}

pub fn run(config: Config) -> Result<()> {
    force_x11_under_wsl();
    let app = Application::new().with_assets(Assets);
    app.run(move |cx| {
        gpui_component::init(cx);
        // Tall enough that nothing (model status footer included) is
        // cut off.
        let bounds = Bounds::centered(None, size(px(460.0), px(800.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(ts!("settings.window_title")),
                ..Default::default()
            }),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            // Match gpui-component colors to the OS theme (light/dark) at startup.
            #[cfg(target_os = "linux")]
            {
                let is_dark = std::process::Command::new("gsettings")
                    .args(["get", "org.gnome.desktop.interface", "color-scheme"])
                    .output()
                    .map(|out| String::from_utf8_lossy(&out.stdout).contains("dark"))
                    .unwrap_or(false);
                let mode = if is_dark {
                    gpui_component::theme::ThemeMode::Dark
                } else {
                    gpui_component::theme::ThemeMode::Light
                };
                Theme::change(mode, Some(&mut *window), cx);
            }
            #[cfg(not(target_os = "linux"))]
            {
                Theme::sync_system_appearance(Some(&mut *window), cx);
            }
            let view = cx.new(|cx| SettingsView::new(&config, window, cx));
            cx.new(|cx| Root::new(view, window, cx))
        })
        .expect("failed to open settings window");
        cx.activate(true);
    });
    Ok(())
}

/// Which shortcut a recorder widget edits.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Which {
    Dictation,
    PasteLast,
    Grunt,
}

/// A click-to-record shortcut field: click it, press the combination,
/// done. Esc cancels the recording.
struct HotkeyField {
    value: String,
    recording: bool,
    focus_handle: FocusHandle,
}

impl HotkeyField {
    fn new(value: String, cx: &mut Context<SettingsView>) -> Self {
        Self {
            value,
            recording: false,
            focus_handle: cx.focus_handle(),
        }
    }
}

/// Translate a GPUI keystroke into a `global-hotkey` string like
/// "ctrl+alt+Space". Returns None for a bare modifier press (recording
/// keeps waiting for the real key).
fn keystroke_to_hotkey(ks: &Keystroke) -> Option<String> {
    let key = ks.key.as_str();
    if key.is_empty()
        || matches!(
            key,
            "control"
                | "ctrl"
                | "alt"
                | "shift"
                | "platform"
                | "cmd"
                | "super"
                | "win"
                | "fn"
                | "function"
                | "capslock"
        )
    {
        return None;
    }
    let mut combo = String::new();
    for (on, name) in [
        (ks.modifiers.control, "ctrl"),
        (ks.modifiers.alt, "alt"),
        (ks.modifiers.shift, "shift"),
        (ks.modifiers.platform, "super"),
    ] {
        if on {
            combo.push_str(name);
            combo.push('+');
        }
    }
    // The parser is case-insensitive and accepts both single characters
    // and W3C-style names ("space" → SPACE, "up" → UP, "f9" → F9), so
    // uppercasing the first letter is cosmetic only.
    let mut chars = key.chars();
    let first = chars.next()?;
    combo.extend(first.to_uppercase());
    combo.push_str(chars.as_str());
    Some(combo)
}

struct SettingsView {
    hotkey: HotkeyField,
    hotkey_paste: HotkeyField,
    hotkey_grunt: HotkeyField,
    toggle_mode: bool,
    clipboard_only: bool,
    voice_commands: bool,
    remove_fillers: bool,
    collapse_repeats: bool,
    self_correction: bool,
    audio_cues: bool,
    stationary_noise_reduction: bool,
    /// Silence tail that ends a hands-free take; 0 = off.
    auto_stop_silence_ms: u32,
    input_device: Entity<InputState>,
    /// Config-only settings, not editable here: carried through so saving
    /// from this window does not drop them.
    streaming_commit: bool,
    terminal_apps: Vec<String>,
    /// Personal dictionary (spoken → written), edited in place.
    dictionary: BTreeMap<String, String>,
    dict_spoken: Entity<InputState>,
    dict_written: Entity<InputState>,
    status: SharedString,
}

impl SettingsView {
    fn new(config: &Config, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input_placeholder = crate::audio::input_device_names()
            .ok()
            .filter(|names| !names.is_empty())
            .map(|names| {
                ts!(
                    "settings.device.default_with_list",
                    names = names.join(" | ")
                )
            })
            .unwrap_or_else(|| ts!("settings.device.default"));
        Self {
            hotkey: HotkeyField::new(config.hotkey.clone(), cx),
            hotkey_paste: HotkeyField::new(config.hotkey_paste_last.clone(), cx),
            hotkey_grunt: HotkeyField::new(config.hotkey_grunt.clone(), cx),
            toggle_mode: config.mode == DictationMode::Toggle,
            clipboard_only: config.clipboard_only,
            voice_commands: config.voice_commands,
            remove_fillers: config.remove_fillers,
            collapse_repeats: config.collapse_repeats,
            self_correction: config.self_correction,
            audio_cues: config.audio_cues,
            stationary_noise_reduction: config.stationary_noise_reduction,
            auto_stop_silence_ms: config.auto_stop_silence_ms,
            input_device: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(input_placeholder)
                    .default_value(config.input_device.clone())
            }),
            streaming_commit: config.streaming_commit,
            terminal_apps: config.terminal_apps.clone(),
            dictionary: config.dictionary.clone(),
            dict_spoken: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(ts!("settings.dictionary.spoken_placeholder"))
            }),
            dict_written: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(ts!("settings.dictionary.written_placeholder"))
            }),
            status: SharedString::default(),
        }
    }

    /// Add the spoken→written pair from the two inputs to the dictionary.
    fn add_dict_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let spoken = self.dict_spoken.read(cx).value().trim().to_lowercase();
        let written = self.dict_written.read(cx).value().trim().to_string();
        if spoken.is_empty() || written.is_empty() {
            self.status = ts!("settings.dictionary.incomplete");
            return;
        }
        self.dictionary.insert(spoken, written);
        self.dict_spoken
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.dict_written
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.status = ts!("settings.dictionary.added");
    }

    fn field_mut(&mut self, which: Which) -> &mut HotkeyField {
        match which {
            Which::Dictation => &mut self.hotkey,
            Which::PasteLast => &mut self.hotkey_paste,
            Which::Grunt => &mut self.hotkey_grunt,
        }
    }

    fn field(&self, which: Which) -> &HotkeyField {
        match which {
            Which::Dictation => &self.hotkey,
            Which::PasteLast => &self.hotkey_paste,
            Which::Grunt => &self.hotkey_grunt,
        }
    }

    fn save(&mut self, _cx: &mut Context<Self>) {
        for (field, value) in [
            ("settings.field.hotkey", &self.hotkey.value),
            ("settings.field.paste_hotkey", &self.hotkey_paste.value),
            ("settings.field.grunt_hotkey", &self.hotkey_grunt.value),
        ] {
            if value.parse::<global_hotkey::hotkey::HotKey>().is_err() {
                self.status = ts!(
                    "settings.invalid_hotkey",
                    field = rust_i18n::t!(field),
                    value = value
                );
                return;
            }
        }
        let lowered: Vec<String> = [&self.hotkey, &self.hotkey_paste, &self.hotkey_grunt]
            .iter()
            .map(|f| f.value.to_lowercase())
            .collect();
        if lowered[0] == lowered[1] || lowered[0] == lowered[2] || lowered[1] == lowered[2] {
            self.status = ts!("settings.duplicate_hotkeys");
            return;
        }
        let config = Config {
            hotkey: self.hotkey.value.clone(),
            hotkey_paste_last: self.hotkey_paste.value.clone(),
            hotkey_grunt: self.hotkey_grunt.value.clone(),
            mode: if self.toggle_mode {
                DictationMode::Toggle
            } else {
                DictationMode::PushToTalk
            },
            clipboard_only: self.clipboard_only,
            voice_commands: self.voice_commands,
            remove_fillers: self.remove_fillers,
            collapse_repeats: self.collapse_repeats,
            self_correction: self.self_correction,
            audio_cues: self.audio_cues,
            stationary_noise_reduction: self.stationary_noise_reduction,
            auto_stop_silence_ms: self.auto_stop_silence_ms,
            input_device: self.input_device.read(_cx).value().trim().to_string(),
            streaming_commit: self.streaming_commit,
            terminal_apps: self.terminal_apps.clone(),
            dictionary: self.dictionary.clone(),
        };
        self.status = match config::save(&config) {
            Ok(()) => ts!("settings.saved"),
            Err(e) => ts!("settings.save_failed", error = format!("{e:#}")),
        };
    }

    /// The clickable record-a-shortcut control.
    fn recorder(&self, which: Which, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let f = self.field(which);
        let recording = f.recording;
        let label: SharedString = if recording {
            ts!("settings.hotkey.recording")
        } else {
            f.value.clone().into()
        };
        div()
            .id(match which {
                Which::Dictation => "rec-dictation",
                Which::PasteLast => "rec-paste",
                Which::Grunt => "rec-grunt",
            })
            .track_focus(&f.focus_handle)
            .px_3()
            .py_2()
            .rounded(px(6.0))
            .border_1()
            .border_color(if recording {
                cx.theme().primary
            } else {
                cx.theme().border
            })
            .bg(cx.theme().secondary)
            .text_sm()
            .when(recording, |d| d.opacity(0.8))
            .cursor_pointer()
            .child(label)
            .on_click(cx.listener(move |this, _, window, cx| {
                let field = this.field_mut(which);
                field.recording = true;
                let handle = field.focus_handle.clone();
                window.focus(&handle);
                cx.notify();
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                if !this.field(which).recording {
                    return;
                }
                if event.keystroke.key == "escape" {
                    this.field_mut(which).recording = false;
                    cx.notify();
                    return;
                }
                let Some(combo) = keystroke_to_hotkey(&event.keystroke) else {
                    return; // bare modifier — keep waiting
                };
                if combo.parse::<global_hotkey::hotkey::HotKey>().is_ok() {
                    let field = this.field_mut(which);
                    field.value = combo;
                    field.recording = false;
                    this.status = SharedString::default();
                } else {
                    this.status = ts!("settings.unsupported_key", combo = combo);
                }
                cx.notify();
            }))
    }
}

/// A labelled section with a muted description line.
fn field(
    label: impl Into<SharedString>,
    hint: impl Into<SharedString>,
    control: impl IntoElement,
) -> gpui::Div {
    let (label, hint) = (label.into(), hint.into());
    v_flex()
        .gap_1()
        .child(div().text_sm().child(label))
        .child(control)
        .child(div().text_xs().opacity(0.55).child(hint))
}

/// A group of fields under a small uppercase heading.
fn section(title: SharedString, cx: &Context<SettingsView>) -> gpui::Div {
    v_flex().gap_3().child(
        div()
            .text_xs()
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(cx.theme().muted_foreground)
            .child(title),
    )
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = v_flex()
            .gap_1()
            .child(
                gpui_component::h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        // currentColor logo tinted with the theme's foreground,
                        // so it follows light/dark like the Fluent tray colors.
                        gpui::svg()
                            .path("icons/logo.svg")
                            .size(px(28.0))
                            .text_color(cx.theme().foreground),
                    )
                    .child(div().text_xl().child(ts!("settings.title")))
                    .child(div().flex_1())
                    .child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded(px(6.0))
                            .bg(cx.theme().secondary)
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                    ),
            )
            .child(div().text_sm().opacity(0.7).child(ts!("settings.tagline")));

        let is_wayland = cfg!(target_os = "linux") && std::env::var("WAYLAND_DISPLAY").is_ok();

        let dictation_hint = if is_wayland {
            ts!("settings.hotkey.dictation_hint_wayland")
        } else {
            ts!("settings.hotkey.dictation_hint")
        };

        let model_status = if models::model_installed() {
            ts!("settings.model.installed")
        } else {
            ts!("settings.model.missing")
        };

        v_flex()
            .size_full()
            .p_6()
            .gap_5()
            .bg(cx.theme().background)
            .child(header)
            .child(
                section(ts!("settings.section.shortcuts"), cx)
                    .child(field(
                        ts!("settings.hotkey.dictation"),
                        dictation_hint,
                        self.recorder(Which::Dictation, cx),
                    ))
                    .child(field(
                        ts!("settings.hotkey.paste"),
                        ts!("settings.hotkey.paste_hint"),
                        self.recorder(Which::PasteLast, cx),
                    ))
                    .child(field(
                        ts!("settings.hotkey.grunt"),
                        ts!("settings.hotkey.grunt_hint"),
                        self.recorder(Which::Grunt, cx),
                    )),
            )
            .child(
                section(ts!("settings.section.behavior"), cx)
                    .child(
                        Checkbox::new("voice-commands")
                            .label(ts!("settings.check.voice_commands"))
                            .checked(self.voice_commands)
                            .on_click(cx.listener(|this, checked: &bool, _, _| {
                                this.voice_commands = *checked;
                            })),
                    )
                    .child(
                        Checkbox::new("remove-fillers")
                            .label(ts!("settings.check.remove_fillers"))
                            .checked(self.remove_fillers)
                            .on_click(cx.listener(|this, checked: &bool, _, _| {
                                this.remove_fillers = *checked;
                            })),
                    )
                    .child(
                        Checkbox::new("collapse-repeats")
                            .label(ts!("settings.check.collapse_repeats"))
                            .checked(self.collapse_repeats)
                            .on_click(cx.listener(|this, checked: &bool, _, _| {
                                this.collapse_repeats = *checked;
                            })),
                    )
                    .child(
                        Checkbox::new("self-correction")
                            .label(ts!("settings.check.self_correction"))
                            .checked(self.self_correction)
                            .on_click(cx.listener(|this, checked: &bool, _, _| {
                                this.self_correction = *checked;
                            })),
                    )
                    .child(
                        Checkbox::new("auto-stop-silence")
                            .label(ts!("settings.check.auto_stop"))
                            .checked(self.auto_stop_silence_ms >= 500)
                            .on_click(cx.listener(|this, checked: &bool, _, _| {
                                this.auto_stop_silence_ms = if *checked {
                                    config::DEFAULT_AUTO_STOP_SILENCE_MS
                                } else {
                                    0
                                };
                            })),
                    )
                    .child({
                        let cb = Checkbox::new("toggle-mode")
                            .label(if is_wayland {
                                ts!("settings.check.toggle_mode_wayland")
                            } else {
                                ts!("settings.check.toggle_mode")
                            })
                            .checked(if is_wayland { true } else { self.toggle_mode });
                        if is_wayland {
                            cb
                        } else {
                            cb.on_click(cx.listener(|this, checked: &bool, _, _| {
                                this.toggle_mode = *checked;
                            }))
                        }
                    }),
            )
            .child(
                section(ts!("settings.section.delivery"), cx)
                    .child(field(
                        ts!("settings.device.label"),
                        ts!("settings.device.hint"),
                        Input::new(&self.input_device),
                    ))
                    .child(
                        Checkbox::new("audio-cues")
                            .label(ts!("settings.check.audio_cues"))
                            .checked(self.audio_cues)
                            .on_click(cx.listener(|this, checked: &bool, _, _| {
                                this.audio_cues = *checked;
                            })),
                    )
                    .child(
                        Checkbox::new("stationary-noise-reduction")
                            .label(ts!("settings.check.noise_reduction"))
                            .checked(self.stationary_noise_reduction)
                            .on_click(cx.listener(|this, checked: &bool, _, _| {
                                this.stationary_noise_reduction = *checked;
                            })),
                    )
                    .child(
                        Checkbox::new("clipboard-only")
                            .label(ts!("settings.check.clipboard_only"))
                            .checked(self.clipboard_only)
                            .on_click(cx.listener(|this, checked: &bool, _, _| {
                                this.clipboard_only = *checked;
                            })),
                    ),
            )
            .child({
                let mut section = section(ts!("settings.section.dictionary"), cx).child(
                    div()
                        .text_xs()
                        .opacity(0.55)
                        .child(ts!("settings.dictionary.hint")),
                );
                for (spoken, written) in self.dictionary.clone() {
                    let label: SharedString = format!("{spoken} → {written}").into();
                    section = section.child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().text_sm().child(label))
                            .child(
                                Button::new(SharedString::from(format!("dict-del-{spoken}")))
                                    .ghost()
                                    .label("✕")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.dictionary.remove(&spoken);
                                        this.status = ts!("settings.dictionary.removed");
                                        cx.notify();
                                    })),
                            ),
                    );
                }
                section.child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().child(Input::new(&self.dict_spoken)))
                        .child(div().flex_1().child(Input::new(&self.dict_written)))
                        .child(
                            Button::new("dict-add")
                                .label(ts!("settings.dictionary.add"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.add_dict_entry(window, cx);
                                    cx.notify();
                                })),
                        ),
                )
            })
            .child(
                Button::new("save")
                    .primary()
                    .label(ts!("settings.save"))
                    .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
            )
            .child(div().text_sm().child(self.status.clone()))
            .child(div().flex_1())
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(model_status),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ks(control: bool, alt: bool, shift: bool, key: &str) -> Keystroke {
        Keystroke {
            modifiers: gpui::Modifiers {
                control,
                alt,
                shift,
                ..Default::default()
            },
            key: key.to_string(),
            key_char: None,
        }
    }

    #[test]
    fn keystroke_maps_to_parsable_hotkeys() {
        for (stroke, expected) in [
            (ks(true, true, false, "space"), "ctrl+alt+Space"),
            (ks(false, false, false, "f9"), "F9"),
            (ks(false, true, true, "z"), "alt+shift+Z"),
            (ks(true, false, false, "pageup"), "ctrl+Pageup"),
        ] {
            let combo = keystroke_to_hotkey(&stroke).unwrap();
            assert_eq!(combo, expected);
            assert!(combo.parse::<global_hotkey::hotkey::HotKey>().is_ok());
        }
    }

    #[test]
    fn bare_modifiers_keep_waiting() {
        assert!(keystroke_to_hotkey(&ks(true, false, false, "control")).is_none());
        assert!(keystroke_to_hotkey(&ks(false, false, true, "shift")).is_none());
    }
}
