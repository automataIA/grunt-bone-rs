//! Deterministic cleanup of a raw transcript: the disfluencies you say
//! but never mean to write.
//!
//! Everything here is rule-based on purpose — no model, no rewriting, no
//! latency. The cost of that choice is coverage: only patterns that are
//! safe without understanding the sentence are handled, and anything
//! ambiguous is left alone rather than guessed at.
//!
//! Runs on the raw ASR text, before the personal dictionary and the
//! trailing voice commands.

/// Which passes to run. Mirrors the config flags of the same names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Drop hesitation sounds ("ehm", "um") and comma-fenced verbal tics.
    pub remove_fillers: bool,
    /// Collapse an immediately stuttered word ("il il documento").
    pub collapse_repeats: bool,
    /// Keep only the corrected half of "X, anzi Y". Off by default: the
    /// markers are ordinary connectives too, and a wrong cut deletes
    /// words the speaker meant to keep.
    pub self_correction: bool,
}

/// Hesitation sounds that are never words: safe to drop anywhere.
const HESITATIONS: &[&str] = &[
    "ehm", "ehmm", "hem", "mmm", "mh", "mhm", "uhm", "uhmm", "um", "umm", "uh", "uhh", "er", "erm",
    "hmm", "hm",
];

/// Verbal tics that *are* real words. Dropped only when the speaker
/// fenced them off with commas ("…, cioè, …"), which is where they carry
/// no meaning; "un tipo strano" or "I like it" stay untouched.
const FENCED_TICS: &[&str] = &[
    "cioè",
    "diciamo",
    "praticamente",
    "insomma",
    "ecco",
    "appunto",
    "like",
    "basically",
    "actually",
];

/// Multi-word tics, matched only inside commas like [`FENCED_TICS`].
const FENCED_TIC_PHRASES: &[&[&str]] = &[&["you", "know"], &["i", "mean"], &["sort", "of"]];

/// Doublings that are idiomatic rather than stuttered, in Italian and
/// English: leave them exactly as spoken.
const IDIOMATIC_DOUBLES: &[&str] = &[
    "no", "sì", "si", "piano", "quasi", "appena", "via", "forte", "poco", "adagio", "very", "far",
];

/// Markers that introduce a spoken correction of what came just before.
const CORRECTION_MARKERS: &[&[&str]] = &[
    &["anzi"],
    &["no", "scusa"],
    &["scusa"],
    &["volevo", "dire"],
    &["i", "mean"],
    &["sorry"],
];

/// How many words before a correction marker may be thrown away when no
/// comma marks the start of the misspoken phrase.
const CORRECTION_MAX_WORDS: usize = 4;

/// A whitespace-separated word split into its punctuation and its letters,
/// so a pass can drop the word while keeping the sentence's punctuation.
#[derive(Debug, Clone)]
struct Token {
    lead: String,
    core: String,
    trail: String,
}

impl Token {
    fn parse(word: &str) -> Self {
        let core_start = word
            .char_indices()
            .find(|(_, c)| c.is_alphanumeric())
            .map(|(i, _)| i);
        let Some(start) = core_start else {
            // Punctuation only (a stray "-"): keep it as a lead.
            return Self {
                lead: word.to_string(),
                core: String::new(),
                trail: String::new(),
            };
        };
        let end = word
            .char_indices()
            .rfind(|(_, c)| c.is_alphanumeric())
            .map(|(i, c)| i + c.len_utf8())
            .unwrap_or(word.len());
        Self {
            lead: word[..start].to_string(),
            core: word[start..end].to_string(),
            trail: word[end..].to_string(),
        }
    }

    /// Lowercase letters only, for matching against the word lists.
    fn key(&self) -> String {
        self.core.to_lowercase()
    }

    fn ends_sentence(&self) -> bool {
        self.trail.contains(['.', '!', '?', ':', ';'])
    }

    fn ends_clause(&self) -> bool {
        self.ends_sentence() || self.trail.contains(',')
    }

    fn render(&self) -> String {
        format!("{}{}{}", self.lead, self.core, self.trail)
    }
}

/// Clean `text` according to `options`.
///
/// Never returns an empty string for non-empty input: if the passes would
/// delete everything (a dictation that is nothing but "ehm"), the original
/// text is kept — losing the take is worse than keeping a filler.
pub fn apply(text: &str, options: Options) -> String {
    let mut tokens: Vec<Token> = text.split_whitespace().map(Token::parse).collect();
    if tokens.is_empty() {
        return text.trim().to_string();
    }

    if options.self_correction {
        tokens = drop_corrected_phrases(tokens);
    }
    if options.remove_fillers {
        tokens = drop_fillers(tokens);
    }
    if options.collapse_repeats {
        tokens = collapse_repeats(tokens);
    }

    if tokens.iter().all(|t| t.core.is_empty()) {
        return text.trim().to_string();
    }
    render(&tokens)
}

