//! Global hotkey via evdev: every readable keyboard is watched in its own
//! thread. Events are not swallowed, so the key still reaches the application.

use std::sync::{Arc, Mutex};

use anyhow::{bail, Result};
use easy_lang_switch_core::Modifiers;
use evdev::{Device, EventType, KeyCode};

use crate::TriggerHandler;

const KEY_LEFTCTRL: u16 = 29;
const KEY_RIGHTCTRL: u16 = 97;
const KEY_LEFTALT: u16 = 56;
const KEY_RIGHTALT: u16 = 100;
const KEY_LEFTSHIFT: u16 = 42;
const KEY_RIGHTSHIFT: u16 = 54;
const KEY_LEFTMETA: u16 = 125;
const KEY_RIGHTMETA: u16 = 126;

pub fn keyboard_count() -> Result<usize> {
    let mut count = 0;
    for (_, device) in evdev::enumerate() {
        if is_keyboard(&device) {
            count += 1;
        }
    }
    Ok(count)
}

fn is_keyboard(device: &Device) -> bool {
    match device.supported_keys() {
        Some(keys) => keys.contains(KeyCode::KEY_A) && keys.contains(KeyCode::KEY_SPACE),
        None => false,
    }
}

pub fn listen(keycode: u16, expected: Modifiers, handler: TriggerHandler) -> Result<()> {
    let handler = Arc::new(Mutex::new(handler));
    let mut watched = 0usize;

    for (path, device) in evdev::enumerate() {
        if !is_keyboard(&device) {
            continue;
        }
        let name = device.name().unwrap_or("<unnamed>").to_string();
        if name.contains("easy_lang_switch") {
            continue;
        }
        tracing::info!(device = %path.display(), name = %name, "listening for the hotkey");
        let handler = Arc::clone(&handler);
        std::thread::Builder::new()
            .name("easy-lang-switch-hotkey".to_string())
            .spawn(move || monitor(device, keycode, expected, handler))?;
        watched += 1;
    }

    if watched == 0 {
        bail!(
            "no keyboard devices are readable: add the udev rule and join the `input` group \
             (`easy_lang_switch install` prints the commands)"
        );
    }

    loop {
        std::thread::park();
    }
}

fn monitor(
    mut device: Device,
    keycode: u16,
    expected: Modifiers,
    handler: Arc<Mutex<TriggerHandler>>,
) {
    let mut mods = Modifiers::default();
    let mut trigger_down = false;
    let mut pending = false;
    loop {
        let events = match device.fetch_events() {
            Ok(events) => events,
            Err(err) => {
                tracing::warn!("input device stopped: {err}");
                return;
            }
        };
        for event in events {
            if event.event_type() != EventType::KEY {
                continue;
            }
            let value = event.value();
            if value == 2 {
                continue; // autorepeat
            }
            let pressed = value == 1;
            let code = event.code();
            if code == keycode {
                trigger_down = pressed;
            }
            match code {
                KEY_LEFTCTRL | KEY_RIGHTCTRL => mods.ctrl = pressed,
                KEY_LEFTALT | KEY_RIGHTALT => mods.alt = pressed,
                KEY_LEFTSHIFT | KEY_RIGHTSHIFT => mods.shift = pressed,
                KEY_LEFTMETA | KEY_RIGHTMETA => mods.meta = pressed,
                _ => {}
            }
            if code == keycode && pressed && mods == expected {
                pending = true;
            }
            // Wait until the hotkey and all modifiers are released before
            // calling the handler: synthetic events (uinput Ctrl+C / Ctrl+V)
            // sent while the user still holds Ctrl+Alt would reach the app as
            // Ctrl+Alt+C / Ctrl+Alt+V and do nothing.
            if pending && !trigger_down && mods == Modifiers::default() {
                pending = false;
                // Let the app process the modifier release events first.
                std::thread::sleep(std::time::Duration::from_millis(40));
                if let Ok(mut handler) = handler.lock() {
                    handler();
                }
            }
        }
    }
}
