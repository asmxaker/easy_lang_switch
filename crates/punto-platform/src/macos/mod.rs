//! macOS integration: Accessibility for reading/replacing text, CGEvent for
//! synthetic keys and the hotkey tap, TextInputSources for layout switching.

mod ax;
mod clipboard;
mod events;
mod layout;

use std::sync::Mutex;
use std::thread::sleep;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Context, Result};
use punto_core::{Combo, Layout, LayoutSet};

use crate::{Capture, Check, Options, Platform, TriggerHandler};

use clipboard as clip;

pub struct MacPlatform {
    en: Layout,
    options: Mutex<Options>,
}

impl MacPlatform {
    pub fn new() -> Result<Self> {
        if !ax::is_trusted(false) {
            tracing::warn!(
                "permission is not granted yet; System Settings -> Privacy & Security -> \
                 Device Control and Data Access (Accessibility)"
            );
        }
        let en = LayoutSet::builtin()
            .get("en")
            .context("built-in en layout is missing")?
            .clone();
        Ok(Self {
            en,
            options: Mutex::new(Options::default()),
        })
    }

    fn restore_clipboard(&self) -> bool {
        self.options
            .lock()
            .map(|options| options.restore_clipboard)
            .unwrap_or(true)
    }

    fn force_paste(&self) -> bool {
        self.options
            .lock()
            .map(|options| options.paste_only)
            .unwrap_or(false)
    }

    fn paste_text(&self, text: &str) -> Result<()> {
        let restore = self.restore_clipboard();
        // With a fast AX capture the paste can fire while the user is still
        // holding the hotkey modifiers; give them a moment to let go.
        sleep(Duration::from_millis(120));
        clip::with_text(text, restore, || {
            events::paste()?;
            // Give the app time to read the pasteboard before restoring it.
            sleep(Duration::from_millis(250));
            Ok(())
        })
    }

    /// Copies the selection; if there is none, selects the previous word first.
    fn capture_via_clipboard(&self) -> Result<Capture> {
        let restore = self.restore_clipboard();
        let saved = clip::get().ok().flatten();
        let marker = format!(
            "punto-probe-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default()
        );

        clip::set(&marker)?;
        events::copy_selection()?;
        sleep(Duration::from_millis(200));
        let mut copied = clip::get()
            .ok()
            .flatten()
            .filter(|text| !text.is_empty() && text != &marker);

        if copied.is_none() {
            clip::set(&marker)?;
            events::select_previous_word()?;
            sleep(Duration::from_millis(40));
            events::copy_selection()?;
            sleep(Duration::from_millis(200));
            copied = clip::get()
                .ok()
                .flatten()
                .filter(|text| !text.is_empty() && text != &marker);
        }

        // Hand the user's clipboard back before the replacement step, which
        // saves and restores it around the paste.
        if restore {
            if let Some(saved) = saved {
                let current = clip::get().ok().flatten();
                let ours = current
                    .as_deref()
                    .is_some_and(|current| current == marker || copied.as_deref() == Some(current));
                if ours {
                    let _ = clip::set(&saved);
                }
            }
        }
        Ok(Capture::Selection(copied.unwrap_or_default()))
    }
}

