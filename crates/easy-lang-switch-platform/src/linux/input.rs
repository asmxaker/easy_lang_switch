//! Synthetic input through a uinput virtual keyboard.

use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context, Result};
use uinput::event::keyboard::{Key, Keyboard};

const KEY_DELAY: Duration = Duration::from_millis(6);

pub struct VirtualKeyboard {
    device: uinput::Device,
}

impl VirtualKeyboard {
    pub fn new() -> Result<Self> {
        let device = uinput::default()
            .context("cannot open /dev/uinput")?
            .name("easy_lang_switch virtual keyboard")?
            .event(Keyboard::All)?
            .create()
            .context(
                "cannot create a virtual keyboard: add the udev rule and join the `input` group \
                 (`easy_lang_switch install` prints the commands)",
            )?;
        Ok(Self { device })
    }

    fn send(&mut self, key: Key, down: bool) -> Result<()> {
        let event = Keyboard::Key(key);
        if down {
            self.device.press(&event)?;
        } else {
            self.device.release(&event)?;
        }
        // Without SYN_REPORT libinput buffers the event until the next one.
        self.device.synchronize()?;
        Ok(())
    }

    pub fn chord(&mut self, modifiers: &[Key], key: Key) -> Result<()> {
        for modifier in modifiers {
            self.send(*modifier, true)?;
            sleep(KEY_DELAY);
        }
        self.send(key, true)?;
        sleep(Duration::from_millis(2));
        self.send(key, false)?;
        sleep(Duration::from_millis(2));
        for modifier in modifiers.iter().rev() {
            self.send(*modifier, false)?;
            sleep(KEY_DELAY);
        }
        Ok(())
    }

    /// Presses and releases `key` `times` times.
    pub fn repeat(&mut self, key: Key, times: usize) -> Result<()> {
        for _ in 0..times {
            self.send(key, true)?;
            sleep(Duration::from_millis(1));
            self.send(key, false)?;
            sleep(KEY_DELAY);
        }
        Ok(())
    }
}
