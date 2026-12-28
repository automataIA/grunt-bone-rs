//! "My Grunts" / "History" list window (feature `ui`): saved voice
//! notes or recent dictation transcripts, newest first, each with its
//! date, a Copy button and a two-click delete. Opened from the tray
//! menu as `grunt-bone-rs ui --grunts` / `ui --history`.

use anyhow::Result;
use chrono::{DateTime, Local, NaiveDate};
use eframe::egui;
use std::time::{Duration, Instant};

use crate::config;
use crate::grunts;
use crate::history;
use crate::ts;

/// Padding, icon side and gap inside a row action button.
const ACTION_PAD: f32 = 10.0;
const ACTION_ICON: f32 = 16.0;
const ACTION_GAP: f32 = 6.0;
/// Vertical space between the note text and its date.
const DATE_GAP: f32 = 6.0;

/// Which store this window lists.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Grunts,
    History,
}

impl Kind {
    fn title(self) -> String {
        match self {
            Kind::Grunts => ts!("list.grunts.title").to_string(),
            Kind::History => ts!("list.history.title").to_string(),
        }
    }

    /// Rows as (text, created) pairs, newest first.
    fn load(self) -> Result<Vec<(String, String)>> {
        Ok(match self {
            Kind::Grunts => grunts::load()?
                .grunts
                .into_iter()
                .map(|g| (g.text, g.created))
                .collect(),
            Kind::History => history::load()?
                .entries
                .into_iter()
                .map(|e| (e.text, e.created))
                .collect(),
        })
    }

    fn remove(self, index: usize) -> Result<()> {
        match self {
            Kind::Grunts => grunts::remove(index),
            Kind::History => history::remove(index),
        }
    }

    /// The Wayland hint is needed only if the key cannot be held. A voice note
    /// is held whatever the mode says.
    fn press_twice(
        self,
        config: &config::Config,
        is_wayland: bool,
        can_hold: fn(&str) -> bool,
    ) -> bool {
        is_wayland
            && match self {
                Kind::Grunts => !can_hold(&config.hotkey_grunt),
                Kind::History => {
                    config.mode == config::DictationMode::Toggle || !can_hold(&config.hotkey)
                }
            }
    }

    fn empty_hint(self, config: &config::Config, press_twice: bool) -> String {
        match (self, press_twice) {
            (Kind::Grunts, false) => ts!("list.grunts.empty", hotkey = &config.hotkey_grunt),
            (Kind::Grunts, true) => ts!("list.grunts.empty_wayland", hotkey = &config.hotkey_grunt),
            (Kind::History, false) => ts!("list.history.empty", hotkey = &config.hotkey),
            (Kind::History, true) => ts!("list.history.empty_wayland", hotkey = &config.hotkey),
        }
    }
}

/// List date in the interface language: today, yesterday, otherwise day/month/year.
/// English (also the fallback for untranslated languages) uses year-month-day,
/// which cannot be misread. An unparsable value is shown as it is.
fn display_date(rfc3339: &str, today: NaiveDate) -> String {
    let Ok(parsed) = DateTime::parse_from_rfc3339(rfc3339) else {
        return rfc3339.to_string();
    };
    let local = parsed.with_timezone(&Local);
    let date = local.date_naive();
    let time = local.format("%H:%M").to_string();
    if date == today {
        return ts!("list.date.today", time = time);
    }
    if today.pred_opt() == Some(date) {
        return ts!("list.date.yesterday", time = time);
    }
    let locale = rust_i18n::locale();
    let english = &*locale == "en"
        || !rust_i18n::available_locales!()
            .iter()
            .any(|l| *l == &*locale);
    let day = local.format(if english { "%Y-%m-%d" } else { "%d/%m/%Y" });
    format!("{day} {time}")
}

