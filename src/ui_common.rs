//! Shared egui helpers (window viewport options, WSL workaround and
//! shortcut-recorder key mapping). Pure helpers are unit-tested without a
//! display or microphone.

use eframe::egui;

/// WSLg advertises a Wayland socket that can make the GL backend fail;
/// force X11 there (same rule the gpui UI already used). Must run before
/// `eframe::run_native`.
pub(crate) fn force_x11_under_wsl() {
    if cfg!(target_os = "linux")
        && std::fs::read_to_string("/proc/version")
            .is_ok_and(|v| v.to_lowercase().contains("microsoft"))
    {
        // SAFETY: called at process start before threads read the env.
        unsafe { std::env::remove_var("WAYLAND_DISPLAY") };
    }
}

/// Matches the `.desktop` file name, its `Icon=` and its `StartupWMClass`.
pub(crate) const APP_ID: &str = "grunt-bone-rs";

/// Window icon for X11 and Windows. Wayland takes it from the `.desktop`
/// file through [`APP_ID`].
pub(crate) fn window_icon() -> egui::IconData {
    egui::IconData {
        rgba: include_bytes!("../assets/window-icon-128.rgba").to_vec(),
        width: 128,
        height: 128,
    }
}

/// Standard viewport options for the app's windows. On Wayland the
/// compositor decides final placement; Windows/macOS honor centering on
/// creation where supported.
pub(crate) fn window_options(
    w: f32,
    h: f32,
    title: impl Into<String>,
    decorations: bool,
    transparent: bool,
    resizable: bool,
) -> eframe::NativeOptions {
    #[cfg_attr(target_os = "linux", allow(unused_mut))]
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([w, h])
        .with_title(title)
        .with_decorations(decorations)
        .with_transparent(transparent)
        .with_resizable(resizable)
        .with_app_id(APP_ID)
        .with_icon(window_icon());
    #[cfg(not(target_os = "linux"))]
    {
        viewport = viewport.with_active(true);
    }
    eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    }
}

/// Convert an egui key event into a `global-hotkey` compatible string such
/// as `"ctrl+alt+Space"` or `"F9"`. Returns `None` for non-combination keys
/// (virtual `Copy`/`Cut`/`Paste` events or pure modifier notifications,
/// which egui reports through `modifiers` rather than as `Key` variants).
pub(crate) fn egui_key_to_combo(key: egui::Key, modifiers: egui::Modifiers) -> Option<String> {
    use egui::Key;
    let base: String = match key {
        Key::Space => "Space".into(),
        Key::Enter => "Enter".into(),
        Key::Tab => "Tab".into(),
        Key::ArrowUp => "Up".into(),
        Key::ArrowDown => "Down".into(),
        Key::ArrowLeft => "Left".into(),
        Key::ArrowRight => "Right".into(),
        Key::Backspace => "Backspace".into(),
        Key::Delete => "Delete".into(),
        Key::Insert => "Insert".into(),
        Key::Home => "Home".into(),
        Key::End => "End".into(),
        Key::PageUp => "Pageup".into(),
        Key::PageDown => "Pagedown".into(),
        Key::Copy | Key::Cut | Key::Paste => return None,
        _ => {
            let s = format!("{key:?}");
            let is_letter =
                s.len() == 1 && s.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
            let is_fkey = s.starts_with('F')
                && !s[1..].is_empty()
                && s[1..].chars().all(|c| c.is_ascii_digit());
            if is_letter || is_fkey {
                s
            } else {
                return None;
            }
        }
    };
    Some(format!("{}{}", modifiers_prefix(modifiers), base))
}

fn modifiers_prefix(m: egui::Modifiers) -> String {
    let mut out = String::new();
    if m.ctrl {
        out.push_str("ctrl+");
    }
    if m.alt {
        out.push_str("alt+");
    }
    if m.shift {
        out.push_str("shift+");
    }
    if m.command && !m.ctrl {
        out.push_str("super+");
    }
    out
}

/// Height of ordinary buttons and fields.
pub(crate) const CONTROL_HEIGHT: f32 = 32.0;
/// Height of the main action of a window.
pub(crate) const PRIMARY_HEIGHT: f32 = 40.0;

