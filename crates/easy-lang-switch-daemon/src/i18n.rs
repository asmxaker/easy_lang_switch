//! Two-language interface (Russian and English).
//!
//! The language is `auto` by default (system locale: macOS preference or
//! `LC_ALL`/`LC_MESSAGES`/`LANG`) and can be forced with `[ui] language` in
//! the config: `"ru"` or `"en"`.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ru,
    En,
}

const EN: u8 = 0;
const RU: u8 = 1;

static CURRENT: AtomicU8 = AtomicU8::new(EN);

impl Lang {
    /// Resolves the `ui.language` setting (`auto`, `ru`, `en`).
    pub fn from_config(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "ru" | "russian" => Self::Ru,
            "en" | "english" => Self::En,
            _ => Self::detect(),
        }
    }

    /// Detects the language from the system locale.
    pub fn detect() -> Self {
        #[cfg(target_os = "macos")]
        if let Some(tag) = macos_preferred_language() {
            return Self::from_tag(&tag);
        }
        for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            match std::env::var(var) {
                Ok(value) if !value.trim().is_empty() => return Self::from_tag(&value),
                _ => {}
            }
        }
        Self::En
    }

    fn from_tag(tag: &str) -> Self {
        if tag.trim().to_ascii_lowercase().starts_with("ru") {
            Self::Ru
        } else {
            Self::En
        }
    }

    pub fn pick(self, ru: &'static str, en: &'static str) -> &'static str {
        match self {
            Self::Ru => ru,
            Self::En => en,
        }
    }
}

/// Reads the first entry of the `AppleLanguages` preference (`ru-BY`, `en-US`).
#[cfg(target_os = "macos")]
fn macos_preferred_language() -> Option<String> {
    let output = std::process::Command::new("defaults")
        .args(["read", "-g", "AppleLanguages"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let start = text.find('"')? + 1;
    let rest = &text[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

pub fn set(lang: Lang) {
    CURRENT.store(
        match lang {
            Lang::Ru => RU,
            Lang::En => EN,
        },
        Ordering::Relaxed,
    );
}

pub fn lang() -> Lang {
    if CURRENT.load(Ordering::Relaxed) == RU {
        Lang::Ru
    } else {
        Lang::En
    }
}

/// Shorthand for `i18n::lang().pick(ru, en)`.
pub fn t(ru: &'static str, en: &'static str) -> &'static str {
    lang().pick(ru, en)
}

#[cfg(test)]
mod tests {
    use super::Lang;

    #[test]
    fn parses_language_tags() {
        assert_eq!(Lang::from_tag("ru-BY"), Lang::Ru);
        assert_eq!(Lang::from_tag("RU"), Lang::Ru);
        assert_eq!(Lang::from_tag("en-US"), Lang::En);
        assert_eq!(Lang::from_tag("C"), Lang::En);
    }

    #[test]
    fn config_override_wins() {
        assert_eq!(Lang::from_config("ru"), Lang::Ru);
        assert_eq!(Lang::from_config("en"), Lang::En);
    }
}
