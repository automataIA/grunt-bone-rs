//! Grunt capture window (feature `ui`).
//!
//! Spawned by the daemon as `grunt-bone-rs ui --grunt` while the grunt
//! hotkey is held. Driven by line commands on stdin: `level` / `partial`
//! / `proc` / `final` / `error` / `quit`. Shows the live transcription while
//! recording; once the final text arrives it becomes editable with
//! Cancel/Save, and Save appends the note to the grunts store. On `error` the
//! provisional text is reviewed the same way, under the message.

use std::collections::VecDeque;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::Result;
use eframe::egui;

use crate::grunts;
use crate::ts;
use crate::ui_common::{
    ButtonTone, PRIMARY_HEIGHT, RowIcon, announce, icon_button, icon_button_width,
    paint_focus_ring, paint_row_icon,
};
use crate::ui_theme::{Mode, palette};

/// Waveform bars while listening.
const BAR_COUNT: usize = 14;

/// Column of one step (icon over label) and connector between two columns.
const STEP_WIDTH: f32 = 84.0;
const STEP_LINK: f32 = 56.0;
const STEP_ICON: f32 = 22.0;
/// Square reserved for the icon, so the pulse never moves the layout.
const STEP_ICON_BOX: f32 = 26.0;
/// Seconds of one pulse of the active step icon, and its largest growth.
const PULSE_PERIOD: f64 = 1.6;
const PULSE_GROWTH: f32 = 0.15;

enum Cmd {
    Level(f32),
    Partial(String),
    Proc,
    Final(String),
    /// Translated message: the final transcription will not come.
    Error(String),
    Quit,
    /// Daemon dropped our stdin. Quit unless the note is under review —
    /// a review window outlives the pipe (a new capture may replace it).
    Eof,
}

fn unescape_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some(other) => out.push(other),
                None => break,
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn parse_cmd(line: &str) -> Option<Cmd> {
    let line = line.trim_end_matches(['\r', '\n']);
    let (cmd, rest) = line.split_once(' ').unwrap_or((line, ""));
    match cmd {
        "level" => rest.parse().ok().map(Cmd::Level),
        "partial" => Some(Cmd::Partial(unescape_line(rest))),
        "proc" => Some(Cmd::Proc),
        "final" => Some(Cmd::Final(unescape_line(rest))),
        "error" => Some(Cmd::Error(unescape_line(rest))),
        "quit" => Some(Cmd::Quit),
        _ => None,
    }
}

