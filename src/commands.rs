//! Offline voice commands: short phrases spoken at the *end* of a
//! dictation that control what happens to the text, instead of being
//! typed out.
//!
//! Only trailing phrases are matched, so the same words inside a
//! sentence are still dictated normally ("ho premuto invio per errore"
//! keeps its text; "…grazie mille. Premi invio." sends Enter).

/// What to do after pasting the transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostAction {
    None,
    /// Press Enter once the text is in place (send the message).
    PressEnter,
    /// Throw the whole dictation away.
    Discard,
}

/// What a trailing phrase asks for: either something to do after the
/// paste, or an edit of the text that is about to be pasted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Post(PostAction),
    /// End the text with a line break ("a capo").
    NewLine,
    /// End the text with a blank line ("nuovo paragrafo").
    NewParagraph,
    /// Drop the sentence just dictated, keeping the ones before it.
    DropLastSentence,
}

/// Trailing phrase → action, English: the source language of the command
/// set, always active whatever the desktop language is.
///
/// Longest phrases first inside each table, so "delete everything" wins
/// over a shorter phrase that is its suffix.
const COMMANDS_EN: &[(&str, Command)] = &[
    // send
    ("press enter", Command::Post(PostAction::PressEnter)),
    ("send it", Command::Post(PostAction::PressEnter)),
    // discard
    ("delete everything", Command::Post(PostAction::Discard)),
    ("scratch that", Command::Post(PostAction::Discard)),
    ("cancel that", Command::Post(PostAction::Discard)),
    // edit the text itself
    ("delete that sentence", Command::DropLastSentence),
    ("new paragraph", Command::NewParagraph),
    ("new line", Command::NewLine),
];

/// Italian phrases, added to [`COMMANDS_EN`] when the desktop language is
/// Italian. Spoken phrases stay in code rather than in `locales/app.yml`:
/// they are matched, not displayed, and a wrong translation would silently
/// stop triggering instead of just reading badly.
const COMMANDS_IT: &[(&str, Command)] = &[
    ("annulla dettatura", Command::Post(PostAction::Discard)),
    ("cancella ultima frase", Command::DropLastSentence),
    ("cancella tutto", Command::Post(PostAction::Discard)),
    ("nuovo paragrafo", Command::NewParagraph),
    ("premi invio", Command::Post(PostAction::PressEnter)),
    ("premi inviò", Command::Post(PostAction::PressEnter)), // common ASR accent slip
    ("invio grazie", Command::Post(PostAction::PressEnter)),
    ("a capo", Command::NewLine),
];

/// German phrases.
const COMMANDS_DE: &[(&str, Command)] = &[
    ("lösche diesen satz", Command::DropLastSentence),
    ("diktat abbrechen", Command::Post(PostAction::Discard)),
    ("lösche alles", Command::Post(PostAction::Discard)),
    ("neuer absatz", Command::NewParagraph),
    ("drücke enter", Command::Post(PostAction::PressEnter)),
    ("neue zeile", Command::NewLine),
];

/// Spanish phrases.
const COMMANDS_ES: &[(&str, Command)] = &[
    ("borra esa frase", Command::DropLastSentence),
    ("anula dictado", Command::Post(PostAction::Discard)),
    ("nuevo párrafo", Command::NewParagraph),
    ("borra todo", Command::Post(PostAction::Discard)),
    ("pulsa intro", Command::Post(PostAction::PressEnter)),
    ("nueva línea", Command::NewLine),
];

/// Portuguese phrases.
const COMMANDS_PT: &[(&str, Command)] = &[
    ("apaga essa frase", Command::DropLastSentence),
    ("cancela ditado", Command::Post(PostAction::Discard)),
    ("novo parágrafo", Command::NewParagraph),
    ("apaga tudo", Command::Post(PostAction::Discard)),
    ("prime enter", Command::Post(PostAction::PressEnter)),
    ("nova linha", Command::NewLine),
];

/// French phrases.
const COMMANDS_FR: &[(&str, Command)] = &[
    ("supprime cette phrase", Command::DropLastSentence),
    ("appuie sur entrée", Command::Post(PostAction::PressEnter)),
    ("annule la dictée", Command::Post(PostAction::Discard)),
    ("nouveau paragraphe", Command::NewParagraph),
    ("supprime tout", Command::Post(PostAction::Discard)),
    ("nouvelle ligne", Command::NewLine),
];

