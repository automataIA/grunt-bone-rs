//! `install-shortcuts`: bind F8/F9/Shift+Alt+Z to `grunt-bone-rs trigger …`
//! in COSMIC's custom-shortcut file.
//!
//! COSMIC keeps custom bindings as a RON map in
//! `~/.config/cosmic/com.system76.CosmicSettings.Shortcuts/v1/custom`, and
//! on Wayland those bindings are the only way to reach the daemon. The file
//! is edited **textually**: `Spawn("…")` is a named variant that no generic
//! RON value can round-trip, so re-serializing would destroy every entry the
//! user wrote by hand. We splice byte ranges instead and leave everything
//! else — comments included — untouched.
//!
//! When COSMIC is set to forward a key to XWayland applications, the daemon
//! receives it directly (press and release): such a key must **not** be in
//! COSMIC's file, which would grab it and swallow the release.

use std::io::Write as _;
use std::ops::Range;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use directories::BaseDirs;

/// Trigger actions, with the description COSMIC shows in its settings list.
const ACTIONS: [(&str, &str); 3] = [
    ("dictation", "Grunt-Bone dictation"),
    ("grunt", "Grunt-Bone voice note"),
    ("paste", "Grunt-Bone paste last"),
];

pub fn run(dry_run: bool, yes: bool, uninstall: bool) -> Result<()> {
    if !on_cosmic() {
        print_manual_instructions()?;
        return Ok(());
    }
    let path = custom_path()?;
    let text = read_or_empty(&path)?;

    let (new_text, notes) = if uninstall {
        strip(&text)?
    } else {
        plan(&text, &desired()?, read_forwarding()?)?
    };

    for note in &notes {
        println!("{note}");
    }
    if new_text == text {
        println!("\n{} is already up to date.", path.display());
        return Ok(());
    }
    if dry_run {
        println!("\n--dry-run: {} left untouched.", path.display());
        return Ok(());
    }
    if !yes && !confirm(&path)? {
        println!("Aborted.");
        return Ok(());
    }

    if let Some(backup) = backup_or_create_dir(&path)? {
        println!("Backup: {}", backup.display());
    }
    write(&path, &new_text)?;
    println!("Wrote {}", path.display());
    println!("COSMIC picks the file up on the fly; log out and in if it does not.");
    Ok(())
}

/// State of our bindings in COSMIC's file, for the settings window.
#[cfg_attr(not(feature = "ui"), allow(dead_code))]
#[derive(Debug, PartialEq, Eq)]
pub enum CosmicShortcuts {
    NotCosmic,
    Missing,
    Outdated,
    /// Keys taken by other commands.
    Blocked(Vec<String>),
    /// Keys that reach the app directly, but that one of our entries grabs.
    Intercepted(Vec<String>),
    Active,
}

/// What COSMIC forwards to XWayland applications.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Forwarding {
    None,
    Modifiers,
    Combinations,
    All,
}

impl Forwarding {
    /// From `(keyboard: Combinations, pointer: false)`; unrecognised is `None`.
    fn parse(text: &str) -> Self {
        let value = text
            .trim()
            .strip_prefix('(')
            .and_then(|t| t.strip_suffix(')'))
            .and_then(|body| {
                body.split(',').find_map(|field| {
                    let (name, value) = field.split_once(':')?;
                    (name.trim() == "keyboard").then(|| value.trim())
                })
            });
        match value {
            Some("Modifiers") => Self::Modifiers,
            Some("Combinations") => Self::Combinations,
            Some("All") => Self::All,
            _ => Self::None,
        }
    }

    /// True if the key reaches the daemon without a COSMIC shortcut.
    fn forwards(self, binding: &Binding) -> bool {
        match self {
            Self::All => true,
            Self::Combinations => binding.modifiers.iter().any(|m| {
                ["Ctrl", "Alt", "Super"]
                    .iter()
                    .any(|held| m.eq_ignore_ascii_case(held))
            }),
            Self::None | Self::Modifiers => false,
        }
    }
}

/// A missing file is `None`.
fn read_forwarding() -> Result<Forwarding> {
    let dirs = BaseDirs::new().context("cannot determine the config directory")?;
    let path = dirs
        .config_dir()
        .join("cosmic/com.system76.CosmicComp/v1/xwayland_eavesdropping");
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(Forwarding::parse(&text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Forwarding::None),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

/// Whether one key can be held to talk, as far as the configuration says.
#[cfg_attr(not(feature = "ui"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Works,
    /// COSMIC forwards no ordinary key.
    OptionOff,
    /// Only keys with Ctrl, Alt or Super are forwarded.
    NeedsModifier,
    /// Forwarded, but a COSMIC shortcut grabs it.
    Taken,
    /// Not COSMIC, or a file could not be read.
    Unavailable,
}

#[cfg_attr(not(feature = "ui"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoldSupport {
    pub hold: Hold,
    /// COSMIC forwards every key: any X11 application can read the typing.
    pub all_keys: bool,
}

const DEFAULT_SHORTCUTS: &str =
    "/usr/share/cosmic/com.system76.CosmicSettings.Shortcuts/v1/defaults";