const ICON_SIDE: f32 = 16.0;
const ICON_GAP: f32 = 6.0;
const BUTTON_MARGIN: f32 = 10.0;
const BUTTON_FONT_SIZE: f32 = 13.0;

/// Colors of an [`icon_button`].
#[derive(Clone, Copy)]
pub(crate) struct ButtonTone {
    pub(crate) fill: egui::Color32,
    pub(crate) fg: egui::Color32,
    pub(crate) stroke: egui::Color32,
}

/// Natural width of an [`icon_button`] with this label, so callers can give
/// every button of a group the same width.
pub(crate) fn icon_button_width(ui: &egui::Ui, label: &str) -> f32 {
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(BUTTON_FONT_SIZE),
        egui::Color32::PLACEHOLDER,
    );
    (2.0 * BUTTON_MARGIN + ICON_SIDE + ICON_GAP + galley.size().x).ceil()
}

/// Button with a vector icon and a label, centered. A label that does not fit
/// is elided with `…`; the accessible name is always the full `label`.
pub(crate) fn icon_button(
    ui: &mut egui::Ui,
    icon: RowIcon,
    label: &str,
    size: egui::Vec2,
    tone: ButtonTone,
    enabled: bool,
) -> egui::Response {
    ui.add_enabled(enabled, |ui: &mut egui::Ui| {
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
        let enabled = ui.is_enabled();
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let width = if enabled && resp.hovered() { 2.0 } else { 1.0 };
        ui.painter().rect(
            rect,
            6.0,
            tone.fill,
            egui::Stroke::new(width, tone.stroke),
            egui::StrokeKind::Inside,
        );
        let mut job = egui::text::LayoutJob::simple_singleline(
            label.to_owned(),
            egui::FontId::proportional(BUTTON_FONT_SIZE),
            tone.fg,
        );
        let text_width = rect.width() - 2.0 * BUTTON_MARGIN - ICON_SIDE - ICON_GAP;
        job.wrap = egui::text::TextWrapping::truncate_at_width(text_width.max(0.0));
        let galley = ui.painter().layout_job(job);
        let content = ICON_SIDE + ICON_GAP + galley.size().x;
        let left = rect.center().x - content.min(rect.width()) * 0.5;
        let painter = ui.painter().with_clip_rect(rect);
        paint_row_icon(
            &painter,
            icon,
            egui::pos2(left, rect.center().y - ICON_SIDE * 0.5),
            ICON_SIDE,
            tone.fg,
        );
        painter.galley(
            egui::pos2(
                left + ICON_SIDE + ICON_GAP,
                rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            tone.fg,
        );
        if resp.has_focus() {
            paint_focus_ring(ui, rect, 6.0);
        }
        resp
    })
}

/// 2-point accent ring outside `rect`, one point away from it so it stays
/// visible around accent-filled buttons.
pub(crate) fn paint_focus_ring(ui: &egui::Ui, rect: egui::Rect, radius: f32) {
    const REACH: f32 = 3.0;
    if !ui.is_rect_visible(rect) {
        return;
    }
    let mut painter = ui.painter().clone();
    // Tight parents clip at the widget edge: let the ring reach past it.
    painter.set_clip_rect(ui.clip_rect().expand(REACH));
    // A widget flush with the window edge gets the ring pulled inside.
    let ring = rect.expand(REACH).intersect(ui.ctx().content_rect());
    painter.rect_stroke(
        ring,
        radius + REACH,
        egui::Stroke::new(2.0, ui.visuals().selection.stroke.color),
        egui::StrokeKind::Inside,
    );
}

/// Turn the accessibility node `id` into a live region, so screen readers
/// speak it without moving focus. Call after the widget has been added.
pub(crate) fn announce(ui: &egui::Ui, id: egui::Id, assertive: bool) {
    let live = if assertive {
        egui::accesskit::Live::Assertive
    } else {
        egui::accesskit::Live::Polite
    };
    ui.ctx()
        .accesskit_node_builder(id, |node| node.set_live(live));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_strings_parse_in_global_hotkey() {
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
    fn virtual_copy_paste_events_are_ignored() {
        assert!(egui_key_to_combo(egui::Key::Copy, egui::Modifiers::CTRL).is_none());
        assert!(egui_key_to_combo(egui::Key::Paste, egui::Modifiers::CTRL).is_none());
    }
}

#[cfg(test)]
mod widget_tests {
    use super::*;
    use kittest::Queryable;

    #[test]
    fn recorder_button_accepts_keypress_and_escape_cancels() {
        #[derive(Default)]
        struct RecState {
            recording: bool,
            value: String,
        }
        impl RecState {
            fn step(&mut self, ctx: &egui::Context) {
                if !self.recording {
                    return;
                }
                let events = ctx.input(|i| i.events.clone());
                for ev in events {
                    if let egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } = ev
                    {
                        if key == egui::Key::Escape {
                            self.recording = false;
                        } else if let Some(combo) = egui_key_to_combo(key, modifiers)
                            && combo.parse::<global_hotkey::hotkey::HotKey>().is_ok()
                        {
                            self.value = combo;
                            self.recording = false;
                        }
                    }
                }
            }
        }
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(460.0, 200.0))
            .build_ui_state(
                |ui, state: &mut RecState| {
                    let label = if state.recording {
                        "Press shortcut (Esc cancels)".to_string()
                    } else if state.value.is_empty() {
                        "F8".to_string()
                    } else {
                        state.value.clone()
                    };
                    if ui.button(label).clicked() {
                        state.recording = true;
                    }
                    state.step(ui.ctx());
                },
                RecState::default(),
            );
        harness.run();
        harness.get_by_label("F8").click();
        harness.run();
        assert!(harness.state().recording);

        // Escape cancels without changing value
        harness.key_press(egui::Key::Escape);
        harness.run();
        assert!(!harness.state().recording);
        assert_eq!(harness.state().value, "");

        // Click again and press F9 -> accepted and closes recorder
        harness.get_by_label("F8").click();
        harness.run();
        harness.key_press(egui::Key::F9);
        harness.run();
        assert!(!harness.state().recording);
        assert_eq!(harness.state().value, "F9");

        // Ctrl+Alt+Space also works via modifiers
        harness.get_by_label("F9").click();
        harness.run();
        harness.key_press_modifiers(
            egui::Modifiers::CTRL | egui::Modifiers::ALT,
            egui::Key::Space,
        );
        harness.run();
        assert_eq!(harness.state().value, "ctrl+alt+Space");
    }

    #[test]
    fn long_localized_labels_do_not_overflow_settings_height() {
        // German/Polish/Ukrainian style long strings as literals (no global locale mutation).
        let long_checks = [
            "Tastenbelegungen",
            "Sprachbefehle: schließen Sie das Diktat mit \"Eingabetaste drücken\", \"Zeilenumbruch\"",
            "Zurückhalten nur die korrigierte Hälfte von \"Dienstag, nein Mittwoch\" (kann Wörter löschen)",
            "Przycisk dyktowania — skrót klawiszowy uruchomienia i zatrzymania",
            "Режим перемикання (натисніть для запуску або зупинення диктування)",
        ];
        for mode in [crate::ui_theme::Mode::Light, crate::ui_theme::Mode::Dark] {
            let mut harness = egui_kittest::Harness::builder()
                .with_size(egui::vec2(460.0, 800.0))
                .build_ui(move |ui| {
                    crate::ui_theme::apply(ui.ctx(), mode);
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for label in long_checks {
                            ui.checkbox(&mut false, label);
                        }
                        ui.button("Save changes and apply now").clicked();
                    });
                });
            harness.run();
            // The save button exists in the accessibility tree and its box
            // lies inside the 460x800 content width when scrolled.
            let rect = harness.get_by_label("Save changes and apply now").rect();
            assert!(rect.left() >= 0.0 && rect.width() <= 460.0);
        }
    }
}