pub fn run(kind: Kind) -> Result<()> {
    crate::ui_common::force_x11_under_wsl();
    let title = kind.title();
    let options = crate::ui_common::window_options(440.0, 560.0, title, true, false, true);
    eframe::run_native(
        &kind.title(),
        options,
        Box::new(move |cc| {
            let mode = crate::ui_theme::setup(&cc.egui_ctx);
            Ok(Box::new(ListApp::new(kind, mode)))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

struct ListApp {
    kind: Kind,
    /// (text, created) rows, newest first.
    rows: Vec<(String, String)>,
    status: String,
    /// Errors are announced assertively, successes politely.
    status_error: bool,
    /// The status is only spoken: not painted and taking no space.
    status_hidden: bool,
    /// Leave the live node empty for one pass, so a repeated text is spoken.
    status_blank_once: bool,
    /// Deletes one row from the store (replaced by tests).
    remove_fn: fn(Kind, usize) -> Result<()>,
    /// Index whose ✕ was clicked once; the next click really deletes.
    confirm_delete: Option<usize>,
    /// Row whose copy just succeeded (shows "Copiato ✓" feedback).
    copied_index: Option<usize>,
    copied_at: Option<Instant>,
    /// Row whose full text is expanded after a click; None = max 2 lines with "…".
    expanded_index: Option<usize>,
    /// For the empty-state hint (actual configured hotkeys).
    config: config::Config,
    /// Picks the press-to-toggle hints (set by tests).
    press_twice: bool,
    mode: crate::ui_theme::Mode,
    last_refresh: Instant,
    focused_last: bool,
}

impl ListApp {
    fn new(kind: Kind, mode: crate::ui_theme::Mode) -> Self {
        let config = config::load().unwrap_or_default();
        let is_wayland = cfg!(target_os = "linux") && std::env::var("WAYLAND_DISPLAY").is_ok();
        let press_twice = kind.press_twice(&config, is_wayland, crate::ui::can_hold);
        let mut app = Self {
            kind,
            rows: Vec::new(),
            status: String::new(),
            status_error: false,
            status_hidden: false,
            status_blank_once: false,
            remove_fn: Kind::remove,
            confirm_delete: None,
            copied_index: None,
            copied_at: None,
            expanded_index: None,
            config,
            press_twice,
            mode,
            last_refresh: Instant::now(),
            focused_last: true,
        };
        app.apply_loaded_rows(kind.load(), true);
        app
    }

    /// Re-read the store from disk and update the list only if it changed.
    fn refresh(&mut self) {
        self.last_refresh = Instant::now();
        let result = self.kind.load();
        self.apply_loaded_rows(result, false);
    }

    fn apply_loaded_rows(&mut self, result: Result<Vec<(String, String)>>, is_initial: bool) {
        match result {
            Ok(rows) => {
                if is_initial || rows != self.rows {
                    if !is_initial {
                        self.confirm_delete = None;
                    }
                    self.copied_index = None;
                    self.copied_at = None;
                    self.expanded_index = None;
                    self.rows = rows;
                }
            }
            Err(e) if is_initial => {
                self.rows = Vec::new();
                self.status = ts!("list.load_failed", error = format!("{e:#}")).to_string();
                self.status_hidden = false;
                self.status_error = true;
            }
            Err(e) => {
                self.status = ts!("list.refresh_failed", error = format!("{e:#}")).to_string();
                self.status_hidden = false;
                self.status_error = true;
            }
        }
    }

    fn request_delete(&mut self, index: usize) {
        self.confirm_delete = Some(index);
        self.status.clear();
    }

    fn delete(&mut self, index: usize) {
        let (kind, remove_fn) = (self.kind, self.remove_fn);
        self.delete_with(index, |i| remove_fn(kind, i));
    }

    fn delete_with(&mut self, index: usize, remove_fn: impl FnOnce(usize) -> Result<()>) {
        match remove_fn(index) {
            Ok(()) => {
                if index < self.rows.len() {
                    self.rows.remove(index);
                }
                self.status = ts!("list.deleted").to_string();
                self.status_hidden = true;
                self.status_error = false;
            }
            Err(e) => {
                self.status = ts!("list.delete_failed", error = format!("{e:#}")).to_string();
                self.status_hidden = false;
                self.status_error = true;
            }
        }
        self.status_blank_once = true;
        self.confirm_delete = None;
        self.copied_index = None;
        self.copied_at = None;
    }

    fn copy(&mut self, index: usize) {
        let Some((text, _)) = self.rows.get(index) else {
            return;
        };
        let text = text.clone();
        let ok = self.copy_with(&text, |t| {
            arboard::Clipboard::new()
                .and_then(|mut c| c.set_text(t.to_owned()))
                .map_err(|e| e.to_string())
        });
        if ok {
            self.copied_index = Some(index);
            self.copied_at = Some(Instant::now());
        }
    }

    fn copy_with(
        &mut self,
        text: &str,
        copy_fn: impl Fn(&str) -> std::result::Result<(), String>,
    ) -> bool {
        let ok = match copy_fn(text) {
            Ok(()) => {
                self.status = ts!("list.copied").to_string();
                true
            }
            Err(e) => {
                self.status = ts!("list.copy_failed", error = e).to_string();
                false
            }
        };
        self.confirm_delete = None;
        self.status_error = !ok;
        self.status_hidden = false;
        self.status_blank_once = true;
        if !ok {
            self.copied_index = None;
            self.copied_at = None;
        }
        ok
    }
}

impl eframe::App for ListApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let focused = ctx.input(|i| i.focused);
        if (focused && !self.focused_last) || self.last_refresh.elapsed() >= Duration::from_secs(1)
        {
            self.refresh();
        }
        self.focused_last = focused;
        if self
            .copied_at
            .is_some_and(|at| at.elapsed() >= Duration::from_secs(2))
        {
            self.copied_at = None;
            self.copied_index = None;
        }
        if self.copied_index.is_some_and(|i| i >= self.rows.len()) {
            self.copied_index = None;
            self.copied_at = None;
        }
        ctx.request_repaint_after(Duration::from_millis(250));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl ListApp {
    /// Status message as a live region. The node exists even without a
    /// message, taking no space, so screen readers catch the next change.
    fn draw_status(&mut self, ui: &mut egui::Ui, color: egui::Color32) {
        let rect = if self.status.is_empty() || self.status_hidden {
            egui::Rect::from_min_size(ui.cursor().min, egui::Vec2::ZERO)
        } else {
            let width = ui.available_width();
            let galley = ui.painter().layout(
                self.status.clone(),
                egui::FontId::proportional(13.0),
                color,
                width,
            );
            let (_, rect) = ui.allocate_space(egui::vec2(width, galley.size().y));
            ui.painter().galley(rect.min, galley, color);
            ui.add_space(8.0);
            rect
        };
        let id = egui::Id::unique("list_status");
        let spoken = if std::mem::take(&mut self.status_blank_once) {
            ui.ctx().request_repaint();
            ""
        } else {
            self.status.as_str()
        };
        ui.interact(rect, id, egui::Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, spoken));
        crate::ui_common::announce(ui, id, self.status_error);
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        let p = crate::ui_theme::palette(self.mode);
        let (ok_tone, danger_tone) = crate::ui_theme::action_tones(self.mode);
        egui::Frame::new()
            .fill(p.bg)
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                self.draw_status(ui, p.sub);

                // One column for both actions, wide enough for the longest label.
                let rail_w = [
                    ts!("list.copy"),
                    ts!("list.copied"),
                    ts!("list.delete"),
                    ts!("list.delete_confirm"),
                ]
                .iter()
                .map(|label| {
                    ui.painter()
                        .layout_no_wrap(label.to_string(), egui::FontId::proportional(12.0), p.sub)
                        .size()
                        .x
                })
                .fold(0.0, f32::max);
                let rail_w = (2.0 * ACTION_PAD + ACTION_ICON + ACTION_GAP + rail_w)
                    .ceil()
                    .clamp(108.0, 140.0);

                egui::ScrollArea::vertical()
                    .max_height(ui.available_height())
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 12.0;
                        if self.rows.is_empty() {
                            ui.add_space(24.0);
                            egui::Frame::new()
                                .fill(p.card)
                                .stroke(egui::Stroke::new(1.0, p.edge))
                                .corner_radius(10u8)
                                .inner_margin(egui::Margin::same(18))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.vertical_centered(|ui| {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(
                                                    self.kind
                                                        .empty_hint(&self.config, self.press_twice),
                                                )
                                                .color(p.sub),
                                            )
                                            .wrap(),
                                        );
                                    });
                                });
                        }
                        let window_right = ui.clip_rect().right();
                        let today = Local::now().date_naive();
                        // Applied after the loop: removing a row mid-loop would
                        // index past the end.
                        let mut to_delete = None;
                        for i in 0..self.rows.len() {
                            let (text, created) = self.rows[i].clone();
                            let confirming = self.confirm_delete == Some(i);
                            let copied = self.copied_index == Some(i);
                            let expanded = self.expanded_index == Some(i);
                            let mut card_clicked_outside = false;

                            let card_w = ui.available_width();
                            // Measure natural card height from text galley so the card hugs its contents
                            // without ever exceeding `window_right`.
                            let col_gap: f32 = 14.0;
                            let pad: f32 = 14.0;
                            let inner_w = (card_w - 2.0 * pad).max(80.0);
                            let text_w = (inner_w - rail_w - col_gap).max(40.0);
                            let galley = crate::ui_common::layout_rows_galley(
                                ui.painter(),
                                &text,
                                14.0,
                                p.text,
                                text_w,
                                if expanded { usize::MAX } else { 2 },
                            );
                            let date = display_date(&created, today);
                            let date_h = ui
                                .painter()
                                .layout_no_wrap(
                                    date.clone(),
                                    egui::FontId::proportional(12.0),
                                    p.sub,
                                )
                                .size()
                                .y;
                            let text_block_h = galley.size().y + DATE_GAP + date_h;
                            // The action column is two buttons with 8px between them.
                            let rail_h = 2.0 * crate::ui_common::CONTROL_HEIGHT + 8.0;
                            let card_h = text_block_h.max(rail_h) + 2.0 * pad;

                            let (card_rect, _) = ui.allocate_exact_size(
                                egui::vec2(card_w.min(window_right - ui.cursor().left()), card_h),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(card_rect, 10.0, p.secondary);

                            // Column 1: fixed rail inside card_rect (never grows on hover).
                            let rail_rect = egui::Rect::from_min_size(
                                egui::pos2(card_rect.left() + pad, card_rect.top() + pad),
                                egui::vec2(rail_w, card_h - 2.0 * pad),
                            );
                            ui.scope_builder(egui::UiBuilder::new().max_rect(rail_rect), |ui| {
                                ui.spacing_mut().item_spacing.y = 8.0;
                                let del_tone = if confirming {
                                    crate::ui_theme::ActionTone {
                                        bg: egui::Color32::from_rgb(0xb4, 0x23, 0x18),
                                        fg: egui::Color32::WHITE,
                                    }
                                } else {
                                    danger_tone
                                };
                                let del_label = if confirming {
                                    ts!("list.delete_confirm")
                                } else {
                                    ts!("list.delete")
                                };
                                if action_icon_hover_button(
                                    ui,
                                    egui::Id::unique(("row_delete", i)),
                                    rail_w,
                                    crate::ui_common::RowIcon::Trash,
                                    &del_label,
                                    del_tone,
                                    confirming,
                                )
                                .clicked()
                                {
                                    if confirming {
                                        to_delete = Some(i);
                                    } else {
                                        self.request_delete(i);
                                    }
                                }
                                let copy_label = if copied {
                                    ts!("list.copied")
                                } else {
                                    ts!("list.copy")
                                };
                                if action_icon_hover_button(
                                    ui,
                                    egui::Id::unique(("row_copy", i)),
                                    rail_w,
                                    if copied {
                                        crate::ui_common::RowIcon::Check
                                    } else {
                                        crate::ui_common::RowIcon::Copy
                                    },
                                    &copy_label,
                                    ok_tone,
                                    false,
                                )
                                .clicked()
                                {
                                    self.copy(i);
                                }
                            });

                            // Column 2: text strictly bounded to [text_left, card_rect.right() - pad].
                            let text_left = rail_rect.right() + col_gap;
                            let text_right = (card_rect.right() - pad).min(window_right);
                            let text_rect = egui::Rect::from_min_max(
                                egui::pos2(text_left, card_rect.top() + pad),
                                egui::pos2(text_right, card_rect.bottom() - pad),
                            );
                            ui.scope_builder(egui::UiBuilder::new().max_rect(text_rect), |ui| {
                                // Intersect, so scrolled rows never paint outside the list.
                                ui.shrink_clip_rect(text_rect);
                                ui.spacing_mut().item_spacing.y = DATE_GAP;
                                let draw_w = (text_rect.width()).max(1.0);
                                let g = crate::ui_common::layout_rows_galley(
                                    ui.painter(),
                                    &text,
                                    14.0,
                                    p.text,
                                    draw_w,
                                    if expanded { usize::MAX } else { 2 },
                                );
                                let (_, rect) = ui.allocate_space(egui::vec2(draw_w, g.size().y));
                                let resp = ui.interact(
                                    rect,
                                    egui::Id::unique(("row_note", i)),
                                    egui::Sense::click(),
                                );
                                ui.painter().galley(rect.min, g, p.text);
                                if resp.clicked() {
                                    self.expanded_index = if expanded { None } else { Some(i) };
                                }
                                resp.widget_info(|| {
                                    egui::WidgetInfo::labeled(egui::Role::Button, true, &text)
                                });
                                let open = self.expanded_index == Some(i);
                                ui.ctx().accesskit_node_builder(resp.id, |node| {
                                    node.set_expanded(open);
                                });
                                if resp.has_focus() {
                                    crate::ui_common::paint_focus_ring(ui, rect, 4.0);
                                }
                                scroll_to_keyboard_focus(&resp);
                                let text_hovered = resp.hovered();
                                resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                if expanded
                                    && ui.ctx().input(|inp| inp.pointer.any_pressed())
                                    && !text_hovered
                                {
                                    card_clicked_outside = true;
                                }
                                ui.label(egui::RichText::new(date).size(12.0).color(p.sub));
                            });

                            if card_clicked_outside {
                                self.expanded_index = None;
                            }
                        }
                        if let Some(i) = to_delete {
                            self.delete(i);
                            ui.ctx().request_repaint();
                        }
                    });
            });
    }
}

