use std::fmt;

use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

impl Modifiers {
    pub const NONE: Self = Self {
        ctrl: false,
        alt: false,
        shift: false,
        meta: false,
    };

    pub fn any(&self) -> bool {
        self.ctrl || self.alt || self.shift || self.meta
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamedKey {
    Space,
    Tab,
    Enter,
    Escape,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Left,
    Right,
    Up,
    Down,
    Pause,
    PrintScreen,
    Menu,
}

impl NamedKey {
    fn parse(token: &str) -> Option<Self> {
        Some(match token {
            "space" => Self::Space,
            "tab" => Self::Tab,
            "enter" | "return" => Self::Enter,
            "escape" | "esc" => Self::Escape,
            "backspace" => Self::Backspace,
            "delete" | "del" => Self::Delete,
            "insert" | "ins" => Self::Insert,
            "home" => Self::Home,
            "end" => Self::End,
            "pageup" | "pgup" => Self::PageUp,
            "pagedown" | "pgdn" => Self::PageDown,
            "left" => Self::Left,
            "right" => Self::Right,
            "up" => Self::Up,
            "down" => Self::Down,
            "pause" | "break" => Self::Pause,
            "printscreen" | "prtsc" => Self::PrintScreen,
            "menu" => Self::Menu,
            _ => return None,
        })
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Space => "space",
            Self::Tab => "tab",
            Self::Enter => "enter",
            Self::Escape => "escape",
            Self::Backspace => "backspace",
            Self::Delete => "delete",
            Self::Insert => "insert",
            Self::Home => "home",
            Self::End => "end",
            Self::PageUp => "pageup",
            Self::PageDown => "pagedown",
            Self::Left => "left",
            Self::Right => "right",
            Self::Up => "up",
            Self::Down => "down",
            Self::Pause => "pause",
            Self::PrintScreen => "printscreen",
            Self::Menu => "menu",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComboKey {
    /// A printable character, stored lowercase.
    Char(char),
    Function(u8),
    Named(NamedKey),
}

impl fmt::Display for ComboKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Char(c) => write!(f, "{c}"),
            Self::Function(n) => write!(f, "f{n}"),
            Self::Named(k) => write!(f, "{}", k.as_str()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Combo {
    pub mods: Modifiers,
    pub key: ComboKey,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ComboError {
    #[error("hotkey is empty")]
    Empty,
    #[error("hotkey must contain exactly one key, e.g. `ctrl+alt+z`")]
    MissingKey,
    #[error("hotkey contains more than one key")]
    MultipleKeys,
    #[error("unknown key `{0}`")]
    UnknownKey(String),
    #[error("duplicate modifier `{0}`")]
    DuplicateModifier(String),
    #[error("a printable key needs at least one modifier (ctrl, alt, shift, meta)")]
    NeedsModifier,
}

impl Combo {
    /// Parses strings like `ctrl+alt+z`, `cmd+shift+f5`, `alt+pause`.
    ///
    /// Modifier aliases: ctrl/control, alt/opt/option, shift,
    /// meta/cmd/command/super/win.
    pub fn parse(input: &str) -> Result<Self, ComboError> {
        let input = input.trim();
        if input.is_empty() {
            return Err(ComboError::Empty);
        }
        let mut mods = Modifiers::default();
        let mut key: Option<ComboKey> = None;
        for part in input.split('+') {
            let token = part.trim();
            if token.is_empty() {
                return Err(ComboError::MissingKey);
            }
            let lower = token.to_ascii_lowercase();
            let set_mod = |slot: &mut bool, name: &str| -> Result<(), ComboError> {
                if *slot {
                    return Err(ComboError::DuplicateModifier(name.to_string()));
                }
                *slot = true;
                Ok(())
            };
            match lower.as_str() {
                "ctrl" | "control" => set_mod(&mut mods.ctrl, "ctrl")?,
                "alt" | "opt" | "option" => set_mod(&mut mods.alt, "alt")?,
                "shift" => set_mod(&mut mods.shift, "shift")?,
                "meta" | "cmd" | "command" | "super" | "win" | "windows" => {
                    set_mod(&mut mods.meta, "meta")?
                }
                _ => {
                    if key.is_some() {
                        return Err(ComboError::MultipleKeys);
                    }
                    key = Some(parse_key(&lower)?);
                }
            }
        }
        let key = key.ok_or(ComboError::MissingKey)?;
        if matches!(key, ComboKey::Char(_)) && !mods.any() {
            return Err(ComboError::NeedsModifier);
        }
        Ok(Self { mods, key })
    }

    pub fn matches(&self, mods: Modifiers, key: &ComboKey) -> bool {
        self.mods == mods && &self.key == key
    }
}

fn parse_key(token: &str) -> Result<ComboKey, ComboError> {
    let mut chars = token.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_ascii_alphanumeric() {
            return Ok(ComboKey::Char(c.to_ascii_lowercase()));
        }
        if !c.is_whitespace() && !c.is_control() {
            return Ok(ComboKey::Char(c));
        }
    }
    if let Some(n) = token.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
        if (1..=24).contains(&n) {
            return Ok(ComboKey::Function(n));
        }
    }
    NamedKey::parse(token)
        .map(ComboKey::Named)
        .ok_or_else(|| ComboError::UnknownKey(token.to_string()))
}

impl fmt::Display for Combo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts: Vec<&str> = Vec::new();
        if self.mods.ctrl {
            parts.push("ctrl");
        }
        if self.mods.alt {
            parts.push("alt");
        }
        if self.mods.shift {
            parts.push("shift");
        }
        if self.mods.meta {
            parts.push("meta");
        }
        let prefix = parts.join("+");
        if prefix.is_empty() {
            write!(f, "{}", self.key)
        } else {
            write!(f, "{prefix}+{}", self.key)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_combo() {
        let combo = Combo::parse("ctrl+alt+z").unwrap();
        assert!(combo.mods.ctrl);
        assert!(combo.mods.alt);
        assert!(!combo.mods.shift);
        assert_eq!(combo.key, ComboKey::Char('z'));
        assert_eq!(combo.to_string(), "ctrl+alt+z");
    }

    #[test]
    fn parses_aliases_and_functions() {
        let combo = Combo::parse("Cmd + Option + F5").unwrap();
        assert!(combo.mods.meta);
        assert!(combo.mods.alt);
        assert_eq!(combo.key, ComboKey::Function(5));
    }

    #[test]
    fn parses_named_keys() {
        let combo = Combo::parse("alt+pause").unwrap();
        assert_eq!(combo.key, ComboKey::Named(NamedKey::Pause));
    }

    #[test]
    fn rejects_bare_letter() {
        assert_eq!(Combo::parse("z"), Err(ComboError::NeedsModifier));
    }

    #[test]
    fn rejects_garbage() {
        assert!(Combo::parse("").is_err());
        assert!(Combo::parse("ctrl+alt+").is_err());
        assert!(Combo::parse("ctrl+alt+z+q").is_err());
        assert!(Combo::parse("hyper+z").is_err());
    }

    #[test]
    fn matches_exact_modifiers() {
        let combo = Combo::parse("ctrl+alt+z").unwrap();
        let key = ComboKey::Char('z');
        assert!(combo.matches(
            Modifiers {
                ctrl: true,
                alt: true,
                ..Modifiers::NONE
            },
            &key
        ));
        assert!(!combo.matches(
            Modifiers {
                ctrl: true,
                alt: true,
                shift: true,
                ..Modifiers::NONE
            },
            &key
        ));
        assert!(!combo.matches(
            Modifiers {
                ctrl: true,
                ..Modifiers::NONE
            },
            &key
        ));
    }
}
