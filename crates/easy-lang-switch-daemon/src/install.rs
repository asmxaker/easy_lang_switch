//! Login service installation: LaunchAgent on macOS, systemd user unit on Linux.
//!
//! `install` writes the service and starts it now; `set_autostart` only registers
//! it for the next login, so the tray can toggle it without spawning a second
//! daemon (the old one keeps running until quit).

use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::i18n::t;

#[cfg(target_os = "macos")]
const LABEL: &str = "dev.easylangswitch.agent";

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn exe() -> Result<PathBuf> {
    std::env::current_exe().context("cannot locate the easy_lang_switch binary")
}

#[cfg(target_os = "macos")]
fn plist() -> PathBuf {
    home()
        .join("Library")
        .join("LaunchAgents")
        .join(format!("{LABEL}.plist"))
}

#[cfg(target_os = "macos")]
fn log() -> PathBuf {
    home()
        .join("Library")
        .join("Logs")
        .join("easy_lang_switch.log")
}

#[cfg(target_os = "macos")]
fn write_plist() -> Result<PathBuf> {
    let plist = plist();
    let log = log();
    let exe = exe()?;
    if let Some(parent) = plist.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if let Some(parent) = log.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let body = include_str!("../../../assets/launchd/dev.easylangswitch.agent.plist")
        .replace("@EXE@", &exe.display().to_string())
        .replace("@LOG@", &log.display().to_string());
    std::fs::write(&plist, body).with_context(|| format!("writing {}", plist.display()))?;
    Ok(plist)
}

#[cfg(target_os = "macos")]
pub fn autostart_enabled() -> bool {
    plist().exists()
}