/// Top-aligned checkbox: 16×16 box aligned with the FIRST line of text and a
/// wrapping label that never exceeds `ui.available_width()` (egui 0.38's built-in
/// checkbox stretches the icon to the whole multi-line height and does not wrap).
/// Also keyboard-focusable and Space-toggable like a normal egui widget.
pub(crate) fn top_aligned_checkbox(
    ui: &mut egui::Ui,
    checked: &mut bool,
    label: &str,
    enabled: bool,
) -> egui::Response {
    ui.scope(|ui| {
        ui.add_enabled_ui(enabled, |ui| {
            let avail_w = ui.available_width();
            let box_side = 16.0;
            let gap = 10.0;
            let font = egui::FontId::proportional(13.0);
            let row_h = (font.size * 1.35).max(box_side);
            let mut job = egui::text::LayoutJob::simple(
                label.to_owned(),
                font,
                ui.visuals().text_color(),
                (avail_w - box_side - gap).max(40.0),
            );
            job.wrap =
                egui::text::TextWrapping::wrap_at_width((avail_w - box_side - gap).max(40.0));
            let galley = ui.painter().layout_job(job);
            let h = galley.size().y.max(row_h);
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(avail_w, h), egui::Sense::click());
            if resp.clicked() && enabled {
                *checked = !*checked;
            }
            let box_rect = egui::Rect::from_min_size(
                egui::pos2(rect.left(), rect.top() + (row_h - box_side) * 0.5),
                egui::vec2(box_side, box_side),
            );
            let visuals = ui.visuals();
            let fg = visuals.text_color();
            let stroke = if resp.hovered() && enabled {
                egui::Stroke::new(1.5, visuals.selection.stroke.color)
            } else {
                egui::Stroke::new(1.5, fg.gamma_multiply(0.65))
            };
            let pnt = ui.painter();
            pnt.rect_filled(
                box_rect,
                3.0,
                if *checked {
                    fg.gamma_multiply(0.9)
                } else {
                    visuals.extreme_bg_color
                },
            );
            pnt.rect_stroke(box_rect, 3.0, stroke, egui::StrokeKind::Inside);
            if *checked {
                let check_stroke = egui::Stroke::new(2.0, visuals.extreme_bg_color);
                let c = box_rect.center();
                pnt.line_segment(
                    [
                        egui::pos2(box_rect.left() + 3.5, c.y + 0.5),
                        egui::pos2(c.x - 0.5, box_rect.bottom() - 4.0),
                    ],
                    check_stroke,
                );
                pnt.line_segment(
                    [
                        egui::pos2(c.x - 0.5, box_rect.bottom() - 4.0),
                        egui::pos2(box_rect.right() - 3.0, box_rect.top() + 4.0),
                    ],
                    check_stroke,
                );
            }
            pnt.galley(egui::pos2(box_rect.right() + gap, rect.top()), galley, fg);
            if resp.has_focus() {
                paint_focus_ring(ui, rect, 4.0);
            }
            resp.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, *checked, label)
            });
            resp
        })
        .inner
    })
    .inner
}

