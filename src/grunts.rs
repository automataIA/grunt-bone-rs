//! Storage for "Grunts": voice notes captured with the grunt hotkey and
//! saved (with their creation date) instead of being pasted.
//!
//! Plain TOML file in the platform data dir, read-modify-written whole —
//! the list is user-scale (tens of notes), not a database.

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::models;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Grunt {
    pub text: String,
    /// RFC 3339 local timestamp, e.g. "2026-07-22T14:30:05+02:00".
    pub created: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    pub grunts: Vec<Grunt>,
}

fn store_path() -> Result<PathBuf> {
    Ok(models::data_dir()?.join("grunts.toml"))
}

/// Load the store; missing file = empty store.
pub fn load() -> Result<Store> {
    let path = store_path()?;
    if !path.exists() {
        return Ok(Store::default());
    }
    let text =
        fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
    toml::from_str(&text).with_context(|| format!("invalid grunts store in {}", path.display()))
}

fn save(store: &Store) -> Result<()> {
    let path = store_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, toml::to_string_pretty(store)?)
        .with_context(|| format!("cannot write {}", path.display()))
}

/// Append a new grunt (newest first), stamped with the current time.
pub fn add(text: &str) -> Result<()> {
    let mut store = load()?;
    store.grunts.insert(
        0,
        Grunt {
            text: text.to_string(),
            created: Local::now().to_rfc3339(),
        },
    );
    save(&store)
}

/// Delete the grunt at `index` (as ordered by [`load`]).
pub fn remove(index: usize) -> Result<()> {
    let mut store = load()?;
    if index < store.grunts.len() {
        store.grunts.remove(index);
        save(&store)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_roundtrips() {
        let store = Store {
            grunts: vec![Grunt {
                text: "multi\nline note".into(),
                created: "2026-07-22T14:30:05+02:00".into(),
            }],
        };
        let text = toml::to_string_pretty(&store).unwrap();
        let parsed: Store = toml::from_str(&text).unwrap();
        assert_eq!(parsed.grunts.len(), 1);
        assert_eq!(parsed.grunts[0].text, store.grunts[0].text);
        assert_eq!(parsed.grunts[0].created, store.grunts[0].created);
    }

    #[test]
    fn empty_store_parses() {
        let parsed: Store = toml::from_str("").unwrap();
        assert!(parsed.grunts.is_empty());
    }
}