/// Registers (or unregisters) the agent for the next login without starting it.
#[allow(dead_code)] // used by the tray; `install`/`uninstall` have their own paths
#[cfg(target_os = "macos")]
pub fn set_autostart(enabled: bool) -> Result<()> {
    if enabled {
        let plist = write_plist()?;
        println!(
            "{} {} ({})",
            t("зарегистрирован", "registered"),
            plist.display(),
            t("запустится при следующем входе", "starts at next login")
        );
    } else {
        let plist = plist();
        match std::fs::remove_file(&plist) {
            Ok(()) => println!("{} {}", t("удалён", "removed"), plist.display()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(err).with_context(|| format!("removing {}", plist.display())),
        }
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn install() -> Result<()> {
    let plist = write_plist()?;
    let exe = exe()?;
    let domain = format!("gui/{}", uid()?);
    let _ = std::process::Command::new("launchctl")
        .args(["bootout", &domain, plist.to_str().unwrap_or_default()])
        .status();
    let status = std::process::Command::new("launchctl")
        .args(["bootstrap", &domain, plist.to_str().unwrap_or_default()])
        .status()
        .context("running launchctl bootstrap")?;
    anyhow::ensure!(status.success(), "launchctl bootstrap failed");

    println!(
        "{} LaunchAgent {}",
        t("установлен", "installed"),
        plist.display()
    );
    println!("{}: {}", t("бинарь", "binary"), exe.display());
    // Accessibility trust is bound to the binary path/signature.
    if !exe.starts_with("/usr/local/bin") && !exe.starts_with("/opt/homebrew/bin") {
        println!(
            "{}: {}",
            t("примечание", "note"),
            t(
                "агент запускает именно этот путь; выдайте разрешение на управление \
                 компьютером этому бинарю (или установите easy_lang_switch в /usr/local/bin)",
                "the agent runs this exact path; grant Accessibility to that binary \
                 (or reinstall easy_lang_switch into /usr/local/bin)"
            )
        );
    }
    println!("{}: {}", t("лог", "logs"), log().display());
    println!(
        "{}",
        t(
            "иконка появится в строке меню; хоткей читается из конфига",
            "the tray icon appears in the menu bar; the hotkey is read from the config"
        )
    );
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn uninstall() -> Result<()> {
    let plist = plist();
    let domain = format!("gui/{}", uid()?);
    let _ = std::process::Command::new("launchctl")
        .args(["bootout", &domain, plist.to_str().unwrap_or_default()])
        .status();
    match std::fs::remove_file(&plist) {
        Ok(()) => println!("{} {}", t("удалён", "removed"), plist.display()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(err).with_context(|| format!("removing {}", plist.display())),
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn uid() -> Result<String> {
    let out = std::process::Command::new("id").arg("-u").output()?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn autostart_writes_and_removes_the_agent() {
        let dir = std::env::temp_dir().join(format!(
            "easy_lang_switch-install-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let old_home = std::env::var_os("HOME");
        std::env::set_var("HOME", &dir);

        assert!(!autostart_enabled());
        set_autostart(true).unwrap();
        assert!(autostart_enabled());
        let body = std::fs::read_to_string(plist()).unwrap();
        assert!(body.contains("dev.easylangswitch.agent"));
        assert!(body.contains("<key>RunAtLoad</key>"));
        assert!(body.contains("ProgramArguments"));

        set_autostart(false).unwrap();
        assert!(!autostart_enabled());
        // Removing twice is fine.
        set_autostart(false).unwrap();

        match old_home {
            Some(value) => std::env::set_var("HOME", value),
            None => std::env::remove_var("HOME"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(target_os = "linux")]
fn unit() -> PathBuf {
    home()
        .join(".config")
        .join("systemd")
        .join("user")
        .join("easy_lang_switch.service")
}

#[cfg(target_os = "linux")]
fn write_unit() -> Result<PathBuf> {
    let unit = unit();
    let exe = exe()?;
    if let Some(parent) = unit.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let body = include_str!("../../../assets/systemd/easy_lang_switch.service")
        .replace("@EXE@", &exe.display().to_string());
    std::fs::write(&unit, body).with_context(|| format!("writing {}", unit.display()))?;
    Ok(unit)
}

#[cfg(target_os = "linux")]
fn systemctl(args: &[&str]) -> Result<()> {
    let status = std::process::Command::new("systemctl")
        .args(["--user"])
        .args(args)
        .status()
        .context("running systemctl --user")?;
    anyhow::ensure!(status.success(), "systemctl --user {args:?} failed");
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn autostart_enabled() -> bool {
    unit().exists()
}

/// Enables the unit for the next login without starting it now.
#[allow(dead_code)] // used by the tray; `install`/`uninstall` have their own paths
#[cfg(target_os = "linux")]
pub fn set_autostart(enabled: bool) -> Result<()> {
    if enabled {
        let unit = write_unit()?;
        let _ = systemctl(&["daemon-reload"]);
        systemctl(&["enable", "easy_lang_switch.service"])?;
        println!(
            "{} {} ({})",
            t("включён", "enabled"),
            unit.display(),
            t("запустится при следующем входе", "starts at next login")
        );
    } else {
        let unit = unit();
        let _ = systemctl(&["disable", "easy_lang_switch.service"]);
        match std::fs::remove_file(&unit) {
            Ok(()) => println!("{} {}", t("удалён", "removed"), unit.display()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(err).with_context(|| format!("removing {}", unit.display())),
        }
        let _ = systemctl(&["daemon-reload"]);
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn install() -> Result<()> {
    let unit = write_unit()?;
    let exe = exe()?;
    let _ = systemctl(&["daemon-reload"]);
    // enable --now starts a second instance if one is already running; the
    // instance lock makes that one exit immediately.
    systemctl(&["enable", "--now", "easy_lang_switch.service"])?;

    println!(
        "{} systemd user {} {}",
        t("установлен", "installed"),
        t("юнит", "unit"),
        unit.display()
    );
    println!("{}: {}", t("бинарь", "binary"), exe.display());

    let rule = home()
        .join(".config")
        .join("easy_lang_switch")
        .join("99-easy_lang_switch.rules");
    if std::fs::create_dir_all(rule.parent().unwrap_or(&home())).is_ok() {
        std::fs::write(
            &rule,
            include_str!("../../../assets/udev/99-easy_lang_switch.rules"),
        )?;
    }
    println!(
        "{}",
        t(
            "чтобы выдать доступ к устройствам ввода, выполните один раз:",
            "to grant input access (needed for hooks) run once:"
        )
    );
    println!(
        "  sudo install -m 0644 {} /etc/udev/rules.d/99-easy_lang_switch.rules",
        rule.display()
    );
    println!("  sudo udevadm control --reload-rules && sudo udevadm trigger");
    println!(
        "  sudo usermod -aG input $USER   # {}",
        t("затем перелогиньтесь", "then log out and back in")
    );
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn uninstall() -> Result<()> {
    let unit = unit();
    let _ = systemctl(&["disable", "--now", "easy_lang_switch.service"]);
    match std::fs::remove_file(&unit) {
        Ok(()) => println!("{} {}", t("удалён", "removed"), unit.display()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(err).with_context(|| format!("removing {}", unit.display())),
    }
    let _ = systemctl(&["daemon-reload"]);
    Ok(())
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn autostart_enabled() -> bool {
    false
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn set_autostart(_enabled: bool) -> Result<()> {
    anyhow::bail!("autostart is only implemented for macOS and Linux")
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn install() -> Result<()> {
    anyhow::bail!("login service installation is only implemented for macOS and Linux")
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn uninstall() -> Result<()> {
    anyhow::bail!("login service installation is only implemented for macOS and Linux")
}
