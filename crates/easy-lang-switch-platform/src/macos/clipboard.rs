//! Clipboard access used for the paste fallback.

use anyhow::{anyhow, Result};
use arboard::Clipboard;

fn open() -> Result<Clipboard> {
    Clipboard::new().map_err(|err| anyhow!("cannot open the pasteboard: {err}"))
}

pub fn get() -> Result<Option<String>> {
    let mut clipboard = open()?;
    Ok(clipboard.get_text().ok())
}

pub fn set(text: &str) -> Result<()> {
    let mut clipboard = open()?;
    clipboard
        .set_text(text)
        .map_err(|err| anyhow!("cannot write the pasteboard: {err}"))
}

/// Replaces the clipboard with `text`, runs `action`, then restores the
/// previous content (unless someone else has overwritten it meanwhile).
pub fn with_text<T>(text: &str, restore: bool, action: impl FnOnce() -> Result<T>) -> Result<T> {
    let saved = get().ok().flatten();
    set(text)?;
    let result = action();
    if restore {
        if let Some(saved) = saved {
            if get().ok().flatten().as_deref() == Some(text) {
                let _ = set(&saved);
            }
        }
    }
    result
}