/// Read-only.
#[cfg_attr(not(feature = "ui"), allow(dead_code))]
pub fn hold_support(hotkey: &str) -> HoldSupport {
    let mut support = HoldSupport {
        hold: Hold::Unavailable,
        all_keys: false,
    };
    if !on_cosmic() {
        return support;
    }
    let Ok(forwarding) = read_forwarding() else {
        return support;
    };
    support.all_keys = forwarding == Forwarding::All;
    if let Ok(custom) = custom_path().and_then(|path| read_or_empty(&path)) {
        let defaults = std::fs::read_to_string(DEFAULT_SHORTCUTS).ok();
        support.hold = hold_of(hotkey, forwarding, &custom, defaults.as_deref());
    }
    support
}

#[cfg_attr(not(feature = "ui"), allow(dead_code))]
fn hold_of(hotkey: &str, forwarding: Forwarding, custom: &str, defaults: Option<&str>) -> Hold {
    let Ok(binding) = Binding::parse(hotkey) else {
        return Hold::Unavailable;
    };
    if !forwarding.forwards(&binding) {
        return if forwarding == Forwarding::Combinations {
            Hold::NeedsModifier
        } else {
            Hold::OptionOff
        };
    }
    let Ok((entries, ..)) = parse(custom) else {
        return Hold::Unavailable;
    };
    let same_key = |e: &&Entry| e.binding.as_ref().is_some_and(|b| b.matches(&binding));
    let grabs = |e: &Entry| e.value != "Disable";
    // The user's own entry for a key replaces COSMIC's default one.
    let mut own = entries.iter().filter(same_key).peekable();
    let taken = if own.peek().is_some() {
        own.any(grabs)
    } else {
        defaults
            .and_then(|text| parse(text).ok())
            .is_some_and(|(defaults, ..)| defaults.iter().filter(same_key).any(grabs))
    };
    if taken { Hold::Taken } else { Hold::Works }
}

/// Read-only.
#[cfg_attr(not(feature = "ui"), allow(dead_code))]
pub fn status() -> Result<CosmicShortcuts> {
    if !on_cosmic() {
        return Ok(CosmicShortcuts::NotCosmic);
    }
    status_of(
        &read_or_empty(&custom_path()?)?,
        &desired()?,
        read_forwarding()?,
    )
}

/// `run` for the settings window: no questions, no output.
#[cfg_attr(not(feature = "ui"), allow(dead_code))]
pub fn install() -> Result<()> {
    if !on_cosmic() {
        bail!("this desktop is not COSMIC, there is no shortcut file to edit");
    }
    install_at(&custom_path()?, &desired()?, read_forwarding()?)
}

/// The file as it should be: none of our entries for the keys that arrive
/// directly, the others merged in.
fn plan(text: &str, desired: &[Desired], forwarding: Forwarding) -> Result<(String, Vec<String>)> {
    let (direct, rest): (Vec<Desired>, Vec<Desired>) = desired
        .iter()
        .cloned()
        .partition(|want| forwarding.forwards(&want.binding));
    let (text, mut notes) = strip_actions(text, |action| {
        direct.iter().any(|want| want.action == action)
    })?;
    let (text, merged) = merge(&text, &rest)?;
    notes.extend(merged);
    Ok((text, notes))
}

fn status_of(text: &str, desired: &[Desired], forwarding: Forwarding) -> Result<CosmicShortcuts> {
    let (entries, ..) = parse(text)?;
    let blocked: Vec<String> = desired
        .iter()
        .filter(|want| {
            // The same entry `merge` would look at, and skip.
            entries
                .iter()
                .find(|e| e.binding.as_ref().is_some_and(|b| b.matches(&want.binding)))
                .is_some_and(|e| trigger_action(&e.value).is_none())
        })
        .map(|want| want.binding.display())
        .collect();
    if !blocked.is_empty() {
        return Ok(CosmicShortcuts::Blocked(blocked));
    }
    let intercepted: Vec<String> = desired
        .iter()
        .filter(|want| {
            forwarding.forwards(&want.binding)
                && entries.iter().any(|e| {
                    trigger_action(&e.value).is_some()
                        && e.binding.as_ref().is_some_and(|b| b.matches(&want.binding))
                })
        })
        .map(|want| want.binding.display())
        .collect();
    if !intercepted.is_empty() {
        return Ok(CosmicShortcuts::Intercepted(intercepted));
    }
    let missing = desired.iter().any(|want| {
        !forwarding.forwards(&want.binding)
            && !entries
                .iter()
                .any(|e| trigger_action(&e.value) == Some(want.action))
    });
    Ok(if missing {
        CosmicShortcuts::Missing
    } else if plan(text, desired, forwarding)?.0 == text {
        CosmicShortcuts::Active
    } else {
        CosmicShortcuts::Outdated
    })
}

fn install_at(path: &Path, desired: &[Desired], forwarding: Forwarding) -> Result<()> {
    let text = read_or_empty(path)?;
    let (new_text, _) = plan(&text, desired, forwarding)?;
    if new_text == text {
        return Ok(());
    }
    // Nobody reviews the notes here, so never write a result that does not
    // check out (`merge` drops entries when two of our keys are swapped).
    if !matches!(
        status_of(&new_text, desired, forwarding),
        Ok(CosmicShortcuts::Active | CosmicShortcuts::Blocked(_))
    ) {
        bail!("cannot update {} safely, left untouched", path.display());
    }
    backup_or_create_dir(path)?;
    write(path, &new_text)
}

