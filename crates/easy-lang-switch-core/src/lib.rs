//! Platform-independent core of the app: keyboard layout tables, text
//! conversion, word boundaries and configuration.

pub mod combo;
pub mod config;
pub mod convert;
pub mod layout;
pub mod word;

pub use combo::{Combo, ComboKey, Modifiers, NamedKey};
pub use config::Config;
pub use convert::{convert, Conversion};
pub use layout::{Layout, LayoutSet};
pub use word::{is_exception, split_trailing_word};