/// Polish phrases.
const COMMANDS_PL: &[(&str, Command)] = &[
    ("anuluj dyktowanie", Command::Post(PostAction::Discard)),
    ("usuń to zdanie", Command::DropLastSentence),
    ("naciśnij enter", Command::Post(PostAction::PressEnter)),
    ("usuń wszystko", Command::Post(PostAction::Discard)),
    ("nowy akapit", Command::NewParagraph),
    ("nowa linia", Command::NewLine),
];

/// Greek phrases.
const COMMANDS_EL: &[(&str, Command)] = &[
    ("διέγραψε αυτή την πρόταση", Command::DropLastSentence),
    ("ακύρωσε την υπαγόρευση", Command::Post(PostAction::Discard)),
    ("διέγραψε τα πάντα", Command::Post(PostAction::Discard)),
    ("νέα παράγραφος", Command::NewParagraph),
    ("πάτα enter", Command::Post(PostAction::PressEnter)),
    ("νέα γραμμή", Command::NewLine),
];

/// Ukrainian phrases.
const COMMANDS_UK: &[(&str, Command)] = &[
    ("скасуй диктування", Command::Post(PostAction::Discard)),
    ("видали це речення", Command::DropLastSentence),
    ("натисни enter", Command::Post(PostAction::PressEnter)),
    ("видали все", Command::Post(PostAction::Discard)),
    ("новий абзац", Command::NewParagraph),
    ("новий рядок", Command::NewLine),
];

/// Every phrase that is live right now: English plus the desktop language.
fn active_commands() -> impl Iterator<Item = &'static (&'static str, Command)> {
    COMMANDS_EN.iter().chain(localized_commands())
}

/// The extra table for the desktop language, empty when there is no
/// translation for it.
fn localized_commands() -> &'static [(&'static str, Command)] {
    match crate::locale::desktop_language().as_deref() {
        Some("it") => COMMANDS_IT,
        Some("de") => COMMANDS_DE,
        Some("es") => COMMANDS_ES,
        Some("pt") => COMMANDS_PT,
        Some("fr") => COMMANDS_FR,
        Some("pl") => COMMANDS_PL,
        Some("el") => COMMANDS_EL,
        Some("uk") => COMMANDS_UK,
        _ => &[],
    }
}

/// Strip a trailing command phrase and report the action it requests.
///
/// Returns the text to paste plus the action; the text keeps its
/// original casing and inner punctuation.
pub fn extract(text: &str) -> (String, PostAction) {
    extract_from(text, active_commands())
}

/// [`extract`] against an explicit phrase set, so tests do not depend on
/// the machine's locale.
fn extract_from<'a>(
    text: &str,
    commands: impl Iterator<Item = &'a (&'a str, Command)>,
) -> (String, PostAction) {
    let trimmed = text.trim();
    let normalized = normalize(trimmed);

    for (phrase, command) in commands {
        if let Some(rest) = normalized.strip_suffix(phrase) {
            // Only a whole-word match counts.
            if !rest.is_empty() && !rest.ends_with(' ') {
                continue;
            }
            if *command == Command::Post(PostAction::Discard) {
                return (String::new(), PostAction::Discard);
            }
            // Cut the same number of words off the original text so the
            // remaining casing/punctuation is untouched.
            let words_to_drop = phrase.split_whitespace().count();
            let kept: Vec<&str> = trimmed.split_whitespace().collect();
            let keep = kept.len().saturating_sub(words_to_drop);
            let mut out = kept[..keep].join(" ");
            // A trailing comma before the command reads as a pause.
            while out.ends_with(',') {
                out.pop();
            }
            let out = out.trim().to_string();
            return match command {
                Command::Post(action) => (out, *action),
                Command::NewLine => (format!("{out}\n"), PostAction::None),
                Command::NewParagraph => (format!("{out}\n\n"), PostAction::None),
                Command::DropLastSentence => (drop_last_sentence(&out), PostAction::None),
            };
        }
    }
    (trimmed.to_string(), PostAction::None)
}