/// Draw `text` capped to `max_rows` rows with native `…` elision when `expanded`
/// is false. Returns the laid-out galley size so callers can allocate exact height.
pub(crate) fn layout_rows_galley(
    painter: &egui::Painter,
    text: &str,
    font_size: f32,
    color: egui::Color32,
    max_width: f32,
    max_rows: usize,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(
        text.to_owned(),
        egui::FontId::proportional(font_size),
        color,
        max_width.max(32.0),
    );
    job.wrap = egui::text::TextWrapping {
        max_width: max_width.max(32.0),
        max_rows,
        break_anywhere: false,
        overflow_character: Some('…'),
    };
    painter.layout_job(job)
}

/// Paint vector icons for copy/delete on a 16x16 grid (same crisp style as SirQuota,
/// no font-glyph coverage risk).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowIcon {
    Copy,
    Check,
    Close,
    ChevronDown,
    ChevronRight,
    Trash,
    Keyboard,
    Plus,
    Sliders,
    Speaker,
    Book,
    Chip,
    Mic,
    Note,
    Paste,
    Alert,
    Wave,
    Refresh,
}

pub(crate) fn paint_row_icon(
    painter: &egui::Painter,
    icon: RowIcon,
    origin: egui::Pos2,
    size: f32,
    color: egui::Color32,
) {
    let s = size / 16.0;
    let at = |x: f32, y: f32| origin + egui::vec2(x, y) * s;
    let stroke = egui::Stroke::new(1.5 * s.max(0.8), color);
    let line = |pts: &[(f32, f32)]| {
        painter.add(egui::Shape::line(
            pts.iter().map(|&(x, y)| at(x, y)).collect(),
            stroke,
        ));
    };
    match icon {
        RowIcon::Copy => {
            // two overlapping rectangles
            painter.rect_stroke(
                egui::Rect::from_min_max(at(5.0, 5.0), at(13.5, 13.5)),
                1.5 * s,
                stroke,
                egui::StrokeKind::Inside,
            );
            line(&[
                (11.5, 5.0),
                (11.5, 2.5),
                (2.5, 2.5),
                (2.5, 11.5),
                (5.0, 11.5),
            ]);
        }
        RowIcon::Check => line(&[(3.5, 8.3), (6.8, 11.5), (12.8, 4.8)]),
        RowIcon::Close => {
            line(&[(4.5, 4.5), (11.5, 11.5)]);
            line(&[(11.5, 4.5), (4.5, 11.5)]);
        }
        RowIcon::ChevronDown => line(&[(4.0, 6.0), (8.0, 10.0), (12.0, 6.0)]),
        RowIcon::ChevronRight => line(&[(6.0, 4.0), (10.0, 8.0), (6.0, 12.0)]),
        RowIcon::Trash => {
            line(&[(2.5, 4.0), (13.5, 4.0)]);
            line(&[(6.0, 4.0), (6.0, 2.5), (10.0, 2.5), (10.0, 4.0)]);
            line(&[(4.0, 4.0), (4.8, 13.5), (11.2, 13.5), (12.0, 4.0)]);
            line(&[(6.8, 6.8), (7.1, 11.0)]);
            line(&[(9.2, 6.8), (8.9, 11.0)]);
        }
        RowIcon::Keyboard => {
            painter.rect_stroke(
                egui::Rect::from_min_max(at(1.5, 4.0), at(14.5, 12.0)),
                1.5 * s,
                stroke,
                egui::StrokeKind::Middle,
            );
            for x in [4.0, 7.0, 10.0, 12.5] {
                painter.circle_filled(at(x, 7.0), 0.9 * s, color);
            }
            line(&[(5.0, 9.7), (11.0, 9.7)]);
        }
        RowIcon::Plus => {
            line(&[(8.0, 3.0), (8.0, 13.0)]);
            line(&[(3.0, 8.0), (13.0, 8.0)]);
        }
        RowIcon::Sliders => {
            line(&[(2.0, 5.0), (9.0, 5.0)]);
            line(&[(13.0, 5.0), (14.0, 5.0)]);
            line(&[(2.0, 11.0), (3.0, 11.0)]);
            line(&[(7.0, 11.0), (14.0, 11.0)]);
            painter.circle_stroke(at(11.0, 5.0), 1.8 * s, stroke);
            painter.circle_stroke(at(5.0, 11.0), 1.8 * s, stroke);
        }
        RowIcon::Speaker => {
            line(&[
                (2.5, 6.0),
                (2.5, 10.0),
                (5.0, 10.0),
                (8.5, 13.0),
                (8.5, 3.0),
                (5.0, 6.0),
                (2.5, 6.0),
            ]);
            line(&[
                (11.0, 6.0),
                (11.6, 7.0),
                (11.8, 8.0),
                (11.6, 9.0),
                (11.0, 10.0),
            ]);
            line(&[
                (12.8, 4.0),
                (13.9, 5.8),
                (14.3, 8.0),
                (13.9, 10.2),
                (12.8, 12.0),
            ]);
        }
        RowIcon::Book => {
            line(&[
                (3.0, 12.0),
                (3.0, 2.5),
                (12.5, 2.5),
                (12.5, 13.5),
                (4.5, 13.5),
                (3.4, 13.1),
                (3.0, 12.0),
                (3.4, 10.9),
                (4.5, 10.5),
                (12.5, 10.5),
            ]);
        }
        RowIcon::Chip => {
            painter.rect_stroke(
                egui::Rect::from_min_max(at(4.0, 4.0), at(12.0, 12.0)),
                1.5 * s,
                stroke,
                egui::StrokeKind::Middle,
            );
            for p in [6.0, 10.0] {
                line(&[(p, 1.5), (p, 4.0)]);
                line(&[(p, 12.0), (p, 14.5)]);
                line(&[(1.5, p), (4.0, p)]);
                line(&[(12.0, p), (14.5, p)]);
            }
        }
        RowIcon::Mic => {
            painter.rect_stroke(
                egui::Rect::from_min_max(at(5.8, 1.8), at(10.2, 9.2)),
                2.2 * s,
                stroke,
                egui::StrokeKind::Middle,
            );
            // Lower half circle of the stand, centered on (8, 7.5).
            let stand: Vec<(f32, f32)> = (0u8..=12)
                .map(|i| {
                    let a = (f32::from(i) * 15.0).to_radians();
                    (8.0 + 4.5 * a.cos(), 7.5 + 4.5 * a.sin())
                })
                .collect();
            line(&stand);
            line(&[(8.0, 12.0), (8.0, 14.3)]);
        }
        RowIcon::Note => {
            line(&[
                (3.0, 2.5),
                (13.0, 2.5),
                (13.0, 10.5),
                (10.0, 13.5),
                (3.0, 13.5),
                (3.0, 2.5),
            ]);
            line(&[(10.0, 13.5), (10.0, 10.5), (13.0, 10.5)]);
            line(&[(5.5, 5.5), (10.5, 5.5)]);
            line(&[(5.5, 8.0), (8.5, 8.0)]);
        }
        RowIcon::Paste => {
            painter.rect_stroke(
                egui::Rect::from_min_max(at(3.0, 3.5), at(13.0, 14.0)),
                1.5 * s,
                stroke,
                egui::StrokeKind::Middle,
            );
            line(&[(6.0, 3.5), (6.0, 2.0), (10.0, 2.0), (10.0, 3.5)]);
            line(&[(5.5, 9.0), (7.5, 11.0), (10.7, 7.0)]);
        }
        RowIcon::Alert => {
            line(&[(8.0, 2.2), (14.0, 13.2), (2.0, 13.2), (8.0, 2.2)]);
            line(&[(8.0, 6.5), (8.0, 9.5)]);
            painter.circle_filled(at(8.0, 11.5), 0.9 * s, color);
        }
        RowIcon::Wave => {
            line(&[(2.0, 8.0), (3.5, 8.0)]);
            line(&[(5.0, 5.0), (5.0, 11.0)]);
            line(&[(8.0, 3.0), (8.0, 13.0)]);
            line(&[(11.0, 5.5), (11.0, 10.5)]);
            line(&[(13.0, 8.0), (14.0, 8.0)]);
        }
        RowIcon::Refresh => {
            // Clockwise from 12 o'clock to the arrow head, centered on (8, 8).
            let arc: Vec<(f32, f32)> = (0u8..=20)
                .map(|i| {
                    let a = (-90.0 + f32::from(i) * (289.65 / 20.0)).to_radians();
                    (8.0 + 6.0 * a.cos(), 8.0 + 6.0 * a.sin())
                })
                .collect();
            line(&arc);
            line(&[(2.0, 2.5), (2.0, 6.0), (5.5, 6.0)]);
        }
    }
}