/// A missing file is an empty map.
fn read_or_empty(path: &Path) -> Result<String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok("{\n}\n".to_string()),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

/// Copy an existing file to `.bak` and return that path; otherwise make sure
/// its directory exists.
fn backup_or_create_dir(path: &Path) -> Result<Option<PathBuf>> {
    if path.exists() {
        let backup = path.with_extension("bak");
        std::fs::copy(path, &backup)
            .with_context(|| format!("writing backup {}", backup.display()))?;
        return Ok(Some(backup));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    Ok(None)
}

fn write(path: &Path, text: &str) -> Result<()> {
    std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))
}

/// The three bindings we want, from the configured hotkeys and the path of
/// the running executable.
fn desired() -> Result<Vec<Desired>> {
    let config = crate::config::load().unwrap_or_default();
    let exe = std::env::current_exe().context("locating the running executable")?;
    let exe = exe
        .to_str()
        .context("executable path is not UTF-8")?
        .to_string();
    ACTIONS
        .iter()
        .map(|&(action, description)| {
            let hotkey = match action {
                "dictation" => &config.hotkey,
                "grunt" => &config.hotkey_grunt,
                _ => &config.hotkey_paste_last,
            };
            Ok(Desired {
                binding: Binding::parse(hotkey)
                    .with_context(|| format!("hotkey for {action}: {hotkey:?}"))?,
                action,
                description,
                command: format!("{exe} trigger {action}"),
            })
        })
        .collect()
}

#[derive(Clone)]
struct Desired {
    binding: Binding,
    action: &'static str,
    description: &'static str,
    command: String,
}

impl Desired {
    fn key_text(&self) -> String {
        format!(
            "(modifiers: [{}], key: \"{}\", description: Some(\"{}\"))",
            self.binding.modifiers.join(", "),
            self.binding.key,
            self.description
        )
    }

    fn value_text(&self) -> String {
        format!(
            "Spawn(\"{}\")",
            self.command.replace('\\', "\\\\").replace('"', "\\\"")
        )
    }
}

/// A COSMIC key combination: xkb key name plus modifier names.
#[derive(Clone, Debug)]
struct Binding {
    modifiers: Vec<String>,
    key: String,
}

impl Binding {
    /// From the `global-hotkey` syntax used in our config: `"F8"`,
    /// `"shift+alt+Z"`, `"ctrl+shift+KeyD"`.
    fn parse(hotkey: &str) -> Result<Self> {
        let mut modifiers = Vec::new();
        let mut key = None;
        for token in hotkey.split('+').map(str::trim).filter(|t| !t.is_empty()) {
            match token.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => modifiers.push("Ctrl"),
                "alt" | "option" => modifiers.push("Alt"),
                "shift" => modifiers.push("Shift"),
                "super" | "meta" | "cmd" | "command" => modifiers.push("Super"),
                _ => key = Some(xkb_name(token)),
            }
        }
        let key = key.context("no key in the hotkey")?;
        // COSMIC's own order, so a re-written entry looks hand-written.
        let order = ["Super", "Ctrl", "Alt", "Shift"];
        let mut modifiers: Vec<String> = order
            .iter()
            .filter(|m| modifiers.contains(m))
            .map(|m| m.to_string())
            .collect();
        modifiers.dedup();
        Ok(Self { modifiers, key })
    }

    /// Same combination, whatever the spelling and order.
    fn matches(&self, other: &Binding) -> bool {
        let norm = |b: &Binding| {
            let mut m: Vec<String> = b.modifiers.iter().map(|m| m.to_lowercase()).collect();
            m.sort();
            m.dedup();
            (m, b.key.to_lowercase())
        };
        norm(self) == norm(other)
    }

    fn display(&self) -> String {
        let mut parts = self.modifiers.clone();
        parts.push(self.key.clone());
        parts.join("+")
    }
}

/// `KeyD` → `d`, `Digit1` → `1`, `Space` → `space`, `F8` → `F8`.
/// Anything else is passed through: COSMIC resolves it with
/// `xkb::keysym_from_name`, which is case-insensitive.
fn xkb_name(code: &str) -> String {
    if let Some(letter) = code.strip_prefix("Key") {
        return letter.to_ascii_lowercase();
    }
    if let Some(digit) = code.strip_prefix("Digit") {
        return digit.to_string();
    }
    let upper = code.to_ascii_uppercase();
    if upper.starts_with('F') && upper[1..].chars().all(|c| c.is_ascii_digit()) && upper.len() > 1 {
        return upper;
    }
    match upper.as_str() {
        "ENTER" | "RETURN" => "Return".to_string(),
        "ESC" | "ESCAPE" => "Escape".to_string(),
        _ if code.chars().count() == 1 => code.to_ascii_lowercase(),
        _ => code.to_ascii_lowercase(),
    }
}

