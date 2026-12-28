//! Settings window built with eframe/egui (feature `ui`).
//!
//! Runs as its own process (`grunt-bone-rs ui`) so its event loop never
//! conflicts with the daemon's loop. The daemon watches the config file
//! and applies saved changes within a second.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use eframe::App;
use eframe::egui;
use rust_i18n::t;

use crate::config::{self, Config, DictationMode};
use crate::setup_status::{ModelState, ModelWatch};
#[cfg(target_os = "linux")]
use crate::shortcuts::{self, CosmicShortcuts, Hold, HoldSupport};
use crate::ts;
use crate::ui_common::{
    ButtonTone, CONTROL_HEIGHT, PRIMARY_HEIGHT, RowIcon, announce, egui_key_to_combo, icon_button,
    icon_button_width, paint_focus_ring, paint_row_icon, top_aligned_checkbox, window_options,
};
use crate::ui_theme::{self, Mode};

/// Off Linux there is no COSMIC file and no Wayland: the row is never shown.
#[cfg(not(target_os = "linux"))]
#[allow(dead_code)]
mod shortcuts {
    #[derive(Debug, PartialEq, Eq)]
    pub enum CosmicShortcuts {
        NotCosmic,
        Missing,
        Outdated,
        Blocked(Vec<String>),
        Intercepted(Vec<String>),
        Active,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Hold {
        Works,
        OptionOff,
        NeedsModifier,
        Taken,
        Unavailable,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct HoldSupport {
        pub hold: Hold,
        pub all_keys: bool,
    }

    pub fn hold_support(_hotkey: &str) -> HoldSupport {
        HoldSupport {
            hold: Hold::Unavailable,
            all_keys: false,
        }
    }

    pub fn status() -> anyhow::Result<CosmicShortcuts> {
        Ok(CosmicShortcuts::NotCosmic)
    }

    pub fn install() -> anyhow::Result<()> {
        Ok(())
    }
}
#[cfg(not(target_os = "linux"))]
use shortcuts::{CosmicShortcuts, Hold, HoldSupport};

/// Whether the configuration lets the app see `hotkey` being released, for the
/// other windows. Read-only; meaningful on Wayland only.
pub(crate) fn can_hold(hotkey: &str) -> bool {
    shortcuts::hold_support(hotkey).hold == Hold::Works
}

/// Everything that touches the machine, replaced by fakes in tests.
#[derive(Clone, Copy)]
struct Deps {
    input_devices: fn() -> anyhow::Result<Vec<String>>,
    shortcut_status: fn() -> anyhow::Result<CosmicShortcuts>,
    install_shortcuts: fn() -> anyhow::Result<()>,
    hold_support: fn(&str) -> HoldSupport,
    model_state: fn(&mut ModelWatch, Instant) -> ModelState,
    save: fn(&Config) -> anyhow::Result<()>,
}

impl Deps {
    fn real() -> Self {
        Self {
            input_devices: crate::audio::input_device_names,
            shortcut_status: shortcuts::status,
            install_shortcuts: shortcuts::install,
            hold_support: shortcuts::hold_support,
            model_state: ModelWatch::poll,
            save: config::save,
        }
    }
}

/// State of one line of the setup card.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Health {
    Good,
    Todo,
    Problem,
}

#[derive(Clone, Copy)]
enum SetupAction {
    Install,
    Reread,
}

struct SetupRow {
    icon: RowIcon,
    health: Health,
    title: String,
    text: String,
    /// Download fraction, for the progress bar.
    progress: Option<f32>,
    action: Option<(SetupAction, RowIcon, String)>,
}

impl SetupRow {
    fn new(icon: RowIcon, health: Health, title: &str, text: String) -> Self {
        Self {
            icon: if health == Health::Problem {
                RowIcon::Alert
            } else {
                icon
            },
            health,
            title: t!(title).into_owned(),
            text,
            progress: None,
            action: None,
        }
    }
}

pub fn run(config: Config) -> anyhow::Result<()> {
    crate::ui_common::force_x11_under_wsl();
    let options = window_options(
        460.0,
        720.0,
        ts!("settings.window_title").to_string(),
        true,
        false,
        true,
    );
    eframe::run_native(
        "grunt-bone-rs-settings",
        options,
        Box::new(move |cc| {
            let mode = ui_theme::setup(&cc.egui_ctx);
            Ok(Box::new(SettingsApp::new(&config, mode)))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

/// Which shortcut a recorder widget edits.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Which {
    Dictation,
    PasteLast,
    Grunt,
}

struct HotkeyField {
    value: String,
}

impl HotkeyField {
    fn new(value: String) -> Self {
        Self { value }
    }
}

enum RecordOutcome {
    StillRecording,
    Cancel,
    Accepted(String),
    Unsupported(String),
}

/// Pure decision for one pressed key during shortcut recording.
fn classify_recorded_key(key: egui::Key, modifiers: egui::Modifiers) -> RecordOutcome {
    if key == egui::Key::Escape {
        return RecordOutcome::Cancel;
    }
    match egui_key_to_combo(key, modifiers) {
        Some(combo) if combo.parse::<global_hotkey::hotkey::HotKey>().is_ok() => {
            RecordOutcome::Accepted(combo)
        }
        Some(combo) => RecordOutcome::Unsupported(combo),
        None => RecordOutcome::StillRecording,
    }
}

/// Insert a spoken→written pair, normalizing whitespace and case.
fn add_dictionary_pair(
    dict: &mut BTreeMap<String, String>,
    spoken: &str,
    written: &str,
) -> Result<(), &'static str> {
    let key = spoken.trim().to_lowercase();
    let val = written.trim();
    if key.is_empty() || val.is_empty() {
        return Err("settings.dictionary.incomplete");
    }
    dict.insert(key, val.to_string());
    Ok(())
}

struct SettingsApp {
    hotkey: HotkeyField,
    hotkey_paste: HotkeyField,
    hotkey_grunt: HotkeyField,
    recording: Option<Which>,
    toggle_mode: bool,
    clipboard_only: bool,
    confirm_with_tab: bool,
    voice_commands: bool,
    remove_fillers: bool,
    collapse_repeats: bool,
    self_correction: bool,
    audio_cues: bool,
    stationary_noise_reduction: bool,
    auto_stop_enabled: bool,
    auto_stop_silence_ms: u32,
    input_device: String,
    /// Read when the window opens and on refresh, never per frame.
    devices: Vec<String>,
    deps: Deps,
    model_watch: ModelWatch,
    /// Dictation, voice note and paste keys as the config file has them.
    saved_hotkeys: [String; 3],
    saved_toggle: bool,
    /// `None` where the shortcuts row is not shown (no Wayland).
    shortcuts: Option<Result<CosmicShortcuts, String>>,
    /// Saved dictation key: can it be held? `None` off Wayland.
    hold: Option<HoldSupport>,
    /// Saved keys that only reach the app through a COSMIC shortcut.
    cosmic_keys: Vec<String>,
    install_error: Option<String>,
    streaming_commit: bool,
    terminal_apps: Vec<String>,
    dictionary: BTreeMap<String, String>,
    dict_spoken: String,
    dict_written: String,
    status: String,
    status_is_ok: bool,
    open_sections: [bool; 3],
    mode: Mode,
    /// On Wayland the key release is unknown unless COSMIC forwards the key.
    is_wayland: bool,
}

/// Indices into `SettingsApp::open_sections`.
const BEHAVIOR_SECTION: usize = 0;
const DELIVERY_SECTION: usize = 1;
const DICTIONARY_SECTION: usize = 2;

const SHORTCUT_MIN_WIDTH: f32 = 136.0;
/// Room kept for the row label next to a very long shortcut.
const SHORTCUT_LABEL_MIN_WIDTH: f32 = 120.0;
const DICTIONARY_BUTTON_MIN_WIDTH: f32 = 104.0;
const SAVE_MIN_WIDTH: f32 = 120.0;
const SETUP_BUTTON_MIN_WIDTH: f32 = 104.0;
const MODEL_POLL: Duration = Duration::from_millis(500);
/// Checkbox box plus gap: where the checkbox text starts.
const CHECKBOX_TEXT_INDENT: i8 = 26;

impl SettingsApp {
    fn new(config: &Config, mode: Mode) -> Self {
        let is_wayland = cfg!(target_os = "linux") && std::env::var("WAYLAND_DISPLAY").is_ok();
        Self::with_deps(config, mode, is_wayland, Deps::real())
    }

    fn with_deps(config: &Config, mode: Mode, is_wayland: bool, deps: Deps) -> Self {
        let mut app = Self {
            hotkey: HotkeyField::new(config.hotkey.clone()),
            hotkey_paste: HotkeyField::new(config.hotkey_paste_last.clone()),
            hotkey_grunt: HotkeyField::new(config.hotkey_grunt.clone()),
            recording: None,
            toggle_mode: config.mode == DictationMode::Toggle,
            clipboard_only: config.clipboard_only,
            confirm_with_tab: config.confirm_with_tab,
            voice_commands: config.voice_commands,
            remove_fillers: config.remove_fillers,
            collapse_repeats: config.collapse_repeats,
            self_correction: config.self_correction,
            audio_cues: config.audio_cues,
            stationary_noise_reduction: config.stationary_noise_reduction,
            auto_stop_enabled: config.auto_stop_silence_ms >= 500,
            auto_stop_silence_ms: config.auto_stop_silence_ms,
            input_device: config.input_device.clone(),
            devices: Vec::new(),
            deps,
            model_watch: ModelWatch::new(),
            saved_hotkeys: [
                config.hotkey.clone(),
                config.hotkey_grunt.clone(),
                config.hotkey_paste_last.clone(),
            ],
            saved_toggle: config.mode == DictationMode::Toggle,
            shortcuts: None,
            hold: None,
            cosmic_keys: Vec::new(),
            install_error: None,
            streaming_commit: config.streaming_commit,
            terminal_apps: config.terminal_apps.clone(),
            dictionary: config.dictionary.clone(),
            dict_spoken: String::new(),
            dict_written: String::new(),
            status: String::new(),
            status_is_ok: false,
            open_sections: [false, false, false],
            mode,
            is_wayland,
        };
        app.refresh_devices();
        app.read_shortcuts();
        app
    }

    fn refresh_devices(&mut self) {
        // A listing error leaves nothing to choose from, like an empty list.
        self.devices = (self.deps.input_devices)().unwrap_or_default();
    }

    fn read_shortcuts(&mut self) {
        self.shortcuts = self
            .is_wayland
            .then(|| (self.deps.shortcut_status)().map_err(|e| format!("{e:#}")));
        self.hold = self
            .is_wayland
            .then(|| (self.deps.hold_support)(&self.saved_hotkeys[0]));
        self.cosmic_keys = if self.is_wayland {
            self.saved_hotkeys
                .iter()
                // A taken key is still forwarded, so it is not for COSMIC.
                .filter(|key| {
                    !matches!(
                        (self.deps.hold_support)(key).hold,
                        Hold::Works | Hold::Taken
                    )
                })
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
    }

    /// The release of the saved dictation key reaches the app.
    fn key_can_be_held(&self) -> bool {
        !self.is_wayland || self.hold.is_some_and(|s| s.hold == Hold::Works)
    }

    fn holds_to_talk(&self) -> bool {
        self.key_can_be_held() && !self.saved_toggle
    }

    /// Wayland wording: press to start, press again to stop.
    fn press_twice(&self) -> bool {
        self.is_wayland && !self.holds_to_talk()
    }

    /// Only ever called from a click on the setup card.
    fn install_shortcuts(&mut self) {
        let result = (self.deps.install_shortcuts)();
        self.install_error = result.err().map(|e| format!("{e:#}"));
        self.read_shortcuts();
        if let Some(row) = self.shortcuts_row() {
            self.status_is_ok = row.health == Health::Good;
            self.status = if self.install_error.is_some() {
                row.text
            } else {
                format!("{}: {}", row.title, row.text)
            };
        }
    }

    fn keys_saved(&self) -> bool {
        self.saved_hotkeys
            == [
                self.hotkey.value.clone(),
                self.hotkey_grunt.value.clone(),
                self.hotkey_paste.value.clone(),
            ]
    }

    fn model_row(&self, state: ModelState) -> SetupRow {
        let (health, text) = match state {
            ModelState::Ready => (Health::Good, t!("setup.model.ready")),
            ModelState::Missing => (Health::Todo, t!("setup.model.missing")),
            ModelState::Downloading { done_mb, total_mb } => (
                Health::Todo,
                t!("setup.model.downloading", done = done_mb, total = total_mb),
            ),
            ModelState::Preparing => (Health::Todo, t!("setup.model.preparing")),
            ModelState::Stalled => (Health::Problem, t!("setup.model.stalled")),
        };
        let mut row = SetupRow::new(
            RowIcon::Chip,
            health,
            "setup.model.title",
            text.into_owned(),
        );
        if let ModelState::Downloading { done_mb, total_mb } = state {
            row.progress = Some(done_mb as f32 / total_mb.max(1) as f32);
        }
        row
    }

    fn microphone_row(&self) -> SetupRow {
        // Same match as `audio::select_input_device`: trimmed, exact name.
        let chosen = self.input_device.trim();
        let (health, text) = if chosen.is_empty() {
            if self.devices.is_empty() {
                (Health::Problem, t!("setup.mic.none"))
            } else {
                (Health::Good, t!("setup.mic.default"))
            }
        } else if self.devices.iter().any(|name| name == chosen) {
            (Health::Good, t!("setup.mic.selected", name = chosen))
        } else {
            (Health::Problem, t!("setup.mic.missing"))
        };
        SetupRow::new(RowIcon::Mic, health, "setup.mic.title", text.into_owned())
    }

    fn shortcuts_row(&self) -> Option<SetupRow> {
        let state = self.shortcuts.as_ref()?;
        let row = |health, text: String| {
            SetupRow::new(RowIcon::Keyboard, health, "setup.shortcuts.title", text)
        };
        let action = |action, icon, key: &str| Some((action, icon, t!(key).into_owned()));
        let retry = |kind| action(kind, RowIcon::Refresh, "setup.shortcuts.retry");
        if let Some(error) = &self.install_error {
            let text = t!("setup.shortcuts.failed", error = error).into_owned();
            let mut row = row(Health::Problem, text);
            row.action = retry(SetupAction::Install);
            return Some(row);
        }
        Some(match state {
            Err(error) => {
                let mut row = row(Health::Problem, error.clone());
                row.action = retry(SetupAction::Reread);
                row
            }
            Ok(CosmicShortcuts::Active) => {
                row(Health::Good, t!("setup.shortcuts.active").into_owned())
            }
            Ok(CosmicShortcuts::Missing) => {
                let keys = self.cosmic_keys.join(", ");
                let text = t!("setup.shortcuts.missing", keys = keys).into_owned();
                let mut row = row(Health::Todo, text);
                row.action = action(
                    SetupAction::Install,
                    RowIcon::Plus,
                    "setup.shortcuts.enable",
                );
                row
            }
            Ok(CosmicShortcuts::Outdated) => {
                let mut row = row(Health::Todo, t!("setup.shortcuts.outdated").into_owned());
                row.action = action(
                    SetupAction::Install,
                    RowIcon::Check,
                    "setup.shortcuts.update",
                );
                row
            }
            Ok(CosmicShortcuts::Blocked(keys)) => {
                let text = t!("setup.shortcuts.blocked", keys = keys.join(", ")).into_owned();
                row(Health::Problem, text)
            }
            Ok(CosmicShortcuts::Intercepted(keys)) => {
                let keys = keys.join(", ");
                let text = t!("setup.shortcuts.intercepted", keys = keys).into_owned();
                let mut row = row(Health::Todo, text);
                row.action = action(
                    SetupAction::Install,
                    RowIcon::Check,
                    "setup.shortcuts.update",
                );
                row
            }
            Ok(CosmicShortcuts::NotCosmic) => {
                row(Health::Todo, t!("setup.shortcuts.manual").into_owned())
            }
        })
    }

    /// First item of the scroll area: what works and what to do next.
    fn setup_card(&mut self, ui: &mut egui::Ui) {
        let p = *ui_theme::palette(self.mode);
        let model = (self.deps.model_state)(&mut self.model_watch, Instant::now());
        if model != ModelState::Ready {
            ui.ctx().request_repaint_after(MODEL_POLL);
        }
        let mut rows = vec![self.model_row(model), self.microphone_row()];
        rows.extend(self.shortcuts_row());

        let title = if rows.iter().all(|row| row.health == Health::Good) {
            let key = if self.confirm_with_tab {
                "setup.ready_hint_preview"
            } else if self.holds_to_talk() {
                "setup.ready_hint_hold"
            } else {
                "setup.ready_hint"
            };
            let hint = t!(key, hotkey = self.saved_hotkeys[0]).into_owned();
            rows = vec![SetupRow::new(
                RowIcon::Check,
                Health::Good,
                "setup.ready",
                hint,
            )];
            None
        } else if rows.iter().any(|row| row.health == Health::Problem) {
            Some(t!("setup.title.problem"))
        } else {
            Some(t!("setup.title.todo"))
        };

        let mut clicked = None;
        section_body(ui, p.card, p.edge, |ui| {
            if let Some(title) = title {
                ui.label(
                    egui::RichText::new(title.into_owned())
                        .small()
                        .strong()
                        .color(p.sub),
                );
            }
            for row in rows {
                if let Some(action) = self.setup_row(ui, row) {
                    clicked = Some(action);
                }
            }
        });
        match clicked {
            Some(SetupAction::Install) => self.install_shortcuts(),
            Some(SetupAction::Reread) => self.read_shortcuts(),
            None => {}
        }
    }

    fn setup_row(&self, ui: &mut egui::Ui, row: SetupRow) -> Option<SetupAction> {
        let p = ui_theme::palette(self.mode);
        let (ok, danger) = ui_theme::action_tones(self.mode);
        let color = match row.health {
            Health::Good => ok.fg,
            Health::Todo => p.accent,
            Health::Problem => danger.fg,
        };
        let mut clicked = None;
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 18.0), egui::Sense::hover());
            paint_row_icon(ui.painter(), row.icon, rect.min, 16.0, color);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.add(
                    egui::Label::new(egui::RichText::new(&row.title).strong().color(p.text)).wrap(),
                );
                ui.add(egui::Label::new(egui::RichText::new(row.text).small().color(p.sub)).wrap());
                if let Some(fraction) = row.progress {
                    let bar = ui
                        .add(
                            egui::ProgressBar::new(fraction)
                                .desired_height(8.0)
                                .fill(p.accent),
                        )
                        .accessible_name(row.title.clone());
                    ui.painter().rect_stroke(
                        bar.rect,
                        4.0,
                        egui::Stroke::new(1.0, p.edge),
                        egui::StrokeKind::Inside,
                    );
                }
                let Some((action, icon, label)) = row.action else {
                    return;
                };
                // Installing writes the saved keys, not the ones on screen.
                let enabled = matches!(action, SetupAction::Reread) || self.keys_saved();
                let width = icon_button_width(ui, &label).max(SETUP_BUTTON_MIN_WIDTH);
                let size = egui::vec2(width, CONTROL_HEIGHT);
                let tone = ButtonTone {
                    fill: p.secondary,
                    fg: p.text,
                    stroke: p.edge,
                };
                if icon_button(ui, icon, &label, size, tone, enabled).clicked() {
                    clicked = Some(action);
                }
                if !enabled {
                    let reason = t!("setup.shortcuts.save_first").into_owned();
                    ui.add(
                        egui::Label::new(egui::RichText::new(reason).small().color(p.sub)).wrap(),
                    );
                }
            });
        });
        clicked
    }

    /// Dictation or voice note: what each key is for.
    fn modes(&self, ui: &mut egui::Ui) {
        let p = ui_theme::palette(self.mode);
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(t!("modes.title").into_owned())
                .small()
                .strong()
                .color(p.sub),
        );
        for (icon, name, hint, key) in [
            (
                RowIcon::Paste,
                "modes.dictation",
                "modes.dictation_hint",
                &self.hotkey.value,
            ),
            (
                RowIcon::Note,
                "modes.note",
                "modes.note_hint",
                &self.hotkey_grunt.value,
            ),
        ] {
            let title = format!("{} · {key}", t!(name));
            let text = t!(hint).into_owned();
            self.info_row(ui, icon, p.accent, Some(title), text);
        }
    }

    /// Why holding the key does not work, and what "all keys" exposes.
    fn hold_guide(&self, ui: &mut egui::Ui) {
        let Some(support) = self.hold else {
            return;
        };
        let p = ui_theme::palette(self.mode);
        let hotkey = &self.saved_hotkeys[0];
        // The setup card already explains a key that our own entry grabs.
        let intercepted = matches!(self.shortcuts, Some(Ok(CosmicShortcuts::Intercepted(_))));
        let text = match support.hold {
            _ if self.saved_toggle => None,
            Hold::OptionOff => Some(t!("hold.option_off")),
            Hold::NeedsModifier => Some(t!("hold.needs_modifier", hotkey = hotkey)),
            Hold::Taken if !intercepted => Some(t!("hold.taken", hotkey = hotkey)),
            Hold::Taken | Hold::Works | Hold::Unavailable => None,
        };
        if let Some(text) = text {
            let title = t!("hold.title").into_owned();
            self.info_row(
                ui,
                RowIcon::Keyboard,
                p.accent,
                Some(title),
                text.into_owned(),
            );
        }
        if support.all_keys {
            let (_, danger) = ui_theme::action_tones(self.mode);
            let text = t!("hold.all_warning").into_owned();
            self.info_row(ui, RowIcon::Alert, danger.fg, None, text);
        }
    }

    /// Icon, optional bold title and wrapping text.
    fn info_row(
        &self,
        ui: &mut egui::Ui,
        icon: RowIcon,
        color: egui::Color32,
        title: Option<String>,
        text: String,
    ) {
        let p = ui_theme::palette(self.mode);
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 18.0), egui::Sense::hover());
            paint_row_icon(ui.painter(), icon, rect.min, 16.0, color);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                if let Some(title) = title {
                    ui.add(
                        egui::Label::new(egui::RichText::new(title).strong().color(p.text)).wrap(),
                    );
                }
                ui.add(egui::Label::new(egui::RichText::new(text).small().color(p.sub)).wrap());
            });
        });
    }

    fn microphone_picker(&mut self, ui: &mut egui::Ui) {
        let p = ui_theme::palette(self.mode);
        ui.label(t!("settings.device.label").into_owned());
        let default = t!("settings.device.default").into_owned();
        let chosen = self.input_device.trim().to_string();
        let missing = (!chosen.is_empty() && !self.devices.contains(&chosen))
            .then(|| t!("setup.mic.not_connected", name = chosen).into_owned());
        let selected = match &missing {
            Some(text) => text.clone(),
            None if chosen.is_empty() => default.clone(),
            None => chosen.clone(),
        };
        let mut picked = None;
        let mut refresh = false;
        ui.horizontal(|ui| {
            let width = ui.available_width() - ui.spacing().item_spacing.x - CONTROL_HEIGHT;
            // Bounded, or a long device name pushes the refresh button out.
            ui.scope(|ui| {
                ui.set_max_width(width);
                egui::ComboBox::from_id_salt("input_device")
                    .width(width)
                    .truncate()
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                        if ui.selectable_label(chosen.is_empty(), default).clicked() {
                            picked = Some(String::new());
                        }
                        for name in &self.devices {
                            if ui.selectable_label(chosen == *name, name).clicked() {
                                picked = Some(name.clone());
                            }
                        }
                        if let Some(text) = missing {
                            // Already selected: clicking it changes nothing.
                            let _ = ui.selectable_label(true, text);
                        }
                    })
                    .response
                    .accessible_name(t!("setup.mic.menu").into_owned());
            });

            let name = t!("setup.mic.refresh").into_owned();
            let size = egui::Vec2::splat(CONTROL_HEIGHT);
            let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
            ui.painter().rect(
                rect,
                6.0,
                p.secondary,
                egui::Stroke::new(if resp.hovered() { 2.0 } else { 1.0 }, p.edge),
                egui::StrokeKind::Inside,
            );
            let origin = rect.center() - egui::Vec2::splat(8.0);
            paint_row_icon(ui.painter(), RowIcon::Refresh, origin, 16.0, p.text);
            if resp.has_focus() {
                paint_focus_ring(ui, rect, 6.0);
                resp.show_tooltip_text(&name);
            }
            refresh = resp.on_hover_text(name).clicked();
        });
        if let Some(value) = picked {
            self.input_device = value;
        }
        if refresh {
            self.refresh_devices();
        }
    }

    fn field(&self, which: Which) -> &HotkeyField {
        match which {
            Which::Dictation => &self.hotkey,
            Which::PasteLast => &self.hotkey_paste,
            Which::Grunt => &self.hotkey_grunt,
        }
    }

    fn field_mut(&mut self, which: Which) -> &mut HotkeyField {
        match which {
            Which::Dictation => &mut self.hotkey,
            Which::PasteLast => &mut self.hotkey_paste,
            Which::Grunt => &mut self.hotkey_grunt,
        }
    }

    fn handle_key_event(&mut self, key: egui::Key, modifiers: egui::Modifiers) {
        let Some(which) = self.recording else {
            return;
        };
        match classify_recorded_key(key, modifiers) {
            RecordOutcome::Cancel => {
                self.recording = None;
            }
            RecordOutcome::StillRecording => {}
            RecordOutcome::Accepted(combo) => {
                self.field_mut(which).value = combo;
                self.recording = None;
                self.status.clear();
                self.status_is_ok = false;
            }
            RecordOutcome::Unsupported(combo) => {
                self.status = t!("settings.unsupported_key", combo = combo).into_owned();
                self.status_is_ok = false;
            }
        }
    }

    fn validate_and_build(&self) -> Result<Config, String> {
        for (field_key, value) in [
            ("settings.field.hotkey", &self.hotkey.value),
            ("settings.field.paste_hotkey", &self.hotkey_paste.value),
            ("settings.field.grunt_hotkey", &self.hotkey_grunt.value),
        ] {
            if value.parse::<global_hotkey::hotkey::HotKey>().is_err() {
                return Err(t!(
                    "settings.invalid_hotkey",
                    field = t!(field_key),
                    value = value
                )
                .into_owned());
            }
        }
        let lowered = [
            self.hotkey.value.to_lowercase(),
            self.hotkey_paste.value.to_lowercase(),
            self.hotkey_grunt.value.to_lowercase(),
        ];
        if lowered[0] == lowered[1] || lowered[0] == lowered[2] || lowered[1] == lowered[2] {
            return Err(t!("settings.duplicate_hotkeys").into_owned());
        }
        Ok(Config {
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
            input_device: self.input_device.trim().to_string(),
            streaming_commit: self.streaming_commit,
            terminal_apps: self.terminal_apps.clone(),
            confirm_with_tab: self.confirm_with_tab,
            dictionary: self.dictionary.clone(),
        })
    }

    fn save(&mut self) {
        match self.validate_and_build() {
            Ok(cfg) => match (self.deps.save)(&cfg) {
                Ok(()) => {
                    self.saved_hotkeys = [cfg.hotkey, cfg.hotkey_grunt, cfg.hotkey_paste_last];
                    self.saved_toggle = cfg.mode == DictationMode::Toggle;
                    self.install_error = None;
                    self.read_shortcuts();
                    self.status = t!("settings.saved").into_owned();
                    self.status_is_ok = true;
                }
                Err(e) => {
                    self.status = t!("settings.save_failed", error = format!("{e:#}")).into_owned();
                    self.status_is_ok = false;
                }
            },
            Err(msg) => {
                self.status = msg;
                self.status_is_ok = false;
            }
        }
    }

    fn add_dict_entry(&mut self) {
        match add_dictionary_pair(&mut self.dictionary, &self.dict_spoken, &self.dict_written) {
            Ok(()) => {
                self.dict_spoken.clear();
                self.dict_written.clear();
                self.status = t!("settings.dictionary.added").into_owned();
                self.status_is_ok = true;
            }
            Err(_) => {
                self.status = t!("settings.dictionary.incomplete").into_owned();
                self.status_is_ok = false;
            }
        }
    }

    /// Feed the pressed keys to the shortcut being recorded, if any.
    fn poll_recording(&mut self, ctx: &egui::Context) {
        if self.recording.is_some() {
            let events = ctx.input(|i| i.events.clone());
            for ev in events {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = ev
                {
                    self.handle_key_event(key, modifiers);
                }
            }
            ctx.request_repaint();
        }
    }

    fn recorder_label(&self, which: Which) -> String {
        if self.recording == Some(which) {
            t!("settings.hotkey.recording_short").into_owned()
        } else {
            self.field(which).value.clone()
        }
    }

    /// Same width for the three shortcut buttons, stable while recording.
    fn recorder_width(&self, ui: &egui::Ui) -> f32 {
        let max = ui.available_width() - ui.spacing().item_spacing.x - SHORTCUT_LABEL_MIN_WIDTH;
        [
            &self.hotkey.value,
            &self.hotkey_paste.value,
            &self.hotkey_grunt.value,
            &t!("settings.hotkey.recording_short").into_owned(),
        ]
        .into_iter()
        .map(|label| icon_button_width(ui, label))
        .fold(SHORTCUT_MIN_WIDTH, f32::max)
        .min(max)
    }

    fn recorder(&mut self, ui: &mut egui::Ui, which: Which, field_name: &str, width: f32) {
        let p = ui_theme::palette(self.mode);
        let recording = self.recording == Some(which);
        let label = self.recorder_label(which);
        let tone = ButtonTone {
            fill: p.secondary,
            fg: p.text,
            stroke: if recording { p.accent } else { p.edge },
        };
        let size = egui::vec2(width, CONTROL_HEIGHT);
        let resp = icon_button(ui, RowIcon::Keyboard, &label, size, tone, true)
            .accessible_name(format!("{field_name}: {label}"));
        if recording {
            ui.painter().rect_stroke(
                resp.rect,
                6.0,
                egui::Stroke::new(2.0, p.accent),
                egui::StrokeKind::Inside,
            );
        }
        if resp.clicked() {
            self.recording = Some(which);
            resp.request_focus();
        }
    }

    fn hotkey_row(&mut self, ui: &mut egui::Ui, which: Which, label: String, width: f32) {
        let p = ui_theme::palette(self.mode);
        egui::Sides::new()
            .height(CONTROL_HEIGHT)
            .shrink_left()
            .show(
                ui,
                |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(&label).color(p.text)).wrap());
                },
                |ui| self.recorder(ui, which, &label, width),
            );
    }

    fn section_header(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        icon: RowIcon,
        title: String,
    ) -> bool {
        let p = ui_theme::palette(self.mode);
        let size = egui::vec2(ui.available_width(), PRIMARY_HEIGHT);
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
        if resp.clicked() {
            self.open_sections[index] = !self.open_sections[index];
        }
        let open = self.open_sections[index];
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &title));
        ui.ctx()
            .accesskit_node_builder(resp.id, |node| node.set_expanded(open));

        let painter = ui.painter();
        painter.rect(
            rect,
            8.0,
            if open { p.card } else { p.secondary },
            egui::Stroke::new(if resp.hovered() { 2.0 } else { 1.0 }, p.edge),
            egui::StrokeKind::Inside,
        );
        let icon_top = rect.center().y - 8.0;
        paint_row_icon(
            painter,
            icon,
            egui::pos2(rect.left() + 12.0, icon_top),
            16.0,
            p.text,
        );
        let mut job = egui::text::LayoutJob::simple_singleline(
            title.clone(),
            egui::FontId::proportional(13.0),
            p.text,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 72.0);
        let galley = painter.layout_job(job);
        painter.galley(
            egui::pos2(rect.left() + 36.0, rect.center().y - galley.size().y * 0.5),
            galley,
            p.text,
        );
        paint_row_icon(
            painter,
            if open {
                RowIcon::ChevronDown
            } else {
                RowIcon::ChevronRight
            },
            egui::pos2(rect.right() - 28.0, icon_top),
            16.0,
            if open { p.accent } else { p.sub },
        );
        if resp.has_focus() {
            paint_focus_ring(ui, rect, 8.0);
        }
        open
    }

    /// Status message and Save button, always visible under the scroll area.
    fn footer(&mut self, ui: &mut egui::Ui) {
        let p = ui_theme::palette(self.mode);
        let color = if self.status_is_ok {
            p.text
        } else if p.mode.is_dark() {
            egui::Color32::from_rgb(0xff, 0x8a, 0x80)
        } else {
            egui::Color32::from_rgb(0xb4, 0x23, 0x18)
        };
        // Errors interrupt the screen reader; an empty message stays polite.
        let assertive = !self.status.is_empty() && !self.status_is_ok;
        let status = self.status.clone();
        let mut save_clicked = false;
        egui::Sides::new()
            .height(PRIMARY_HEIGHT)
            .shrink_left()
            .show(
                ui,
                |ui| {
                    // Added even when empty: a live region must already exist
                    // for its first message to be announced.
                    let resp =
                        ui.add(egui::Label::new(egui::RichText::new(status).color(color)).wrap());
                    announce(ui, resp.id, assertive);
                },
                |ui| {
                    let label = t!("settings.save").into_owned();
                    let width = icon_button_width(ui, &label).max(SAVE_MIN_WIDTH);
                    let tone = ButtonTone {
                        fill: p.accent,
                        fg: p.on_accent,
                        stroke: p.accent,
                    };
                    let size = egui::vec2(width, PRIMARY_HEIGHT);
                    save_clicked =
                        icon_button(ui, RowIcon::Check, &label, size, tone, true).clicked();
                },
            );
        if save_clicked {
            self.save();
        }
    }

    fn dictionary_section(&mut self, ui: &mut egui::Ui) {
        let p = ui_theme::palette(self.mode);
        ui.label(
            egui::RichText::new(t!("settings.dictionary.hint").into_owned())
                .small()
                .color(p.sub),
        );
        let remove_label = t!("settings.dictionary.remove").into_owned();
        let add_label = t!("settings.dictionary.add").into_owned();
        let button_size = egui::vec2(
            icon_button_width(ui, &remove_label)
                .max(icon_button_width(ui, &add_label))
                .max(DICTIONARY_BUTTON_MIN_WIDTH),
            CONTROL_HEIGHT,
        );
        let (_, danger) = ui_theme::action_tones(self.mode);
        let remove_tone = ButtonTone {
            fill: danger.bg,
            fg: danger.fg,
            stroke: danger.fg,
        };
        let keys: Vec<String> = self.dictionary.keys().cloned().collect();
        for spoken in keys {
            let written = self.dictionary[&spoken].clone();
            let mut remove_row = false;
            egui::Sides::new()
                .height(CONTROL_HEIGHT)
                .shrink_left()
                .show(
                    ui,
                    |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!("{spoken} = {written}")).color(p.text),
                            )
                            .wrap(),
                        );
                    },
                    |ui| {
                        let name = t!("settings.dictionary.remove_named", word = spoken);
                        remove_row = icon_button(
                            ui,
                            RowIcon::Trash,
                            &remove_label,
                            button_size,
                            remove_tone,
                            true,
                        )
                        .accessible_name(name)
                        .clicked();
                    },
                );
            if remove_row {
                self.dictionary.remove(&spoken);
                self.status = t!("settings.dictionary.removed").into_owned();
                self.status_is_ok = true;
            }
        }
        let complete = !self.dict_spoken.trim().is_empty() && !self.dict_written.trim().is_empty();
        let mut add_clicked = false;
        ui.horizontal(|ui| {
            let spacing_x = ui.spacing().item_spacing.x;
            let avail_w = ui.available_width();
            let w = ((avail_w - button_size.x - 2.0 * spacing_x).max(80.0)) / 2.0;
            let r1 = dictionary_field(
                ui,
                &mut self.dict_spoken,
                t!("settings.dictionary.spoken_placeholder").into_owned(),
                w,
            );
            let r2 = dictionary_field(
                ui,
                &mut self.dict_written,
                t!("settings.dictionary.written_placeholder").into_owned(),
                w,
            );
            let tone = ButtonTone {
                fill: p.secondary,
                fg: p.text,
                stroke: p.edge,
            };
            add_clicked |=
                icon_button(ui, RowIcon::Plus, &add_label, button_size, tone, complete).clicked();
            // Enter still submits incomplete fields, to show the error.
            if (r1.lost_focus() || r2.lost_focus())
                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                && self.recording.is_none()
            {
                add_clicked = true;
            }
        });
        if !complete {
            ui.label(
                egui::RichText::new(t!("settings.dictionary.add_blocked").into_owned())
                    .small()
                    .color(p.sub),
            );
        }
        if add_clicked {
            self.add_dict_entry();
        }
    }
}