#[cfg(test)]
mod checkbox_layout_tests {
    use super::*;
    use kittest::Queryable;

    #[test]
    fn top_aligned_checkbox_wraps_long_text_inside_width() {
        for mode in [crate::ui_theme::Mode::Light, crate::ui_theme::Mode::Dark] {
            let labels = [
                "Comandi vocali: chiudi la dettatura con \"premi invio\", \"a capo\", \"cancella ultima frase\", \"cancella tutto\"",
                "Rückmeldung & Ausgabe — Sprachbefehle mit extrem langer Beschriftung zum Umbruch prüfen",
                "SPRZĘŻENIE I DOSTAWA — komunikat głosowy zamykający dyktowanie z bardzo długim opisem",
            ];
            let mut harness = egui_kittest::Harness::builder()
                .with_size(egui::vec2(460.0, 600.0))
                .build_ui(move |ui| {
                    crate::ui_theme::apply(ui.ctx(), mode);
                    egui::Frame::new()
                        .inner_margin(egui::Margin::same(16))
                        .show(ui, |ui| {
                            for label in labels {
                                top_aligned_checkbox(ui, &mut false, label, true);
                                ui.add_space(5.0);
                            }
                        });
                });
            harness.run();
            for label in labels {
                let r = harness.get_by_label(label).rect();
                assert!(
                    r.left() >= 15.0 && r.right() <= 445.0,
                    "overflow: {r:?} mode {mode:?}"
                );
            }
        }
    }
}

