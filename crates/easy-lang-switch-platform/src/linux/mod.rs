//! Linux integration: evdev for the global hotkey, uinput for synthetic input,
//! the compositor clipboard, and layout switching via xkb-switch / GNOME.

mod clipboard;
mod hotkey;
mod input;
mod layout;

use std::sync::Mutex;
use std::thread::sleep;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};
use easy_lang_switch_core::{Combo, Layout, LayoutSet};
use uinput::event::keyboard::Key;

use crate::{Capture, Check, Options, Platform, TriggerHandler};

use clipboard as clip;
use input::VirtualKeyboard;

pub struct LinuxPlatform {
    en: Layout,
    options: Mutex<Options>,
    keyboard: Mutex<Option<VirtualKeyboard>>,
}

impl LinuxPlatform {
    pub fn new() -> Result<Self> {
        let en = LayoutSet::builtin()
            .get("en")
            .context("built-in en layout is missing")?
            .clone();
        Ok(Self {
            en,
            options: Mutex::new(Options::default()),
            keyboard: Mutex::new(None),
        })
    }

    fn restore_clipboard(&self) -> bool {
        self.options
            .lock()
            .map(|options| options.restore_clipboard)
            .unwrap_or(true)
    }

    fn with_keyboard<T>(
        &self,
        action: impl FnOnce(&mut VirtualKeyboard) -> Result<T>,
    ) -> Result<T> {
        let mut slot = self
            .keyboard
            .lock()
            .map_err(|_| anyhow::anyhow!("keyboard state is poisoned"))?;
        if slot.is_none() {
            *slot = Some(VirtualKeyboard::new()?);
        }
        action(slot.as_mut().expect("keyboard was just created"))
    }

    fn paste_text(&self, text: &str) -> Result<()> {
        let restore = self.restore_clipboard();
        clip::with_text(text, restore, || {
            self.with_keyboard(|keyboard| keyboard.chord(&[Key::LeftControl], Key::V))?;
            // Give the app time to read the clipboard before restoring it.
            sleep(Duration::from_millis(250));
            Ok(())
        })
    }

    /// Copies the current selection into the clipboard and returns it if the
    /// app actually put something new there.
    ///
    /// Ctrl+Insert is tried first (it is the traditional copy key in Qt/KDE and
    /// many terminals), then Ctrl+C (GNOME/GTK, browsers, Electron).
    fn copy_probe(&self, marker: &str) -> Option<String> {
        for (name, key) in [("Ctrl+Insert", Key::Insert), ("Ctrl+C", Key::C)] {
            if let Err(err) = clip::set(marker) {
                tracing::debug!("cannot write the clipboard probe: {err:#}");
                return None;
            }
            if let Err(err) =
                self.with_keyboard(|keyboard| keyboard.chord(&[Key::LeftControl], key))
            {
                tracing::debug!("{name} injection failed: {err:#}");
                return None;
            }
            sleep(Duration::from_millis(150));
            if let Some(copied) = read_not_marker(marker) {
                tracing::debug!(shortcut = name, "copied the selection");
                return Some(copied);
            }
        }
        None
    }

    fn capture_via_clipboard(&self) -> Result<Capture> {
        let restore = self.restore_clipboard();
        let saved = clip::get().ok().flatten();
        let marker = format!(
            "easy-lang-switch-probe-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default()
        );

        // Give the focused app a moment to settle after the hotkey release.
        sleep(Duration::from_millis(40));
        if let Some(copied) = self.copy_probe(&marker) {
            restore_after_copy(restore, saved.as_deref(), &marker, Some(&copied));
            return Ok(Capture::Selection(copied));
        }

        // Nothing was selected: select the previous word, copy it, then
        // collapse the selection so the caret sits after the word again.
        self.with_keyboard(|keyboard| {
            keyboard.chord(&[Key::LeftControl, Key::LeftShift], Key::Left)
        })?;
        sleep(Duration::from_millis(50));
        let copied = self.copy_probe(&marker);
        self.with_keyboard(|keyboard| keyboard.chord(&[], Key::Right))?;
        sleep(Duration::from_millis(30));
        restore_after_copy(restore, saved.as_deref(), &marker, copied.as_deref());

        // The clipboard holds the word (possibly with preceding whitespace),
        // so report it as a prefix and let the flow find the trailing word.
        Ok(Capture::Prefix(copied.unwrap_or_default()))
    }
}

