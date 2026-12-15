//! Clipboard on Linux: Wayland (wl-clipboard-rs) with an X11/XWayland fallback
//! through arboard.

use std::io::Read;

use anyhow::{anyhow, Result};
use wl_clipboard_rs::paste::{get_contents, ClipboardType, MimeType, Seat};

fn on_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
}

pub fn get() -> Result<Option<String>> {
    if on_wayland() {
        match wayland_get() {
            Ok(text) => return Ok(text),
            Err(err) => tracing::debug!("wayland clipboard read failed: {err:#}"),
        }
    }
    x11_get()
}

pub fn set(text: &str) -> Result<()> {
    if on_wayland() {
        match wayland_set(text) {
            Ok(()) => return Ok(()),
            Err(err) => tracing::debug!("wayland clipboard write failed: {err:#}"),
        }
    }
    x11_set(text)
}

fn wayland_get() -> Result<Option<String>> {
    let (mut pipe, _mime) = get_contents(ClipboardType::Regular, Seat::Unspecified, MimeType::Text)
        .map_err(|err| anyhow!("{err}"))?;
    let mut text = String::new();
    pipe.read_to_string(&mut text)?;
    Ok(Some(text))
}

fn wayland_set(text: &str) -> Result<()> {
    let source = wl_clipboard_rs::copy::Source::Bytes(text.as_bytes().to_vec().into_boxed_slice());
    wl_clipboard_rs::copy::copy(
        wl_clipboard_rs::copy::Options::new(),
        source,
        wl_clipboard_rs::copy::MimeType::Text,
    )
    .map_err(|err| anyhow!("{err}"))?;
    Ok(())
}

fn x11_get() -> Result<Option<String>> {
    let mut clipboard = arboard::Clipboard::new().map_err(|err| anyhow!("{err}"))?;
    Ok(clipboard.get_text().ok())
}

fn x11_set(text: &str) -> Result<()> {
    let mut clipboard = arboard::Clipboard::new().map_err(|err| anyhow!("{err}"))?;
    clipboard
        .set_text(text)
        .map_err(|err| anyhow!("cannot write the clipboard: {err}"))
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