#[cfg(test)]
mod button_tests {
    use super::*;
    use crate::ui_theme::{Mode, palette};
    use egui::accesskit::{Live, Role};
    use kittest::{NodeT, Queryable};

    const LONG: &str = "Eine außerordentlich lange Beschriftung, die niemals hineinpasst";

    #[derive(Default)]
    struct Clicks {
        on: usize,
        off: usize,
    }

    fn harness(mode: Mode) -> egui_kittest::Harness<'static, Clicks> {
        egui_kittest::Harness::builder()
            .with_size(egui::vec2(460.0, 300.0))
            .build_ui_state(
                move |ui, clicks: &mut Clicks| {
                    crate::ui_theme::apply(ui.ctx(), mode);
                    let p = palette(mode);
                    let tone = ButtonTone {
                        fill: p.secondary,
                        fg: p.text,
                        stroke: p.edge,
                    };
                    let size = egui::vec2(120.0, CONTROL_HEIGHT);
                    if icon_button(ui, RowIcon::Plus, "Add", size, tone, true).clicked() {
                        clicks.on += 1;
                    }
                    if icon_button(ui, RowIcon::Trash, "Remove", size, tone, false).clicked() {
                        clicks.off += 1;
                    }
                    let size = egui::vec2(120.0, PRIMARY_HEIGHT);
                    icon_button(ui, RowIcon::Book, LONG, size, tone, true);
                },
                Clicks::default(),
            )
    }

    #[test]
    fn icon_button_size_role_name_and_disabled_state() {
        for mode in [Mode::Light, Mode::Dark] {
            let mut h = harness(mode);
            h.run();
            for (label, height, disabled) in [
                ("Add", CONTROL_HEIGHT, false),
                ("Remove", CONTROL_HEIGHT, true),
                (LONG, PRIMARY_HEIGHT, false),
            ] {
                let node = h.get_by_role_and_label(Role::Button, label);
                assert_eq!(node.rect().height(), height, "{label} {mode:?}");
                assert_eq!(node.rect().width(), 120.0, "{label} {mode:?}");
                assert_eq!(node.accesskit_node().is_disabled(), disabled, "{label}");
            }
            h.get_by_label("Remove").click();
            h.run();
            h.get_by_label("Add").click();
            h.run();
            assert_eq!((h.state().on, h.state().off), (1, 0));
        }
    }

    #[test]
    fn long_label_is_elided_inside_the_button() {
        for mode in [Mode::Light, Mode::Dark] {
            let mut h = harness(mode);
            h.run();
            let button = h.get_by_label(LONG).rect();
            let text = h
                .output()
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == LONG => Some(text),
                    _ => None,
                })
                .expect("label painted");
            assert!(text.galley.elided, "{mode:?}");
            let painted = text.galley.rect.translate(text.pos.to_vec2());
            assert!(button.contains_rect(painted), "{painted:?} in {button:?}");
        }
    }

    #[test]
    fn icon_button_activates_with_space_and_enter() {
        for mode in [Mode::Light, Mode::Dark] {
            let mut h = harness(mode);
            h.run();
            h.get_by_label("Add").focus();
            h.run();
            h.key_press(egui::Key::Space);
            h.run();
            h.key_press(egui::Key::Enter);
            h.run();
            assert_eq!(h.state().on, 2);
        }
    }

    #[test]
    fn natural_width_fits_the_label_without_elision() {
        let h = egui_kittest::Harness::new_ui(|ui| {
            let width = icon_button_width(ui, "Remove");
            let text = width - 2.0 * BUTTON_MARGIN - ICON_SIDE - ICON_GAP;
            let galley = layout_rows_galley(
                ui.painter(),
                "Remove",
                BUTTON_FONT_SIZE,
                egui::Color32::WHITE,
                text,
                1,
            );
            assert!(!galley.elided);
            assert!(icon_button_width(ui, LONG) > width);
        });
        drop(h);
    }

    #[test]
    fn announce_marks_the_node_as_a_live_region() {
        for (assertive, expected) in [(false, Live::Polite), (true, Live::Assertive)] {
            let mut h = egui_kittest::Harness::new_ui(move |ui| {
                let resp = ui.label("Saved.");
                announce(ui, resp.id, assertive);
            });
            h.run();
            let node = h.get_by_label("Saved.");
            assert_eq!(node.accesskit_node().data().live(), Some(expected));
        }
    }

    #[test]
    fn new_strings_are_translated_in_every_language() {
        let _guard = crate::locale::locale_test_guard();
        for key in [
            "settings.hotkey.recording_short",
            "settings.dictionary.remove",
            "settings.dictionary.remove_named",
            "settings.dictionary.add_blocked",
            "settings.check.toggle_mode_wayland_reason",
        ] {
            rust_i18n::set_locale("en");
            let english = rust_i18n::t!(key, word = "gpu").into_owned();
            assert_ne!(english, key);
            for language in ["it", "de", "es", "pt", "fr", "pl", "el", "uk"] {
                rust_i18n::set_locale(language);
                let text = rust_i18n::t!(key, word = "gpu");
                assert_ne!(text, english, "{key} {language}");
                assert_ne!(text, key, "{key} {language}");
            }
        }
    }
}

