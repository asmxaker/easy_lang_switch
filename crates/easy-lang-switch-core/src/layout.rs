use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde::Deserialize;
use thiserror::Error;

const BUILTIN_LAYOUTS: [&str; 3] = [
    include_str!("../../../assets/layouts/en.json"),
    include_str!("../../../assets/layouts/ru.json"),
    include_str!("../../../assets/layouts/ru-mac.json"),
];

#[derive(Debug, Error)]
pub enum LayoutError {
    #[error("invalid layout json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("layout `{id}`: key `{key}` must have exactly two single-character strings")]
    BadKey { id: String, key: String },
    #[error("layout `{id}` has no keys")]
    Empty { id: String },
}

#[derive(Debug, Deserialize)]
struct RawLayout {
    id: String,
    name: String,
    keys: BTreeMap<String, Vec<String>>,
}

/// A physical key hit: which key and whether shift was held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyHit<'a> {
    pub key: &'a str,
    pub shift: bool,
}

/// One keyboard layout: physical key id -> (unshifted char, shifted char).
#[derive(Debug, Clone)]
pub struct Layout {
    id: String,
    name: String,
    keys: BTreeMap<String, [char; 2]>,
    index: HashMap<char, (String, bool)>,
}

impl Layout {
    pub fn from_json(raw: &str) -> Result<Self, LayoutError> {
        let raw: RawLayout = serde_json::from_str(raw)?;
        if raw.keys.is_empty() {
            return Err(LayoutError::Empty { id: raw.id });
        }
        let mut keys = BTreeMap::new();
        let mut index = HashMap::new();
        for (key, chars) in raw.keys {
            if chars.len() != 2 {
                return Err(LayoutError::BadKey { id: raw.id, key });
            }
            let mut parsed = ['\0'; 2];
            for (i, s) in chars.iter().enumerate() {
                let mut it = s.chars();
                match (it.next(), it.next()) {
                    (Some(c), None) => parsed[i] = c,
                    _ => return Err(LayoutError::BadKey { id: raw.id, key }),
                }
            }
            index.entry(parsed[0]).or_insert((key.clone(), false));
            index.entry(parsed[1]).or_insert((key.clone(), true));
            keys.insert(key, parsed);
        }
        Ok(Self {
            id: raw.id,
            name: raw.name,
            keys,
            index,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Char produced by `key` with or without shift.
    pub fn char_for(&self, key: &str, shift: bool) -> Option<char> {
        self.keys.get(key).map(|chars| chars[usize::from(shift)])
    }

    /// Physical key that produces `ch` in this layout.
    pub fn key_for(&self, ch: char) -> Option<KeyHit<'_>> {
        self.index.get(&ch).map(|(key, shift)| KeyHit {
            key: key.as_str(),
            shift: *shift,
        })
    }

    pub fn keys(&self) -> impl Iterator<Item = (&str, [char; 2])> {
        self.keys.iter().map(|(k, v)| (k.as_str(), *v))
    }
}

/// All known layouts: built-in ones plus any user layouts found on disk.
#[derive(Debug, Clone)]
pub struct LayoutSet {
    layouts: BTreeMap<String, Layout>,
}

impl Default for LayoutSet {
    fn default() -> Self {
        Self::builtin()
    }
}

impl LayoutSet {
    pub fn builtin() -> Self {
        let mut set = Self {
            layouts: BTreeMap::new(),
        };
        for raw in BUILTIN_LAYOUTS {
            let layout = Layout::from_json(raw).expect("built-in layout must be valid");
            set.insert(layout);
        }
        set
    }

    pub fn insert(&mut self, layout: Layout) {
        self.layouts.insert(layout.id().to_string(), layout);
    }

    pub fn get(&self, id: &str) -> Option<&Layout> {
        self.layouts.get(id)
    }

    pub fn contains(&self, id: &str) -> bool {
        self.layouts.contains_key(id)
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.layouts.keys().map(String::as_str)
    }

    /// Loads `*.json` layouts from `dir`, overriding built-in ids.
    pub fn load_dir(&mut self, dir: &Path) -> Vec<(std::path::PathBuf, LayoutError)> {
        let mut errors = Vec::new();
        let Ok(entries) = std::fs::read_dir(dir) else {
            return errors;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            match std::fs::read_to_string(&path)
                .map_err(|e| LayoutError::Json(serde_json::Error::io(e)))
                .and_then(|raw| Layout::from_json(&raw))
            {
                Ok(layout) => self.insert(layout),
                Err(err) => errors.push((path, err)),
            }
        }
        errors
    }
}

/// Layout pair used when the config does not specify one.
///
/// The Russian layout differs between macOS and PC/xkb in the shifted digit
/// row, so the default depends on the target OS.
pub fn default_pair() -> [String; 2] {
    let second = if cfg!(target_os = "macos") {
        "ru-mac"
    } else {
        "ru"
    };
    ["en".to_string(), second.to_string()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_layouts_are_consistent() {
        let set = LayoutSet::builtin();
        for id in ["en", "ru", "ru-mac"] {
            let layout = set.get(id).unwrap_or_else(|| panic!("missing {id}"));
            assert_eq!(layout.keys().count(), 47, "{id}");
        }
    }

    #[test]
    fn en_lookup_roundtrip() {
        let set = LayoutSet::builtin();
        let en = set.get("en").unwrap();
        for (key, chars) in en.keys() {
            assert_eq!(en.char_for(key, false), Some(chars[0]));
            assert_eq!(en.char_for(key, true), Some(chars[1]));
        }
        let hit = en.key_for('g').unwrap();
        assert_eq!(hit.key, "KeyG");
        assert!(!hit.shift);
        let hit = en.key_for('G').unwrap();
        assert_eq!(hit.key, "KeyG");
        assert!(hit.shift);
    }

    #[test]
    fn duplicate_chars_do_not_break_index() {
        let raw = r#"{"id":"t","name":"t","keys":{"KeyA":["x","X"],"KeyB":["x","Y"]}}"#;
        let layout = Layout::from_json(raw).unwrap();
        assert_eq!(layout.key_for('x').unwrap().key, "KeyA");
        assert_eq!(layout.key_for('Y').unwrap().key, "KeyB");
    }

    #[test]
    fn rejects_multi_char_keys() {
        let raw = r#"{"id":"t","name":"t","keys":{"KeyA":["ab","X"]}}"#;
        assert!(Layout::from_json(raw).is_err());
    }
}