pub fn run() -> Result<()> {
    crate::ui_common::force_x11_under_wsl();

    // Blocking stdin reader; commands are drained from `logic`.
    let (tx, rx) = mpsc::channel::<Cmd>();
    std::thread::spawn(move || {
        let mut line = String::new();
        loop {
            line.clear();
            if std::io::stdin().read_line(&mut line).unwrap_or(0) == 0 {
                let _ = tx.send(Cmd::Eof);
                return;
            }
            if let Some(cmd) = parse_cmd(&line)
                && tx.send(cmd).is_err()
            {
                return;
            }
        }
    });

    let viewport = egui::ViewportBuilder::default()
        .with_inner_size([420.0, 340.0])
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_minimize_button(false)
        .with_title("grunt-bone")
        .with_app_id(crate::ui_common::APP_ID)
        .with_icon(crate::ui_common::window_icon());
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        run_and_return: false,
        ..Default::default()
    };
    let mut app = CaptureApp::new(rx);
    eframe::run_native(
        "grunt-bone-grunt",
        options,
        Box::new(move |cc| {
            app.mode = crate::ui_theme::setup(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Recording: live text + waveform.
    Listening,
    /// Hotkey released, final transcription in flight.
    Processing,
    /// Final text shown in an editable input with Cancel/Save.
    Review,
}

/// Pure state machine for the capture window (no egui context needed).
struct CaptureCore {
    stage: Stage,
    live_text: String,
    levels: VecDeque<f32>,
    started: Instant,
    elapsed: String,
    text_buf: String,
    status: String,
    /// Set by Cancel/Save/Esc; `logic` turns it into a viewport close.
    closed: bool,
    /// First Esc in review only arms the discard; the second one closes.
    esc_armed: bool,
    /// Configured dictation hotkey, shown in the review hint.
    dictate_hotkey: String,
    /// In review: false = compact 2-line preview, true = full expanded editor.
    review_selected: bool,
}

/// Fixed height for the compact (unselected) 2-line review preview.
const REVIEW_TWO_ROWS_HEIGHT: f32 = 36.0;

impl CaptureCore {
    fn new(dictate_hotkey: String) -> Self {
        Self {
            stage: Stage::Listening,
            live_text: String::new(),
            levels: VecDeque::from(vec![0.0; BAR_COUNT]),
            started: Instant::now(),
            elapsed: "00:00".into(),
            text_buf: String::new(),
            status: String::new(),
            closed: false,
            esc_armed: false,
            dictate_hotkey,
            review_selected: false,
        }
    }

    fn set_review_selected(&mut self, selected: bool) {
        self.review_selected = selected;
    }

    /// Height of the review text area: max 2 rows when not selected,
    /// otherwise fills what is left above the footer (min 48 px).
    fn review_text_height(&self, available_before_footer: f32) -> f32 {
        if self.review_selected {
            available_before_footer.max(48.0)
        } else {
            REVIEW_TWO_ROWS_HEIGHT
        }
    }

    /// Handle one daemon command; true means "quit the app".
    fn apply(&mut self, cmd: Cmd) -> bool {
        match cmd {
            Cmd::Level(level) => {
                if self.stage != Stage::Review {
                    self.levels.pop_front();
                    self.levels.push_back(level);
                }
            }
            Cmd::Partial(text) => {
                if self.stage != Stage::Review {
                    self.live_text = text;
                }
            }
            Cmd::Proc => {
                if self.stage != Stage::Review {
                    self.stage = Stage::Processing;
                }
            }
            Cmd::Final(text) => {
                self.stage = Stage::Review;
                self.text_buf = text;
                self.review_selected = false;
            }
            Cmd::Error(message) => {
                if self.stage != Stage::Review {
                    self.stage = Stage::Review;
                    self.text_buf = self.live_text.clone();
                    self.status = message;
                }
            }
            Cmd::Quit => return true,
            Cmd::Eof => return self.stage != Stage::Review,
        }
        false
    }

    /// Keep the timer ticking while recording.
    fn tick(&mut self) {
        if self.stage == Stage::Listening {
            let secs = self.started.elapsed().as_secs();
            self.elapsed = format!("{:02}:{:02}", secs / 60, secs % 60);
        }
    }

    fn on_escape(&mut self) {
        // In review a first Esc could throw away a long note by accident:
        // arm the discard and ask for a second press.
        let has_text = self.stage == Stage::Review && !self.text_buf.trim().is_empty();
        if has_text && !self.esc_armed {
            self.esc_armed = true;
            self.status = ts!("grunt.discard_confirm").to_string();
        } else {
            self.closed = true;
        }
    }

    fn save_with(&mut self, add_fn: impl FnOnce(&str) -> Result<()>) {
        let text = self.text_buf.trim().to_string();
        if text.is_empty() {
            self.closed = true;
            return;
        }
        match add_fn(&text) {
            Ok(()) => self.closed = true,
            Err(e) => {
                self.status = ts!("grunt.save_failed", error = format!("{e:#}")).to_string();
            }
        }
    }

    fn save(&mut self) {
        self.save_with(grunts::add);
    }
}

struct CaptureApp {
    core: CaptureCore,
    rx: mpsc::Receiver<Cmd>,
    review_focus_pending: bool,
    /// Desktop theme, read once when the window opens.
    mode: Mode,
    /// On Wayland, when the key release is unknown: the key is pressed twice.
    press_twice: bool,
}

impl CaptureApp {
    fn new(rx: mpsc::Receiver<Cmd>) -> Self {
        let config = crate::config::load().unwrap_or_default();
        let is_wayland = cfg!(target_os = "linux") && std::env::var("WAYLAND_DISPLAY").is_ok();
        // A voice note is held whatever the dictation mode says.
        let press_twice = is_wayland && !crate::ui::can_hold(&config.hotkey_grunt);
        Self {
            core: CaptureCore::new(config.hotkey),
            rx,
            review_focus_pending: false,
            mode: Mode::Light,
            press_twice,
        }
    }

    fn save(&mut self) {
        self.core.save();
    }
}

/// Foreground and tinted fill of the stage pill. The foreground also paints
/// the dot, the pill border and the waveform, so it is >= 4.5:1 on the fill
/// and on the card.
fn stage_colors(stage: Stage, mode: Mode) -> (egui::Color32, egui::Color32) {
    let rgb = egui::Color32::from_rgb;
    match (stage, mode.is_dark()) {
        (Stage::Listening, false) => (rgb(0xb4, 0x23, 0x18), rgb(0xfd, 0xec, 0xeb)),
        (Stage::Processing, false) => (rgb(0x8a, 0x53, 0x00), rgb(0xff, 0xf3, 0xd6)),
        (Stage::Review, false) => (rgb(0x1b, 0x6b, 0x34), rgb(0xe3, 0xf4, 0xe8)),
        (Stage::Listening, true) => (rgb(0xff, 0x8a, 0x80), rgb(0x3d, 0x24, 0x27)),
        (Stage::Processing, true) => (rgb(0xff, 0xd5, 0x4f), rgb(0x3a, 0x32, 0x20)),
        (Stage::Review, true) => (rgb(0x81, 0xe6, 0x9f), rgb(0x21, 0x36, 0x2a)),
    }
}

fn error_color(mode: Mode) -> egui::Color32 {
    if mode.is_dark() {
        egui::Color32::from_rgb(0xff, 0x8a, 0x80)
    } else {
        egui::Color32::from_rgb(0xb4, 0x23, 0x18)
    }
}

/// Size factor of the active step icon at `time`. It stays still in review
/// and when animations are turned off.
fn pulse_scale(stage: Stage, time: f64, animation_time: f32) -> f32 {
    if stage == Stage::Review || animation_time <= 0.0 {
        return 1.0;
    }
    let phase = (time / PULSE_PERIOD).fract() * std::f64::consts::TAU;
    1.0 + PULSE_GROWTH * (0.5 - 0.5 * phase.cos()) as f32
}

/// Speak, transcribe, review: three icons joined by a line. The active one
/// takes the stage color, bold and underlined label. Screen readers get one
/// node with the active name; it is not live, the title already is.
fn draw_steps(ui: &mut egui::Ui, stage: Stage, mode: Mode) {
    let p = palette(mode);
    let (stage_fg, _) = stage_colors(stage, mode);
    let active = match stage {
        Stage::Listening => 0,
        Stage::Processing => 1,
        Stage::Review => 2,
    };
    let steps = [
        (RowIcon::Mic, ts!("grunt.step.speak").to_string()),
        (RowIcon::Wave, ts!("grunt.step.transcribe").to_string()),
        (RowIcon::Check, ts!("grunt.step.review").to_string()),
    ];
    let scale = pulse_scale(stage, ui.input(|i| i.time), ui.style().animation_time);

    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), STEP_ICON_BOX + 18.0),
        egui::Sense::hover(),
    );
    let left = rect.center().x - (3.0 * STEP_WIDTH + 2.0 * STEP_LINK) / 2.0;
    let icon_y = rect.top() + STEP_ICON_BOX / 2.0;
    let painter = ui.painter();
    for (index, (icon, label)) in steps.iter().enumerate() {
        let column = left + index as f32 * (STEP_WIDTH + STEP_LINK);
        let center = column + STEP_WIDTH / 2.0;
        if index > 0 {
            painter.hline(
                column - STEP_LINK..=column,
                icon_y,
                egui::Stroke::new(2.0, p.edge),
            );
        }
        let is_active = index == active;
        let color = if is_active { stage_fg } else { p.sub };
        let side = STEP_ICON * if is_active { scale } else { 1.0 };
        paint_row_icon(
            painter,
            *icon,
            egui::pos2(center - side / 2.0, icon_y - side / 2.0),
            side,
            color,
        );
        let galley = painter.layout_no_wrap(label.clone(), egui::FontId::proportional(12.0), color);
        let pos = egui::pos2(center - galley.size().x / 2.0, rect.top() + STEP_ICON_BOX);
        let size = galley.size();
        if is_active {
            // egui ships no bold face: paint twice, half a point apart.
            painter.galley(pos + egui::vec2(0.6, 0.0), galley.clone(), color);
            painter.hline(
                pos.x..=pos.x + size.x,
                pos.y + size.y + 1.0,
                egui::Stroke::new(2.0, color),
            );
        }
        painter.galley(pos, galley, color);
    }

    let resp = ui.interact(rect, egui::Id::unique("grunt-steps"), egui::Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &steps[active].1));
}