/// Puts the user's clipboard back after a copy probe, unless another app has
/// written something in the meantime.
fn restore_after_copy(restore: bool, saved: Option<&str>, marker: &str, copied: Option<&str>) {
    if !restore {
        return;
    }
    let Some(saved) = saved else { return };
    let current = clip::get().ok().flatten();
    let ours = current
        .as_deref()
        .is_some_and(|current| current == marker || Some(current) == copied);
    if ours {
        let _ = clip::set(saved);
    }
}

fn read_not_marker(marker: &str) -> Option<String> {
    clip::get()
        .ok()
        .flatten()
        .filter(|text| !text.is_empty() && text != marker)
}

impl Platform for LinuxPlatform {
    fn name(&self) -> &'static str {
        "linux"
    }

    fn configure(&self, options: Options) {
        if let Ok(mut slot) = self.options.lock() {
            *slot = options;
        }
    }

    fn capture(&self, _max_chars: usize) -> Result<Capture> {
        self.capture_via_clipboard()
    }

    fn replace_selection(&self, text: &str) -> Result<()> {
        self.paste_text(text)
    }

    fn replace_prefix(&self, chars: usize, text: &str) -> Result<()> {
        // Remove exactly the word we converted, then paste the result. This
        // avoids selection semantics (trailing whitespace, selection extension)
        // differing between apps.
        if chars > 0 {
            self.with_keyboard(|keyboard| keyboard.repeat(Key::BackSpace, chars))?;
            sleep(Duration::from_millis(30));
        }
        self.paste_text(text)
    }

    fn active_layout(&self) -> Option<String> {
        layout::active()
    }

    fn select_layout(&self, id: &str) -> Result<()> {
        let result = layout::select(id);
        if result.is_ok() {
            return result;
        }
        if layout::is_gnome() {
            self.with_keyboard(|keyboard| keyboard.chord(&[Key::LeftMeta], Key::Space))?;
            sleep(Duration::from_millis(80));
            return Ok(());
        }
        result
    }

    fn run_hotkey(&self, combo: &Combo, handler: TriggerHandler) -> Result<()> {
        let keycode = match &combo.key {
            easy_lang_switch_core::ComboKey::Char(ch) => {
                let id = crate::keys::id_for_char(&self.en, *ch)
                    .ok_or_else(|| anyhow::anyhow!("hotkey `{combo}` is not a printable key"))?;
                crate::keys::from_id(id)
                    .map(|key| key.linux)
                    .ok_or_else(|| anyhow::anyhow!("no evdev code for `{id}`"))?
            }
            easy_lang_switch_core::ComboKey::Function(n) => crate::keys::linux_function(*n)
                .ok_or_else(|| anyhow::anyhow!("unsupported function key in `{combo}`"))?,
            easy_lang_switch_core::ComboKey::Named(named) => crate::keys::linux_named(*named)
                .ok_or_else(|| anyhow::anyhow!("unsupported key in `{combo}`"))?,
        };
        hotkey::listen(keycode, combo.mods, handler)
    }

    fn checks(&self) -> Vec<Check> {
        let keyboards = hotkey::keyboard_count();
        let input = match keyboards {
            Ok(0) => Check::fail(
                "input",
                "no keyboard devices readable; add the udev rule and join the `input` group",
            ),
            Ok(count) => Check::ok("input", format!("{count} keyboard device(s) readable")),
            Err(err) => Check::fail("input", format!("{err:#}")),
        };

        let uinput = match std::fs::OpenOptions::new().write(true).open("/dev/uinput") {
            Ok(_) => Check::ok("uinput", "/dev/uinput is writable"),
            Err(err) => Check::fail(
                "uinput",
                format!(
                    "/dev/uinput is not writable ({err}); run `easy_lang_switch install` for instructions"
                ),
            ),
        };

        let clipboard = match clip::get() {
            Ok(Some(text)) if text.is_empty() => Check::ok("clipboard", "readable (empty)"),
            Ok(Some(_)) => Check::ok("clipboard", "readable"),
            Ok(None) => Check::ok("clipboard", "readable (no text)"),
            Err(err) => Check::fail("clipboard", format!("{err:#}")),
        };

        let layout = match layout::active() {
            Some(id) => Check::ok("layout", format!("active layout is `{id}`")),
            None => Check::fail(
                "layout",
                "cannot detect the active layout; install xkb-switch or set switch_after = false",
            ),
        };

        vec![input, uinput, clipboard, layout]
    }
}

#[allow(dead_code)]
fn unsupported() -> Result<()> {
    bail!("not implemented")
}
