//! Optional tray icon: convert once, toggle start-at-login, open the config, quit.
//!
//! The tray is only a front-end: every action is a closure supplied by `flow`, so
//! this module does not know how conversion or autostart work.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
#[cfg(target_os = "macos")]
use std::time::Instant;

use anyhow::{Context, Result};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

const ICON_SIZE: u32 = 22;

/// How often the tray re-checks permissions and autostart.
const POLL_INTERVAL: Duration = Duration::from_secs(2);

const MENU_PERMISSIONS: &str = "permissions";
const MENU_CONVERT: &str = "convert";
const MENU_AUTOSTART: &str = "autostart";
const MENU_CONFIG: &str = "config";
const MENU_QUIT: &str = "quit";

/// Mutable state shown by the tray; refreshed periodically so that a permission
/// granted while the daemon is already running updates the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayStatus {
    /// Missing permission, e.g. Accessibility; shown as a clickable warning.
    pub notice: Option<String>,
    pub autostart: bool,
}

/// Static information shown in the tooltip.
pub struct TrayState {
    pub tooltip: String,
}

/// What the menu entries do. All closures may run on any thread.
#[derive(Clone)]
pub struct TrayActions {
    pub convert: Arc<dyn Fn() + Send + Sync>,
    /// Enables or disables start-at-login; returns whether it worked.
    pub set_autostart: Arc<dyn Fn(bool) -> bool + Send + Sync>,
    pub open_config: Arc<dyn Fn() + Send + Sync>,
    /// Opens the system permission settings (Accessibility on macOS).
    pub open_permissions: Arc<dyn Fn() + Send + Sync>,
    /// Returns the current notice and autostart state.
    pub status: Arc<dyn Fn() -> TrayStatus + Send + Sync>,
}

fn build(
    state: &TrayState,
    actions: &TrayActions,
    status: &TrayStatus,
    quit: Arc<dyn Fn() + Send + Sync>,
) -> Result<TrayIcon> {
    let menu = Menu::new();
    let convert = MenuItem::with_id(
        MENU_CONVERT,
        crate::i18n::t("Преобразовать слово", "Convert word"),
        true,
        None,
    );
    let autostart = CheckMenuItem::with_id(
        MENU_AUTOSTART,
        crate::i18n::t("Запускать при входе", "Start at login"),
        true,
        status.autostart,
        None,
    );
    let config = MenuItem::with_id(
        MENU_CONFIG,
        crate::i18n::t("Открыть конфиг…", "Open config…"),
        true,
        None,
    );
    let quit_item = MenuItem::with_id(MENU_QUIT, crate::i18n::t("Выход", "Quit"), true, None);

    if let Some(notice) = &status.notice {
        // Clickable: opens System Settings, so the warning is not a dead grey line.
        let permissions = MenuItem::with_id(MENU_PERMISSIONS, format!("⚠ {notice}"), true, None);
        menu.append(&permissions)?;
        menu.append(&PredefinedMenuItem::separator())?;
    }
    menu.append(&convert)?;
    menu.append(&autostart)?;
    menu.append(&config)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&quit_item)?;

    let actions = actions.clone();
    let autostart_state = Arc::new(AtomicBool::new(status.autostart));
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        match event.id().as_ref() {
            MENU_PERMISSIONS => (actions.open_permissions.as_ref())(),
            MENU_CONVERT => (actions.convert.as_ref())(),
            MENU_AUTOSTART => {
                let enabled = !autostart_state.fetch_xor(true, Ordering::SeqCst);
                if !(actions.set_autostart.as_ref())(enabled) {
                    tracing::warn!(enabled, "cannot change start-at-login");
                }
            }
            MENU_CONFIG => (actions.open_config.as_ref())(),
            MENU_QUIT => (quit.as_ref())(),
            _ => {}
        }
    })));

    let icon = Icon::from_rgba(icon_rgba(), ICON_SIZE, ICON_SIZE)
        .context("generating the tray icon failed")?;
    let tooltip = match &status.notice {
        Some(notice) => format!("{} — {notice}", state.tooltip),
        None => state.tooltip.clone(),
    };
    let builder = TrayIconBuilder::new()
        .with_id("dev.easylangswitch.tray")
        .with_menu(Box::new(menu))
        .with_tooltip(&tooltip);

    #[cfg(target_os = "macos")]
    let builder = builder
        .with_icon_templated(icon)
        .with_autosave_name("dev.easylangswitch.tray");

    #[cfg(not(target_os = "macos"))]
    let builder = builder.with_icon(icon);

    builder.build().context("cannot create the tray icon")
}