/// One `key: value` pair of the RON map, with the byte ranges needed to
/// rewrite it in place.
struct Entry {
    binding: Option<Binding>,
    value: String,
    key_span: Range<usize>,
    value_span: Range<usize>,
    /// Entry plus its trailing comma, for removal.
    full_span: Range<usize>,
}

/// Merge the desired bindings into `text`, returning the new file and a
/// human-readable account of what changed.
fn merge(text: &str, desired: &[Desired]) -> Result<(String, Vec<String>)> {
    let (entries, insert_at, indent) = parse(text)?;
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    let mut additions: Vec<String> = Vec::new();
    let mut notes = Vec::new();

    for want in desired {
        let same_key = entries
            .iter()
            .position(|e| e.binding.as_ref().is_some_and(|b| b.matches(&want.binding)));
        let same_action = entries
            .iter()
            .position(|e| trigger_action(&e.value) == Some(want.action));

        match same_key {
            Some(i) if trigger_action(&entries[i].value).is_some() => {
                if entries[i].value == want.value_text() {
                    notes.push(format!(
                        "keep    {} → {}",
                        want.binding.display(),
                        want.action
                    ));
                } else {
                    notes.push(format!(
                        "update  {} → {} (was {})",
                        want.binding.display(),
                        want.action,
                        entries[i].value
                    ));
                    edits.push((entries[i].value_span.clone(), want.value_text()));
                }
                // The same action bound to a second key: drop the stale one.
                if let Some(j) = same_action.filter(|&j| j != i) {
                    notes.push(format!("remove  duplicate {}", entries[j].value));
                    edits.push((removal_span(text, &entries[j].full_span), String::new()));
                }
            }
            Some(i) => {
                notes.push(format!(
                    "skip    {} is already bound to {} — leaving it alone",
                    want.binding.display(),
                    entries[i].value
                ));
            }
            None => match same_action {
                Some(i) => {
                    notes.push(format!(
                        "rebind  {} → {}",
                        want.binding.display(),
                        want.action
                    ));
                    edits.push((entries[i].key_span.clone(), want.key_text()));
                    edits.push((entries[i].value_span.clone(), want.value_text()));
                }
                None => {
                    notes.push(format!(
                        "add     {} → {}",
                        want.binding.display(),
                        want.action
                    ));
                    additions.push(format!("{}: {}", want.key_text(), want.value_text()));
                }
            },
        }
    }

    Ok((apply(text, edits, additions, insert_at, &indent), notes))
}

/// Remove every entry that spawns one of our triggers.
fn strip(text: &str) -> Result<(String, Vec<String>)> {
    let (new_text, mut notes) = strip_actions(text, |_| true)?;
    if notes.is_empty() {
        notes.push("nothing to remove".to_string());
    }
    Ok((new_text, notes))
}

/// Remove our entries whose action matches `remove`.
fn strip_actions(text: &str, remove: impl Fn(&str) -> bool) -> Result<(String, Vec<String>)> {
    let (entries, insert_at, indent) = parse(text)?;
    let mut edits = Vec::new();
    let mut notes = Vec::new();
    for entry in &entries {
        if let Some(action) = trigger_action(&entry.value).filter(|a| remove(a)) {
            notes.push(format!("remove  {action}"));
            edits.push((removal_span(text, &entry.full_span), String::new()));
        }
    }
    Ok((apply(text, edits, Vec::new(), insert_at, &indent), notes))
}

/// Splice the edits (right to left, so earlier offsets stay valid) and
/// append the new entries.
fn apply(
    text: &str,
    mut edits: Vec<(Range<usize>, String)>,
    additions: Vec<String>,
    insert_at: usize,
    indent: &str,
) -> String {
    if !additions.is_empty() {
        let added: String = additions
            .iter()
            .map(|e| format!("\n{indent}{e},"))
            .collect();
        edits.push((insert_at..insert_at, added));
    }
    edits.sort_by_key(|(span, _)| std::cmp::Reverse(span.start));
    let mut out = text.to_string();
    for (span, replacement) in edits {
        out.replace_range(span, &replacement);
    }
    out
}

/// Also swallow the whitespace and newline the entry sat on, so removing it
/// does not leave a blank line behind.
fn removal_span(text: &str, span: &Range<usize>) -> Range<usize> {
    let bytes = text.as_bytes();
    let mut start = span.start;
    while start > 0 && matches!(bytes[start - 1], b' ' | b'\t') {
        start -= 1;
    }
    if start > 0 && bytes[start - 1] == b'\n' {
        start -= 1;
    }
    start..span.end
}

/// `Spawn("… trigger dictation")` → `Some("dictation")`, for entries whose
/// executable is a grunt-bone binary (any path: the user may have moved it).
fn trigger_action(value: &str) -> Option<&'static str> {
    let inner = value
        .trim()
        .strip_prefix("Spawn(")?
        .trim()
        .strip_suffix(')')?
        .trim()
        .strip_prefix('"')?
        .strip_suffix('"')?;
    let parts: Vec<&str> = inner.split_whitespace().collect();
    let exe = Path::new(parts.first()?).file_name()?.to_str()?;
    if !exe.starts_with("grunt-bone") {
        return None;
    }
    let index = parts.iter().position(|p| *p == "trigger")?;
    let action = *parts.get(index + 1)?;
    ACTIONS
        .iter()
        .find(|(name, _)| *name == action)
        .map(|(name, _)| *name)
}