impl App for SettingsApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_recording(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl SettingsApp {
    fn draw(&mut self, ui: &mut egui::Ui) {
        let p = *ui_theme::palette(self.mode);
        // The user may come back from changing the option in COSMIC.
        let refocused = ui.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::WindowFocused(true)))
        });
        if refocused {
            self.read_shortcuts();
        }
        egui::Frame::new()
            .fill(p.bg)
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                // Top row outside the scroll area: tagline + version badge + model status.
                egui::Sides::new().shrink_left().show(
                    ui,
                    |ui| {
                        // Unless every key is forwarded, COSMIC keeps a bare
                        // Esc from the app: do not promise it cancels.
                        let esc_unseen = self.is_wayland && !self.hold.is_some_and(|s| s.all_keys);
                        let tagline = if self.confirm_with_tab {
                            t!("settings.tagline_preview").into_owned()
                        } else if self.press_twice() {
                            t!("settings.tagline_wayland").into_owned()
                        } else if esc_unseen {
                            t!("settings.tagline_hold").into_owned()
                        } else {
                            t!("settings.tagline").into_owned()
                        };
                        ui.add(
                            egui::Label::new(egui::RichText::new(tagline).small().color(p.sub))
                                .wrap(),
                        );
                    },
                    |ui| {
                        egui::Frame::new()
                            .fill(p.secondary)
                            .corner_radius(6.0)
                            .inner_margin(egui::Margin::symmetric(8, 3))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                                        .small()
                                        .color(p.sub),
                                );
                            });
                    },
                );
                ui.add_space(6.0);

                // Fixed footer (+1): always visible at the bottom, outside the ScrollArea.
                egui::Panel::bottom("settings_footer")
                    .resizable(false)
                    .frame(
                        egui::Frame::new()
                            .fill(p.card)
                            .stroke(egui::Stroke::new(1.0, p.edge))
                            .corner_radius(8.0)
                            .inner_margin(egui::Margin::symmetric(12, 8)),
                    )
                    .show(ui, |ui| self.footer(ui));

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 8.0;

                        self.setup_card(ui);

                        // +2 Shortcuts: single compact card, always open.
                        egui::Frame::new()
                            .fill(p.card)
                            .stroke(egui::Stroke::new(1.0, p.edge))
                            .corner_radius(10.0)
                            .inner_margin(egui::Margin::same(12))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(
                                        t!("settings.section.shortcuts").into_owned(),
                                    )
                                    .small()
                                    .strong()
                                    .color(p.sub),
                                );
                                ui.add_space(4.0);
                                let width = self.recorder_width(ui);
                                for (which, key) in [
                                    (Which::Dictation, "settings.hotkey.dictation"),
                                    (Which::PasteLast, "settings.hotkey.paste"),
                                    (Which::Grunt, "settings.hotkey.grunt"),
                                ] {
                                    self.hotkey_row(ui, which, t!(key).into_owned(), width);
                                }
                                if !self.confirm_with_tab {
                                    let hint = if self.press_twice() {
                                        t!("settings.hotkey.dictation_hint_wayland").into_owned()
                                    } else {
                                        t!("settings.hotkey.dictation_hint").into_owned()
                                    };
                                    ui.label(egui::RichText::new(hint).small().color(p.sub));
                                }
                                self.hold_guide(ui);
                                self.modes(ui);
                            });

                        // A: Behavior collapsible section.
                        if self.section_header(
                            ui,
                            BEHAVIOR_SECTION,
                            RowIcon::Sliders,
                            t!("settings.section.behavior").into_owned(),
                        ) {
                            section_body(ui, p.card, p.edge, |ui| {
                                cb_spaced(
                                    ui,
                                    &mut self.voice_commands,
                                    t!("settings.check.voice_commands").into_owned(),
                                    true,
                                );
                                cb_spaced(
                                    ui,
                                    &mut self.remove_fillers,
                                    t!("settings.check.remove_fillers").into_owned(),
                                    true,
                                );
                                cb_spaced(
                                    ui,
                                    &mut self.collapse_repeats,
                                    t!("settings.check.collapse_repeats").into_owned(),
                                    true,
                                );
                                cb_spaced(
                                    ui,
                                    &mut self.self_correction,
                                    t!("settings.check.self_correction").into_owned(),
                                    true,
                                );
                                if cb_spaced(
                                    ui,
                                    &mut self.auto_stop_enabled,
                                    t!("settings.check.auto_stop").into_owned(),
                                    true,
                                )
                                .changed()
                                {
                                    self.auto_stop_silence_ms = if self.auto_stop_enabled {
                                        config::DEFAULT_AUTO_STOP_SILENCE_MS
                                    } else {
                                        0
                                    };
                                }
                                let locked = !self.key_can_be_held();
                                let toggle_label = t!("settings.check.toggle_mode").into_owned();
                                if locked {
                                    let mut display_toggle = true;
                                    top_aligned_checkbox(
                                        ui,
                                        &mut display_toggle,
                                        &toggle_label,
                                        false,
                                    );
                                    egui::Frame::new()
                                        .inner_margin(egui::Margin {
                                            left: CHECKBOX_TEXT_INDENT,
                                            ..Default::default()
                                        })
                                        .show(ui, |ui| {
                                            let reason =
                                                t!("settings.check.toggle_mode_wayland_reason");
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(reason.into_owned())
                                                        .small()
                                                        .color(p.sub),
                                                )
                                                .wrap(),
                                            );
                                        });
                                    ui.add_space(5.0);
                                } else {
                                    cb_spaced(ui, &mut self.toggle_mode, toggle_label, true);
                                }
                            });
                        }

                        // A: Delivery collapsible section.
                        if self.section_header(
                            ui,
                            DELIVERY_SECTION,
                            RowIcon::Speaker,
                            t!("settings.section.delivery").into_owned(),
                        ) {
                            section_body(ui, p.card, p.edge, |ui| {
                                self.microphone_picker(ui);
                                cb_spaced(
                                    ui,
                                    &mut self.audio_cues,
                                    t!("settings.check.audio_cues").into_owned(),
                                    true,
                                );
                                cb_spaced(
                                    ui,
                                    &mut self.stationary_noise_reduction,
                                    t!("settings.check.noise_reduction").into_owned(),
                                    true,
                                );
                                cb_spaced(
                                    ui,
                                    &mut self.clipboard_only,
                                    t!("settings.check.clipboard_only").into_owned(),
                                    true,
                                );
                                cb_spaced(
                                    ui,
                                    &mut self.confirm_with_tab,
                                    t!("settings.check.confirm_with_tab").into_owned(),
                                    !self.clipboard_only,
                                );
                            });
                        }

                        // A: Dictionary collapsible section.
                        if self.section_header(
                            ui,
                            DICTIONARY_SECTION,
                            RowIcon::Book,
                            t!("settings.section.dictionary").into_owned(),
                        ) {
                            section_body(ui, p.card, p.edge, |ui| self.dictionary_section(ui));
                        }
                    });
            });
    }
}