/// Remove `indexes` from `tokens`, keeping the sentence readable: the
/// punctuation of a dropped word moves onto the previous one, and a
/// dropped sentence opener hands its capital to the next word.
fn remove(tokens: Vec<Token>, drop: &[bool]) -> Vec<Token> {
    debug_assert_eq!(tokens.len(), drop.len());
    let mut out: Vec<Token> = Vec::with_capacity(tokens.len());
    // True while the next kept word starts a sentence and must be capitalized.
    let mut capitalize_next = false;
    for (i, token) in tokens.into_iter().enumerate() {
        if !drop[i] {
            let mut token = token;
            if capitalize_next {
                token.core = capitalize(&token.core);
                capitalize_next = false;
            }
            out.push(token);
            continue;
        }
        let started_sentence = i == 0 || out.last().is_some_and(Token::ends_sentence);
        if started_sentence && !token.core.is_empty() && starts_uppercase(&token.core) {
            capitalize_next = true;
        }
        // Keep the strongest punctuation the dropped word carried.
        if let Some(prev) = out.last_mut()
            && !token.trail.is_empty()
            && (prev.trail.is_empty() || (!prev.ends_sentence() && token.ends_sentence()))
        {
            prev.trail = token.trail.clone();
        }
    }
    out
}

fn drop_fillers(tokens: Vec<Token>) -> Vec<Token> {
    let keys: Vec<String> = tokens.iter().map(Token::key).collect();
    let mut drop = vec![false; tokens.len()];
    for (i, key) in keys.iter().enumerate() {
        if key.is_empty() {
            continue;
        }
        if HESITATIONS.contains(&key.as_str()) {
            drop[i] = true;
            continue;
        }
        if FENCED_TICS.contains(&key.as_str()) && is_fenced(&tokens, i, i) {
            drop[i] = true;
        }
    }
    for phrase in FENCED_TIC_PHRASES {
        for start in 0..keys.len() {
            let end = start + phrase.len();
            if end <= keys.len()
                && keys[start..end] == **phrase
                && !drop[start..end].iter().any(|d| *d)
                && is_fenced(&tokens, start, end - 1)
            {
                drop[start..end].fill(true);
            }
        }
    }
    remove(tokens, &drop)
}

/// True when `[start, end]` is fenced off by clause punctuation on both
/// sides — the shape a meaningless tic takes ("…, cioè, …", "Cioè, …").
fn is_fenced(tokens: &[Token], start: usize, end: usize) -> bool {
    let opened = match start.checked_sub(1) {
        None => true, // sentence opener
        Some(prev) => tokens[prev].ends_clause(),
    };
    opened && tokens[end].ends_clause() && end + 1 < tokens.len()
}

fn collapse_repeats(tokens: Vec<Token>) -> Vec<Token> {
    let mut drop = vec![false; tokens.len()];
    for i in 1..tokens.len() {
        let (first, second) = (&tokens[i - 1], &tokens[i]);
        let key = first.key();
        if key.is_empty() || key != second.key() {
            continue;
        }
        // A stutter runs on: punctuation between the two means the
        // repetition was deliberate ("no, no").
        if first.trail.chars().any(|c| !c.is_whitespace()) || !second.lead.is_empty() {
            continue;
        }
        if IDIOMATIC_DOUBLES.contains(&key.as_str()) {
            continue;
        }
        drop[i - 1] = true;
    }
    remove(tokens, &drop)
}

fn drop_corrected_phrases(tokens: Vec<Token>) -> Vec<Token> {
    let keys: Vec<String> = tokens.iter().map(Token::key).collect();
    let mut drop = vec![false; tokens.len()];
    for marker in CORRECTION_MARKERS {
        for start in 0..keys.len() {
            let end = start + marker.len(); // exclusive
            if end > keys.len() || keys[start..end] != **marker {
                continue;
            }
            // Something must precede the marker (the misspoken phrase)
            // and something must follow it (the correction).
            if start == 0 || end >= keys.len() || drop[start..end].iter().any(|d| *d) {
                continue;
            }
            // A correction replaces roughly as many words as it spends:
            // "martedì, anzi mercoledì" swaps one word, "a Marco no scusa
            // a Luca" swaps two. Sizing the cut by the correction itself
            // needs no grammar and cannot run away.
            let wanted = correction_len(&tokens, end);
            let mut first = start;
            let mut taken = 0;
            while first > 0 && taken < wanted {
                let candidate = first - 1;
                if tokens[candidate].ends_sentence() {
                    break; // never reach into the previous sentence
                }
                if tokens[candidate].ends_clause() && taken > 0 {
                    break; // …nor past a comma we have already crossed
                }
                first = candidate;
                taken += 1;
                if tokens[candidate].ends_clause() {
                    break; // the comma right before the marker ends the phrase
                }
            }
            if taken == 0 {
                continue; // the marker opens its own clause: nothing to correct
            }
            drop[first..end].fill(true);
        }
    }
    // The comma that fenced off the misspoken phrase goes with it; a full
    // stop is sentence structure and stays.
    let mut tokens = tokens;
    for (token, dropped) in tokens.iter_mut().zip(&drop) {
        if *dropped && !token.ends_sentence() {
            token.trail.clear();
        }
    }
    remove(tokens, &drop)
}