impl CaptureApp {
    fn draw(&mut self, ui: &mut egui::Ui) {
        let p = palette(self.mode);
        let (stage_fg, stage_fill) = stage_colors(self.core.stage, self.mode);
        let title = match self.core.stage {
            Stage::Listening => ts!("grunt.stage.listening").to_string(),
            Stage::Processing => ts!("grunt.stage.processing").to_string(),
            Stage::Review => ts!("grunt.stage.review").to_string(),
        };
        let hint = match self.core.stage {
            Stage::Listening if self.press_twice => ts!("grunt.hint.listening_wayland").to_string(),
            Stage::Listening => ts!("grunt.hint.listening").to_string(),
            Stage::Processing => ts!("grunt.hint.processing").to_string(),
            Stage::Review => ts!(
                "grunt.hint.review",
                hotkey = self.core.dictate_hotkey.as_str()
            )
            .to_string(),
        };

        egui::Frame::new()
            .fill(p.card)
            .corner_radius(egui::CornerRadius::same(18))
            .inner_margin(egui::Margin::same(16))
            .stroke(egui::Stroke::new(1.0, p.edge))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                // Header rows hold no controls: keep them compact.
                let control_height = ui.spacing().interact_size.y;
                ui.spacing_mut().interact_size.y = 18.0;
                // Centered status pill with painted 7px dot (no exotic glyphs).
                let header = ui.vertical_centered(|ui| {
                    egui::Frame::new()
                        .fill(stage_fill)
                        .stroke(egui::Stroke::new(1.0, stage_fg))
                        .corner_radius(egui::CornerRadius::same(99))
                        .inner_margin(egui::Margin::symmetric(14, 5))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(7.0, 7.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().circle_filled(rect.center(), 3.5, stage_fg);
                                let resp = ui
                                    .label(egui::RichText::new(&title).size(12.0).color(stage_fg));
                                announce(ui, resp.id, false);
                            });
                        });
                });
                // Elapsed badge on the right of the same row.
                let mut badge = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(header.response.rect)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                egui::Frame::new()
                    .fill(p.secondary)
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(8, 2))
                    .show(&mut badge, |ui| {
                        ui.label(
                            egui::RichText::new(&self.core.elapsed)
                                .size(12.0)
                                .color(p.text),
                        );
                    });
                draw_steps(ui, self.core.stage, self.mode);
                ui.spacing_mut().interact_size.y = control_height;

                ui.add_space(8.0);

                // Measure the wrapped footer texts, so the body gets exactly
                // what is left in every language.
                let width = ui.available_width();
                let hint_galley =
                    ui.painter()
                        .layout(hint, egui::FontId::proportional(12.0), p.sub, width);
                let status_galley = crate::ui_common::layout_rows_galley(
                    ui.painter(),
                    &self.core.status,
                    12.0,
                    error_color(self.mode),
                    width,
                    2,
                );
                let gap = ui.spacing().item_spacing.y;
                let texts_h = 4.0 + hint_galley.size().y + gap + status_galley.size().y;

                match self.core.stage {
                    Stage::Review => {
                        let footer_h = 6.0 + PRIMARY_HEIGHT + gap + texts_h;
                        self.draw_review_text(ui, (ui.available_height() - footer_h).max(48.0));
                        ui.add_space(6.0);
                        self.draw_review_buttons(ui);
                    }
                    _ => {
                        let (text, color) = if self.core.live_text.is_empty() {
                            (ts!("grunt.speak_placeholder").to_string(), p.sub)
                        } else {
                            (self.core.live_text.clone(), p.text)
                        };
                        let bars_h = 36.0;
                        let body_h =
                            (ui.available_height() - (gap + bars_h + gap + texts_h)).max(48.0);
                        let text_galley = ui.painter().layout(
                            text.clone(),
                            egui::FontId::proportional(18.0),
                            color,
                            width,
                        );
                        // Long partials scroll, following the newest words.
                        egui::ScrollArea::vertical()
                            .id_salt("grunt-live-text")
                            .auto_shrink(false)
                            .max_height(body_h)
                            .min_scrolled_height(body_h)
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                ui.vertical_centered(|ui| {
                                    ui.add_space((body_h - text_galley.size().y).max(0.0) / 2.0);
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(text).size(18.0).color(color),
                                        )
                                        .wrap(),
                                    );
                                });
                            });
                        ui.horizontal(|ui| {
                            let total_w = BAR_COUNT as f32 * 8.0 - 4.0;
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui.add_space(((ui.available_width() - total_w) / 2.0).max(0.0));
                            for level in &self.core.levels {
                                let h = 4.0 + (level.max(0.0) * 9.0).min(1.0) * 32.0;
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(4.0, bars_h),
                                    egui::Sense::hover(),
                                );
                                let bar_rect =
                                    egui::Rect::from_center_size(rect.center(), egui::vec2(4.0, h));
                                ui.painter().rect_filled(bar_rect, 2.0, stage_fg);
                            }
                        });
                    }
                }

                ui.add_space(4.0);
                ui.add(egui::Label::new(hint_galley));
                // Always present, with a fixed id, so that screen readers
                // hear errors and the discard confirmation when they appear.
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(width, status_galley.size().y),
                    egui::Sense::hover(),
                );
                ui.painter()
                    .galley(rect.min, status_galley, error_color(self.mode));
                let resp =
                    ui.interact(rect, egui::Id::unique("grunt-status"), egui::Sense::hover());
                resp.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Label, true, &self.core.status)
                });
                announce(ui, resp.id, true);
            });
    }

    /// Review text: a 2-line preview until opened, then a scrolling editor.
    /// Both states take `avail` height, so the buttons below never move.
    fn draw_review_text(&mut self, ui: &mut egui::Ui, avail: f32) {
        let p = palette(self.mode);
        let text_h = self.core.review_text_height(avail);
        let name = ts!("grunt.stage.review").to_string();

        if self.core.review_selected {
            let input_id = egui::Id::unique("grunt-review-input");
            if self.review_focus_pending {
                ui.memory_mut(|m| m.request_focus(input_id));
                self.review_focus_pending = false;
            }
            let width = ui.available_width();
            let area = egui::ScrollArea::vertical()
                .id_salt("grunt-review-scroll")
                .auto_shrink(false)
                .max_height(text_h)
                .min_scrolled_height(text_h)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.core.text_buf)
                            .id(input_id)
                            .desired_rows(1)
                            .desired_width(f32::INFINITY)
                            .min_size(egui::vec2(width, text_h)),
                    )
                });
            let resp = area.inner;
            ui.ctx()
                .accesskit_node_builder(resp.id, |node| node.set_label(name));
            let rect = egui::Rect::from_min_size(
                area.inner_rect.min,
                egui::vec2(width, area.inner_rect.height()),
            );
            if resp.has_focus() {
                paint_focus_ring(ui, rect, 4.0);
            }
            let clicked_outside = ui.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|pos| !rect.contains(pos))
            });
            if clicked_outside {
                self.core.set_review_selected(false);
                resp.surrender_focus();
            }
        } else {
            let (rect, resp) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), text_h),
                egui::Sense::click(),
            );
            let label = if self.core.text_buf.trim().is_empty() {
                name.as_str()
            } else {
                self.core.text_buf.as_str()
            };
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
            ui.painter().rect(
                rect,
                4.0,
                p.card,
                egui::Stroke::new(1.0, p.edge),
                egui::StrokeKind::Inside,
            );
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect.shrink(6.0))
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            child.set_clip_rect(rect.shrink(2.0));
            let inner_w = (rect.width() - 16.0).max(40.0);
            let galley = crate::ui_common::layout_rows_galley(
                ui.painter(),
                &self.core.text_buf,
                13.0,
                p.text,
                inner_w,
                2,
            );
            child
                .painter()
                .galley(rect.min + egui::vec2(8.0, 3.0), galley, p.text);
            if resp.has_focus() {
                paint_focus_ring(ui, rect, 4.0);
            }
            if resp.clicked() {
                self.core.set_review_selected(true);
                self.review_focus_pending = true;
            }
            ui.add_space((avail - text_h).max(0.0));
        }
    }

    /// Save and Cancel: same size, centered as a pair.
    fn draw_review_buttons(&mut self, ui: &mut egui::Ui) {
        let p = palette(self.mode);
        let save = ts!("grunt.save").to_string();
        let cancel = ts!("grunt.cancel").to_string();
        let width = icon_button_width(ui, &save)
            .max(icon_button_width(ui, &cancel))
            .max(128.0);
        let size = egui::vec2(width, PRIMARY_HEIGHT);
        let row = egui::vec2(ui.available_width(), PRIMARY_HEIGHT);
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(row, layout, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.add_space(((row.x - 2.0 * width - 8.0) / 2.0).max(0.0));
            let tone = ButtonTone {
                fill: p.accent,
                fg: p.on_accent,
                stroke: p.accent,
            };
            if icon_button(ui, RowIcon::Check, &save, size, tone, true).clicked() {
                self.save();
            }
            let tone = ButtonTone {
                fill: p.card,
                fg: p.text,
                stroke: p.edge,
            };
            if icon_button(ui, RowIcon::Close, &cancel, size, tone, true).clicked() {
                self.core.closed = true;
            }
        });
    }
}