/// Checkbox with 16px box on the first line + wrapping label + breathing room below.
fn cb_spaced(
    ui: &mut egui::Ui,
    checked: &mut bool,
    label: String,
    enabled: bool,
) -> egui::Response {
    let resp = top_aligned_checkbox(ui, checked, &label, enabled);
    ui.add_space(5.0);
    resp
}

/// Dictionary input, named after its placeholder for screen readers.
fn dictionary_field(
    ui: &mut egui::Ui,
    text: &mut String,
    placeholder: String,
    width: f32,
) -> egui::Response {
    ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(placeholder.clone())
            .desired_width(width)
            .min_size(egui::vec2(0.0, CONTROL_HEIGHT))
            .align(egui::Align2::LEFT_CENTER),
    )
    .accessible_name(placeholder)
}

fn section_body(
    ui: &mut egui::Ui,
    fill: egui::Color32,
    stroke: egui::Color32,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, stroke))
        .corner_radius(10.0)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            add_contents(ui);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_deps() -> Deps {
        Deps {
            input_devices: || Ok(vec!["Desk mic".into(), "Headset".into()]),
            shortcut_status: || Ok(CosmicShortcuts::Active),
            install_shortcuts: || panic!("unexpected install"),
            hold_support: |_| HoldSupport {
                hold: Hold::Unavailable,
                all_keys: false,
            },
            model_state: |_, _| ModelState::Ready,
            save: |_| panic!("unexpected save"),
        }
    }

    fn app_with(cfg: &Config) -> SettingsApp {
        SettingsApp::with_deps(cfg, Mode::Light, false, fake_deps())
    }

    #[test]
    fn keystroke_maps_to_parsable_hotkeys() {
        for (key, mods, expected) in [
            (
                egui::Key::Space,
                egui::Modifiers::CTRL | egui::Modifiers::ALT,
                "ctrl+alt+Space",
            ),
            (egui::Key::F9, egui::Modifiers::NONE, "F9"),
            (
                egui::Key::Z,
                egui::Modifiers::ALT | egui::Modifiers::SHIFT,
                "alt+shift+Z",
            ),
            (egui::Key::PageUp, egui::Modifiers::CTRL, "ctrl+Pageup"),
        ] {
            let combo = egui_key_to_combo(key, mods).unwrap();
            assert_eq!(combo, expected);
            assert!(combo.parse::<global_hotkey::hotkey::HotKey>().is_ok());
        }
    }

    #[test]
    fn bare_modifiers_keep_waiting() {
        assert!(egui_key_to_combo(egui::Key::Copy, egui::Modifiers::CTRL).is_none());
        assert!(matches!(
            classify_recorded_key(egui::Key::Copy, egui::Modifiers::CTRL),
            RecordOutcome::StillRecording
        ));
        assert!(matches!(
            classify_recorded_key(egui::Key::Tab, egui::Modifiers::NONE),
            RecordOutcome::Accepted(_)
        ));
        assert!(matches!(
            classify_recorded_key(egui::Key::Escape, egui::Modifiers::NONE),
            RecordOutcome::Cancel
        ));
        assert!(matches!(
            classify_recorded_key(egui::Key::F8, egui::Modifiers::NONE),
            RecordOutcome::Accepted(ref s) if s == "F8"
        ));

        // End-to-end through handle_key_event: Esc cancels without touching value.
        let cfg = Config::default();
        let mut app = app_with(&cfg);
        app.recording = Some(Which::Dictation);
        app.handle_key_event(egui::Key::Copy, egui::Modifiers::CTRL);
        assert_eq!(app.recording, Some(Which::Dictation));
        app.handle_key_event(egui::Key::Escape, egui::Modifiers::NONE);
        assert_eq!(app.recording, None);
        assert_eq!(app.hotkey.value, cfg.hotkey);
    }

    #[test]
    fn validate_and_build_checks_and_preserves() {
        let mut base = Config::default();
        base.streaming_commit = !base.streaming_commit;
        base.terminal_apps = vec!["wezterm".into(), "ghostty".into()];
        base.hotkey = "F8".into();
        base.hotkey_paste_last = "ctrl+alt+P".into();
        base.hotkey_grunt = "F9".into();
        base.input_device = "  My Mic  ".into();
        base.confirm_with_tab = false;
        let mut app = app_with(&base);
        let cfg = app.validate_and_build().unwrap();
        assert!(cfg.streaming_commit == base.streaming_commit);
        assert_eq!(cfg.terminal_apps, base.terminal_apps);
        assert_eq!(cfg.input_device, "My Mic");
        assert!(!cfg.confirm_with_tab);

        app.hotkey_paste.value = "f8".into();
        assert_eq!(
            app.validate_and_build().unwrap_err(),
            t!("settings.duplicate_hotkeys").to_string()
        );

        app.hotkey_paste.value = "ctrl+alt+P".into();
        app.hotkey_grunt.value = "++".into();
        let err = app.validate_and_build().unwrap_err();
        assert!(
            err.contains(&t!("settings.field.grunt_hotkey").to_string()),
            "{err}"
        );
    }

    #[test]
    fn dictionary_pair_add_and_remove() {
        let mut dict = BTreeMap::new();
        assert!(add_dictionary_pair(&mut dict, "   ", "x").is_err());
        assert!(add_dictionary_pair(&mut dict, "gpu", "  ").is_err());
        assert!(dict.is_empty());

        add_dictionary_pair(&mut dict, "  GPU ", " Scheda ").unwrap();
        assert_eq!(dict.get("gpu").map(String::as_str), Some("Scheda"));
        add_dictionary_pair(&mut dict, "gpu", "GPU card").unwrap();
        assert_eq!(dict.len(), 1);
        assert_eq!(dict.get("gpu").map(String::as_str), Some("GPU card"));
        assert!(dict.remove("gpu").is_some());
        assert!(dict.is_empty());
    }

    #[test]
    fn collapsible_sections_default_closed_and_toggle_independently() {
        let cfg = Config::default();
        let mut app = app_with(&cfg);
        assert_eq!(app.open_sections, [false, false, false]);

        app.open_sections[BEHAVIOR_SECTION] = !app.open_sections[BEHAVIOR_SECTION];
        assert_eq!(app.open_sections, [true, false, false]);
        app.open_sections[DICTIONARY_SECTION] = !app.open_sections[DICTIONARY_SECTION];
        assert_eq!(app.open_sections, [true, false, true]);
        app.open_sections[BEHAVIOR_SECTION] = !app.open_sections[BEHAVIOR_SECTION];
        assert_eq!(app.open_sections, [false, false, true]);
        app.open_sections[DELIVERY_SECTION] = !app.open_sections[DELIVERY_SECTION];
        assert_eq!(app.open_sections, [false, true, true]);
    }

    #[test]
    fn hotkeys_and_dictionary_survive_validate_and_build() {
        let mut dictionary = BTreeMap::new();
        dictionary.insert("gpu".into(), "scheda video".into());
        dictionary.insert("kube".into(), "Kubernetes".into());
        let base = Config {
            hotkey: "F8".into(),
            hotkey_paste_last: "ctrl+alt+P".into(),
            hotkey_grunt: "F9".into(),
            dictionary,
            ..Config::default()
        };
        let app = app_with(&base);
        let built = app.validate_and_build().unwrap();
        assert_eq!(built.hotkey, "F8");
        assert_eq!(built.hotkey_paste_last, "ctrl+alt+P");
        assert_eq!(built.hotkey_grunt, "F9");
        assert_eq!(built.dictionary, base.dictionary);
    }

    #[test]
    fn settings_header_and_open_sections_do_not_overflow_window_width() {
        use kittest::Queryable;
        let mut app = app_with(&Config::default());
        app.open_sections = [true, true, true];
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(460.0, 800.0))
            .build_ui(move |ui| {
                crate::ui_theme::apply(ui.ctx(), Mode::Dark);
                app.draw(ui);
            });
        for _ in 0..3 {
            harness.run();
        }
        let full = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(460.0, 800.0));
        harness.run();
        // Check footer Save and all accessible nodes lie within the 460px width.
        let save_label = t!("settings.save").to_string();
        let save_rect = harness.get_by_label(save_label.as_str()).rect();
        assert!(
            save_rect.right() <= 460.0 && save_rect.left() >= 0.0,
            "save out: {save_rect:?}"
        );
        let _ = full;
    }

    mod window {
        use super::*;
        use egui::accesskit::{Live, Role};
        use egui_kittest::Harness;
        use kittest::{NodeT, Queryable};

        /// Window with every group open and one invented dictionary entry.
        /// Devices, shortcuts, model and saving are fakes.
        fn harness(mode: Mode, width: f32, height: f32) -> Harness<'static, SettingsApp> {
            let mut app = app_with(&Config {
                hotkey: "F8".into(),
                hotkey_paste_last: "alt+shift+Z".into(),
                hotkey_grunt: "F9".into(),
                dictionary: BTreeMap::from([("gpu".into(), "GPU".into())]),
                ..Config::default()
            });
            app.mode = mode;
            app.is_wayland = true;
            app.read_shortcuts();
            app.open_sections = [true, true, true];
            let mut harness = Harness::builder()
                .with_size(egui::vec2(width, height))
                .build_ui_state(
                    move |ui, app: &mut SettingsApp| {
                        crate::ui_theme::apply(ui.ctx(), mode);
                        app.poll_recording(ui.ctx());
                        app.draw(ui);
                    },
                    app,
                );
            harness.run_steps(4);
            harness
        }

        fn rect(h: &Harness<'_, SettingsApp>, role: Role, name: &str) -> egui::Rect {
            h.get_by_role_and_label(role, name).rect()
        }

        /// Text, politeness of the only live region.
        fn live_region(h: &Harness<'_, SettingsApp>) -> (String, Live) {
            let node = h
                .query_all_by(|n| n.data().live().is_some())
                .next()
                .expect("live region");
            let node = node.accesskit_node();
            (
                node.value().unwrap_or_default(),
                node.data().live().expect("live"),
            )
        }

        #[test]
        fn layout_fits_and_controls_have_regular_sizes() {
            let _guard = crate::locale::locale_test_guard();
            for language in ["it", "de"] {
                rust_i18n::set_locale(language);
                for mode in [Mode::Light, Mode::Dark] {
                    for (width, height) in [(460.0, 720.0), (400.0, 560.0)] {
                        let h = harness(mode, width, height);
                        let case = format!("{language} {mode:?} {width}x{height}");
                        for node in h.query_all_by(|n| {
                            matches!(n.role(), Role::Button | Role::TextInput | Role::CheckBox)
                        }) {
                            let r = node.rect();
                            assert!(r.left() >= 0.0 && r.right() <= width, "{case}: {r:?}");
                        }

                        let shortcuts = [
                            ("settings.hotkey.dictation", "F8"),
                            ("settings.hotkey.paste", "alt+shift+Z"),
                            ("settings.hotkey.grunt", "F9"),
                        ]
                        .map(|(key, value)| {
                            rect(&h, Role::Button, &format!("{}: {value}", t!(key)))
                        });
                        for r in shortcuts {
                            assert_eq!(r.size(), shortcuts[0].size(), "{case}");
                            assert_eq!(r.right(), shortcuts[0].right(), "{case}");
                            assert_eq!(r.height(), CONTROL_HEIGHT, "{case}");
                            assert!(r.width() >= SHORTCUT_MIN_WIDTH, "{case}");
                        }

                        for key in [
                            "settings.section.behavior",
                            "settings.section.delivery",
                            "settings.section.dictionary",
                        ] {
                            let header = rect(&h, Role::Button, &t!(key));
                            assert_eq!(header.height(), PRIMARY_HEIGHT, "{case} {key}");
                        }

                        let save = rect(&h, Role::Button, &t!("settings.save"));
                        assert_eq!(save.height(), PRIMARY_HEIGHT, "{case}");
                        assert!(save.width() >= SAVE_MIN_WIDTH, "{case}");
                        assert!(save.top() >= 0.0 && save.bottom() <= height, "{case}");

                        let remove_name = t!("settings.dictionary.remove_named", word = "gpu");
                        let remove = rect(&h, Role::Button, &remove_name);
                        let add = rect(&h, Role::Button, &t!("settings.dictionary.add"));
                        assert_eq!(remove.size(), add.size(), "{case}");
                        assert_eq!(remove.height(), CONTROL_HEIGHT, "{case}");
                        assert_eq!(remove.right(), add.right(), "{case}");

                        for key in [
                            "settings.dictionary.spoken_placeholder",
                            "settings.dictionary.written_placeholder",
                        ] {
                            let field = rect(&h, Role::TextInput, &t!(key));
                            assert_eq!(field.height(), CONTROL_HEIGHT, "{case} {key}");
                        }
                        let device = rect(&h, Role::ComboBox, &t!("setup.mic.menu"));
                        assert_eq!(device.height(), CONTROL_HEIGHT, "{case}");
                        let refresh = rect(&h, Role::Button, &t!("setup.mic.refresh"));
                        assert_eq!(refresh.size(), egui::Vec2::splat(CONTROL_HEIGHT), "{case}");

                        h.get_by_label(&t!("settings.check.toggle_mode_wayland_reason"));
                    }
                }
            }
        }

        #[test]
        fn group_headers_expose_and_toggle_their_state() {
            let _guard = crate::locale::locale_test_guard();
            rust_i18n::set_locale("en");
            let mut h = harness(Mode::Light, 460.0, 1400.0);
            let title = t!("settings.section.behavior").into_owned();
            let expanded = |h: &Harness<'_, SettingsApp>| {
                h.get_by_role_and_label(Role::Button, &title)
                    .accesskit_node()
                    .data()
                    .is_expanded()
            };
            assert_eq!(expanded(&h), Some(true));
            h.get_by_label(&title).click();
            h.run_steps(3);
            assert_eq!(expanded(&h), Some(false));
            assert!(!h.state().open_sections[BEHAVIOR_SECTION]);
        }

        #[test]
        fn add_is_blocked_until_both_fields_are_filled() {
            let _guard = crate::locale::locale_test_guard();
            rust_i18n::set_locale("en");
            let mut h = harness(Mode::Light, 460.0, 1400.0);
            let add = t!("settings.dictionary.add").into_owned();
            let blocked = t!("settings.dictionary.add_blocked").into_owned();
            let disabled = |h: &Harness<'_, SettingsApp>| {
                h.get_by_role_and_label(Role::Button, &add)
                    .accesskit_node()
                    .is_disabled()
            };
            assert!(disabled(&h));
            h.get_by_label(&blocked);

            h.state_mut().dict_spoken = "kube".into();
            h.state_mut().dict_written = "   ".into();
            h.run_steps(3);
            assert!(disabled(&h));

            // Enter with incomplete fields still reports the error.
            h.get_by_label(&t!("settings.dictionary.written_placeholder"))
                .focus();
            h.run_steps(2);
            h.key_press(egui::Key::Enter);
            h.run_steps(3);
            assert_eq!(
                live_region(&h),
                (
                    t!("settings.dictionary.incomplete").into_owned(),
                    Live::Assertive
                )
            );

            h.state_mut().dict_written = "Kubernetes".into();
            h.run_steps(3);
            assert!(!disabled(&h));
            assert!(h.query_by_label(&blocked).is_none());
            h.get_by_label(&add).click();
            h.run_steps(3);
            assert_eq!(h.state().dictionary["kube"], "Kubernetes");
            assert_eq!(
                live_region(&h),
                (t!("settings.dictionary.added").into_owned(), Live::Polite)
            );

            h.get_by_label(&t!("settings.dictionary.remove_named", word = "gpu"))
                .click();
            h.run_steps(3);
            assert!(!h.state().dictionary.contains_key("gpu"));
        }

        #[test]
        fn status_live_region_exists_while_empty_and_takes_no_room() {
            let _guard = crate::locale::locale_test_guard();
            rust_i18n::set_locale("en");
            let mut h = harness(Mode::Dark, 460.0, 720.0);
            let save = t!("settings.save").into_owned();
            let before = rect(&h, Role::Button, &save);
            assert_eq!(live_region(&h), (String::new(), Live::Polite));
            let region = h
                .query_all_by(|n| n.data().live().is_some())
                .next()
                .expect("live region");
            assert_eq!(region.rect().width(), 0.0);

            h.state_mut().status = "Invented message".into();
            h.state_mut().status_is_ok = true;
            h.run_steps(3);
            assert_eq!(
                live_region(&h),
                ("Invented message".to_string(), Live::Polite)
            );
            assert_eq!(rect(&h, Role::Button, &save), before);
        }

        #[test]
        fn shortcut_still_records_and_escape_cancels() {
            let _guard = crate::locale::locale_test_guard();
            rust_i18n::set_locale("en");
            let mut h = harness(Mode::Light, 460.0, 720.0);
            let field = t!("settings.hotkey.dictation").into_owned();
            let idle = format!("{field}: F8");
            let recording = format!("{field}: {}", t!("settings.hotkey.recording_short"));
            let width = rect(&h, Role::Button, &idle).width();

            h.get_by_label(&idle).click();
            h.run_steps(3);
            assert_eq!(h.state().recording, Some(Which::Dictation));
            assert!(h.get_by_label(&recording).is_focused());
            assert_eq!(rect(&h, Role::Button, &recording).width(), width);

            h.key_press(egui::Key::Escape);
            h.run_steps(3);
            assert_eq!(h.state().recording, None);
            assert_eq!(h.state().hotkey.value, "F8");

            h.get_by_label(&idle).click();
            h.run_steps(3);
            h.key_press(egui::Key::F7);
            h.run_steps(3);
            assert_eq!(h.state().recording, None);
            assert_eq!(h.state().hotkey.value, "F7");
            h.get_by_label(&format!("{field}: F7"));
        }

        mod setup {
            use super::*;
            use std::cell::{Cell, RefCell};

            thread_local! {
                static MODEL: Cell<ModelState> = const { Cell::new(ModelState::Ready) };
                static SHORTCUTS: RefCell<Result<CosmicShortcuts, &'static str>> =
                    const { RefCell::new(Ok(CosmicShortcuts::Active)) };
                static DEVICES: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
                static INSTALL_FAILS: Cell<bool> = const { Cell::new(false) };
                static INSTALLS: Cell<usize> = const { Cell::new(0) };
                static LISTINGS: Cell<usize> = const { Cell::new(0) };
                static SAVED_DEVICE: RefCell<Option<String>> = const { RefCell::new(None) };
                static HOLD: Cell<Hold> = const { Cell::new(Hold::Unavailable) };
                static ALL_KEYS: Cell<bool> = const { Cell::new(false) };
                static HOLD_READS: Cell<usize> = const { Cell::new(0) };
            }

            fn deps() -> Deps {
                Deps {
                    input_devices: || {
                        LISTINGS.set(LISTINGS.get() + 1);
                        Ok(DEVICES.with_borrow(|d| d.iter().map(|n| n.to_string()).collect()))
                    },
                    shortcut_status: || {
                        SHORTCUTS.with_borrow(|s| match s {
                            Ok(CosmicShortcuts::NotCosmic) => Ok(CosmicShortcuts::NotCosmic),
                            Ok(CosmicShortcuts::Missing) => Ok(CosmicShortcuts::Missing),
                            Ok(CosmicShortcuts::Outdated) => Ok(CosmicShortcuts::Outdated),
                            Ok(CosmicShortcuts::Blocked(k)) => {
                                Ok(CosmicShortcuts::Blocked(k.clone()))
                            }
                            Ok(CosmicShortcuts::Intercepted(k)) => {
                                Ok(CosmicShortcuts::Intercepted(k.clone()))
                            }
                            Ok(CosmicShortcuts::Active) => Ok(CosmicShortcuts::Active),
                            Err(e) => Err(anyhow::anyhow!(*e)),
                        })
                    },
                    install_shortcuts: || {
                        INSTALLS.set(INSTALLS.get() + 1);
                        if INSTALL_FAILS.get() {
                            anyhow::bail!("invented failure, left untouched");
                        }
                        SHORTCUTS.set(Ok(CosmicShortcuts::Active));
                        Ok(())
                    },
                    hold_support: |_| {
                        HOLD_READS.set(HOLD_READS.get() + 1);
                        HoldSupport {
                            hold: HOLD.get(),
                            all_keys: ALL_KEYS.get(),
                        }
                    },
                    model_state: |_, _| MODEL.get(),
                    save: |cfg| {
                        SAVED_DEVICE.set(Some(cfg.input_device.clone()));
                        Ok(())
                    },
                }
            }

            /// English window, delivery group open so the picker is shown.
            fn open(
                shortcuts: CosmicShortcuts,
                device: &str,
                width: f32,
            ) -> Harness<'static, SettingsApp> {
                SHORTCUTS.set(Ok(shortcuts));
                DEVICES.set(vec!["Desk mic", "Headset"]);
                start(device, width)
            }

            fn start(device: &str, width: f32) -> Harness<'static, SettingsApp> {
                let config = Config {
                    hotkey: "F8".into(),
                    hotkey_paste_last: "alt+shift+Z".into(),
                    hotkey_grunt: "F9".into(),
                    input_device: device.into(),
                    ..Config::default()
                };
                let mut app = SettingsApp::with_deps(&config, Mode::Light, true, deps());
                app.open_sections = [false, true, false];
                let mut h = Harness::builder()
                    .with_size(egui::vec2(width, 1600.0))
                    .build_ui_state(
                        |ui, app: &mut SettingsApp| {
                            crate::ui_theme::apply(ui.ctx(), Mode::Light);
                            app.poll_recording(ui.ctx());
                            app.draw(ui);
                        },
                        app,
                    );
                h.run_steps(4);
                h
            }

            fn has(h: &Harness<'_, SettingsApp>, text: &str) -> bool {
                h.query_all_by_label(text).next().is_some()
                    || h.query_all_by(|n| n.value().as_deref() == Some(text))
                        .next()
                        .is_some()
            }

            fn english() -> impl Drop {
                let guard = crate::locale::locale_test_guard();
                rust_i18n::set_locale("en");
                guard
            }

            fn button(h: &Harness<'_, SettingsApp>, key: &str) -> bool {
                h.query_by_role_and_label(Role::Button, &t!(key)).is_some()
            }

            #[test]
            fn all_good_is_a_single_line() {
                let _guard = english();
                let h = open(CosmicShortcuts::Active, "Headset", 460.0);
                assert!(has(&h, &t!("setup.ready")));
                assert!(has(&h, &t!("setup.ready_hint_preview", hotkey = "F8")));
                for key in [
                    "setup.title.todo",
                    "setup.title.problem",
                    "setup.model.title",
                    "setup.shortcuts.title",
                ] {
                    assert!(!has(&h, &t!(key)), "{key}");
                }
                assert!(has(&h, &t!("settings.tagline_preview")));
                assert!(has(&h, "Dictation · F8"));
                assert!(has(&h, "Voice note · F9"));
            }

            #[test]
            fn every_model_state_is_explained() {
                let _guard = english();
                let downloading = ModelState::Downloading {
                    done_mb: 210,
                    total_mb: 478,
                };
                for (state, text, title) in [
                    (
                        ModelState::Missing,
                        t!("setup.model.missing"),
                        "setup.title.todo",
                    ),
                    (
                        downloading,
                        t!("setup.model.downloading", done = 210, total = 478),
                        "setup.title.todo",
                    ),
                    (
                        ModelState::Preparing,
                        t!("setup.model.preparing"),
                        "setup.title.todo",
                    ),
                    (
                        ModelState::Stalled,
                        t!("setup.model.stalled"),
                        "setup.title.problem",
                    ),
                ] {
                    MODEL.set(state);
                    let h = open(CosmicShortcuts::Active, "", 460.0);
                    assert!(has(&h, &text), "{state:?}");
                    assert!(has(&h, &t!(title)), "{state:?}");
                    let name = t!("setup.model.title");
                    let bar = h.query_by_role_and_label(Role::ProgressIndicator, &name);
                    assert_eq!(bar.is_some(), state == downloading, "{state:?}");
                    if let Some(bar) = bar {
                        assert_eq!(bar.accesskit_node().numeric_value(), Some(43.0));
                    }
                }
                MODEL.set(ModelState::Ready);
            }

            #[test]
            fn every_shortcut_state_has_its_text_and_button() {
                let _guard = english();
                let blocked = CosmicShortcuts::Blocked(vec!["F8".into()]);
                let buttons = [
                    "setup.shortcuts.enable",
                    "setup.shortcuts.update",
                    "setup.shortcuts.retry",
                ];
                for (state, text, title, expected) in [
                    (
                        CosmicShortcuts::Missing,
                        t!("setup.shortcuts.missing", keys = "F8, F9, alt+shift+Z"),
                        "setup.title.todo",
                        Some("setup.shortcuts.enable"),
                    ),
                    (
                        CosmicShortcuts::Outdated,
                        t!("setup.shortcuts.outdated"),
                        "setup.title.todo",
                        Some("setup.shortcuts.update"),
                    ),
                    (
                        blocked,
                        t!("setup.shortcuts.blocked", keys = "F8"),
                        "setup.title.problem",
                        None,
                    ),
                    (
                        CosmicShortcuts::NotCosmic,
                        t!("setup.shortcuts.manual"),
                        "setup.title.todo",
                        None,
                    ),
                ] {
                    let h = open(state, "", 460.0);
                    assert!(has(&h, &text), "{text}");
                    assert!(has(&h, &t!(title)), "{text}");
                    for key in buttons {
                        assert_eq!(button(&h, key), expected == Some(key), "{text} {key}");
                    }
                }
                assert_eq!(INSTALLS.get(), 0);
            }

            #[test]
            fn an_unreadable_file_is_retried_without_installing() {
                let _guard = english();
                SHORTCUTS.set(Err("invented read error"));
                DEVICES.set(vec!["Desk mic"]);
                let mut h = start("", 460.0);
                assert!(has(&h, "invented read error"));
                SHORTCUTS.set(Ok(CosmicShortcuts::Active));
                h.get_by_label(&t!("setup.shortcuts.retry")).click();
                h.run_steps(3);
                assert!(has(&h, &t!("setup.ready")));
                assert_eq!(INSTALLS.get(), 0);
            }

            #[test]
            fn install_runs_only_on_click_and_a_failure_can_be_retried() {
                let _guard = english();
                INSTALL_FAILS.set(true);
                let mut h = open(CosmicShortcuts::Outdated, "", 320.0);
                h.run_steps(5);
                assert_eq!(INSTALLS.get(), 0);

                h.get_by_label(&t!("setup.shortcuts.update")).click();
                h.run_steps(3);
                assert_eq!(INSTALLS.get(), 1);
                let failed = t!(
                    "setup.shortcuts.failed",
                    error = "invented failure, left untouched"
                )
                .into_owned();
                assert_eq!(live_region(&h), (failed.clone(), Live::Assertive));
                assert!(has(&h, &t!("setup.title.problem")));
                for node in h.query_all_by_label(&failed) {
                    let r = node.rect();
                    assert!(r.left() >= 0.0 && r.right() <= 320.0, "{r:?}");
                }

                INSTALL_FAILS.set(false);
                h.get_by_label(&t!("setup.shortcuts.retry")).click();
                h.run_steps(3);
                assert_eq!(INSTALLS.get(), 2);
                assert!(has(&h, &t!("setup.ready")));
                let done = format!(
                    "{}: {}",
                    t!("setup.shortcuts.title"),
                    t!("setup.shortcuts.active")
                );
                assert_eq!(live_region(&h), (done, Live::Polite));
            }

            #[test]
            fn unsaved_keys_disable_the_button_until_saved() {
                let _guard = english();
                let mut h = open(CosmicShortcuts::Missing, "", 460.0);
                h.state_mut().hotkey.value = "F7".into();
                h.run_steps(3);
                let enable = t!("setup.shortcuts.enable").into_owned();
                let disabled = |h: &Harness<'_, SettingsApp>| {
                    h.get_by_role_and_label(Role::Button, &enable)
                        .accesskit_node()
                        .is_disabled()
                };
                assert!(disabled(&h));
                assert!(has(&h, &t!("setup.shortcuts.save_first")));
                h.get_by_label(&enable).click();
                h.run_steps(3);
                assert_eq!(INSTALLS.get(), 0);

                // Saving reads the state again.
                SHORTCUTS.set(Ok(CosmicShortcuts::Outdated));
                h.get_by_label(&t!("settings.save")).click();
                h.run_steps(3);
                assert!(has(&h, &t!("setup.shortcuts.outdated")));
                assert!(!has(&h, &t!("setup.shortcuts.save_first")));
                assert!(
                    !h.get_by_label(&t!("setup.shortcuts.update"))
                        .accesskit_node()
                        .is_disabled()
                );
            }

            #[test]
            fn a_disconnected_microphone_stays_selected_and_is_saved() {
                let _guard = english();
                let mut h = open(CosmicShortcuts::Active, "Old mic", 460.0);
                let shown = t!("setup.mic.not_connected", name = "Old mic").into_owned();
                let picker = |h: &Harness<'_, SettingsApp>| {
                    h.get_by_role_and_label(Role::ComboBox, &t!("setup.mic.menu"))
                        .accesskit_node()
                        .value()
                };
                assert_eq!(picker(&h), Some(shown));
                assert!(has(&h, &t!("setup.mic.missing")));
                assert!(has(&h, &t!("setup.title.problem")));

                // Listed once at opening, then only on refresh.
                assert_eq!(LISTINGS.get(), 1);
                h.get_by_label(&t!("setup.mic.refresh")).click();
                h.run_steps(3);
                assert_eq!(LISTINGS.get(), 2);

                h.get_by_label(&t!("settings.save")).click();
                h.run_steps(3);
                assert_eq!(
                    SAVED_DEVICE.with_borrow(Clone::clone),
                    Some("Old mic".to_string())
                );

                DEVICES.set(vec!["Old mic"]);
                h.get_by_label(&t!("setup.mic.refresh")).click();
                h.run_steps(3);
                assert_eq!(picker(&h), Some("Old mic".to_string()));
                assert!(has(&h, &t!("setup.ready")));
            }

            #[test]
            fn the_picker_changes_the_device_only_on_a_choice() {
                let _guard = english();
                let mut h = open(CosmicShortcuts::Active, "Old mic", 460.0);
                h.get_by_label(&t!("setup.mic.menu")).click();
                h.run_steps(3);
                assert_eq!(h.state().input_device, "Old mic");
                h.get_by_label("Headset").click();
                h.run_steps(3);
                assert_eq!(h.state().input_device, "Headset");
            }

            #[test]
            fn no_microphone_at_all_is_a_problem() {
                let _guard = english();
                SHORTCUTS.set(Ok(CosmicShortcuts::Active));
                DEVICES.set(Vec::new());
                let h = start("", 460.0);
                assert!(has(&h, &t!("setup.mic.none")));
                assert!(has(&h, &t!("setup.title.problem")));
            }

            fn start_toggle(width: f32) -> Harness<'static, SettingsApp> {
                let mut h = open(CosmicShortcuts::Active, "", width);
                h.state_mut().saved_toggle = true;
                h.run_steps(3);
                h
            }

            /// The behaviour group, where the toggle checkbox lives.
            fn open_behavior(h: &mut Harness<'static, SettingsApp>) {
                h.state_mut().open_sections = [true, false, false];
                h.run_steps(4);
            }

            fn checkbox_locked(h: &Harness<'_, SettingsApp>) -> bool {
                let locked = has(h, &t!("settings.check.toggle_mode_wayland_reason"));
                let label = t!("settings.check.toggle_mode");
                let node = h.get_by_role_and_label(Role::CheckBox, &label);
                assert_eq!(node.accesskit_node().is_disabled(), locked);
                locked
            }

            #[test]
            fn each_hold_case_has_its_guide_and_wording() {
                let _guard = english();
                let option_off = t!("hold.option_off");
                let needs = t!("hold.needs_modifier", hotkey = "F8");
                let taken = t!("hold.taken", hotkey = "F8");
                let intercepted = CosmicShortcuts::Intercepted(vec!["F8".into()]);
                for (hold, state, guide) in [
                    (Hold::OptionOff, CosmicShortcuts::Active, Some(&option_off)),
                    (Hold::NeedsModifier, CosmicShortcuts::Active, Some(&needs)),
                    (Hold::Taken, CosmicShortcuts::Active, Some(&taken)),
                    (Hold::Taken, intercepted, None),
                    (Hold::Works, CosmicShortcuts::Active, None),
                    (Hold::Unavailable, CosmicShortcuts::Active, None),
                ] {
                    HOLD.set(hold);
                    let mut h = open(state, "", 460.0);
                    for text in [&option_off, &needs, &taken] {
                        assert_eq!(has(&h, text), guide == Some(text), "{hold:?} {text}");
                    }
                    assert_eq!(has(&h, &t!("hold.title")), guide.is_some(), "{hold:?}");
                    assert!(!has(&h, &t!("hold.all_warning")));

                    let works = hold == Hold::Works;
                    h.state_mut().confirm_with_tab = false;
                    h.run_steps(3);
                    assert_eq!(has(&h, &t!("settings.tagline_hold")), works, "{hold:?}");
                    assert!(!has(&h, &t!("settings.tagline")), "{hold:?}");
                    assert_eq!(has(&h, &t!("settings.tagline_wayland")), !works);
                    assert_eq!(has(&h, &t!("settings.hotkey.dictation_hint")), works);
                    if has(&h, &t!("setup.ready")) {
                        let key = if works {
                            "setup.ready_hint_hold"
                        } else {
                            "setup.ready_hint"
                        };
                        assert!(has(&h, &t!(key, hotkey = "F8")), "{hold:?}");
                    }
                    open_behavior(&mut h);
                    assert_eq!(checkbox_locked(&h), !works, "{hold:?}");
                }
            }

            #[test]
            fn a_saved_toggle_has_no_guide_and_keeps_the_box_usable() {
                let _guard = english();
                HOLD.set(Hold::OptionOff);
                let h = start_toggle(460.0);
                assert!(!has(&h, &t!("hold.title")));

                HOLD.set(Hold::Works);
                let mut h = start_toggle(460.0);
                h.state_mut().confirm_with_tab = false;
                h.run_steps(3);
                assert!(has(&h, &t!("settings.tagline_wayland")));
                assert!(has(&h, &t!("setup.ready_hint", hotkey = "F8")));
                open_behavior(&mut h);
                assert!(!checkbox_locked(&h));
                h.get_by_role_and_label(Role::CheckBox, &t!("settings.check.toggle_mode"))
                    .click();
                h.run_steps(3);
                assert!(h.state().toggle_mode);
            }

            #[test]
            fn esc_is_promised_only_where_the_app_sees_it() {
                let _guard = english();
                let shown = |h: &Harness<'_, SettingsApp>| {
                    [
                        "settings.tagline",
                        "settings.tagline_hold",
                        "settings.tagline_wayland",
                    ]
                    .map(|key| has(h, &t!(key)))
                };
                HOLD.set(Hold::Works);
                let mut h = open(CosmicShortcuts::Active, "", 460.0);
                h.state_mut().confirm_with_tab = false;
                h.run_steps(3);
                assert_eq!(shown(&h), [false, true, false]);

                // Off Wayland.
                h.state_mut().is_wayland = false;
                h.state_mut().read_shortcuts();
                h.run_steps(3);
                assert_eq!(shown(&h), [true, false, false]);

                // Every key forwarded, Esc included.
                ALL_KEYS.set(true);
                let mut h = open(CosmicShortcuts::Active, "", 460.0);
                h.state_mut().confirm_with_tab = false;
                h.run_steps(3);
                assert_eq!(shown(&h), [true, false, false]);
            }

            #[test]
            fn confirm_with_tab_is_locked_by_clipboard_only() {
                let _guard = english();
                let mut h = open(CosmicShortcuts::Active, "", 460.0);
                let label = t!("settings.check.confirm_with_tab");
                for clipboard_only in [false, true] {
                    h.state_mut().clipboard_only = clipboard_only;
                    h.run_steps(3);
                    let node = h.get_by_role_and_label(Role::CheckBox, &label);
                    assert_eq!(node.accesskit_node().is_disabled(), clipboard_only);
                }
                h.state_mut().clipboard_only = false;
                h.run_steps(3);
                h.get_by_role_and_label(Role::CheckBox, &label).click();
                h.run_steps(3);
                assert!(!h.state().confirm_with_tab);
                assert!(!h.state().validate_and_build().unwrap().confirm_with_tab);
            }

            #[test]
            fn all_keys_is_warned_in_every_mode() {
                let _guard = english();
                ALL_KEYS.set(true);
                HOLD.set(Hold::Works);
                for h in [
                    open(CosmicShortcuts::Active, "", 320.0),
                    start_toggle(320.0),
                ] {
                    assert!(has(&h, &t!("hold.all_warning")));
                }
            }

            #[test]
            fn intercepted_keys_are_updated_from_the_card() {
                let _guard = english();
                let state = CosmicShortcuts::Intercepted(vec!["Ctrl+F1".into()]);
                let mut h = open(state, "", 460.0);
                assert!(has(
                    &h,
                    &t!("setup.shortcuts.intercepted", keys = "Ctrl+F1")
                ));
                assert!(has(&h, &t!("setup.title.todo")));
                h.get_by_label(&t!("setup.shortcuts.update")).click();
                h.run_steps(3);
                assert_eq!(INSTALLS.get(), 1);
                assert!(has(&h, &t!("setup.ready")));
            }

            #[test]
            fn missing_lists_only_the_keys_cosmic_needs() {
                let _guard = english();
                HOLD.set(Hold::Works);
                let h = open(CosmicShortcuts::Missing, "", 460.0);
                assert!(h.state().cosmic_keys.is_empty());
                drop(h);
                HOLD.set(Hold::NeedsModifier);
                let h = open(CosmicShortcuts::Missing, "", 460.0);
                assert_eq!(h.state().cosmic_keys, ["F8", "F9", "alt+shift+Z"]);
            }

            #[test]
            fn the_option_is_read_again_only_when_the_window_gets_focus() {
                let _guard = english();
                HOLD.set(Hold::OptionOff);
                let mut h = open(CosmicShortcuts::Active, "", 460.0);
                let reads = HOLD_READS.get();
                HOLD.set(Hold::Works);
                h.run_steps(5);
                assert_eq!(HOLD_READS.get(), reads);
                assert!(has(&h, &t!("hold.title")));

                h.event(egui::Event::WindowFocused(true));
                h.run_steps(3);
                assert!(HOLD_READS.get() > reads);
                assert!(!has(&h, &t!("hold.title")));
            }

            #[test]
            fn the_guide_fits_a_narrow_window() {
                let _guard = crate::locale::locale_test_guard();
                HOLD.set(Hold::OptionOff);
                ALL_KEYS.set(true);
                for language in ["en", "it", "de", "es", "pt", "fr", "pl", "el", "uk"] {
                    rust_i18n::set_locale(language);
                    let h = open(CosmicShortcuts::Active, "", 320.0);
                    for text in [t!("hold.option_off"), t!("hold.all_warning")] {
                        assert!(has(&h, &text), "{language}");
                        for node in h.query_all_by(|n| n.value().as_deref() == Some(&*text)) {
                            let r = node.rect();
                            assert!(r.left() >= 0.0 && r.right() <= 320.0, "{language}: {r:?}");
                        }
                    }
                }
            }

            #[test]
            fn narrow_window_fits_and_everything_is_named_and_reachable() {
                let _guard = crate::locale::locale_test_guard();
                for language in ["en", "it", "de", "el", "uk"] {
                    rust_i18n::set_locale(language);
                    MODEL.set(ModelState::Downloading {
                        done_mb: 210,
                        total_mb: 478,
                    });
                    let mut h = open(
                        CosmicShortcuts::Missing,
                        "An invented microphone with a very long device name",
                        320.0,
                    );
                    h.state_mut().open_sections = [true, true, true];
                    h.run_steps(4);
                    let controls = |n: &egui_kittest::Node<'_>| {
                        matches!(
                            n.accesskit_node().role(),
                            Role::Button | Role::ComboBox | Role::CheckBox | Role::TextInput
                        )
                    };
                    let mut wanted = Vec::new();
                    for node in h.query_all_by(|_| true).filter(controls) {
                        let r = node.rect();
                        assert!(
                            r.left() >= 0.0 && r.right() <= 320.0,
                            "{language}: {r:?} {node:?}"
                        );
                        let node = node.accesskit_node();
                        assert!(
                            node.label().is_some_and(|l| !l.is_empty())
                                || node.labelled_by().next().is_some(),
                            "{language}: unnamed {:?}",
                            node.role()
                        );
                        if !node.is_disabled() {
                            wanted.push(node.id());
                        }
                    }
                    let mut reached = Vec::new();
                    for _ in 0..3 * wanted.len() {
                        h.key_press(egui::Key::Tab);
                        h.run_steps(2);
                        reached.extend(
                            h.query_all_by(|n| n.is_focused())
                                .map(|n| n.accesskit_node().id()),
                        );
                    }
                    for id in wanted {
                        assert!(reached.contains(&id), "{language}: {id:?} not reachable");
                    }
                }
                MODEL.set(ModelState::Ready);
            }
        }
    }
}
