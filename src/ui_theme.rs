//! Shared egui theme tokens (SirQuota-inspired pastels, soft cards) and
//! startup-only OS theme detection. Never follows live theme changes
//! while a window is open (explicit product decision).

use eframe::egui::{self, Color32, Stroke, Visuals};

/// Light or dark theme selected once when the window opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Light,
    Dark,
}

impl Mode {
    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}

/// Read the desktop color scheme once. Never polls afterwards.
pub fn detect_mode() -> Mode {
    #[cfg(target_os = "linux")]
    {
        linux_is_dark()
            .map(|dark| if dark { Mode::Dark } else { Mode::Light })
            .unwrap_or(Mode::Light)
    }
    #[cfg(not(target_os = "linux"))]
    {
        Mode::Light
    }
}

/// Linux desktop theme once, in priority order:
/// 1. COSMIC config `com.system76.CosmicTheme.Mode/v1/is_dark` (`true`/`false`).
///    COSMIC's XDG Settings portal does not expose `color-scheme` via
///    `org.freedesktop.DBus.Properties` reliably, so the file is authoritative.
/// 2. XDG portal `Read("org.freedesktop.appearance", "color-scheme")`.
/// 3. `gsettings get org.gnome.desktop.interface color-scheme` (GNOME / fallback).
#[cfg(target_os = "linux")]
fn linux_is_dark() -> Option<bool> {
    if let Some(dark) = cosmic_theme_is_dark() {
        return Some(dark);
    }
    if let Some(dark) = linux_portal_is_dark() {
        return Some(dark);
    }
    gsettings_is_dark()
}

#[cfg(target_os = "linux")]
fn cosmic_theme_is_dark() -> Option<bool> {
    let home = std::env::var_os("HOME")?;
    let path = std::path::PathBuf::from(home)
        .join(".config/cosmic/com.system76.CosmicTheme.Mode/v1/is_dark");
    parse_cosmic_is_dark(&std::fs::read_to_string(path).ok()?)
}