/// Split the RON map into entries. Returns the entries, the offset where a
/// new entry may be inserted, and the indentation to use for it.
fn parse(text: &str) -> Result<(Vec<Entry>, usize, String)> {
    let bytes = text.as_bytes();
    let open = text.find('{').context("not a RON map: no '{' found")?;
    let close = match_brace(text, open).context("unbalanced braces in the shortcut file")?;

    let mut entries = Vec::new();
    let mut i = open + 1;
    while i < close {
        // Between entries: whitespace, commas, comments.
        match bytes[i] {
            b' ' | b'\t' | b'\r' | b'\n' | b',' => {
                i += 1;
                continue;
            }
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < close && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            _ => {}
        }

        let start = i;
        let mut depth = 0i32;
        let mut in_string = false;
        let mut separator = None;
        while i < close {
            let c = bytes[i];
            if in_string {
                match c {
                    b'\\' => i += 1,
                    b'"' => in_string = false,
                    _ => {}
                }
            } else {
                match c {
                    b'"' => in_string = true,
                    b'/' if bytes.get(i + 1) == Some(&b'/') => {
                        while i < close && bytes[i] != b'\n' {
                            i += 1;
                        }
                        continue;
                    }
                    b'{' | b'(' | b'[' => depth += 1,
                    b'}' | b')' | b']' => depth -= 1,
                    b':' if depth == 0 && separator.is_none() => separator = Some(i),
                    b',' if depth == 0 => break,
                    _ => {}
                }
            }
            i += 1;
        }
        let end = start + text[start..i].trim_end().len();
        let separator = separator.context("shortcut entry without a ':' separator")?;
        let key_span = start..start + text[start..separator].trim_end().len();
        let value_start = separator
            + 1
            + (text[separator + 1..end].len() - text[separator + 1..end].trim_start().len());
        let full_end = if bytes.get(i) == Some(&b',') {
            i + 1
        } else {
            i
        };
        entries.push(Entry {
            binding: parse_binding(&text[key_span.clone()]),
            value: text[value_start..end].to_string(),
            key_span,
            value_span: value_start..end,
            full_span: start..full_end,
        });
        i = full_end;
    }

    let insert_at = entries.last().map_or(open + 1, |e| e.full_span.end);
    let indent = entries
        .first()
        .map(|e| {
            let line_start = text[..e.full_span.start].rfind('\n').map_or(0, |n| n + 1);
            text[line_start..e.full_span.start].to_string()
        })
        .filter(|i| i.chars().all(char::is_whitespace) && !i.is_empty())
        .unwrap_or_else(|| "    ".to_string());
    Ok((entries, insert_at, indent))
}

