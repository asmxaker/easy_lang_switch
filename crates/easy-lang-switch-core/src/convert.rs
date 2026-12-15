use crate::layout::Layout;

/// Result of converting a fragment from one layout to another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversion {
    pub text: String,
    /// True when at least one character was actually remapped.
    pub changed: bool,
    /// Characters remapped through a physical key.
    pub mapped: usize,
    /// Characters that have no key in the source layout (kept as is).
    pub unmapped: usize,
}

/// Re-maps every character of `text` through its physical key: the character
/// is looked up in `from`, then the same key is read in `to`.
///
/// Characters that the source layout cannot produce (digits are fine, but e.g.
/// emoji or Cyrillic typed while the pair is en/ru) are left untouched.
pub fn convert(text: &str, from: &Layout, to: &Layout) -> Conversion {
    let mut out = String::with_capacity(text.len());
    let mut mapped = 0;
    let mut unmapped = 0;
    for ch in text.chars() {
        match from.key_for(ch) {
            Some(hit) => match to.char_for(hit.key, hit.shift) {
                Some(converted) => {
                    out.push(converted);
                    mapped += 1;
                }
                None => {
                    out.push(ch);
                    unmapped += 1;
                }
            },
            None => {
                out.push(ch);
                unmapped += 1;
            }
        }
    }
    let changed = out != text;
    Conversion {
        text: out,
        changed,
        mapped,
        unmapped,
    }
}

/// Converts in both directions; returns the direction that produced a change.
pub fn convert_any(text: &str, a: &Layout, b: &Layout) -> Option<Conversion> {
    let forward = convert(text, a, b);
    if forward.changed {
        return Some(forward);
    }
    let backward = convert(text, b, a);
    if backward.changed {
        return Some(backward);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::LayoutSet;

    fn pair() -> (Layout, Layout) {
        let set = LayoutSet::builtin();
        (
            set.get("en").unwrap().clone(),
            set.get("ru").unwrap().clone(),
        )
    }

    #[test]
    fn converts_latin_to_cyrillic() {
        let (en, ru) = pair();
        assert_eq!(convert("ghbdtn", &en, &ru).text, "привет");
    }

    #[test]
    fn converts_cyrillic_to_latin() {
        let (en, ru) = pair();
        assert_eq!(convert("привет", &ru, &en).text, "ghbdtn");
    }

    #[test]
    fn keeps_case() {
        let (en, ru) = pair();
        assert_eq!(convert("Ghbdtn", &en, &ru).text, "Привет");
        assert_eq!(convert("ПРИВЕТ", &ru, &en).text, "GHBDTN");
    }

    #[test]
    fn converts_punctuation_through_keycodes() {
        let (en, ru) = pair();
        assert_eq!(convert(";", &en, &ru).text, "ж");
        assert_eq!(convert(":", &en, &ru).text, "Ж");
        assert_eq!(convert("?", &en, &ru).text, ",");
        assert_eq!(convert(",", &ru, &en).text, "?");
    }

    #[test]
    fn leaves_unmapped_chars_alone() {
        let (en, ru) = pair();
        let result = convert("ghbdtn 42!", &en, &ru);
        assert_eq!(result.text, "привет 42!");
        assert_eq!(result.unmapped, 1); // space
        assert!(result.changed);
    }

    #[test]
    fn noop_is_reported() {
        let (en, ru) = pair();
        let result = convert("", &en, &ru);
        assert!(!result.changed);
        assert_eq!(result.mapped, 0);
    }

    #[test]
    fn conversion_is_reversible() {
        let (en, ru) = pair();
        for word in ["ghbdtn", "Rf[f;t", "ntrcn", "Hello, World!"] {
            let there = convert(word, &en, &ru).text;
            let back = convert(&there, &ru, &en).text;
            assert_eq!(back, word, "{word} -> {there}");
        }
    }

    #[test]
    fn macos_digits_differ_from_pc() {
        let set = LayoutSet::builtin();
        let en = set.get("en").unwrap();
        let ru_pc = set.get("ru").unwrap();
        let ru_mac = set.get("ru-mac").unwrap();
        assert_eq!(convert("^", en, ru_pc).text, ":");
        assert_eq!(convert("^", en, ru_mac).text, ",");
        assert_eq!(convert("\\", en, ru_mac).text, "ё");
    }
}