#[cfg(target_os = "linux")]
fn parse_cosmic_is_dark(raw: &str) -> Option<bool> {
    match raw.trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

#[cfg(target_os = "linux")]
fn gsettings_is_dark() -> Option<bool> {
    let out = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_gsettings_color_scheme(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(target_os = "linux")]
fn parse_gsettings_color_scheme(raw: &str) -> Option<bool> {
    match raw.trim().trim_matches('\'') {
        "prefer-dark" => Some(true),
        "prefer-light" => Some(false),
        _ => None,
    }
}

/// XDG portal `org.freedesktop.portal.Settings` (`color-scheme` u32:
/// 0 = no preference, 1 = dark, 2 = light). Runs in a small helper thread
/// joined with a bounded timeout so a missing/slow D-Bus portal never
/// blocks window startup. Returns `None` on timeout/no preference.
#[cfg(target_os = "linux")]
fn linux_portal_is_dark() -> Option<bool> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("xdg-theme-probe".into())
        .spawn(move || {
            let res = read_portal_color_scheme();
            let _ = tx.send(res);
        })
        .ok()?;
    rx.recv_timeout(std::time::Duration::from_millis(350))
        .ok()
        .flatten()
}

#[cfg(target_os = "linux")]
fn read_portal_color_scheme() -> Option<bool> {
    use zbus::blocking::Connection;
    use zbus::zvariant::OwnedValue;
    let conn = Connection::session().ok()?;
    let proxy = zbus::blocking::Proxy::new(
        &conn,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Settings",
    )
    .ok()?;
    let val: OwnedValue = proxy
        .call("Read", &("org.freedesktop.appearance", "color-scheme"))
        .ok()?;
    let u: u32 = u32::try_from(val).ok()?;
    match u {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

/// Palette tokens shared by settings, capture, lists and tests.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub mode: Mode,
    pub bg: Color32,
    pub card: Color32,
    pub secondary: Color32,
    pub line: Color32,
    /// Control border and focus ring: >= 3:1 against `bg` and `card`.
    pub edge: Color32,
    pub text: Color32,
    /// Secondary text: >= 4.5:1 against `bg` and `card`.
    pub sub: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub const LIGHT: Palette = Palette {
    mode: Mode::Light,
    bg: rgb(0xf4f6fa),
    card: rgb(0xffffff),
    secondary: rgb(0xe8ecf4),
    line: rgb(0xe2e7f0),
    edge: rgb(0x6b768c),
    text: rgb(0x1c2330),
    sub: rgb(0x4a5568),
    accent: rgb(0x2456d6),
    on_accent: rgb(0xffffff),
};

pub const DARK: Palette = Palette {
    mode: Mode::Dark,
    bg: rgb(0x17191e),
    card: rgb(0x22252d),
    secondary: rgb(0x2d313c),
    line: rgb(0x3b404d),
    edge: rgb(0x8c96aa),
    text: rgb(0xeef1f6),
    sub: rgb(0xb6bfd0),
    accent: rgb(0x7aa2ff),
    on_accent: rgb(0x101828),
};

pub fn palette(mode: Mode) -> &'static Palette {
    match mode {
        Mode::Light => &LIGHT,
        Mode::Dark => &DARK,
    }
}

#[cfg(test)]
fn relative_luminance(c: Color32) -> f64 {
    fn channel(u: u8) -> f64 {
        let v = f64::from(u) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
}

#[cfg(test)]
fn contrast_ratio(a: Color32, b: Color32) -> f64 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Pastel action tones matching `sirquota`'s `Status::Ok` and `Status::Danger`
/// (`bg` = soft background fill, `fg` = icon/text color). Used by list row
/// action buttons (icon-only, expanding to icon+label on hover).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionTone {
    pub bg: Color32,
    pub fg: Color32,
}

/// `(ok_tone, danger_tone)` for the current palette, identical hues to SirQuota.
pub fn action_tones(mode: Mode) -> (ActionTone, ActionTone) {
    match mode {
        Mode::Light => (
            ActionTone {
                bg: rgb(0xdff3e8),
                fg: rgb(0x2d6a4d),
            },
            ActionTone {
                bg: rgb(0xfadadd),
                fg: rgb(0x9b2f3a),
            },
        ),
        Mode::Dark => (
            ActionTone {
                bg: rgb(0x22382d),
                fg: rgb(0x9adbb7),
            },
            ActionTone {
                bg: rgb(0x40262a),
                fg: rgb(0xf2a7ae),
            },
        ),
    }
}

fn visuals_for(p: &Palette) -> Visuals {
    let mut v = if p.mode.is_dark() {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.dark_mode = p.mode.is_dark();
    v.override_text_color = Some(p.text);
    v.weak_text_alpha = 1.0;
    v.weak_text_color = Some(p.sub);
    v.panel_fill = p.bg;
    v.window_fill = p.bg;
    v.extreme_bg_color = p.card;
    v.faint_bg_color = p.secondary;
    v.window_stroke = Stroke::new(1.0, p.line);
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.widgets.noninteractive.bg_fill = p.card;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.bg_fill = p.secondary;
        w.bg_stroke = Stroke::new(1.0, p.edge);
        w.fg_stroke = Stroke::new(1.0, p.text);
        w.corner_radius = 6.0.into();
    }
    v.widgets.hovered.bg_fill = p.secondary;
    v.widgets.hovered.bg_stroke = Stroke::new(1.5, p.accent);
    v.widgets.active.bg_fill = p.accent;
    v.widgets.active.fg_stroke = Stroke::new(1.0, p.on_accent);
    v
}

/// Add DejaVu Sans (when installed on Linux) as a Proportional fallback so
/// symbols (…, →) and non-Latin scripts in translations never render as tofu.
fn install_symbol_fallback_font(ctx: &egui::Context) {
    #[cfg(target_os = "linux")]
    if let Ok(bytes) = std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf") {
        ctx.add_font(egui::FontInsert::new(
            "dejavu-fallback",
            egui::FontData::from_owned(bytes),
            vec![
                egui::InsertFontFamily {
                    family: egui::FontFamily::Proportional,
                    priority: egui::FontPriority::Lowest,
                },
                egui::InsertFontFamily {
                    family: egui::FontFamily::Monospace,
                    priority: egui::FontPriority::Lowest,
                },
            ],
        ));
    }
}

/// Apply the theme and base typography to the egui context once at startup.
pub fn apply(ctx: &egui::Context, mode: Mode) {
    install_symbol_fallback_font(ctx);
    let p = palette(mode);
    ctx.set_theme(if mode.is_dark() {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });
    ctx.all_styles_mut(|style| {
        style.visuals = visuals_for(p);
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.interact_size.y = 32.0;
        style
            .text_styles
            .insert(egui::TextStyle::Small, egui::FontId::proportional(12.0));
    });
}

/// Detect OS theme once and apply it.
pub fn setup(ctx: &egui::Context) -> Mode {
    install_symbol_fallback_font(ctx);
    let mode = detect_mode();
    apply(ctx, mode);
    mode
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn cosmic_and_gsettings_theme_parsing() {
        assert_eq!(parse_cosmic_is_dark("true"), Some(true));
        assert_eq!(parse_cosmic_is_dark(" false \n"), Some(false));
        assert_eq!(parse_cosmic_is_dark("truefalse"), None);
        assert_eq!(parse_cosmic_is_dark(""), None);
        assert_eq!(parse_gsettings_color_scheme("'prefer-dark'\n"), Some(true));
        assert_eq!(parse_gsettings_color_scheme("'prefer-light'"), Some(false));
        assert_eq!(parse_gsettings_color_scheme("'default'"), None);
        for mode in [Mode::Light, Mode::Dark] {
            let (ok, danger) = action_tones(mode);
            let p = palette(mode);
            assert!(contrast_ratio(ok.fg, ok.bg) >= 4.5, "ok tone contrast");
            assert!(
                contrast_ratio(danger.fg, danger.bg) >= 4.5,
                "danger tone contrast"
            );
            assert_ne!(ok.bg, p.bg);
        }
    }

    #[test]
    fn text_contrast_is_at_least_4_5_on_backgrounds_and_cards() {
        for p in [palette(Mode::Light), palette(Mode::Dark)] {
            for bg in [p.bg, p.card, p.secondary] {
                assert!(contrast_ratio(p.text, bg) >= 4.5, "text contrast failed");
                assert!(contrast_ratio(p.sub, bg) >= 4.5, "sub text contrast failed");
            }
            assert!(
                contrast_ratio(p.on_accent, p.accent) >= 4.5,
                "accent button text"
            );
            let danger = if p.mode.is_dark() {
                rgb(0xff8a80)
            } else {
                rgb(0xb42318)
            };
            assert!(contrast_ratio(danger, p.bg) >= 4.5, "danger on bg");
            assert!(contrast_ratio(danger, p.card) >= 4.5, "danger on card");
        }
    }

    #[test]
    fn default_widget_foreground_and_stroke_contrast_meet_wcag() {
        for mode in [Mode::Light, Mode::Dark] {
            let p = palette(mode);
            let ctx = egui::Context::default();
            apply(&ctx, mode);
            ctx.style_mut_of(
                if mode.is_dark() {
                    egui::Theme::Dark
                } else {
                    egui::Theme::Light
                },
                |s| s.visuals = visuals_for(p),
            );
            let v = visuals_for(p);
            // Default interactive text on secondary button background
            assert!(
                contrast_ratio(
                    v.widgets.inactive.fg_stroke.color,
                    v.widgets.inactive.bg_fill
                ) >= 4.5
            );
            assert!(contrast_ratio(v.widgets.inactive.fg_stroke.color, p.card) >= 4.5);
            assert!(contrast_ratio(v.override_text_color.unwrap(), v.extreme_bg_color) >= 4.5);
            assert!(
                contrast_ratio(v.widgets.active.fg_stroke.color, v.widgets.active.bg_fill) >= 4.5
            );
        }
    }

    #[test]
    fn small_text_is_12_and_controls_are_32_high() {
        for mode in [Mode::Light, Mode::Dark] {
            let ctx = egui::Context::default();
            apply(&ctx, mode);
            let style = ctx.global_style();
            assert_eq!(style.text_styles[&egui::TextStyle::Small].size, 12.0);
            assert_eq!(style.spacing.interact_size.y, 32.0);
        }
    }

    #[test]
    fn focus_ring_color_contrast_is_at_least_3() {
        for mode in [Mode::Light, Mode::Dark] {
            let p = palette(mode);
            let ring = visuals_for(p).selection.stroke.color;
            for bg in [p.bg, p.card, p.secondary] {
                assert!(contrast_ratio(ring, bg) >= 3.0, "focus ring {mode:?}");
            }
        }
    }

    #[test]
    fn border_and_focus_contrast_is_at_least_3() {
        for p in [palette(Mode::Light), palette(Mode::Dark)] {
            for bg in [p.bg, p.card, p.secondary] {
                assert!(contrast_ratio(p.edge, bg) >= 3.0, "edge contrast failed");
            }
        }
    }
}