/// Draws two opposing arrows (a layout switch) into an RGBA buffer.
///
/// macOS uses it as a template image, so the colors are ignored there; other
/// platforms get a blue glyph that is visible on light and dark panels.
fn icon_rgba() -> Vec<u8> {
    #[cfg(target_os = "macos")]
    let (r, g, b) = (0u8, 0u8, 0u8);
    #[cfg(not(target_os = "macos"))]
    let (r, g, b) = (74u8, 158u8, 255u8);

    let size = ICON_SIZE as i32;
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    let mut put = |x: i32, y: i32| {
        if (0..size).contains(&x) && (0..size).contains(&y) {
            let offset = ((y * size + x) * 4) as usize;
            pixels[offset] = r;
            pixels[offset + 1] = g;
            pixels[offset + 2] = b;
            pixels[offset + 3] = 255;
        }
    };

    // Top arrow pointing right.
    for x in 3..16 {
        for y in 7..9 {
            put(x, y);
        }
    }
    for i in 0..5 {
        for y in (7 - i)..(9 + i) {
            put(15 + i, y);
        }
    }

    // Bottom arrow pointing left.
    for x in 6..19 {
        for y in 13..15 {
            put(x, y);
        }
    }
    for i in 0..5 {
        for y in (13 - i)..(15 + i) {
            put(6 - i, y);
        }
    }

    pixels
}

#[cfg(target_os = "macos")]
pub fn run(state: TrayState, actions: TrayActions) -> Result<()> {
    use tao::event::{Event, StartCause};
    use tao::event_loop::{ControlFlow, EventLoopBuilder};
    use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
    use tao::platform::run_return::EventLoopExtRunReturn;

    enum UserEvent {
        Quit,
    }

    // The tray must live on the main thread, and AppKit needs an event loop
    // there; the hotkey tap runs on its own thread.
    let mut event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    event_loop.set_activation_policy(ActivationPolicy::Accessory);
    let proxy = event_loop.create_proxy();
    let quit: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        let _ = proxy.send_event(UserEvent::Quit);
    });

    let mut current = (actions.status)();
    let mut tray: Option<TrayIcon> = None;
    let mut failure: Option<anyhow::Error> = None;

    event_loop.run_return(|event, _target, control_flow| {
        *control_flow = ControlFlow::WaitUntil(Instant::now() + POLL_INTERVAL);
        match event {
            Event::NewEvents(StartCause::Init) => {
                match build(&state, &actions, &current, quit.clone()) {
                    Ok(icon) => tray = Some(icon),
                    Err(err) => {
                        failure = Some(err);
                        *control_flow = ControlFlow::Exit;
                    }
                }
            }
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                let status = (actions.status)();
                if status != current {
                    current = status;
                    match build(&state, &actions, &current, quit.clone()) {
                        Ok(icon) => tray = Some(icon),
                        Err(err) => tracing::warn!("cannot refresh the tray: {err:#}"),
                    }
                }
            }
            Event::UserEvent(UserEvent::Quit) => *control_flow = ControlFlow::Exit,
            _ => {}
        }
    });

    drop(tray);
    match failure {
        Some(err) => Err(err),
        None => Ok(()),
    }
}

#[cfg(target_os = "linux")]
pub fn run(state: TrayState, actions: TrayActions) -> Result<()> {
    use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};

    // The KSNI backend owns its own D-Bus worker thread, so no event loop is
    // needed: keep the icon alive and wait for "quit", polling the status.
    let (quit_tx, quit_rx): (Sender<()>, Receiver<()>) = std::sync::mpsc::channel();
    let quit = Arc::new(move || {
        let _ = quit_tx.send(());
    });

    let mut current = (actions.status)();
    let mut _tray = build(&state, &actions, &current, quit.clone())?;
    loop {
        match quit_rx.recv_timeout(POLL_INTERVAL) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Err(RecvTimeoutError::Timeout) => {
                let status = (actions.status)();
                if status != current {
                    current = status;
                    match build(&state, &actions, &current, quit.clone()) {
                        Ok(icon) => _tray = icon,
                        Err(err) => tracing::warn!("cannot refresh the tray: {err:#}"),
                    }
                }
            }
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn run(_state: TrayState, _actions: TrayActions) -> Result<()> {
    anyhow::bail!("the tray is only implemented for macOS and Linux")
}