/// Offset of the `}` closing the brace at `open`.
fn match_brace(text: &str, open: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut in_string = false;
    let mut i = open;
    while i < bytes.len() {
        let c = bytes[i];
        if in_string {
            match c {
                b'\\' => i += 1,
                b'"' => in_string = false,
                _ => {}
            }
        } else {
            match c {
                b'"' => in_string = true,
                b'{' | b'(' | b'[' => depth += 1,
                b'}' | b')' | b']' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i);
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

/// `(modifiers: [Alt, Shift], key: "z", …)` → [`Binding`].
fn parse_binding(key_text: &str) -> Option<Binding> {
    let modifiers = match key_text.find("modifiers:") {
        Some(at) => {
            let rest = &key_text[at..];
            let open = rest.find('[')?;
            let close = rest.find(']')?;
            rest[open + 1..close]
                .split(',')
                .map(str::trim)
                .filter(|m| !m.is_empty())
                .map(str::to_string)
                .collect()
        }
        None => Vec::new(),
    };
    let at = key_text.find("key:")?;
    let rest = &key_text[at + 4..];
    let open = rest.find('"')?;
    let close = rest[open + 1..].find('"')? + open + 1;
    Some(Binding {
        modifiers,
        key: rest[open + 1..close].to_string(),
    })
}

fn on_cosmic() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP")
        .map(|d| d.to_ascii_uppercase().contains("COSMIC"))
        .unwrap_or(false)
}

fn custom_path() -> Result<PathBuf> {
    let dirs = BaseDirs::new().context("cannot determine the config directory")?;
    Ok(dirs
        .config_dir()
        .join("cosmic/com.system76.CosmicSettings.Shortcuts/v1")
        .join("custom"))
}

fn confirm(path: &Path) -> Result<bool> {
    print!("\nApply to {}? [y/N] ", path.display());
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}

fn print_manual_instructions() -> Result<()> {
    let exe = std::env::current_exe()?;
    let exe = exe.display();
    println!("This desktop is not COSMIC, so there is no shortcut file to edit.");
    println!("Add these three commands as global shortcuts in your desktop settings:");
    for (action, description) in ACTIONS {
        println!("  {exe} trigger {action}    # {description}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn want(action: &'static str, hotkey: &str, command: &str) -> Desired {
        let description = ACTIONS
            .iter()
            .find(|(name, _)| *name == action)
            .map(|(_, d)| *d)
            .unwrap();
        Desired {
            binding: Binding::parse(hotkey).unwrap(),
            action,
            description,
            command: command.to_string(),
        }
    }

    fn all() -> Vec<Desired> {
        vec![
            want("dictation", "F8", "/opt/grunt-bone-rs trigger dictation"),
            want("grunt", "F9", "/opt/grunt-bone-rs trigger grunt"),
            want("paste", "shift+alt+Z", "/opt/grunt-bone-rs trigger paste"),
        ]
    }

    #[test]
    fn hotkeys_become_cosmic_bindings() {
        let b = Binding::parse("shift+alt+Z").unwrap();
        assert_eq!(b.modifiers, ["Alt", "Shift"]);
        assert_eq!(b.key, "z");
        assert_eq!(Binding::parse("F8").unwrap().key, "F8");
        assert_eq!(Binding::parse("ctrl+shift+KeyD").unwrap().key, "d");
        assert_eq!(Binding::parse("ctrl+alt+Space").unwrap().key, "space");
        // Spelling and order do not change the combination.
        assert!(
            Binding::parse("alt+shift+z")
                .unwrap()
                .matches(&Binding::parse("shift+alt+Z").unwrap())
        );
    }

    #[test]
    fn empty_file_gets_the_three_entries() {
        let (out, _) = merge("{\n}\n", &all()).unwrap();
        assert_eq!(out.matches("Spawn(").count(), 3);
        assert!(out.contains(r#"(modifiers: [], key: "F8", description: Some("Grunt-Bone dictation")): Spawn("/opt/grunt-bone-rs trigger dictation"),"#));
        assert!(out.contains(r#"(modifiers: [Alt, Shift], key: "z""#));
        assert!(out.trim_end().ends_with('}'));
    }

    /// The three hand-written entries the dev host already has: recognised,
    /// not duplicated.
    #[test]
    fn existing_entries_are_left_alone() {
        let text = r#"{
    (modifiers: [Alt, Shift], key: "z"): Spawn("/opt/grunt-bone-rs trigger paste"),
    (modifiers: [], key: "F8", description: Some("Dettatura")): Spawn("/opt/grunt-bone-rs trigger dictation"),
    (modifiers: [], key: "F9", description: Some("Grunt")): Spawn("/opt/grunt-bone-rs trigger grunt"),
}
"#;
        let (out, notes) = merge(text, &all()).unwrap();
        assert_eq!(out, text, "unchanged file");
        assert!(notes.iter().all(|n| n.starts_with("keep")), "{notes:?}");
    }

    /// A moved binary: same keys, new path — only the values change, the
    /// user's own descriptions survive.
    #[test]
    fn a_moved_binary_only_rewrites_the_command() {
        let text = r#"{
    (modifiers: [], key: "F8", description: Some("Dettatura")): Spawn("/old/grunt-bone-rs trigger dictation"),
}
"#;
        let desired = vec![want(
            "dictation",
            "F8",
            "/new/grunt-bone-rs trigger dictation",
        )];
        let (out, _) = merge(text, &desired).unwrap();
        assert!(out.contains(r#"description: Some("Dettatura")"#));
        assert!(out.contains(r#"Spawn("/new/grunt-bone-rs trigger dictation")"#));
        assert!(!out.contains("/old/"));
    }

    #[test]
    fn a_changed_hotkey_moves_the_entry_instead_of_adding_one() {
        let text = r#"{
    (modifiers: [], key: "F8"): Spawn("/opt/grunt-bone-rs trigger dictation"),
}
"#;
        let desired = vec![want(
            "dictation",
            "ctrl+alt+D",
            "/opt/grunt-bone-rs trigger dictation",
        )];
        let (out, notes) = merge(text, &desired).unwrap();
        assert_eq!(out.matches("Spawn(").count(), 1);
        assert!(out.contains(r#"(modifiers: [Ctrl, Alt], key: "d""#));
        assert!(notes[0].starts_with("rebind"), "{notes:?}");
    }

    /// Someone else's binding on our key is never overwritten, and the rest
    /// of the file survives verbatim — comments included.
    #[test]
    fn foreign_bindings_are_never_clobbered() {
        let text = r#"{
    // volume
    (modifiers: [Super], key: "t"): Spawn("cosmic-term"),
    (modifiers: [], key: "F8"): Spawn("firefox"),
}
"#;
        let (out, notes) = merge(text, &all()).unwrap();
        assert!(out.contains(r#"Spawn("firefox")"#));
        assert!(out.contains("// volume"));
        assert!(out.contains(r#"Spawn("cosmic-term")"#));
        assert!(notes[0].starts_with("skip"), "{notes:?}");
        // Only grunt + paste were added.
        assert_eq!(out.matches("grunt-bone-rs trigger").count(), 2);
    }

    #[test]
    fn uninstall_removes_only_our_entries() {
        let text = r#"{
    (modifiers: [Super], key: "t"): Spawn("cosmic-term"),
    (modifiers: [], key: "F8"): Spawn("/opt/grunt-bone-rs trigger dictation"),
    (modifiers: [Alt, Shift], key: "z"): Spawn("/opt/grunt-bone-rs trigger paste"),
}
"#;
        let (out, _) = strip(text).unwrap();
        assert_eq!(
            out,
            "{\n    (modifiers: [Super], key: \"t\"): Spawn(\"cosmic-term\"),\n}\n"
        );
    }

    #[test]
    fn only_grunt_bone_spawns_are_recognised() {
        assert_eq!(
            trigger_action(r#"Spawn("/opt/grunt-bone-rs trigger paste")"#),
            Some("paste")
        );
        assert_eq!(trigger_action(r#"Spawn("firefox")"#), None);
        assert_eq!(
            trigger_action(r#"Spawn("/usr/bin/other trigger paste")"#),
            None
        );
        assert_eq!(trigger_action(r#"Spawn("/opt/grunt-bone-rs ui")"#), None);
        assert_eq!(trigger_action("System(VolumeRaise)"), None);
    }

    fn status(text: &str) -> CosmicShortcuts {
        status_of(text, &all(), Forwarding::None).unwrap()
    }

    fn install_none(path: &Path) -> Result<()> {
        install_at(path, &all(), Forwarding::None)
    }

    fn installed() -> String {
        merge("{\n}\n", &all()).unwrap().0
    }

    fn temp_file(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "grunt-bone-shortcuts-{label}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("v1").join("custom")
    }

    fn remove_temp(path: &Path) {
        std::fs::remove_dir_all(path.parent().and_then(Path::parent).unwrap()).unwrap();
    }

    #[test]
    fn status_active_missing_outdated() {
        let active = installed();
        assert_eq!(status(&active), CosmicShortcuts::Active);
        assert_eq!(status("{\n}\n"), CosmicShortcuts::Missing);
        let partial = merge("{\n}\n", &all()[..2]).unwrap().0;
        assert_eq!(status(&partial), CosmicShortcuts::Missing);
        let moved = active.replace("/opt/", "/old/");
        assert_eq!(status(&moved), CosmicShortcuts::Outdated);
        let other_key = active.replace("\"F8\"", "\"F7\"");
        assert_eq!(status(&other_key), CosmicShortcuts::Outdated);
        assert!(status_of("garbage", &all(), Forwarding::None).is_err());
    }

    #[test]
    fn status_blocked_lists_the_taken_keys() {
        let text = r#"{
    (modifiers: [], key: "F8"): Spawn("firefox"),
    (modifiers: [Shift, Alt], key: "Z"): System(VolumeRaise),
}
"#;
        assert_eq!(
            status(text),
            CosmicShortcuts::Blocked(vec!["F8".to_string(), "Alt+Shift+z".to_string()])
        );
    }

    #[test]
    fn install_creates_then_backs_up_and_writes_only_changes() {
        let path = temp_file("install");
        let backup = path.with_extension("bak");
        install_none(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), installed());
        assert!(!backup.exists());

        // Nothing to change: no write, so no backup either.
        install_none(&path).unwrap();
        assert!(!backup.exists());

        let old = installed().replace("/opt/", "/old/");
        std::fs::write(&path, &old).unwrap();
        install_none(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), installed());
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), old);
        remove_temp(&path);
    }

    #[test]
    fn install_leaves_a_file_it_cannot_handle_untouched() {
        let path = temp_file("untouched");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        // Unparsable, then two of our keys swapped.
        let swapped = installed()
            .replace("\"F8\"", "\"tmp\"")
            .replace("\"F9\"", "\"F8\"")
            .replace("\"tmp\"", "\"F9\"");
        for text in ["not a map", swapped.as_str()] {
            std::fs::write(&path, text).unwrap();
            assert!(install_none(&path).is_err());
            assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
            assert!(!path.with_extension("bak").exists());
        }
        assert_eq!(status(&swapped), CosmicShortcuts::Outdated);
        remove_temp(&path);
    }

    /// Dictation on a key with Ctrl, voice note and paste on the usual ones.
    fn mixed() -> Vec<Desired> {
        let mut desired = all();
        desired[0] = want(
            "dictation",
            "ctrl+F1",
            "/opt/grunt-bone-rs trigger dictation",
        );
        desired[2] = want("paste", "shift+F10", "/opt/grunt-bone-rs trigger paste");
        desired
    }

    #[test]
    fn forwarding_option_is_read_from_its_ron() {
        for (text, expected) in [
            ("(keyboard: None, pointer: false)", Forwarding::None),
            (
                "(keyboard: Modifiers, pointer: false)",
                Forwarding::Modifiers,
            ),
            (
                "(keyboard: Combinations, pointer: false)\n",
                Forwarding::Combinations,
            ),
            (
                "(\n    keyboard: All,\n    pointer: true,\n)",
                Forwarding::All,
            ),
            ("(keyboard: Everything, pointer: false)", Forwarding::None),
            ("(keyboard: All", Forwarding::None),
            ("All", Forwarding::None),
            ("", Forwarding::None),
        ] {
            assert_eq!(Forwarding::parse(text), expected, "{text:?}");
        }
    }

    #[test]
    fn a_key_is_direct_only_if_the_option_forwards_it() {
        let forwards = |f: Forwarding, key: &str| f.forwards(&Binding::parse(key).unwrap());
        for key in ["F8", "shift+F8", "ctrl+F1", "alt+D", "super+D"] {
            assert!(forwards(Forwarding::All, key), "{key}");
            assert!(!forwards(Forwarding::None, key), "{key}");
            assert!(!forwards(Forwarding::Modifiers, key), "{key}");
        }
        for key in ["ctrl+F1", "alt+D", "super+D", "shift+alt+Z"] {
            assert!(forwards(Forwarding::Combinations, key), "{key}");
        }
        for key in ["F8", "shift+F8"] {
            assert!(!forwards(Forwarding::Combinations, key), "{key}");
        }
    }

    #[test]
    fn mixed_keys_install_only_the_ones_that_need_cosmic() {
        let path = temp_file("mixed");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let user = "    // mine\n    (modifiers: [Super], key: \"t\"): Spawn(\"cosmic-term\"),\n";
        let ours = merge(&format!("{{\n{user}}}\n"), &mixed()).unwrap().0;
        std::fs::write(&path, &ours).unwrap();
        let combos = Forwarding::Combinations;
        let status = |text: &str, f| status_of(text, &mixed(), f).unwrap();

        assert_eq!(
            status(&ours, combos),
            CosmicShortcuts::Intercepted(vec!["Ctrl+F1".to_string()])
        );
        install_at(&path, &mixed(), combos).unwrap();
        let fixed = std::fs::read_to_string(&path).unwrap();
        assert_eq!(status(&fixed, combos), CosmicShortcuts::Active);
        assert!(fixed.contains(user), "{fixed}");
        assert!(!fixed.contains("trigger dictation"), "{fixed}");
        assert!(fixed.contains("trigger grunt") && fixed.contains("trigger paste"));
        assert_eq!(
            std::fs::read_to_string(path.with_extension("bak")).unwrap(),
            ours
        );

        // The option switched off again: the key has to go back.
        assert_eq!(status(&fixed, Forwarding::None), CosmicShortcuts::Missing);

        // Everything direct: nothing of ours, and that is complete.
        assert_eq!(
            status(&user_map(user), Forwarding::All),
            CosmicShortcuts::Active
        );
        assert_eq!(status("{\n}\n", Forwarding::All), CosmicShortcuts::Active);
        install_at(&path, &mixed(), Forwarding::All).unwrap();
        let cleared = std::fs::read_to_string(&path).unwrap();
        assert!(!cleared.contains("grunt-bone"), "{cleared}");
        assert!(cleared.contains(user), "{cleared}");
        remove_temp(&path);
    }

    fn user_map(entry: &str) -> String {
        format!("{{\n{entry}}}\n")
    }

    #[test]
    fn a_stale_entry_of_a_direct_key_is_outdated() {
        let stale = "{\n    (modifiers: [], key: \"F8\"): Spawn(\"/opt/grunt-bone-rs trigger dictation\"),\n}\n";
        let status = status_of(stale, &mixed()[..1], Forwarding::Combinations).unwrap();
        assert_eq!(status, CosmicShortcuts::Outdated);
    }

    #[test]
    fn blocked_wins_and_counts_the_direct_keys_too() {
        let text = r#"{
    (modifiers: [Ctrl], key: "F1"): Spawn("firefox"),
    (modifiers: [Shift], key: "F10"): Spawn("/opt/grunt-bone-rs trigger paste"),
}
"#;
        assert_eq!(
            status_of(text, &mixed(), Forwarding::All).unwrap(),
            CosmicShortcuts::Blocked(vec!["Ctrl+F1".to_string()])
        );
    }

    #[test]
    fn hold_needs_a_forwarded_key_that_cosmic_leaves_alone() {
        let custom = r#"{
    (modifiers: [Ctrl], key: "F2"): Spawn("firefox"),
    (modifiers: [Ctrl], key: "F3"): Disable,
}
"#;
        let defaults = r#"{
    // windows
    (modifiers: [Alt], key: "F4"): Close,
    (modifiers: [Ctrl], key: "F3"): Close,
    (modifiers: [Super]): System(Launcher),
}
"#;
        let hold = |key, f| hold_of(key, f, custom, Some(defaults));
        let combos = Forwarding::Combinations;
        assert_eq!(hold("ctrl+F1", combos), Hold::Works);
        assert_eq!(hold("F8", Forwarding::All), Hold::Works);
        assert_eq!(hold("ctrl+F1", Forwarding::None), Hold::OptionOff);
        assert_eq!(hold("ctrl+F1", Forwarding::Modifiers), Hold::OptionOff);
        assert_eq!(hold("F8", combos), Hold::NeedsModifier);
        assert_eq!(hold("ctrl+F2", combos), Hold::Taken);
        // Disabled by the user, default included.
        assert_eq!(hold("ctrl+F3", combos), Hold::Works);
        assert_eq!(hold("alt+F4", combos), Hold::Taken);
        assert_eq!(hold_of("alt+F4", combos, custom, None), Hold::Works);
        assert_eq!(hold_of("alt+F4", combos, custom, Some("junk")), Hold::Works);
        assert_eq!(hold_of("alt+F4", combos, "junk", None), Hold::Unavailable);
    }
}
