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

/// Trailing phrase → action. Longest phrases first so that
/// "cancella tutto" wins over "cancella".
const COMMANDS: &[(&str, PostAction)] = &[
    // send
    ("premi invio", PostAction::PressEnter),
    ("premi inviò", PostAction::PressEnter), // common ASR accent slip
    ("press enter", PostAction::PressEnter),
    ("invio grazie", PostAction::PressEnter),
    ("send it", PostAction::PressEnter),
    // discard
    ("annulla dettatura", PostAction::Discard),
    ("cancella tutto", PostAction::Discard),
    ("scratch that", PostAction::Discard),
    ("cancel that", PostAction::Discard),
];

/// Strip a trailing command phrase and report the action it requests.
///
/// Returns the text to paste plus the action; the text keeps its
/// original casing and inner punctuation.
pub fn extract(text: &str) -> (String, PostAction) {
    let trimmed = text.trim();
    let normalized = normalize(trimmed);

    for (phrase, action) in COMMANDS {
        if let Some(rest) = normalized.strip_suffix(phrase) {
            // Only a whole-word match counts.
            if !rest.is_empty() && !rest.ends_with(' ') {
                continue;
            }
            if *action == PostAction::Discard {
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
            return (out.trim().to_string(), *action);
        }
    }
    (trimmed.to_string(), PostAction::None)
}

/// Apply the personal dictionary: each spoken form is replaced with its
/// written form, matching case-insensitively on word boundaries only
/// ("gpu" → "GPU" leaves "gpui" alone). Multi-word keys are allowed.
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

    #[test]
    fn trailing_enter_command_is_stripped() {
        let (text, action) = extract("Ci vediamo domani. Premi invio.");
        assert_eq!(text, "Ci vediamo domani.");
        assert_eq!(action, PostAction::PressEnter);
    }

    #[test]
    fn english_enter_command() {
        let (text, action) = extract("see you tomorrow press enter");
        assert_eq!(text, "see you tomorrow");
        assert_eq!(action, PostAction::PressEnter);
    }

    #[test]
    fn comma_before_command_is_removed() {
        let (text, action) = extract("va bene, premi invio");
        assert_eq!(text, "va bene");
        assert_eq!(action, PostAction::PressEnter);
    }

    #[test]
    fn discard_drops_everything() {
        let (text, action) = extract("questa frase non va bene, cancella tutto");
        assert!(text.is_empty());
        assert_eq!(action, PostAction::Discard);
    }

    #[test]
    fn command_inside_sentence_is_kept() {
        let (text, action) = extract("ho premuto invio per errore e poi ho chiuso");
        assert_eq!(text, "ho premuto invio per errore e poi ho chiuso");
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
    fn partial_word_does_not_match() {
        // "compress enter" ends with the phrase's letters but not on a
        // word boundary, so it stays plain text.
        let (text, action) = extract("scrivilo nel compress enter");
        assert_eq!(text, "scrivilo nel compress enter");
        assert_eq!(action, PostAction::None);
    }
}
