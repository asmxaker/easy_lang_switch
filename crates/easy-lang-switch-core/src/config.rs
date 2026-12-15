use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::combo::{Combo, ComboError};
use crate::layout::default_pair;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub hotkey: HotkeyConfig,
    pub layouts: LayoutsConfig,
    pub behavior: BehaviorConfig,
    pub exceptions: ExceptionsConfig,
    pub ui: UiConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct UiConfig {
    /// Interface language: `auto` (system locale), `ru` or `en`.
    pub language: String,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            language: "auto".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HotkeyConfig {
    pub combo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LayoutsConfig {
    /// `[source, target]` layout ids, e.g. `["en", "ru-mac"]`.
    pub pair: [String; 2],
    /// Switch the system layout to the target after a successful conversion.
    pub switch_after: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    /// Selection if there is one, otherwise the word before the caret.
    #[default]
    Auto,
    Selection,
    Word,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum InsertMethod {
    /// Use Accessibility when available, otherwise paste.
    #[default]
    Auto,
    Ax,
    Paste,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct BehaviorConfig {
    pub target: Target,
    pub max_word_len: usize,
    pub insert_method: InsertMethod,
    pub restore_clipboard: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct ExceptionsConfig {
    pub words: Vec<String>,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            combo: "ctrl+alt+z".to_string(),
        }
    }
}

impl Default for LayoutsConfig {
    fn default() -> Self {
        Self {
            pair: default_pair(),
            switch_after: true,
        }
    }
}

impl Default for BehaviorConfig {
    fn default() -> Self {
        Self {
            target: Target::Auto,
            max_word_len: 64,
            insert_method: InsertMethod::Auto,
            restore_clipboard: true,
        }
    }
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("cannot read {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("cannot write {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid toml in {path}: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
    #[error("cannot serialize config: {0}")]
    Serialize(#[from] toml::ser::Error),
    #[error("invalid hotkey: {0}")]
    Combo(#[from] ComboError),
    #[error("layout pair must contain two different layouts, got `{0}` twice")]
    SameLayouts(String),
    #[error("max_word_len must be between 1 and 512")]
    MaxWordLen,
    #[error("ui.language must be `auto`, `ru` or `en`, got `{0}`")]
    Language(String),
}

impl Config {
    /// `$EASY_LANG_SWITCH_CONFIG`, otherwise
    /// `$XDG_CONFIG_HOME/easy_lang_switch/config.toml`, otherwise
    /// `~/.config/easy_lang_switch/config.toml`.
    pub fn default_path() -> PathBuf {
        if let Some(path) = std::env::var_os("EASY_LANG_SWITCH_CONFIG") {
            return PathBuf::from(path);
        }
        if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME").filter(|dir| !dir.is_empty()) {
            return PathBuf::from(dir)
                .join("easy_lang_switch")
                .join("config.toml");
        }
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        home.join(".config")
            .join("easy_lang_switch")
            .join("config.toml")
    }

    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let raw = std::fs::read_to_string(path).map_err(|source| ConfigError::Read {
            path: path.to_path_buf(),
            source,
        })?;
        toml::from_str(&raw).map_err(|source| ConfigError::Parse {
            path: path.to_path_buf(),
            source,
        })
    }

    /// Loads the config, writing a default one when the file is missing.
    /// The boolean is `true` when a new file was created.
    pub fn load_or_create(path: &Path) -> Result<(Self, bool), ConfigError> {
        if path.exists() {
            return Self::load(path).map(|config| (config, false));
        }
        let config = Self::default();
        config.save(path)?;
        Ok((config, true))
    }

    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| ConfigError::Write {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let raw = toml::to_string_pretty(self)?;
        std::fs::write(path, raw).map_err(|source| ConfigError::Write {
            path: path.to_path_buf(),
            source,
        })
    }

    pub fn combo(&self) -> Result<Combo, ConfigError> {
        Ok(Combo::parse(&self.hotkey.combo)?)
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        self.combo()?;
        let [a, b] = &self.layouts.pair;
        if a == b {
            return Err(ConfigError::SameLayouts(a.clone()));
        }
        if self.behavior.max_word_len == 0 || self.behavior.max_word_len > 512 {
            return Err(ConfigError::MaxWordLen);
        }
        if !matches!(self.ui.language.as_str(), "auto" | "ru" | "en") {
            return Err(ConfigError::Language(self.ui.language.clone()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid() {
        let config = Config::default();
        config.validate().unwrap();
        assert_eq!(config.hotkey.combo, "ctrl+alt+z");
        assert_eq!(config.behavior.max_word_len, 64);
    }

    #[test]
    fn default_pair_matches_platform() {
        let config = Config::default();
        let expected = if cfg!(target_os = "macos") {
            "ru-mac"
        } else {
            "ru"
        };
        assert_eq!(config.layouts.pair[1], expected);
    }

    #[test]
    fn roundtrips_through_toml() {
        let config = Config::default();
        let raw = toml::to_string_pretty(&config).unwrap();
        let parsed: Config = toml::from_str(&raw).unwrap();
        assert_eq!(config, parsed);
    }

    #[test]
    fn fills_missing_fields_with_defaults() {
        let parsed: Config = toml::from_str("[hotkey]\ncombo = \"ctrl+shift+x\"\n").unwrap();
        assert_eq!(parsed.hotkey.combo, "ctrl+shift+x");
        assert_eq!(parsed.layouts.pair, Config::default().layouts.pair);
        assert!(parsed.layouts.switch_after);
    }

    #[test]
    fn rejects_bad_values() {
        let mut config = Config::default();
        config.layouts.pair = ["en".into(), "en".into()];
        assert!(config.validate().is_err());

        let mut config = Config::default();
        config.hotkey.combo = "z".into();
        assert!(config.validate().is_err());

        let mut config = Config::default();
        config.behavior.max_word_len = 0;
        assert!(config.validate().is_err());
    }
}