/// Scroll a row widget into view when Tab or the arrows move focus to it.
fn scroll_to_keyboard_focus(resp: &egui::Response) {
    if resp.gained_focus() && keyboard_focused(resp) {
        resp.scroll_to_me(None);
    }
}

/// Focus that arrived from the keyboard, not from a mouse click.
fn keyboard_focused(resp: &egui::Response) -> bool {
    resp.focused_via()
        .is_some_and(|via| via != egui::FocusDirection::None)
}

/// Row action: a square icon button at rest; on mouse hover, keyboard focus
/// or `always_label` (armed delete) it fills the fixed `column_w` with icon +
/// label. The column is always reserved, so nothing around it ever moves.
fn action_icon_hover_button(
    ui: &mut egui::Ui,
    id: egui::Id,
    column_w: f32,
    icon: crate::ui_common::RowIcon,
    label: &str,
    tone: crate::ui_theme::ActionTone,
    always_label: bool,
) -> egui::Response {
    let side = crate::ui_common::CONTROL_HEIGHT;
    let (_, slot) = ui.allocate_space(egui::vec2(column_w, side));
    let wide = slot;
    let square = egui::Rect::from_min_size(slot.min, egui::Vec2::splat(side));
    // The hit area follows what was painted in the previous pass.
    let was_wide = always_label
        || ui
            .ctx()
            .read_response(id)
            .is_some_and(|r| r.hovered() || keyboard_focused(&r));
    let response = ui.interact(
        if was_wide { wide } else { square },
        id,
        egui::Sense::click(),
    );
    let enabled = ui.is_enabled();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    scroll_to_keyboard_focus(&response);

    let expanded = always_label || response.hovered() || keyboard_focused(&response);
    if expanded != was_wide {
        ui.ctx().request_repaint();
    }
    let paint_rect = if expanded { wide } else { square };
    let pnt = ui.painter();
    pnt.rect(
        paint_rect,
        7.0,
        tone.bg,
        egui::Stroke::new(1.0, tone.fg),
        egui::StrokeKind::Inside,
    );
    let icon_left = if expanded {
        paint_rect.left() + ACTION_PAD
    } else {
        paint_rect.center().x - ACTION_ICON / 2.0
    };
    crate::ui_common::paint_row_icon(
        pnt,
        icon,
        egui::pos2(icon_left, paint_rect.center().y - ACTION_ICON / 2.0),
        ACTION_ICON,
        tone.fg,
    );
    if expanded {
        let text_left = icon_left + ACTION_ICON + ACTION_GAP;
        let mut job = egui::text::LayoutJob::simple_singleline(
            label.to_owned(),
            egui::FontId::proportional(12.0),
            tone.fg,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(
            (paint_rect.right() - ACTION_PAD - text_left).max(10.0),
        );
        let galley = pnt.layout_job(job);
        pnt.galley(
            egui::pos2(text_left, paint_rect.center().y - galley.size().y / 2.0),
            galley,
            tone.fg,
        );
    }
    if response.has_focus() {
        crate::ui_common::paint_focus_ring(ui, paint_rect, 7.0);
    }
    response
        .on_hover_text(label.to_string())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_app() -> ListApp {
        ListApp {
            kind: Kind::Grunts,
            rows: vec![
                ("prima nota fittizia".into(), "2026-01-01T10:00:00Z".into()),
                (
                    "seconda nota fittizia".into(),
                    "2026-01-02T10:00:00Z".into(),
                ),
                ("terza nota fittizia".into(), "2026-01-03T10:00:00Z".into()),
            ],
            status: "vecchio stato".into(),
            status_error: false,
            status_hidden: false,
            status_blank_once: false,
            remove_fn: |_, _| Ok(()),
            confirm_delete: None,
            copied_index: None,
            copied_at: None,
            expanded_index: None,
            config: config::Config::default(),
            press_twice: false,
            mode: crate::ui_theme::Mode::Light,
            last_refresh: Instant::now(),
            focused_last: true,
        }
    }

    #[test]
    fn delete_requires_confirmation_and_can_move() {
        let mut app = sample_app();
        app.request_delete(0);
        assert_eq!(app.confirm_delete, Some(0));
        assert_eq!(app.rows.len(), 3);
        assert!(app.status.is_empty());

        app.request_delete(2);
        assert_eq!(app.confirm_delete, Some(2));
        assert_eq!(app.rows.len(), 3);
    }

    #[test]
    fn delete_with_success_and_error() {
        let _guard = crate::locale::locale_test_guard();
        let mut ok_app = sample_app();
        ok_app.confirm_delete = Some(1);
        ok_app.delete_with(1, |_| Ok(()));
        assert_eq!(ok_app.rows.len(), 2);
        assert_eq!(ok_app.rows[1].0, "terza nota fittizia");
        assert_eq!(ok_app.confirm_delete, None);

        let mut err_app = sample_app();
        err_app.confirm_delete = Some(0);
        err_app.delete_with(0, |_| Err(anyhow::anyhow!("disco pieno")));
        assert_eq!(err_app.rows.len(), 3);
        assert_eq!(err_app.confirm_delete, None);
        assert!(err_app.status.contains("disco pieno"));
        let expected = ts!("list.delete_failed", error = "disco pieno").to_string();
        assert_eq!(err_app.status, expected);
    }

    #[test]
    fn copy_with_success_and_error() {
        let _guard = crate::locale::locale_test_guard();
        let mut ok_app = sample_app();
        ok_app.confirm_delete = Some(0);
        ok_app.copy_with("prima", |_| Ok(()));
        assert_eq!(ok_app.status, ts!("list.copied").to_string());
        assert_eq!(ok_app.confirm_delete, None);
        assert_eq!(ok_app.rows.len(), 3);

        let mut row_app = sample_app();
        assert!(row_app.copy_with("prima", |_| Ok(())));
        row_app.copied_index = Some(0);
        row_app.copied_at = Some(Instant::now());
        assert_eq!(row_app.copied_index, Some(0));
        assert!(!row_app.copy_with("prima", |_| Err("clipboard assente".into())));
        assert_eq!(row_app.copied_index, None);

        let mut err_app = sample_app();
        err_app.copy_with("prima", |_| Err("clipboard assente".into()));
        assert!(err_app.status.contains("clipboard assente"));
        assert_eq!(err_app.rows.len(), 3);
    }

    #[test]
    fn apply_loaded_rows_initial_and_refresh() {
        let mut app = sample_app();
        app.apply_loaded_rows(Err(anyhow::anyhow!("io rotto")), true);
        assert!(app.rows.is_empty());
        assert!(app.status.contains("io rotto"));

        app.confirm_delete = Some(1);
        let new_rows = vec![("nuova".into(), "2026-02-01T00:00:00Z".into())];
        app.apply_loaded_rows(Ok(new_rows.clone()), false);
        assert_eq!(app.rows, new_rows);
        assert_eq!(app.confirm_delete, None);

        app.confirm_delete = Some(0);
        app.apply_loaded_rows(Ok(new_rows.clone()), false);
        assert_eq!(app.confirm_delete, Some(0));

        app.apply_loaded_rows(Err(anyhow::anyhow!("errore poll")), false);
        assert_eq!(app.rows, new_rows);
        assert!(app.status.contains("errore poll"));
    }

    #[test]
    fn list_window_can_shrink_to_320px_without_horizontal_overflow() {
        use kittest::Queryable;
        let _guard = crate::locale::locale_test_guard();
        let mut app = sample_app();
        app.rows.push((
            "Testo molto lungo che deve andare a capo dentro la card anche quando la finestra viene stretta a trecentoventi pixel senza spingere fuori i pulsanti.".into(),
            "2026-12-26T12:00:00+01:00".into(),
        ));
        let row_texts: Vec<String> = app.rows.iter().map(|r| r.0.clone()).collect();
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(320.0, 560.0))
            .build_ui(move |ui| {
                crate::ui_theme::apply(ui.ctx(), crate::ui_theme::Mode::Dark);
                app.draw(ui);
            });
        harness.run();
        harness.run();
        // Query every accessible node via full accessibility tree not needed:
        // assert copy/delete buttons lie inside the 320px width.
        let label = ts!("list.copy");
        for btn in harness.get_all_by_label(label.as_str()) {
            let r = btn.rect();
            assert!(
                r.left() >= 0.0 && r.right() <= 320.0,
                "button overflow: {r:?}"
            );
        }
        for text in &row_texts {
            for n in harness.get_all_by_label(text.as_str()) {
                let r = n.rect();
                assert!(
                    r.right() <= 320.0 - 28.0,
                    "row text galley must wrap inside the card, got {r:?}"
                );
            }
        }
    }

    use crate::ui_theme::Mode;
    use egui::accesskit::{Live, Role};
    use kittest::{NodeT, Queryable};

    const LONG_NOTE: &str = "Nota inventata molto lunga, scritta solo per superare le due righe \
        della scheda: parla di un gatto che impara a suonare il mandolino, di un treno che \
        arriva sempre in anticipo e di una ricetta di zuppa che nessuno ha mai provato davvero.";

    fn harness(width: f32, mode: Mode) -> egui_kittest::Harness<'static, ListApp> {
        let mut app = sample_app();
        app.status.clear();
        app.mode = mode;
        app.rows[0].0 = LONG_NOTE.into();
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(width, 560.0))
            .build_ui_state(
                move |ui, app: &mut ListApp| {
                    crate::ui_theme::apply(ui.ctx(), mode);
                    app.draw(ui);
                },
                app,
            );
        h.run();
        h
    }

    fn each_window(test: impl Fn(egui_kittest::Harness<'static, ListApp>, f32)) {
        let _guard = crate::locale::locale_test_guard();
        for width in [320.0, 440.0] {
            for mode in [Mode::Light, Mode::Dark] {
                test(harness(width, mode), width);
            }
        }
    }

    fn press(h: &mut egui_kittest::Harness<'static, ListApp>, key: egui::Key) {
        h.key_press(key);
        h.run();
        h.run();
    }

    /// Rect of the first (top) button with this accessible name.
    fn first_button(h: &egui_kittest::Harness<'static, ListApp>, label: &str) -> egui::Rect {
        h.get_all_by_role_and_label(Role::Button, label)
            .next()
            .expect("button")
            .rect()
    }

    #[test]
    fn row_actions_are_32_square_buttons_with_names() {
        each_window(|h, width| {
            for key in [ts!("list.delete"), ts!("list.copy")] {
                let buttons: Vec<_> = h
                    .get_all_by_role_and_label(Role::Button, key.as_ref())
                    .collect();
                assert_eq!(buttons.len(), 3);
                for button in buttons {
                    let r = button.rect();
                    assert_eq!(r.size(), egui::vec2(32.0, 32.0));
                    assert!(r.right() <= width);
                }
            }
        });
    }

    #[test]
    fn tab_expands_the_label_without_moving_the_text() {
        each_window(|mut h, _| {
            let note = h.get_by_label(LONG_NOTE).rect();
            let (delete, copy) = (ts!("list.delete"), ts!("list.copy"));

            press(&mut h, egui::Key::Tab);
            let wide_delete = first_button(&h, delete.as_ref());
            assert!((108.0..=140.0).contains(&wide_delete.width()));
            assert_eq!(wide_delete.height(), 32.0);
            assert_eq!(h.get_by_label(LONG_NOTE).rect(), note);

            press(&mut h, egui::Key::Tab);
            let wide_copy = first_button(&h, copy.as_ref());
            assert_eq!(wide_copy.width(), wide_delete.width());
            assert_eq!(first_button(&h, delete.as_ref()).width(), 32.0);
            assert_eq!(h.get_by_label(LONG_NOTE).rect(), note);
            assert!(note.left() >= wide_copy.right());
        });
    }

    #[test]
    fn delete_still_takes_two_keyboard_steps() {
        each_window(|mut h, _| {
            press(&mut h, egui::Key::Tab);
            press(&mut h, egui::Key::Enter);
            assert_eq!(h.state().confirm_delete, Some(0));
            assert_eq!(h.state().rows.len(), 3);
            h.get_by_role_and_label(Role::Button, ts!("list.delete_confirm").as_ref());

            press(&mut h, egui::Key::Space);
            assert_eq!(h.state().confirm_delete, None);
            assert_eq!(h.state().rows.len(), 2);
        });
    }

    #[test]
    fn note_opens_and_closes_from_the_keyboard() {
        each_window(|mut h, _| {
            let closed = h.get_by_label(LONG_NOTE).rect().height();
            for _ in 0..3 {
                press(&mut h, egui::Key::Tab);
            }
            let node = h.get_by_role_and_label(Role::Button, LONG_NOTE);
            assert!(node.accesskit_node().is_focused());
            assert_eq!(node.accesskit_node().data().is_expanded(), Some(false));

            press(&mut h, egui::Key::Enter);
            let node = h.get_by_role_and_label(Role::Button, LONG_NOTE);
            assert_eq!(node.accesskit_node().data().is_expanded(), Some(true));
            assert!(node.rect().height() > closed);

            press(&mut h, egui::Key::Space);
            let node = h.get_by_role_and_label(Role::Button, LONG_NOTE);
            assert_eq!(node.accesskit_node().data().is_expanded(), Some(false));
            assert_eq!(node.rect().height(), closed);
        });
    }

    #[test]
    fn status_is_a_live_region_even_when_empty() {
        each_window(|mut h, _| {
            let live = |h: &egui_kittest::Harness<'static, ListApp>| {
                let mut nodes = h.query_all_by(|n| n.data().live().is_some());
                let node = nodes.next().expect("live region");
                assert!(nodes.next().is_none());
                (node.accesskit_node().data().live(), node.rect())
            };
            let (politeness, rect) = live(&h);
            assert_eq!(politeness, Some(Live::Polite));
            assert_eq!(rect.size(), egui::Vec2::ZERO);

            assert!(h.state_mut().copy_with("prima", |_| Ok(())));
            h.run();
            assert_eq!(live(&h).0, Some(Live::Polite));
            h.get_by_label(ts!("list.copied").as_ref());

            h.state_mut()
                .copy_with("prima", |_| Err("clipboard assente".into()));
            h.run();
            assert_eq!(live(&h).0, Some(Live::Assertive));
        });
    }

    #[test]
    fn deletion_is_announced_without_visible_text_or_space() {
        each_window(|mut h, _| {
            let deleted = ts!("list.deleted");
            let first_top = first_button(&h, ts!("list.delete").as_ref()).top();
            let spoken = |h: &egui_kittest::Harness<'static, ListApp>| {
                let node = h.query_all_by(|n| n.data().live().is_some()).next();
                let node = node.expect("live region");
                (node.accesskit_node().value(), node.rect().size())
            };

            for remaining in [2, 1] {
                h.state_mut().request_delete(0);
                h.state_mut().delete(0);
                // One empty pass first, so the same text is spoken again.
                h.step();
                assert_eq!(spoken(&h).0, None);
                h.run();
                assert_eq!(h.state().rows.len(), remaining);
                assert_eq!(spoken(&h), (Some(deleted.to_string()), egui::Vec2::ZERO));
                let painted = h.output().shapes.iter().any(|clipped| {
                    matches!(&clipped.shape, egui::Shape::Text(t) if t.galley.text() == deleted)
                });
                assert!(!painted);
                let top = first_button(&h, ts!("list.delete").as_ref()).top();
                assert_eq!(top, first_top);
            }

            h.state_mut()
                .copy_with("prima", |_| Err("clipboard assente".into()));
            h.run();
            assert!(spoken(&h).0.unwrap().contains("clipboard assente"));
            assert!(spoken(&h).1.y > 0.0);
        });
    }

    #[test]
    fn deleted_message_is_translated_in_every_language() {
        let _guard = crate::locale::locale_test_guard();
        rust_i18n::set_locale("en");
        let english = ts!("list.deleted");
        assert_eq!(english, "Deleted.");
        for language in ["it", "de", "es", "pt", "fr", "pl", "el", "uk"] {
            rust_i18n::set_locale(language);
            let text = ts!("list.deleted");
            assert_ne!(text, english, "{language}");
            assert_ne!(text, "list.deleted", "{language}");
        }
        rust_i18n::set_locale("en");
    }

    #[test]
    fn dates_follow_the_interface_language() {
        use chrono::TimeZone;
        let _guard = crate::locale::locale_test_guard();
        let at = |d, h, m| {
            Local
                .with_ymd_and_hms(2020, 3, d, h, m, 0)
                .unwrap()
                .to_rfc3339()
        };
        let today = NaiveDate::from_ymd_opt(2020, 3, 14).unwrap();
        for (language, expected) in [
            (
                "en",
                ["Today, 09:26", "Yesterday, 18:45", "2020-03-02 07:05"],
            ),
            ("it", ["Oggi, 09:26", "Ieri, 18:45", "02/03/2020 07:05"]),
            ("de", ["Heute, 09:26", "Gestern, 18:45", "02/03/2020 07:05"]),
            // Untranslated language: English texts, so the English date too.
            (
                "ja",
                ["Today, 09:26", "Yesterday, 18:45", "2020-03-02 07:05"],
            ),
        ] {
            rust_i18n::set_locale(language);
            let shown = [at(14, 9, 26), at(13, 18, 45), at(2, 7, 5)]
                .map(|created| display_date(&created, today));
            assert_eq!(shown, expected, "locale {language}");
            assert_eq!(display_date("not-a-date", today), "not-a-date");
        }
    }

    #[test]
    fn wayland_hint_only_when_the_key_cannot_be_held() {
        let mut config = config::Config {
            hotkey: "ctrl+F1".into(),
            hotkey_grunt: "F9".into(),
            mode: config::DictationMode::PushToTalk,
            ..config::Config::default()
        };
        let holds_ctrl: fn(&str) -> bool = |key| key.starts_with("ctrl");
        assert!(!Kind::History.press_twice(&config, true, holds_ctrl));
        assert!(Kind::Grunts.press_twice(&config, true, holds_ctrl));
        config.mode = config::DictationMode::Toggle;
        assert!(Kind::History.press_twice(&config, true, holds_ctrl));
        assert!(!Kind::Grunts.press_twice(&config, true, |_| true));
        // Off Wayland nothing is read.
        for kind in [Kind::Grunts, Kind::History] {
            assert!(!kind.press_twice(&config, false, |_| panic!("unexpected read")));
        }
    }

    #[test]
    fn empty_list_hint_matches_the_hotkey_behaviour() {
        let _guard = crate::locale::locale_test_guard();
        let config = config::Config::default();
        for language in ["en", "it"] {
            rust_i18n::set_locale(language);
            for (kind, key, hotkey) in [
                (Kind::Grunts, "list.grunts.empty", &config.hotkey_grunt),
                (Kind::History, "list.history.empty", &config.hotkey),
            ] {
                for (is_wayland, suffix) in [(false, ""), (true, "_wayland")] {
                    let mut app = sample_app();
                    app.kind = kind;
                    app.rows.clear();
                    app.press_twice = is_wayland;
                    let key = format!("{key}{suffix}");
                    let expected = ts!(&key, hotkey = hotkey);
                    assert_ne!(expected, key);
                    let mut h = egui_kittest::Harness::builder()
                        .with_size(egui::vec2(320.0, 560.0))
                        .build_ui(move |ui| {
                            crate::ui_theme::apply(ui.ctx(), Mode::Light);
                            app.draw(ui);
                        });
                    h.run();
                    h.get_by_label(&expected);
                }
            }
        }
    }
}