#[cfg(test)]
mod catalog_tests {
    use std::collections::{BTreeMap, BTreeSet};

    const LANGUAGES: [&str; 9] = ["de", "el", "en", "es", "fr", "it", "pl", "pt", "uk"];

    /// `%{name}` placeholders of one translation.
    fn params(value: &str) -> BTreeSet<&str> {
        value
            .split("%{")
            .skip(1)
            .filter_map(|rest| rest.split_once('}').map(|(name, _)| name))
            .collect()
    }

    /// Reads the catalog text itself: at run time a missing translation falls
    /// back to English silently.
    fn catalog() -> BTreeMap<&'static str, BTreeMap<&'static str, &'static str>> {
        let mut keys: BTreeMap<_, BTreeMap<_, _>> = BTreeMap::new();
        let mut key = "";
        for line in include_str!("../locales/app.yml").lines() {
            if let Some(entry) = line.strip_prefix("  ") {
                let (language, value) = entry.split_once(": ").expect(line);
                let previous = keys.entry(key).or_default().insert(language, value);
                assert!(previous.is_none(), "{key}: {language} twice");
            } else if let Some(name) = line.strip_suffix(':') {
                key = name;
                assert!(!keys.contains_key(key), "{key} defined twice");
            }
        }
        keys
    }

    #[test]
    fn every_key_has_nine_languages_with_the_same_parameters() {
        let catalog = catalog();
        assert!(!catalog.is_empty());
        for (key, values) in &catalog {
            assert!(values.keys().copied().eq(LANGUAGES), "{key}: languages");
            for (language, value) in values {
                assert_eq!(params(value), params(values["en"]), "{key}: {language}");
            }
        }
        for key in [
            "settings.tagline",
            "grunt.hint.listening",
            "list.grunts.empty",
            "list.history.empty",
        ] {
            let wayland = format!("{key}_wayland");
            assert_eq!(
                params(catalog[wayland.as_str()]["en"]),
                params(catalog[key]["en"]),
                "{wayland}"
            );
        }
    }
}
