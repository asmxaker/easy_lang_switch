//! System keyboard layout on Linux: detection via xkb-switch / gsettings /
//! setxkbmap, switching via xkb-switch (X11) or the GNOME shortcut.

use std::process::Command;

use anyhow::{bail, Result};

fn map_xkb(code: &str) -> Option<String> {
    let code = code.trim().to_ascii_lowercase();
    match code.as_str() {
        "us" | "gb" | "en" => Some("en".to_string()),
        "ru" => Some("ru".to_string()),
        _ => None,
    }
}

fn xkb_code(id: &str) -> &'static str {
    match id {
        "en" => "us",
        _ => "ru",
    }
}

pub fn active() -> Option<String> {
    if let Some(id) = xkb_switch_current() {
        return Some(id);
    }
    if let Some(id) = gnome_current() {
        return Some(id);
    }
    setxkbmap_first()
}

fn xkb_switch_current() -> Option<String> {
    let output = Command::new("xkb-switch").arg("-p").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let code = String::from_utf8_lossy(&output.stdout);
    map_xkb(&code)
}

fn gnome_current() -> Option<String> {
    let output = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.input-sources", "mru-sources"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_mru(&String::from_utf8_lossy(&output.stdout))
}

/// Reads the most recently used xkb layout from a GVariant such as
/// `[('xkb', 'us'), ('xkb', 'ru')]`.
fn parse_mru(text: &str) -> Option<String> {
    let start = text.find("('xkb', '")? + "('xkb', '".len();
    let rest = &text[start..];
    let end = rest.find('\'')?;
    map_xkb(&rest[..end])
}

fn setxkbmap_first() -> Option<String> {
    let output = Command::new("setxkbmap").arg("-query").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        if let Some(layouts) = line.strip_prefix("layout:") {
            let first = layouts.trim().split(',').next()?;
            return map_xkb(first);
        }
    }
    None
}

pub fn is_gnome() -> bool {
    let mut desktop = String::new();
    for var in [
        "XDG_CURRENT_DESKTOP",
        "XDG_SESSION_DESKTOP",
        "DESKTOP_SESSION",
    ] {
        if let Ok(value) = std::env::var(var) {
            desktop.push_str(&value.to_ascii_lowercase());
            desktop.push(':');
        }
    }
    if desktop.contains("gnome") || desktop.contains("ubuntu") {
        return true;
    }
    // Started without desktop environment variables (e.g. from systemd):
    // gsettings with GNOME's input-sources schema is a good indicator.
    gnome_current().is_some()
}

pub fn select(target: &str) -> Result<()> {
    let code = xkb_code(target);
    let status = Command::new("xkb-switch").arg("-s").arg(code).status();
    if let Ok(status) = status {
        if status.success() {
            return Ok(());
        }
    }
    if is_gnome() {
        bail!("xkb-switch is not available; falling back to the GNOME layout shortcut")
    }
    bail!(
        "cannot switch the layout automatically: install xkb-switch or set \
         `switch_after = false` in the config"
    )
}

#[cfg(test)]
mod tests {
    use super::{map_xkb, parse_mru, xkb_code};

    #[test]
    fn maps_xkb_codes() {
        assert_eq!(map_xkb("us\n").as_deref(), Some("en"));
        assert_eq!(map_xkb("RU").as_deref(), Some("ru"));
        assert_eq!(map_xkb("de"), None);
        assert_eq!(xkb_code("en"), "us");
        assert_eq!(xkb_code("ru"), "ru");
        assert_eq!(xkb_code("ru-mac"), "ru");
    }

    #[test]
    fn reads_gnome_mru_sources() {
        let text = "[('xkb', 'us'), ('xkb', 'ru')]";
        assert_eq!(parse_mru(text).as_deref(), Some("en"));
        let text = "[('xkb', 'ru'), ('xkb', 'us')]";
        assert_eq!(parse_mru(text).as_deref(), Some("ru"));
        assert_eq!(parse_mru("[]"), None);
        assert_eq!(parse_mru("[('ibus', 'mozc-jp')]"), None);
    }
}
