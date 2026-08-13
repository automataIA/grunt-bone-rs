//! Desktop language detection, shared by the localized UI and by the
//! translated voice-command tables.
//!
//! The STT model is multilingual, so the interface must not be
//! English-only: the language is read from the environment the way
//! libcosmic's `DesktopLanguageRequester` does, and handed to `rust-i18n`
//! — the same backend `gpui-component` uses internally, so one call also
//! translates the widget library's own strings (date picker, menus).

/// Environment variables in POSIX precedence order.
const VARS: [&str; 4] = ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"];

/// `t!` as a gpui [`SharedString`](gpui::SharedString), which is what the
/// widgets take. Same arguments as `t!`, interpolation included.
#[cfg(feature = "ui")]
#[macro_export]
macro_rules! ts {
    ($($arg:tt)*) => {
        gpui::SharedString::from(rust_i18n::t!($($arg)*).into_owned())
    };
}

/// Point `rust-i18n` at the desktop language. Unknown languages fall back
/// to English through the `fallback = "en"` set in `main.rs`.
pub fn init() {
    if let Some(language) = desktop_language() {
        rust_i18n::set_locale(&language);
        tracing::debug!(%language, "interface language");
    }
}

/// Primary desktop language as a bare code ("it" from `it_IT.UTF-8`).
pub fn desktop_language() -> Option<String> {
    VARS.iter()
        .find_map(|var| language_code(&std::env::var(var).ok()?))
}

/// `it_IT.UTF-8` → `it`; `C`, `POSIX` and empty values → `None`.
fn language_code(value: &str) -> Option<String> {
    let tag = value.split([':', '.', '@']).next()?.trim();
    let code = tag.split(['_', '-']).next().unwrap_or(tag);
    (!code.is_empty() && code != "C" && code != "POSIX").then(|| code.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The catalog really answers in the selected language, and an
    /// untranslated language falls back to English instead of printing the
    /// key. Runs on one thread's global locale, restored at the end.
    #[test]
    fn catalog_translates_and_falls_back() {
        let previous = rust_i18n::locale().to_string();
        rust_i18n::set_locale("it");
        assert_eq!(rust_i18n::t!("tray.quit"), "Esci");
        rust_i18n::set_locale("ja");
        assert_eq!(rust_i18n::t!("tray.quit"), "Quit");
        rust_i18n::set_locale(&previous);
    }

    /// Every shipped language answers in its own words. A locale that is
    /// listed but not actually translated falls back to English silently,
    /// which is what this catches.
    #[test]
    fn every_shipped_language_translates() {
        let previous = rust_i18n::locale().to_string();
        for (language, quit) in [
            ("it", "Esci"),
            ("de", "Beenden"),
            ("es", "Salir"),
            ("pt", "Sair"),
            ("fr", "Quitter"),
            ("pl", "Zakończ"),
            ("el", "Έξοδος"),
            ("uk", "Вийти"),
        ] {
            rust_i18n::set_locale(language);
            assert_eq!(rust_i18n::t!("tray.quit"), quit, "locale {language}");
        }
        rust_i18n::set_locale(&previous);
    }

    #[test]
    fn locale_values_reduce_to_a_bare_language_code() {
        assert_eq!(language_code("it_IT.UTF-8").as_deref(), Some("it"));
        assert_eq!(language_code("it:en_US").as_deref(), Some("it"));
        assert_eq!(language_code("en_US.UTF-8@euro").as_deref(), Some("en"));
        // No locale set → English, the fallback.
        assert_eq!(language_code("C"), None);
        assert_eq!(language_code("POSIX"), None);
        assert_eq!(language_code(""), None);
    }
}
