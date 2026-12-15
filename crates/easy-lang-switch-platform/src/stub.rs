//! No-op platform for tests and for building on unsupported OSes.

use anyhow::{bail, Result};

use easy_lang_switch_core::Combo;

use crate::{Capture, Check, Platform, TriggerHandler};

#[derive(Debug, Default)]
pub struct StubPlatform;

impl StubPlatform {
    pub fn new() -> Self {
        Self
    }
}

fn unsupported<T>() -> Result<T> {
    bail!("this build has no platform integration (stub platform)")
}

impl Platform for StubPlatform {
    fn name(&self) -> &'static str {
        "stub"
    }

    fn capture(&self, _max_chars: usize) -> Result<Capture> {
        unsupported()
    }

    fn replace_selection(&self, _text: &str) -> Result<()> {
        unsupported()
    }

    fn replace_prefix(&self, _chars: usize, _text: &str) -> Result<()> {
        unsupported()
    }

    fn active_layout(&self) -> Option<String> {
        None
    }

    fn select_layout(&self, _id: &str) -> Result<()> {
        unsupported()
    }

    fn run_hotkey(&self, _combo: &Combo, _handler: TriggerHandler) -> Result<()> {
        unsupported()
    }

    fn checks(&self) -> Vec<Check> {
        vec![Check::fail("platform", "stub platform: no OS integration")]
    }
}
