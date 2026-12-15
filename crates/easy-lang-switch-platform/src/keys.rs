//! Physical keyboard table shared by both platforms.
//!
//! `id` matches the key ids used in `assets/layouts/*.json`.

#![allow(dead_code)]

use easy_lang_switch_core::{ComboKey, NamedKey};

#[derive(Debug, Clone, Copy)]
pub struct KeyDef {
    pub id: &'static str,
    /// macOS virtual keycode (`kVK_ANSI_*`).
    pub mac: u16,
    /// Linux evdev keycode (`KEY_*`).
    pub linux: u16,
}

pub const KEYS: [KeyDef; 47] = [
    KeyDef {
        id: "Backquote",
        mac: 0x32,
        linux: 41,
    },
    KeyDef {
        id: "Digit1",
        mac: 0x12,
        linux: 2,
    },
    KeyDef {
        id: "Digit2",
        mac: 0x13,
        linux: 3,
    },
    KeyDef {
        id: "Digit3",
        mac: 0x14,
        linux: 4,
    },
    KeyDef {
        id: "Digit4",
        mac: 0x15,
        linux: 5,
    },
    KeyDef {
        id: "Digit5",
        mac: 0x17,
        linux: 6,
    },
    KeyDef {
        id: "Digit6",
        mac: 0x16,
        linux: 7,
    },
    KeyDef {
        id: "Digit7",
        mac: 0x1A,
        linux: 8,
    },
    KeyDef {
        id: "Digit8",
        mac: 0x1C,
        linux: 9,
    },
    KeyDef {
        id: "Digit9",
        mac: 0x19,
        linux: 10,
    },
    KeyDef {
        id: "Digit0",
        mac: 0x1D,
        linux: 11,
    },
    KeyDef {
        id: "Minus",
        mac: 0x1B,
        linux: 12,
    },
    KeyDef {
        id: "Equal",
        mac: 0x18,
        linux: 13,
    },
    KeyDef {
        id: "KeyQ",
        mac: 0x0C,
        linux: 16,
    },
    KeyDef {
        id: "KeyW",
        mac: 0x0D,
        linux: 17,
    },
    KeyDef {
        id: "KeyE",
        mac: 0x0E,
        linux: 18,
    },
    KeyDef {
        id: "KeyR",
        mac: 0x0F,
        linux: 19,
    },
    KeyDef {
        id: "KeyT",
        mac: 0x11,
        linux: 20,
    },
    KeyDef {
        id: "KeyY",
        mac: 0x10,
        linux: 21,
    },
    KeyDef {
        id: "KeyU",
        mac: 0x20,
        linux: 22,
    },
    KeyDef {
        id: "KeyI",
        mac: 0x22,
        linux: 23,
    },
    KeyDef {
        id: "KeyO",
        mac: 0x1F,
        linux: 24,
    },
    KeyDef {
        id: "KeyP",
        mac: 0x23,
        linux: 25,
    },
    KeyDef {
        id: "BracketLeft",
        mac: 0x21,
        linux: 26,
    },
    KeyDef {
        id: "BracketRight",
        mac: 0x1E,
        linux: 27,
    },
    KeyDef {
        id: "Backslash",
        mac: 0x2A,
        linux: 43,
    },
    KeyDef {
        id: "KeyA",
        mac: 0x00,
        linux: 30,
    },
    KeyDef {
        id: "KeyS",
        mac: 0x01,
        linux: 31,
    },
    KeyDef {
        id: "KeyD",
        mac: 0x02,
        linux: 32,
    },
    KeyDef {
        id: "KeyF",
        mac: 0x03,
        linux: 33,
    },
    KeyDef {
        id: "KeyG",
        mac: 0x05,
        linux: 34,
    },
    KeyDef {
        id: "KeyH",
        mac: 0x04,
        linux: 35,
    },
    KeyDef {
        id: "KeyJ",
        mac: 0x26,
        linux: 36,
    },
    KeyDef {
        id: "KeyK",
        mac: 0x28,
        linux: 37,
    },
    KeyDef {
        id: "KeyL",
        mac: 0x25,
        linux: 38,
    },
    KeyDef {
        id: "Semicolon",
        mac: 0x29,
        linux: 39,
    },
    KeyDef {
        id: "Quote",
        mac: 0x27,
        linux: 40,
    },
    KeyDef {
        id: "KeyZ",
        mac: 0x06,
        linux: 44,
    },
    KeyDef {
        id: "KeyX",
        mac: 0x07,
        linux: 45,
    },
    KeyDef {
        id: "KeyC",
        mac: 0x08,
        linux: 46,
    },
    KeyDef {
        id: "KeyV",
        mac: 0x09,
        linux: 47,
    },
    KeyDef {
        id: "KeyB",
        mac: 0x0B,
        linux: 48,
    },
    KeyDef {
        id: "KeyN",
        mac: 0x2D,
        linux: 49,
    },
    KeyDef {
        id: "KeyM",
        mac: 0x2E,
        linux: 50,
    },
    KeyDef {
        id: "Comma",
        mac: 0x2B,
        linux: 51,
    },
    KeyDef {
        id: "Period",
        mac: 0x2F,
        linux: 52,
    },
    KeyDef {
        id: "Slash",
        mac: 0x2C,
        linux: 53,
    },
];