impl eframe::App for CaptureApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(33));
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);

        let mut quit = false;
        while let Ok(cmd) = self.rx.try_recv() {
            if self.core.apply(cmd) {
                quit = true;
            }
        }
        self.core.tick();

        let esc_pressed = ctx.input(|i| {
            i.events.iter().any(|ev| {
                matches!(
                    ev,
                    egui::Event::Key {
                        key: egui::Key::Escape,
                        pressed: true,
                        ..
                    }
                )
            })
        });
        if esc_pressed {
            self.core.on_escape();
        }

        if quit || self.core.closed {
            self.core.closed = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    /// The window has rounded corners: nothing may be painted behind them.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unescape_roundtrips_newlines_and_backslashes() {
        assert_eq!(unescape_line("a\\nb"), "a\nb");
        assert_eq!(unescape_line("a\\\\nb"), "a\\nb");
        assert_eq!(unescape_line("plain"), "plain");
    }

    #[test]
    fn parse_recognizes_all_commands() {
        assert!(matches!(parse_cmd("level 0.42"), Some(Cmd::Level(_))));
        assert!(matches!(parse_cmd("partial hello"), Some(Cmd::Partial(_))));
        assert!(matches!(parse_cmd("proc"), Some(Cmd::Proc)));
        assert!(matches!(parse_cmd("final hi there"), Some(Cmd::Final(_))));
        assert!(matches!(parse_cmd("quit"), Some(Cmd::Quit)));
        assert!(matches!(
            parse_cmd("error a\\nb"),
            Some(Cmd::Error(m)) if m == "a\nb"
        ));
        assert!(parse_cmd("bogus 1").is_none());
    }

    #[test]
    fn eof_and_quit_semantics_per_stage() {
        let mut core = CaptureCore::new("F8".into());
        assert!(core.apply(Cmd::Eof));
        let mut core = CaptureCore::new("F8".into());
        assert!(!core.apply(Cmd::Proc));
        assert!(core.apply(Cmd::Eof));

        let mut core = CaptureCore::new("F8".into());
        core.apply(Cmd::Final("nota finale".into()));
        assert!(!core.apply(Cmd::Eof));
        assert_eq!(core.text_buf, "nota finale");
        assert!(core.apply(Cmd::Quit));
    }

    #[test]
    fn late_partial_does_not_overwrite_review_edits() {
        let mut core = CaptureCore::new("F8".into());
        core.apply(Cmd::Final("testo".into()));
        core.text_buf.push_str(" modificato");
        core.apply(Cmd::Partial("vecchio parziale".into()));
        core.apply(Cmd::Level(0.9));
        assert_eq!(core.text_buf, "testo modificato");
        assert!(core.live_text.is_empty());
    }

    #[test]
    fn error_keeps_the_provisional_text_for_review() {
        let mut core = CaptureCore::new("F8".into());
        core.apply(Cmd::Partial("testo provvisorio".into()));
        core.apply(Cmd::Proc);
        assert!(!core.apply(Cmd::Error("errore inventato".into())));
        assert_eq!(core.stage, Stage::Review);
        assert_eq!(core.text_buf, "testo provvisorio");
        assert_eq!(core.status, "errore inventato");
        assert!(!core.apply(Cmd::Eof));
        core.on_escape();
        assert!(!core.closed);

        let mut empty = CaptureCore::new("F8".into());
        empty.apply(Cmd::Error("errore inventato".into()));
        assert_eq!(empty.stage, Stage::Review);
        assert!(empty.text_buf.is_empty());
        assert!(!empty.apply(Cmd::Eof));
        empty.on_escape();
        assert!(empty.closed);

        let mut done = CaptureCore::new("F8".into());
        done.apply(Cmd::Final("nota finale".into()));
        done.apply(Cmd::Error("errore inventato".into()));
        assert_eq!(done.text_buf, "nota finale");
        assert!(done.status.is_empty());
    }

    #[test]
    fn escape_arms_once_in_review_with_text() {
        let mut core = CaptureCore::new("F8".into());
        core.apply(Cmd::Final("una nota".into()));
        core.on_escape();
        assert!(!core.closed);
        assert!(core.esc_armed);
        assert!(!core.status.is_empty());
        core.on_escape();
        assert!(core.closed);

        let mut listening = CaptureCore::new("F8".into());
        listening.on_escape();
        assert!(listening.closed);

        let mut blank = CaptureCore::new("F8".into());
        blank.apply(Cmd::Final("   ".into()));
        blank.on_escape();
        assert!(blank.closed);
        assert!(!blank.esc_armed);
    }

    #[test]
    fn save_trims_skips_empty_and_keeps_window_open_on_error() {
        let mut ok_core = CaptureCore::new("F8".into());
        ok_core.text_buf = "  ciao  ".into();
        let mut called_with = String::new();
        ok_core.save_with(|t| {
            called_with = t.to_string();
            Ok(())
        });
        assert_eq!(called_with, "ciao");
        assert!(ok_core.closed);

        let mut empty_core = CaptureCore::new("F8".into());
        empty_core.text_buf = "   ".into();
        let mut called = false;
        empty_core.save_with(|_| {
            called = true;
            Ok(())
        });
        assert!(!called);
        assert!(empty_core.closed);

        let mut err_core = CaptureCore::new("F8".into());
        err_core.text_buf = "nota".into();
        err_core.save_with(|_| Err(anyhow::anyhow!("simulated disk full")));
        assert!(!err_core.closed);
        assert_eq!(err_core.text_buf, "nota");
        assert!(err_core.status.contains("simulated disk full"));
    }

    #[test]
    fn review_starts_compact_and_expands_only_when_clicked_selected() {
        let mut core = CaptureCore::new("F8".into());
        assert!(!core.review_selected);
        core.apply(Cmd::Final("riga\n".repeat(20)));
        assert_eq!(core.stage, Stage::Review);
        assert!(!core.review_selected);
        assert!(core.review_text_height(200.0) <= 38.0);
        assert!((core.review_text_height(200.0) - REVIEW_TWO_ROWS_HEIGHT).abs() < f32::EPSILON);

        core.set_review_selected(true);
        assert!(core.review_selected);
        assert!(core.review_text_height(200.0) >= REVIEW_TWO_ROWS_HEIGHT);
        assert_eq!(core.review_text_height(180.0), 180.0);

        core.set_review_selected(false);
        assert!(!core.review_selected);
        assert!(core.review_text_height(200.0) <= 38.0);

        core.set_review_selected(true);
        core.apply(Cmd::Final("nuova nota lunga\n".repeat(30)));
        assert!(!core.review_selected);
        assert!(core.review_text_height(200.0) <= 38.0);
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;
    use egui::accesskit::{Live, Role};
    use egui_kittest::Harness;
    use kittest::{NodeT, Queryable};

    const MODES: [Mode; 2] = [Mode::Light, Mode::Dark];
    const STAGES: [Stage; 3] = [Stage::Listening, Stage::Processing, Stage::Review];
    const WINDOW: egui::Vec2 = egui::vec2(420.0, 340.0);

    /// Built by hand: `CaptureApp::new` would read the user's config.
    fn app(mode: Mode, stage: Stage, text: &str) -> CaptureApp {
        let mut core = CaptureCore::new("F8".into());
        match stage {
            Stage::Listening => core.live_text = text.into(),
            Stage::Processing => {
                core.live_text = text.into();
                core.apply(Cmd::Proc);
            }
            Stage::Review => {
                core.apply(Cmd::Final(text.into()));
            }
        }
        CaptureApp {
            core,
            rx: mpsc::channel().1,
            review_focus_pending: false,
            mode,
            press_twice: false,
        }
    }

    fn harness(app: CaptureApp) -> Harness<'static, CaptureApp> {
        let mode = app.mode;
        let mut h = Harness::builder().with_size(WINDOW).build_ui_state(
            move |ui, app: &mut CaptureApp| {
                crate::ui_theme::apply(ui.ctx(), mode);
                app.draw(ui);
            },
            app,
        );
        h.run();
        h
    }

    fn assert_inside(rect: egui::Rect, what: &str) {
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, WINDOW);
        assert!(window.contains_rect(rect), "{what}: {rect:?}");
    }

    fn luminance(c: egui::Color32) -> f64 {
        let channel = |u: u8| {
            let v = f64::from(u) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }

    fn contrast(a: egui::Color32, b: egui::Color32) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn colors_meet_contrast_in_both_themes() {
        for mode in MODES {
            let p = palette(mode);
            for stage in STAGES {
                let (fg, fill) = stage_colors(stage, mode);
                assert!(contrast(fg, fill) >= 4.5, "{stage:?} {mode:?} pill");
                assert!(contrast(fg, p.card) >= 4.5, "{stage:?} {mode:?} bars, step");
            }
            assert!(contrast(error_color(mode), p.card) >= 4.5);
            assert!(contrast(p.sub, p.card) >= 4.5);
            assert!(contrast(p.text, p.secondary) >= 4.5);
            assert!(contrast(p.on_accent, p.accent) >= 4.5);
            assert!(contrast(p.edge, p.card) >= 3.0);
        }
    }

    #[test]
    fn every_stage_fits_with_long_text_and_error_in_long_languages() {
        let _guard = crate::locale::locale_test_guard();
        let long = "una nota inventata molto lunga\n".repeat(30);
        for language in LANGUAGES {
            rust_i18n::set_locale(language);
            for mode in MODES {
                for stage in STAGES {
                    for (selected, is_wayland) in
                        [(false, false), (false, true), (true, false), (true, true)]
                    {
                        let mut app = app(mode, stage, &long);
                        app.press_twice = is_wayland;
                        app.core.review_selected = selected;
                        app.core.status =
                            ts!("grunt.save_failed", error = "errore inventato ".repeat(20))
                                .to_string();
                        let h = harness(app);
                        let hint = match stage {
                            Stage::Listening if is_wayland => {
                                ts!("grunt.hint.listening_wayland").to_string()
                            }
                            Stage::Listening => ts!("grunt.hint.listening").to_string(),
                            Stage::Processing => ts!("grunt.hint.processing").to_string(),
                            Stage::Review => ts!("grunt.hint.review", hotkey = "F8").to_string(),
                        };
                        let what = format!("{language} {mode:?} {stage:?} {selected}");
                        assert_inside(h.get_by_label(&hint).rect(), &what);
                        assert_inside(h.get_by_label(&step_name(stage)).rect(), &what);
                        let title = h
                            .get_by_role_and_label(Role::Label, &stage_title(stage))
                            .rect();
                        let elapsed = h.get_by_label(&h.state().core.elapsed).rect();
                        assert!(!title.intersects(elapsed), "{what}: {title:?} {elapsed:?}");
                        let status = h.get_by_label(&h.state().core.status).rect();
                        assert_inside(status, &what);
                        assert!(status.bottom() <= WINDOW.y - 16.0, "{what}: {status:?}");
                        if stage != Stage::Review {
                            continue;
                        }
                        let save = h
                            .get_by_role_and_label(Role::Button, &ts!("grunt.save"))
                            .rect();
                        let cancel = h
                            .get_by_role_and_label(Role::Button, &ts!("grunt.cancel"))
                            .rect();
                        assert_inside(save, &what);
                        assert_inside(cancel, &what);
                        assert_eq!(save.size(), cancel.size(), "{what}");
                        assert_eq!(save.height(), PRIMARY_HEIGHT, "{what}");
                        assert!(save.width() >= 128.0, "{what}");
                        assert_eq!(save.top(), cancel.top(), "{what}");
                        assert!((cancel.left() - save.right() - 8.0).abs() < 0.5, "{what}");
                        let middle = (save.left() + cancel.right()) / 2.0;
                        assert!((middle - WINDOW.x / 2.0).abs() < 1.0, "{what}: {middle}");
                    }
                }
            }
        }
    }

    #[test]
    fn error_messages_are_whole_and_inside_the_window() {
        let _guard = crate::locale::locale_test_guard();
        let long = "una nota inventata molto lunga\n".repeat(30);
        for language in LANGUAGES {
            rust_i18n::set_locale(language);
            for mode in MODES {
                for message in [
                    ts!("error.microphone"),
                    ts!("error.model"),
                    ts!("error.transcription"),
                    ts!("error.transcription_note"),
                ] {
                    let message = message.to_string();
                    let mut app = app(mode, Stage::Processing, &long);
                    app.core.apply(Cmd::Error(message.clone()));
                    let h = harness(app);
                    let what = format!("{language} {mode:?} {message}");
                    let status = h.get_by_label(&message);
                    assert_inside(status.rect(), &what);
                    assert!(status.rect().bottom() <= WINDOW.y - 16.0, "{what}");
                    assert_eq!(status.accesskit_node().data().live(), Some(Live::Assertive));
                    // Card margins leave 388 points for the two status rows.
                    let elided = h.ctx.fonts_mut(|fonts| {
                        let mut job = egui::text::LayoutJob::simple(
                            message.clone(),
                            egui::FontId::proportional(12.0),
                            egui::Color32::BLACK,
                            status.rect().width(),
                        );
                        job.wrap.max_rows = 2;
                        fonts.layout_job(job).elided
                    });
                    assert!(!elided, "{what}");
                }
            }
        }
    }

    const LANGUAGES: [&str; 9] = ["en", "it", "de", "es", "pt", "fr", "pl", "el", "uk"];

    fn stage_title(stage: Stage) -> String {
        match stage {
            Stage::Listening => ts!("grunt.stage.listening").to_string(),
            Stage::Processing => ts!("grunt.stage.processing").to_string(),
            Stage::Review => ts!("grunt.stage.review").to_string(),
        }
    }

    fn step_name(stage: Stage) -> String {
        match stage {
            Stage::Listening => ts!("grunt.step.speak").to_string(),
            Stage::Processing => ts!("grunt.step.transcribe").to_string(),
            Stage::Review => ts!("grunt.step.review").to_string(),
        }
    }

    #[test]
    fn step_labels_fit_their_column_in_every_language() {
        let _guard = crate::locale::locale_test_guard();
        let h = harness(app(Mode::Light, Stage::Listening, ""));
        for language in LANGUAGES {
            rust_i18n::set_locale(language);
            for stage in STAGES {
                let name = step_name(stage);
                let width = h.ctx.fonts_mut(|fonts| {
                    fonts
                        .layout_no_wrap(
                            name.clone(),
                            egui::FontId::proportional(12.0),
                            egui::Color32::BLACK,
                        )
                        .size()
                        .x
                });
                assert!(width + 1.0 <= STEP_WIDTH, "{language} {name}: {width}");
            }
        }
    }

    #[test]
    fn steps_are_one_silent_node_naming_the_active_step() {
        let _guard = crate::locale::locale_test_guard();
        for mode in MODES {
            for stage in STAGES {
                let h = harness(app(mode, stage, "nota"));
                for other in STAGES {
                    let found = h
                        .query_all_by_role_and_label(Role::Label, &step_name(other))
                        .count();
                    assert_eq!(found, usize::from(other == stage), "{stage:?} {other:?}");
                }
                let name = step_name(stage);
                let node = h.get_by_role_and_label(Role::Label, &name);
                assert_eq!(node.accesskit_node().data().live(), None);
            }
        }
    }

    #[test]
    fn active_icon_pulses_only_while_working_and_with_animations_on() {
        let half = PULSE_PERIOD / 2.0;
        for stage in [Stage::Listening, Stage::Processing] {
            assert_eq!(pulse_scale(stage, 0.0, 0.2), 1.0);
            assert_eq!(pulse_scale(stage, half, 0.2), 1.0 + PULSE_GROWTH);
            assert_eq!(pulse_scale(stage, half, 0.0), 1.0);
        }
        assert_eq!(pulse_scale(Stage::Review, half, 0.2), 1.0);
        const { assert!(STEP_ICON * (1.0 + PULSE_GROWTH) <= STEP_ICON_BOX) };
    }

    #[test]
    fn italian_buttons_are_128_by_40() {
        let _guard = crate::locale::locale_test_guard();
        rust_i18n::set_locale("it");
        for mode in MODES {
            let h = harness(app(mode, Stage::Review, "nota"));
            for label in ["Salva", "Annulla"] {
                let rect = h.get_by_role_and_label(Role::Button, label).rect();
                assert_eq!(rect.size(), egui::vec2(128.0, 40.0), "{label} {mode:?}");
            }
        }
    }

    #[test]
    fn preview_opens_with_space_and_enter_and_editor_is_named() {
        let _guard = crate::locale::locale_test_guard();
        for mode in MODES {
            for key in [egui::Key::Space, egui::Key::Enter] {
                let mut h = harness(app(mode, Stage::Review, "comprare il pane"));
                h.get_by_role_and_label(Role::Button, "comprare il pane")
                    .focus();
                h.run();
                let ring = egui::Stroke::new(2.0, palette(mode).accent);
                assert!(
                    h.output().shapes.iter().any(|clipped| matches!(
                        &clipped.shape,
                        egui::Shape::Rect(shape) if shape.stroke == ring
                    )),
                    "focus ring {mode:?}"
                );
                h.key_press(key);
                h.run();
                h.run();
                assert!(h.state().core.review_selected, "{key:?} {mode:?}");
                let name = ts!("grunt.stage.review");
                let editor = h.get_by_role_and_label(Role::MultilineTextInput, &name);
                assert!(editor.accesskit_node().is_focused(), "{key:?} {mode:?}");
                assert_eq!(h.state().core.text_buf, "comprare il pane");
            }
        }
    }

    #[test]
    fn buttons_do_not_move_and_first_click_counts_while_editing() {
        let _guard = crate::locale::locale_test_guard();
        for mode in MODES {
            // Empty text: Save closes without touching the grunts store.
            for label in [ts!("grunt.save"), ts!("grunt.cancel")] {
                let mut h = harness(app(mode, Stage::Review, ""));
                let before = h.get_by_label(&label).rect();
                h.get_by_role_and_label(Role::Button, &ts!("grunt.stage.review"))
                    .click();
                h.run();
                assert!(h.state().core.review_selected);
                assert_eq!(h.get_by_label(&label).rect(), before);
                h.get_by_label(&label).click();
                h.run();
                assert!(h.state().core.closed, "{mode:?}");
            }
        }
    }

    #[test]
    fn title_is_polite_status_is_assertive_and_the_rest_is_silent() {
        let _guard = crate::locale::locale_test_guard();
        for mode in MODES {
            let mut h = harness(app(mode, Stage::Listening, "testo parziale"));
            let live = |h: &Harness<'_, CaptureApp>, label: &str| {
                h.get_by_label(label).accesskit_node().data().live()
            };
            let title_id = h
                .get_by_label(&ts!("grunt.stage.listening"))
                .accesskit_node()
                .id();
            // The status node exists before there is anything to say.
            let status = |h: &Harness<'_, CaptureApp>| {
                let nodes: Vec<_> = h
                    .root()
                    .children_recursive()
                    .filter(|n| n.accesskit_node().data().live() == Some(Live::Assertive))
                    .map(|n| n.accesskit_node().id())
                    .collect();
                assert_eq!(nodes.len(), 1);
                nodes[0]
            };
            let status_id = status(&h);
            assert_eq!(live(&h, &ts!("grunt.stage.listening")), Some(Live::Polite));
            assert_eq!(live(&h, "testo parziale"), None);
            assert_eq!(live(&h, "00:00"), None);

            h.state_mut().core.apply(Cmd::Final("nota".into()));
            h.state_mut().core.on_escape();
            h.run();
            let name = ts!("grunt.stage.review");
            let title = h.get_by_role_and_label(Role::Label, &name);
            assert_eq!(title.accesskit_node().id(), title_id);
            assert_eq!(title.accesskit_node().data().live(), Some(Live::Polite));
            assert_eq!(status(&h), status_id);
            assert_eq!(
                live(&h, &ts!("grunt.discard_confirm")),
                Some(Live::Assertive)
            );
        }
    }
}