/// Keep everything up to the end of the second-to-last sentence, so
/// "…first sentence. second sentence. delete that sentence" keeps the first.
/// With a single sentence there is nothing left to keep.
fn drop_last_sentence(text: &str) -> String {
    // The last sentence's own terminator must not count as the cut point.
    let body = text.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '.' | '!' | '?'));
    match body.rfind(['.', '!', '?']) {
        Some(end) => text[..=end].trim_end().to_string(),
        None => String::new(),
    }
}

/// Apply the personal dictionary: each spoken form is replaced with its
/// written form, matching case-insensitively on word boundaries only
/// ("gpu" → "GPU" leaves "gpui" alone). Multi-word keys are allowed.
///
/// A written form may contain a literal `\n` (two characters), which
/// expands to a line break: that is how a spoken trigger becomes a
/// multi-line snippet (a signature, an address) rather than a single word.
/// TOML literal strings ('…') keep the backslash as typed, so this works
/// whichever quoting style the config uses.
pub fn apply_dictionary(
    text: &str,
    dictionary: &std::collections::BTreeMap<String, String>,
) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    // Longest keys first so "visual studio code" wins over "visual".
    let mut keys: Vec<(&String, &String)> = dictionary.iter().collect();
    keys.sort_by_key(|(k, _)| std::cmp::Reverse(k.chars().count()));
    for (from, to) in keys {
        let key: Vec<char> = from.chars().flat_map(|c| c.to_lowercase()).collect();
        if key.is_empty() {
            continue;
        }
        let to = to.replace("\\n", "\n");
        let lower: Vec<char> = chars
            .iter()
            .map(|c| c.to_lowercase().next().unwrap_or(*c))
            .collect();
        let mut out: Vec<char> = Vec::with_capacity(chars.len());
        let mut i = 0;
        while i < chars.len() {
            let end = i + key.len();
            let boundary_before = i == 0 || !lower[i - 1].is_alphanumeric();
            let matches = end <= lower.len()
                && lower[i..end] == key[..]
                && boundary_before
                && (end == lower.len() || !lower[end].is_alphanumeric());
            if matches {
                out.extend(to.chars());
                i = end;
            } else {
                out.push(chars[i]);
                i += 1;
            }
        }
        chars = out;
    }
    chars.into_iter().collect()
}

