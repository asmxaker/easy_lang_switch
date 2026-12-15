//! OS integration: global hotkey, reading the text around the caret, replacing
//! it, and switching the system keyboard layout.

use anyhow::Result;

use punto_core::Combo;

pub mod keys;
pub mod stub;

#[cfg(target_os = "macos")]
pub mod macos;

#[cfg(target_os = "linux")]
pub mod linux;

/// Text found in the focused application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Capture {
    /// The user has a selection; converting it replaces the selection.
    Selection(String),
    /// No selection: up to N characters immediately before the caret.
    Prefix(String),
}

impl Capture {
    pub fn text(&self) -> &str {
        match self {
            Self::Selection(text) | Self::Prefix(text) => text,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.text().is_empty()
    }
}

/// One line of `doctor` output.
#[derive(Debug, Clone)]
pub struct Check {
    pub name: &'static str,
    pub ok: bool,
    pub detail: String,
}

impl Check {
    pub fn ok(name: &'static str, detail: impl Into<String>) -> Self {
        Self {
            name,
            ok: true,
            detail: detail.into(),
        }
    }

    pub fn fail(name: &'static str, detail: impl Into<String>) -> Self {
        Self {
            name,
            ok: false,
            detail: detail.into(),
        }
    }
}

pub type TriggerHandler = Box<dyn FnMut() + Send>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub restore_clipboard: bool,
    pub paste_only: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            restore_clipboard: true,
            paste_only: false,
        }
    }
}

pub trait Platform: Send + Sync {
    fn name(&self) -> &'static str;

    /// Applies behavior options from the config before running.
    fn configure(&self, _options: Options) {}

    /// Asks the OS to register this binary in its permission UI (best effort).
    fn request_permissions(&self) {}

    /// Reads the current selection or the text before the caret.
    fn capture(&self, max_chars: usize) -> Result<Capture>;

    fn replace_selection(&self, text: &str) -> Result<()>;

    /// Replaces `chars` characters immediately before the caret.
    fn replace_prefix(&self, chars: usize, text: &str) -> Result<()>;

    /// Layout id known to the platform, if any (`en`, `ru`, `ru-mac`, ...).
    fn active_layout(&self) -> Option<String>;

    /// Best-effort switch of the system layout.
    fn select_layout(&self, id: &str) -> Result<()>;

    /// Blocks and calls `handler` every time the combo is pressed.
    fn run_hotkey(&self, combo: &Combo, handler: TriggerHandler) -> Result<()>;

    /// Human-readable notice when a permission needed to listen for the hotkey
    /// or inject text is missing; `None` when everything is granted.
    fn permission_notice(&self) -> Option<String> {
        None
    }

    fn checks(&self) -> Vec<Check> {
        Vec::new()
    }
}

/// Builds the platform implementation for the current OS.
pub fn create() -> Result<Box<dyn Platform>> {
    #[cfg(target_os = "macos")]
    {
        Ok(Box::new(macos::MacPlatform::new()?))
    }
    #[cfg(target_os = "linux")]
    {
        Ok(Box::new(linux::LinuxPlatform::new()?))
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        anyhow::bail!("unsupported platform: only macOS and Linux are implemented")
    }
}