pub fn from_mac(code: u16) -> Option<&'static KeyDef> {
    KEYS.iter().find(|key| key.mac == code)
}

pub fn from_linux(code: u16) -> Option<&'static KeyDef> {
    KEYS.iter().find(|key| key.linux == code)
}

pub fn from_id(id: &str) -> Option<&'static KeyDef> {
    KEYS.iter().find(|key| key.id == id)
}

pub fn mac_named(key: NamedKey) -> Option<u16> {
    Some(match key {
        NamedKey::Space => 0x31,
        NamedKey::Tab => 0x30,
        NamedKey::Enter => 0x24,
        NamedKey::Escape => 0x35,
        NamedKey::Backspace => 0x33,
        NamedKey::Delete => 0x75,
        NamedKey::Insert => 0x72,
        NamedKey::Home => 0x73,
        NamedKey::End => 0x77,
        NamedKey::PageUp => 0x74,
        NamedKey::PageDown => 0x79,
        NamedKey::Left => 0x7B,
        NamedKey::Right => 0x7C,
        NamedKey::Up => 0x7E,
        NamedKey::Down => 0x7D,
        NamedKey::Pause | NamedKey::PrintScreen | NamedKey::Menu => return None,
    })
}

pub fn linux_named(key: NamedKey) -> Option<u16> {
    Some(match key {
        NamedKey::Space => 57,
        NamedKey::Tab => 15,
        NamedKey::Enter => 28,
        NamedKey::Escape => 1,
        NamedKey::Backspace => 14,
        NamedKey::Delete => 111,
        NamedKey::Insert => 110,
        NamedKey::Home => 102,
        NamedKey::End => 107,
        NamedKey::PageUp => 104,
        NamedKey::PageDown => 109,
        NamedKey::Left => 105,
        NamedKey::Right => 106,
        NamedKey::Up => 103,
        NamedKey::Down => 108,
        NamedKey::Pause => 119,
        NamedKey::PrintScreen => 99,
        NamedKey::Menu => 127,
    })
}

const MAC_FUNCTION: [(u8, u16); 12] = [
    (1, 0x7A),
    (2, 0x78),
    (3, 0x63),
    (4, 0x76),
    (5, 0x60),
    (6, 0x61),
    (7, 0x62),
    (8, 0x64),
    (9, 0x65),
    (10, 0x6D),
    (11, 0x67),
    (12, 0x6F),
];

pub fn mac_function(n: u8) -> Option<u16> {
    MAC_FUNCTION
        .iter()
        .find(|(num, _)| *num == n)
        .map(|(_, code)| *code)
}

pub fn linux_function(n: u8) -> Option<u16> {
    Some(match n {
        1..=10 => 58 + n as u16,
        11 => 87,
        12 => 88,
        _ => return None,
    })
}

/// Key id for a combo key, resolved through the US layout.
pub fn id_for_char(en: &easy_lang_switch_core::Layout, ch: char) -> Option<&'static str> {
    let hit = en.key_for(ch)?;
    from_id(hit.key).map(|key| key.id)
}

pub fn combo_id(en: &easy_lang_switch_core::Layout, key: &ComboKey) -> Option<&'static str> {
    match key {
        ComboKey::Char(ch) => id_for_char(en, *ch),
        ComboKey::Function(_) | ComboKey::Named(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_has_unique_codes() {
        for (i, a) in KEYS.iter().enumerate() {
            for b in &KEYS[i + 1..] {
                assert_ne!(a.mac, b.mac, "{} vs {}", a.id, b.id);
                assert_ne!(a.linux, b.linux, "{} vs {}", a.id, b.id);
                assert_ne!(a.id, b.id);
            }
        }
    }

    #[test]
    fn layout_ids_match_table() {
        let set = easy_lang_switch_core::LayoutSet::builtin();
        let en = set.get("en").unwrap();
        for (id, _) in en.keys() {
            assert!(from_id(id).is_some(), "no physical key for layout id {id}");
        }
        for key in KEYS {
            assert!(en.char_for(key.id, false).is_some(), "{} not in en", key.id);
        }
    }
}