/// Lowercase and drop punctuation so "Premi invio." matches "premi invio".
fn normalize(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .flat_map(|c| c.to_lowercase())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_is_untouched() {
        let (text, action) = extract("Ciao, come stai?");
        assert_eq!(text, "Ciao, come stai?");
        assert_eq!(action, PostAction::None);
    }

    /// Every phrase, English plus every translation: what a user with
    /// that desktop language gets.
    fn all_commands() -> impl Iterator<Item = &'static (&'static str, Command)> {
        COMMANDS_EN
            .iter()
            .chain(TRANSLATED_TABLES.iter().flat_map(|t| t.iter()))
    }

    /// Every locale-gated table, in the order [`localized_commands`] can
    /// return them.
    const TRANSLATED_TABLES: &[&[(&str, Command)]] = &[
        COMMANDS_IT,
        COMMANDS_DE,
        COMMANDS_ES,
        COMMANDS_PT,
        COMMANDS_FR,
        COMMANDS_PL,
        COMMANDS_EL,
        COMMANDS_UK,
    ];

    /// A phrase that never fires is a silent failure: the user says it and
    /// the words land in the text instead of acting. Every translated
    /// phrase must be stripped when its table is active.
    #[test]
    fn every_translated_phrase_is_matched() {
        for table in TRANSLATED_TABLES {
            for (phrase, _) in table.iter() {
                let commands = COMMANDS_EN.iter().chain(table.iter());
                let (text, _) = extract_from(&format!("some words {phrase}"), commands);
                assert_ne!(text, format!("some words {phrase}"), "{phrase} not matched");
            }
        }
    }

    /// `normalize` strips punctuation and lowercases, so a phrase carrying
    /// either would never match what it is compared against.
    #[test]
    fn translated_phrases_are_already_normalized() {
        for table in TRANSLATED_TABLES {
            for (phrase, _) in table.iter() {
                assert_eq!(normalize(phrase), *phrase, "{phrase} is not normalized");
            }
        }
    }

    #[test]
    fn trailing_enter_command_is_stripped() {
        let (text, action) = extract("See you tomorrow. Press enter.");
        assert_eq!(text, "See you tomorrow.");
        assert_eq!(action, PostAction::PressEnter);
    }

    #[test]
    fn translated_enter_command() {
        let (text, action) = extract_from("ci vediamo domani premi invio", all_commands());
        assert_eq!(text, "ci vediamo domani");
        assert_eq!(action, PostAction::PressEnter);
    }

    #[test]
    fn comma_before_command_is_removed() {
        let (text, action) = extract("all right, press enter");
        assert_eq!(text, "all right");
        assert_eq!(action, PostAction::PressEnter);
    }

    #[test]
    fn discard_drops_everything() {
        let (text, action) = extract("this sentence is wrong, delete everything");
        assert!(text.is_empty());
        assert_eq!(action, PostAction::Discard);
    }

    #[test]
    fn command_inside_sentence_is_kept() {
        let (text, action) = extract("I pressed enter by mistake and then closed it");
        assert_eq!(text, "I pressed enter by mistake and then closed it");
        assert_eq!(action, PostAction::None);
    }

    #[test]
    fn dictionary_replaces_word_boundary_case_insensitive() {
        let dict = std::collections::BTreeMap::from([
            ("gpu".to_string(), "GPU".to_string()),
            ("visual studio code".to_string(), "VS Code".to_string()),
        ]);
        assert_eq!(
            apply_dictionary("apro visual studio code sulla gpu.", &dict),
            "apro VS Code sulla GPU."
        );
        // No boundary → untouched ("gpui" contains "gpu").
        assert_eq!(
            apply_dictionary("uso gpui per la UI", &dict),
            "uso gpui per la UI"
        );
        // Start/end of string are boundaries.
        assert_eq!(apply_dictionary("Gpu", &dict), "GPU");
    }

    #[test]
    fn empty_dictionary_is_identity() {
        let dict = std::collections::BTreeMap::new();
        assert_eq!(apply_dictionary("niente da fare", &dict), "niente da fare");
    }

    #[test]
    fn new_line_command_appends_a_break() {
        let (text, action) = extract("shopping list new line");
        assert_eq!(text, "shopping list\n");
        assert_eq!(action, PostAction::None);
    }

    #[test]
    fn new_paragraph_command_appends_a_blank_line() {
        let (text, action) = extract("end of the section, new paragraph");
        assert_eq!(text, "end of the section\n\n");
        assert_eq!(action, PostAction::None);
    }

    #[test]
    fn delete_that_sentence_keeps_the_earlier_ones() {
        let (text, action) = extract("Call me at six. Actually no. delete that sentence");
        assert_eq!(text, "Call me at six.");
        assert_eq!(action, PostAction::None);
    }

    #[test]
    fn delete_that_sentence_on_a_single_sentence_leaves_nothing() {
        let (text, _) = extract("this whole thing is wrong delete that sentence");
        assert!(text.is_empty());
    }

    #[test]
    fn english_commands_do_not_depend_on_the_locale() {
        // COMMANDS_EN is the source table, so it is matched whatever
        // LANG says; only the extra tables are locale-gated.
        for (phrase, _) in COMMANDS_EN {
            let (text, _) = extract(&format!("some words {phrase}"));
            assert_ne!(text, format!("some words {phrase}"), "{phrase} not matched");
        }
    }

    #[test]
    fn dictionary_value_expands_escaped_newlines() {
        let dict = std::collections::BTreeMap::from([(
            "my signature".to_string(),
            "Dio\\nPop!_OS".to_string(),
        )]);
        assert_eq!(
            apply_dictionary("closing with my signature", &dict),
            "closing with Dio\nPop!_OS"
        );
    }

    #[test]
    fn partial_word_does_not_match() {
        // "compress enter" ends with the phrase's letters but not on a
        // word boundary, so it stays plain text.
        let (text, action) = extract("scrivilo nel compress enter");
        assert_eq!(text, "scrivilo nel compress enter");
        assert_eq!(action, PostAction::None);
    }
}
