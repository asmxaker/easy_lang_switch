//! Synthetic keyboard events and the global hotkey tap.

use std::sync::Mutex;
use std::thread::sleep;
use std::time::Duration;

use anyhow::{anyhow, Result};
use core_foundation::runloop::CFRunLoop;
use core_graphics::event::{
    CGEvent, CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventType, CallbackResult, EventField, KeyCode,
};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};

use easy_lang_switch_core::Modifiers;

use crate::keys;
use crate::TriggerHandler;

/// Modifier bits we care about; caps lock and friends are masked out.
const MOD_MASK: u64 = CGEventFlags::CGEventFlagShift.bits()
    | CGEventFlags::CGEventFlagControl.bits()
    | CGEventFlags::CGEventFlagAlternate.bits()
    | CGEventFlags::CGEventFlagCommand.bits();

const EVENT_DELAY: Duration = Duration::from_millis(8);

pub fn flags_for(mods: &Modifiers) -> CGEventFlags {
    let mut flags = CGEventFlags::CGEventFlagNull;
    if mods.shift {
        flags |= CGEventFlags::CGEventFlagShift;
    }
    if mods.ctrl {
        flags |= CGEventFlags::CGEventFlagControl;
    }
    if mods.alt {
        flags |= CGEventFlags::CGEventFlagAlternate;
    }
    if mods.meta {
        flags |= CGEventFlags::CGEventFlagCommand;
    }
    flags
}

fn source() -> Result<CGEventSource> {
    CGEventSource::new(CGEventSourceStateID::CombinedSessionState)
        .map_err(|_| anyhow!("cannot create a CGEventSource"))
}

fn post(source: &CGEventSource, keycode: u16, down: bool, flags: CGEventFlags) -> Result<()> {
    let event = CGEvent::new_keyboard_event(source.clone(), keycode, down)
        .map_err(|_| anyhow!("cannot create a keyboard event"))?;
    event.set_flags(flags);
    event.post(CGEventTapLocation::HID);
    Ok(())
}

/// Posts a chord: modifier key presses, the key itself, then modifier releases.
pub fn send_chord(modifiers: &[u16], keycode: u16, flags: CGEventFlags) -> Result<()> {
    let source = source()?;
    let mut active = CGEventFlags::CGEventFlagNull;
    for code in modifiers {
        active |= modifier_flag(*code);
        post(&source, *code, true, active)?;
        sleep(EVENT_DELAY);
    }
    let flags = if flags.bits() == 0 { active } else { flags };
    post(&source, keycode, true, flags)?;
    sleep(Duration::from_millis(2));
    post(&source, keycode, false, flags)?;
    sleep(Duration::from_millis(2));
    for code in modifiers.iter().rev() {
        active.remove(modifier_flag(*code));
        post(&source, *code, false, active)?;
        sleep(EVENT_DELAY);
    }
    Ok(())
}

fn modifier_flag(code: u16) -> CGEventFlags {
    match code {
        KeyCode::COMMAND | KeyCode::RIGHT_COMMAND => CGEventFlags::CGEventFlagCommand,
        KeyCode::OPTION | KeyCode::RIGHT_OPTION => CGEventFlags::CGEventFlagAlternate,
        KeyCode::CONTROL | KeyCode::RIGHT_CONTROL => CGEventFlags::CGEventFlagControl,
        KeyCode::SHIFT | KeyCode::RIGHT_SHIFT => CGEventFlags::CGEventFlagShift,
        _ => CGEventFlags::CGEventFlagNull,
    }
}

pub fn copy_selection() -> Result<()> {
    send_chord(
        &[KeyCode::COMMAND],
        KeyCode::ANSI_C,
        CGEventFlags::CGEventFlagCommand,
    )
}

pub fn paste() -> Result<()> {
    send_chord(
        &[KeyCode::COMMAND],
        KeyCode::ANSI_V,
        CGEventFlags::CGEventFlagCommand,
    )
}

pub fn select_previous_word() -> Result<()> {
    send_chord(
        &[KeyCode::OPTION, KeyCode::SHIFT],
        KeyCode::LEFT_ARROW,
        CGEventFlags::CGEventFlagAlternate | CGEventFlags::CGEventFlagShift,
    )
}

/// Deletes `times` characters before the caret.
pub fn backspace(times: usize) -> Result<()> {
    let source = source()?;
    for _ in 0..times {
        post(
            &source,
            KeyCode::DELETE,
            true,
            CGEventFlags::CGEventFlagNull,
        )?;
        post(
            &source,
            KeyCode::DELETE,
            false,
            CGEventFlags::CGEventFlagNull,
        )?;
        sleep(Duration::from_millis(1));
    }
    Ok(())
}

/// Resolves the keycode for a combo key through the US layout.
pub fn keycode_for_combo(
    combo: &easy_lang_switch_core::Combo,
    en: &easy_lang_switch_core::Layout,
) -> Option<u16> {
    match &combo.key {
        easy_lang_switch_core::ComboKey::Char(ch) => {
            let id = keys::id_for_char(en, *ch)?;
            keys::from_id(id).map(|key| key.mac)
        }
        easy_lang_switch_core::ComboKey::Function(n) => keys::mac_function(*n),
        easy_lang_switch_core::ComboKey::Named(named) => keys::mac_named(*named),
    }
}

/// Installs a HID-level event tap and blocks in the run loop.
///
/// The matching key-down is swallowed, so the hotkey does not reach the
/// focused application.
pub fn listen(
    combo: &easy_lang_switch_core::Combo,
    keycode: u16,
    handler: TriggerHandler,
) -> Result<()> {
    let expected = flags_for(&combo.mods);
    let expected_bits = expected.bits() & MOD_MASK;
    let handler = Mutex::new(handler);

    let result = CGEventTap::with_enabled(
        CGEventTapLocation::HID,
        CGEventTapPlacement::HeadInsertEventTap,
        CGEventTapOptions::Default,
        vec![CGEventType::KeyDown],
        move |_proxy, event_type, event| {
            if !matches!(event_type, CGEventType::KeyDown) {
                return CallbackResult::Keep;
            }
            let code = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u16;
            if code != keycode {
                return CallbackResult::Keep;
            }
            let bits = event.get_flags().bits() & MOD_MASK;
            if bits != expected_bits {
                return CallbackResult::Keep;
            }
            // Holding the hotkey produces autorepeat key-downs; swallow them
            // without converting again.
            if event.get_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT) != 0 {
                return CallbackResult::Drop;
            }
            if let Ok(mut handler) = handler.lock() {
                handler();
            }
            CallbackResult::Drop
        },
        CFRunLoop::run_current,
    );

    result.map_err(|_| {
        anyhow!("cannot install the hotkey event tap: grant Accessibility permission to easy_lang_switch")
    })
}