impl Platform for MacPlatform {
    fn name(&self) -> &'static str {
        "macos"
    }

    fn configure(&self, options: Options) {
        if let Ok(mut slot) = self.options.lock() {
            *slot = options;
        }
    }

    fn request_permissions(&self) {
        if !ax::is_trusted(false) {
            let _ = ax::is_trusted(true);
        }
    }

    fn capture(&self, max_chars: usize) -> Result<Capture> {
        if let Some(element) = ax::focused_element() {
            if let Some(selection) = ax::selected_text(&element) {
                if !selection.is_empty() {
                    return Ok(Capture::Selection(selection));
                }
            }
            if let Some((text, caret)) = ax::value_and_caret(&element) {
                let prefix = prefix_utf16(&text, caret, max_chars);
                if !prefix.is_empty() {
                    return Ok(Capture::Prefix(prefix));
                }
            }
        }
        self.capture_via_clipboard()
    }

    fn replace_selection(&self, text: &str) -> Result<()> {
        // Paste over the selection. Setting AXSelectedText is silently ignored
        // by several apps (browsers, Electron, web views) even though AX
        // reports success, so it cannot be trusted as the replacement path.
        self.paste_text(text)
    }

    fn replace_prefix(&self, chars: usize, text: &str) -> Result<()> {
        if !self.force_paste() {
            if let Some(element) = ax::focused_element() {
                if ax::select_last_chars(&element, chars) {
                    // The word is selected and the app confirmed it, so pasting
                    // replaces it.
                    return self.paste_text(text);
                }
            }
        }
        // No usable AX text range: delete the word ourselves, then paste.
        if chars > 0 {
            events::backspace(chars)?;
            sleep(Duration::from_millis(30));
        }
        self.paste_text(text)
    }

    fn active_layout(&self) -> Option<String> {
        layout::current_layout()
    }

    fn select_layout(&self, id: &str) -> Result<()> {
        layout::select_layout(id)
    }

    fn run_hotkey(&self, combo: &Combo, handler: TriggerHandler) -> Result<()> {
        if !ax::is_trusted(false) {
            bail!(
                "permission is required: System Settings -> Privacy & Security -> \
                 Device Control and Data Access (Accessibility), enable punto"
            );
        }
        let keycode = events::keycode_for_combo(combo, &self.en)
            .ok_or_else(|| anyhow!("hotkey `{combo}` cannot be mapped to a macOS key"))?;
        events::listen(combo, keycode, handler)
    }

    fn permission_notice(&self) -> Option<String> {
        if ax::is_trusted(false) {
            None
        } else {
            Some("Нет разрешения на управление компьютером — открыть настройки…".to_string())
        }
    }

    fn checks(&self) -> Vec<Check> {
        let trusted = ax::is_trusted(false);
        let accessibility = if trusted {
            Check::ok("accessibility", "punto is allowed to control the computer")
        } else {
            Check::fail(
                "accessibility",
                "System Settings -> Privacy & Security -> Device Control and Data Access \
                 (Accessibility): enable punto",
            )
        };
        let clipboard = match clip::get() {
            Ok(Some(text)) if text.is_empty() => Check::ok("clipboard", "readable (empty)"),
            Ok(Some(_)) => Check::ok("clipboard", "readable"),
            Ok(None) => Check::ok("clipboard", "readable (no text)"),
            Err(err) => Check::fail("clipboard", format!("{err:#}")),
        };
        let layout = match layout::current_layout() {
            Some(id) => Check::ok("layout", format!("active input source is `{id}`")),
            None => Check::fail(
                "layout",
                "active input source is not an en/ru layout; set the pair in the config",
            ),
        };
        vec![accessibility, clipboard, layout]
    }
}

/// Runs the main run loop for at most `timeout`, servicing the main dispatch
/// queue.
///
/// Layout queries (TIS) made by the conversion worker are dispatched to the
/// main queue; when the daemon runs headless the main thread has to keep
/// pumping that queue.
pub fn service_main_queue(timeout: Duration) {
    use core_foundation::runloop::{kCFRunLoopDefaultMode, CFRunLoop};
    CFRunLoop::run_in_mode(unsafe { kCFRunLoopDefaultMode }, timeout, false);
}

/// Last `max_chars` characters before `caret`, where caret is in UTF-16 units.
fn prefix_utf16(text: &str, caret: usize, max_chars: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().take(caret).collect();
    let before = String::from_utf16_lossy(&units);
    let mut start = before.len();
    for (count, (index, _)) in before.char_indices().rev().enumerate() {
        if count >= max_chars {
            break;
        }
        start = index;
    }
    before[start..].to_string()
}

#[cfg(test)]
mod tests {
    use super::prefix_utf16;

    #[test]
    fn prefix_respects_max_chars() {
        assert_eq!(prefix_utf16("hello world", 11, 5), "world");
        assert_eq!(prefix_utf16("hello", 5, 64), "hello");
        assert_eq!(prefix_utf16("hello", 0, 64), "");
    }

    #[test]
    fn prefix_handles_cyrillic_and_emoji() {
        assert_eq!(prefix_utf16("привет", 6, 3), "вет");
        let text = "a🎉b";
        assert_eq!(prefix_utf16(text, 4, 2), "🎉b");
    }
}
