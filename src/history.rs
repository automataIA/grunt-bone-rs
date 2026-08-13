//! Dictation history: the last transcripts pasted into apps, so a
//! dictation is never lost to an unlucky focus change. Same
//! read-modify-write TOML pattern as the grunts store, capped to the
//! most recent entries.

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::models;

/// Keep this many transcripts (newest first).
const MAX_ENTRIES: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub text: String,
    /// RFC 3339 local timestamp, e.g. "2026-07-22T14:30:05+02:00".
    pub created: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    pub entries: Vec<Entry>,
}

fn store_path() -> Result<PathBuf> {
    Ok(models::data_dir()?.join("history.toml"))
}

/// Load the store; missing file = empty store.
pub fn load() -> Result<Store> {
    let path = store_path()?;
    if !path.exists() {
        return Ok(Store::default());
    }
    let text =
        fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
    toml::from_str(&text).with_context(|| format!("invalid history store in {}", path.display()))
}

fn save(store: &Store) -> Result<()> {
    let path = store_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, toml::to_string_pretty(store)?)
        .with_context(|| format!("cannot write {}", path.display()))
}

/// Prepend a transcript, dropping anything past [`MAX_ENTRIES`].
pub fn add(text: &str) -> Result<()> {
    let mut store = load()?;
    store.entries.insert(
        0,
        Entry {
            text: text.to_string(),
            created: Local::now().to_rfc3339(),
        },
    );
    store.entries.truncate(MAX_ENTRIES);
    save(&store)
}

/// Delete the entry at `index` (as ordered by [`load`]). Only the list
/// window deletes entries.
#[cfg(feature = "ui")]
pub fn remove(index: usize) -> Result<()> {
    let mut store = load()?;
    if index < store.entries.len() {
        store.entries.remove(index);
        save(&store)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_roundtrips_and_caps() {
        let mut store = Store::default();
        for i in 0..(MAX_ENTRIES + 5) {
            store.entries.insert(
                0,
                Entry {
                    text: format!("t{i}"),
                    created: "2026-07-22T14:30:05+02:00".into(),
                },
            );
        }
        store.entries.truncate(MAX_ENTRIES);
        assert_eq!(store.entries.len(), MAX_ENTRIES);
        let text = toml::to_string_pretty(&store).unwrap();
        let parsed: Store = toml::from_str(&text).unwrap();
        assert_eq!(parsed.entries.len(), MAX_ENTRIES);
        assert_eq!(parsed.entries[0].text, store.entries[0].text);
    }

    #[test]
    fn empty_store_parses() {
        let parsed: Store = toml::from_str("").unwrap();
        assert!(parsed.entries.is_empty());
    }
}
