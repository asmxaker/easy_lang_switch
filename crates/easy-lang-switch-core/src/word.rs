/// Characters that count as part of a word for conversion purposes.
///
/// Digits and underscore are included so that `ghbdtn2` is converted as a
/// whole; both layouts produce them identically, so they are harmless.
pub fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Splits `text` into (everything before the trailing word, trailing word).
///
/// The scan stops at the first non-word character or after `max_chars`.
pub fn split_trailing_word(text: &str, max_chars: usize) -> (&str, &str) {
    let mut start = text.len();
    for (count, (idx, ch)) in text.char_indices().rev().enumerate() {
        if count >= max_chars || !is_word_char(ch) {
            break;
        }
        start = idx;
    }
    text.split_at(start)
}

/// True when `word` is listed in the user's exceptions, case-insensitively.
pub fn is_exception(word: &str, exceptions: &[String]) -> bool {
    let word = word.to_lowercase();
    exceptions
        .iter()
        .any(|exception| exception.to_lowercase() == word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_last_word() {
        assert_eq!(
            split_trailing_word("hello ghbdtn", 64),
            ("hello ", "ghbdtn")
        );
        assert_eq!(split_trailing_word("ghbdtn", 64), ("", "ghbdtn"));
        assert_eq!(split_trailing_word("ghbdtn ", 64), ("ghbdtn ", ""));
    }

    #[test]
    fn stops_at_punctuation() {
        assert_eq!(split_trailing_word("hi, ghbdtn.", 64), ("hi, ghbdtn.", ""));
        assert_eq!(
            split_trailing_word("ghbdtn, world", 64),
            ("ghbdtn, ", "world")
        );
    }

    #[test]
    fn respects_limit() {
        assert_eq!(split_trailing_word("abcdef", 3), ("abc", "def"));
    }

    #[test]
    fn handles_cyrillic() {
        assert_eq!(split_trailing_word("привет мир", 64), ("привет ", "мир"));
    }

    #[test]
    fn exceptions_are_case_insensitive() {
        let list = vec!["npm".to_string(), "Git".to_string()];
        assert!(is_exception("NPM", &list));
        assert!(is_exception("git", &list));
        assert!(!is_exception("ghbdtn", &list));
    }

    #[test]
    fn exceptions_handle_non_ascii_case() {
        let list = vec!["Привет".to_string()];
        assert!(is_exception("привет", &list));
        assert!(is_exception("ПРИВЕТ", &list));
        assert!(!is_exception("приветик", &list));
    }
}