/// How many words the correction itself spends, up to the end of its
/// clause and never more than [`CORRECTION_MAX_WORDS`].
fn correction_len(tokens: &[Token], after_marker: usize) -> usize {
    let mut len = 0;
    for token in &tokens[after_marker..] {
        len += 1;
        if len == CORRECTION_MAX_WORDS || token.ends_clause() {
            break;
        }
    }
    len
}

fn render(tokens: &[Token]) -> String {
    tokens
        .iter()
        .map(Token::render)
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string()
}

fn starts_uppercase(word: &str) -> bool {
    word.chars().next().is_some_and(char::is_uppercase)
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Options = Options {
        remove_fillers: true,
        collapse_repeats: true,
        self_correction: true,
    };
    const DEFAULTS: Options = Options {
        remove_fillers: true,
        collapse_repeats: true,
        self_correction: false,
    };

    #[test]
    fn clean_text_is_untouched() {
        let text = "Ci vediamo domani alle sette, va bene?";
        assert_eq!(apply(text, ALL), text);
    }

    #[test]
    fn hesitations_are_dropped_anywhere() {
        assert_eq!(
            apply("allora ehm ci vediamo uhm domani", DEFAULTS),
            "allora ci vediamo domani"
        );
        assert_eq!(
            apply("so um I was thinking uh about it", DEFAULTS),
            "so I was thinking about it"
        );
    }

    #[test]
    fn a_dropped_opener_hands_over_its_capital() {
        assert_eq!(apply("Ehm allora vediamo", DEFAULTS), "Allora vediamo");
    }

    #[test]
    fn a_dropped_word_leaves_its_punctuation_behind() {
        assert_eq!(
            apply("non lo so ehm. Poi ti dico", DEFAULTS),
            "non lo so. Poi ti dico"
        );
    }

    #[test]
    fn fenced_tics_go_but_the_same_words_as_content_stay() {
        assert_eq!(
            apply("il file è pronto, cioè, quasi pronto", DEFAULTS),
            "il file è pronto, quasi pronto"
        );
        assert_eq!(
            apply("ho visto un tipo strano", DEFAULTS),
            "ho visto un tipo strano"
        );
        assert_eq!(apply("I like this font", DEFAULTS), "I like this font");
        assert_eq!(
            apply("it works, you know, most of the time", DEFAULTS),
            "it works, most of the time"
        );
    }

    #[test]
    fn a_tic_at_the_very_end_is_kept() {
        // Nothing follows it, so it is the sentence, not an aside.
        assert_eq!(apply("va bene, insomma.", DEFAULTS), "va bene, insomma.");
    }

    #[test]
    fn stutters_collapse_but_idioms_survive() {
        assert_eq!(
            apply("il il documento è è pronto", DEFAULTS),
            "il documento è pronto"
        );
        assert_eq!(apply("no no non è così", DEFAULTS), "no no non è così");
        assert_eq!(apply("vai piano piano", DEFAULTS), "vai piano piano");
        // A comma means the repetition was deliberate.
        assert_eq!(
            apply("dai, dai che ce la fai", DEFAULTS),
            "dai, dai che ce la fai"
        );
    }

    #[test]
    fn self_correction_keeps_the_second_half() {
        assert_eq!(
            apply("ci vediamo martedì, anzi mercoledì", ALL),
            "ci vediamo mercoledì"
        );
        assert_eq!(
            apply("mandalo a Marco no scusa a Luca", ALL),
            "mandalo a Luca"
        );
    }

    #[test]
    fn self_correction_is_off_by_default() {
        let text = "ci vediamo martedì, anzi mercoledì";
        assert_eq!(apply(text, DEFAULTS), text);
    }

    #[test]
    fn a_correction_marker_opening_a_clause_corrects_nothing() {
        // "Anzi" as a connective has no misspoken phrase before it.
        assert_eq!(
            apply("va bene. Anzi ti dirò di più", ALL),
            "va bene. Anzi ti dirò di più"
        );
    }

    #[test]
    fn a_correction_never_reaches_past_the_previous_clause() {
        assert_eq!(
            apply("ho finito il lavoro, mandalo a Marco anzi a Luca", ALL),
            "ho finito il lavoro, mandalo a Luca"
        );
    }

    #[test]
    fn a_dictation_made_only_of_fillers_is_kept() {
        assert_eq!(apply("ehm uhm", DEFAULTS), "ehm uhm");
    }

    #[test]
    fn empty_and_blank_input_are_safe() {
        assert_eq!(apply("", ALL), "");
        assert_eq!(apply("   ", ALL), "");
    }

    #[test]
    fn every_pass_can_be_disabled() {
        let off = Options {
            remove_fillers: false,
            collapse_repeats: false,
            self_correction: false,
        };
        let text = "ehm il il file, anzi la cartella";
        assert_eq!(apply(text, off), text);
    }

    #[test]
    fn accented_and_apostrophed_words_survive_tokenizing() {
        let text = "perché l'idea è quella, però ehm ripensandoci no.";
        assert_eq!(
            apply(text, DEFAULTS),
            "perché l'idea è quella, però ripensandoci no."
        );
    }
}
