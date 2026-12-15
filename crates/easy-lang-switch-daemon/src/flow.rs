//! The conversion flow: hotkey -> capture -> convert -> replace -> maybe switch.

#[cfg(feature = "tray")]
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};

use easy_lang_switch_core::config::{Config, InsertMethod, Target};
use easy_lang_switch_core::layout::LayoutSet;
use easy_lang_switch_core::{convert, split_trailing_word};

use easy_lang_switch_platform::{Capture, Options, Platform};

/// Runtime switches that are not part of the config file.
#[derive(Debug, Clone, Copy)]
pub struct RunOptions {
    /// Show the tray icon. Without it the daemon stays headless (the hotkey
    /// still works).
    pub tray: bool,
}

#[derive(Debug)]
pub enum Outcome {
    Converted {
        from: String,
        to: String,
        scope: &'static str,
        original: String,
        converted: String,
    },
    Skipped(&'static str),
}

impl std::fmt::Display for Outcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Converted {
                from,
                to,
                scope,
                original,
                converted,
            } => write!(f, "{original} -> {converted} ({from}->{to}, {scope})"),
            Self::Skipped(reason) => write!(f, "skipped: {reason}"),
        }
    }
}

/// Runs one conversion against the focused application.
pub fn convert_once(
    platform: &dyn Platform,
    config: &Config,
    layouts: &LayoutSet,
) -> Result<Outcome> {
    let [a, b] = &config.layouts.pair;
    let (from_id, to_id) = direction(platform, a, b);

    let capture = platform.capture(config.behavior.max_word_len)?;
    if capture.is_empty() {
        return Ok(Outcome::Skipped(crate::i18n::t(
            "нечего читать из активного приложения",
            "nothing to read from the focused app",
        )));
    }

    match capture {
        Capture::Selection(text) => {
            if config.behavior.target == Target::Word {
                return Ok(Outcome::Skipped(crate::i18n::t(
                    "выделен текст, но target = word",
                    "text is selected but target = word",
                )));
            }
            let Some((converted, source, target)) = try_convert(&text, &from_id, &to_id, layouts)?
            else {
                return Ok(Outcome::Skipped(crate::i18n::t(
                    "выделение не переводится в другую раскладку",
                    "selection does not map to the other layout",
                )));
            };
            platform.replace_selection(&converted)?;
            finish(
                platform,
                config,
                target,
                Outcome::Converted {
                    from: source.to_string(),
                    to: target.to_string(),
                    scope: crate::i18n::t("выделение", "selection"),
                    original: text,
                    converted,
                },
            )
        }
        Capture::Prefix(text) => {
            if config.behavior.target == Target::Selection {
                return Ok(Outcome::Skipped(crate::i18n::t(
                    "нет выделения, а target = selection",
                    "no selection and target = selection",
                )));
            }
            let (_, word) = split_trailing_word(&text, config.behavior.max_word_len);
            if word.is_empty() {
                return Ok(Outcome::Skipped(crate::i18n::t(
                    "перед курсором нет слова",
                    "no word before the caret",
                )));
            }
            if easy_lang_switch_core::is_exception(word, &config.exceptions.words) {
                return Ok(Outcome::Skipped(crate::i18n::t(
                    "слово в списке исключений",
                    "word is in exceptions",
                )));
            }
            let Some((converted, source, target)) = try_convert(word, &from_id, &to_id, layouts)?
            else {
                return Ok(Outcome::Skipped(crate::i18n::t(
                    "слово не переводится в другую раскладку",
                    "word does not map to the other layout",
                )));
            };
            platform.replace_prefix(word.chars().count(), &converted)?;
            finish(
                platform,
                config,
                target,
                Outcome::Converted {
                    from: source.to_string(),
                    to: target.to_string(),
                    scope: crate::i18n::t("слово", "word"),
                    original: word.to_string(),
                    converted,
                },
            )
        }
    }
}

/// Converts `text` in the chosen direction, or in the opposite one when the
/// chosen direction leaves the text untouched (the active layout can lag behind
/// what was actually typed).
///
/// Returns the converted text and the layout ids that were actually used.
fn try_convert<'a>(
    text: &str,
    from_id: &'a str,
    to_id: &'a str,
    layouts: &LayoutSet,
) -> Result<Option<(String, &'a str, &'a str)>> {
    let from = layouts
        .get(from_id)
        .with_context(|| format!("unknown layout `{from_id}`"))?;
    let to = layouts
        .get(to_id)
        .with_context(|| format!("unknown layout `{to_id}`"))?;
    let forward = convert(text, from, to);
    if forward.changed {
        return Ok(Some((forward.text, from_id, to_id)));
    }
    let backward = convert(text, to, from);
    if backward.changed {
        return Ok(Some((backward.text, to_id, from_id)));
    }
    Ok(None)
}

fn finish(
    platform: &dyn Platform,
    config: &Config,
    target_layout: &str,
    outcome: Outcome,
) -> Result<Outcome> {
    if !config.layouts.switch_after {
        return Ok(outcome);
    }
    let active = platform.active_layout();
    if active
        .as_deref()
        .is_some_and(|id| layout_matches(target_layout, id))
    {
        return Ok(outcome);
    }
    if let Err(err) = platform.select_layout(target_layout) {
        tracing::warn!(layout = target_layout, "cannot switch layout: {err:#}");
    }
    Ok(outcome)
}

/// Picks the conversion direction from the active layout, falling back to the
/// configured order.
fn direction(platform: &dyn Platform, a: &str, b: &str) -> (String, String) {
    match platform.active_layout() {
        Some(active) if layout_matches(a, &active) => (a.to_string(), b.to_string()),
        Some(active) if layout_matches(b, &active) => (b.to_string(), a.to_string()),
        _ => (a.to_string(), b.to_string()),
    }
}

/// `ru-mac` matches an active `ru` and vice versa.
fn layout_matches(configured: &str, active: &str) -> bool {
    configured == active || configured.starts_with(active) || active.starts_with(configured)
}

/// Hotkey loop: the platform blocks and reports triggers, a worker thread does
/// the conversion so that the hotkey callback stays fast.
///
/// Both the hotkey tap and the conversion worker run off the main thread;
/// on macOS the main thread belongs to the tray's AppKit event loop.
pub fn run(
    platform: Box<dyn Platform>,
    config: Config,
    layouts: LayoutSet,
    combo: easy_lang_switch_core::Combo,
    config_path: std::path::PathBuf,
    options: RunOptions,
) -> Result<()> {
    platform.configure(Options {
        restore_clipboard: config.behavior.restore_clipboard,
        paste_only: matches!(config.behavior.insert_method, InsertMethod::Paste),
    });
    platform.request_permissions();
    let platform: Arc<dyn Platform> = Arc::from(platform);
    let worker_platform = Arc::clone(&platform);
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let worker = std::thread::Builder::new()
        .name("easy-lang-switch-convert".into())
        .spawn(move || {
            while rx.recv().is_ok() {
                match convert_once(worker_platform.as_ref(), &config, &layouts) {
                    Ok(outcome) => match &outcome {
                        Outcome::Converted { .. } => tracing::info!("{outcome}"),
                        Outcome::Skipped(_) => tracing::debug!("{outcome}"),
                    },
                    Err(err) => tracing::warn!("conversion failed: {err:#}"),
                }
            }
        })?;
    // Detach: the thread ends when every trigger sender is dropped.
    drop(worker);

    let hotkey_platform = Arc::clone(&platform);
    let trigger_tx = tx.clone();
    let hotkey_combo = combo.clone();
    let hotkey = std::thread::Builder::new()
        .name("easy-lang-switch-hotkey".into())
        .spawn(move || {
            let mut reported = false;
            loop {
                let tx = trigger_tx.clone();
                let result = hotkey_platform.run_hotkey(
                    &hotkey_combo,
                    Box::new(move || {
                        // Ignore bursts: one conversion at a time.
                        let _ = tx.send(());
                    }),
                );
                match result {
                    // Normally `run_hotkey` blocks forever; if it returns, the
                    // daemon has nothing left to listen with.
                    Ok(()) => return Ok(()),
                    Err(err) => {
                        if !reported {
                            tracing::error!("cannot start the hotkey: {err:#}; retrying every 2s");
                            reported = true;
                        }
                        // Permissions can be granted while the daemon is
                        // already running (e.g. from the tray); keep trying.
                        std::thread::sleep(std::time::Duration::from_secs(2));
                    }
                }
            }
        })
        .context("starting the hotkey thread")?;

    #[cfg(feature = "tray")]
    if options.tray {
        let convert_tx = tx.clone();
        let status_platform = Arc::clone(&platform);
        let actions = crate::tray::TrayActions {
            convert: Arc::new(move || {
                let _ = convert_tx.send(());
            }),
            set_autostart: Arc::new(|enabled| {
                crate::install::set_autostart(enabled)
                    .map_err(|err| tracing::warn!("cannot change autostart: {err:#}"))
                    .is_ok()
            }),
            open_config: {
                let path = config_path.clone();
                Arc::new(move || open_in_editor(&path))
            },
            open_permissions: Arc::new(open_permission_settings),
            status: Arc::new(move || crate::tray::TrayStatus {
                notice: if status_platform.permissions_ok() {
                    None
                } else {
                    Some(
                        crate::i18n::t(
                            "Нет разрешения на управление компьютером — открыть настройки…",
                            "No permission to control the computer — open settings…",
                        )
                        .to_string(),
                    )
                },
                autostart: crate::install::autostart_enabled(),
            }),
        };
        let state = crate::tray::TrayState {
            tooltip: format!("Easy lang switch — {combo}"),
        };
        match crate::tray::run(state, actions) {
            Ok(()) => {
                tracing::info!("quit from the tray");
                return Ok(());
            }
            Err(err) => tracing::warn!("tray unavailable ({err:#}); running headless"),
        }
    }
    #[cfg(not(feature = "tray"))]
    let _ = &config_path;
    #[cfg(not(feature = "tray"))]
    if options.tray {
        tracing::warn!("this build has no tray support; running headless");
    }

    // Headless mode: the hotkey thread runs until the process is stopped.
    //
    // On macOS the main thread must keep servicing the main dispatch queue:
    // layout queries from the conversion worker hop there (HIToolbox requires
    // the main queue), so a plain `join` would deadlock.
    #[cfg(target_os = "macos")]
    {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::time::Duration;

        let finished = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&finished);
        let joiner = std::thread::Builder::new()
            .name("easy-lang-switch-join".into())
            .spawn(move || {
                let result = hotkey.join();
                flag.store(true, Ordering::SeqCst);
                result
            })
            .context("starting the join thread")?;
        while !finished.load(Ordering::SeqCst) {
            easy_lang_switch_platform::macos::service_main_queue(Duration::from_millis(25));
        }
        return match joiner.join() {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => anyhow::bail!("the hotkey thread panicked"),
            Err(_) => anyhow::bail!("the join thread panicked"),
        };
    }
    #[cfg(not(target_os = "macos"))]
    match hotkey.join() {
        Ok(result) => result,
        Err(_) => anyhow::bail!("the hotkey thread panicked"),
    }
}

/// Opens the Accessibility pane in System Settings (macOS).
#[cfg(feature = "tray")]
fn open_permission_settings() {
    #[cfg(target_os = "macos")]
    {
        if let Err(err) = std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
            .spawn()
        {
            tracing::warn!("cannot open System Settings: {err}");
        }
    }
}

/// Opens the config in the system's default text editor.
#[cfg(feature = "tray")]
fn open_in_editor(path: &Path) {
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg("-t");
        command
    };
    #[cfg(target_os = "linux")]
    let mut command = std::process::Command::new("xdg-open");
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let mut command = {
        tracing::warn!(path = %path.display(), "cannot open the config on this platform");
        return;
    };

    if let Err(err) = command.arg(path).spawn() {
        tracing::warn!(path = %path.display(), "cannot open the config: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    use easy_lang_switch_core::config::{InsertMethod, Target};
    use easy_lang_switch_core::layout::LayoutSet;
    use easy_lang_switch_platform::{Check, Options};

    struct Mock {
        captured: Mutex<Option<Capture>>,
        selection: Mutex<Option<String>>,
        prefix: Mutex<Option<(usize, String)>>,
        active: Option<String>,
        selected: Mutex<Option<String>>,
    }

    impl Mock {
        fn new(capture: Capture, active: &str) -> Self {
            Self {
                captured: Mutex::new(Some(capture)),
                selection: Mutex::new(None),
                prefix: Mutex::new(None),
                active: Some(active.to_string()),
                selected: Mutex::new(None),
            }
        }
    }

    impl Platform for Mock {
        fn name(&self) -> &'static str {
            "mock"
        }

        fn configure(&self, _options: Options) {}

        fn capture(&self, _max_chars: usize) -> Result<Capture> {
            self.captured
                .lock()
                .unwrap()
                .clone()
                .ok_or_else(|| anyhow::anyhow!("nothing to capture"))
        }

        fn replace_selection(&self, text: &str) -> Result<()> {
            *self.selection.lock().unwrap() = Some(text.to_string());
            Ok(())
        }

        fn replace_prefix(&self, chars: usize, text: &str) -> Result<()> {
            *self.prefix.lock().unwrap() = Some((chars, text.to_string()));
            Ok(())
        }

        fn active_layout(&self) -> Option<String> {
            self.active.clone()
        }

        fn select_layout(&self, id: &str) -> Result<()> {
            *self.selected.lock().unwrap() = Some(id.to_string());
            Ok(())
        }

        fn run_hotkey(
            &self,
            _combo: &easy_lang_switch_core::Combo,
            _handler: easy_lang_switch_platform::TriggerHandler,
        ) -> Result<()> {
            Ok(())
        }

        fn checks(&self) -> Vec<Check> {
            Vec::new()
        }
    }

    fn config() -> Config {
        let mut config = Config::default();
        config.layouts.pair = ["en".to_string(), "ru".to_string()];
        config
    }

    #[test]
    fn converts_word_before_caret() {
        let platform = Mock::new(Capture::Prefix("hello ghbdtn".into()), "en");
        let outcome = convert_once(&platform, &config(), &LayoutSet::builtin()).unwrap();
        match outcome {
            Outcome::Converted {
                converted, scope, ..
            } => {
                assert_eq!(converted, "привет");
                assert_eq!(scope, "word");
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(
            *platform.prefix.lock().unwrap(),
            Some((6, "привет".to_string()))
        );
        assert_eq!(platform.selected.lock().unwrap().as_deref(), Some("ru"));
    }

    #[test]
    fn converts_selection() {
        let platform = Mock::new(Capture::Selection("Ghbdtn".into()), "en");
        convert_once(&platform, &config(), &LayoutSet::builtin()).unwrap();
        assert_eq!(
            platform.selection.lock().unwrap().as_deref(),
            Some("Привет")
        );
    }

    #[test]
    fn respects_active_layout_for_direction() {
        let platform = Mock::new(Capture::Prefix("привет".into()), "ru");
        convert_once(&platform, &config(), &LayoutSet::builtin()).unwrap();
        assert_eq!(
            platform.prefix.lock().unwrap().clone(),
            Some((6, "ghbdtn".to_string()))
        );
        assert_eq!(platform.selected.lock().unwrap().as_deref(), Some("en"));
    }

    #[test]
    fn skips_exceptions_and_empty_words() {
        let mut config = config();
        config.exceptions.words = vec!["ghbdtn".to_string()];

        let platform = Mock::new(Capture::Prefix("ghbdtn".into()), "en");
        let outcome = convert_once(&platform, &config, &LayoutSet::builtin()).unwrap();
        assert!(matches!(outcome, Outcome::Skipped(_)));
        assert!(platform.prefix.lock().unwrap().is_none());

        let platform = Mock::new(Capture::Prefix("hello ".into()), "en");
        let outcome = convert_once(&platform, &config, &LayoutSet::builtin()).unwrap();
        assert!(matches!(outcome, Outcome::Skipped(_)));
    }

    #[test]
    fn target_selection_requires_a_selection() {
        let mut config = config();
        config.behavior.target = Target::Selection;
        let platform = Mock::new(Capture::Prefix("ghbdtn".into()), "en");
        let outcome = convert_once(&platform, &config, &LayoutSet::builtin()).unwrap();
        assert!(matches!(outcome, Outcome::Skipped(_)));
    }

    #[test]
    fn switch_after_can_be_disabled() {
        let mut config = config();
        config.layouts.switch_after = false;
        let platform = Mock::new(Capture::Prefix("ghbdtn".into()), "en");
        convert_once(&platform, &config, &LayoutSet::builtin()).unwrap();
        assert!(platform.selected.lock().unwrap().is_none());
    }

    #[test]
    fn no_switch_when_layout_already_matches() {
        let mut config = config();
        config.layouts.pair = ["en".to_string(), "ru-mac".to_string()];
        let platform = Mock::new(Capture::Prefix("ghbdtn".into()), "ru");
        convert_once(&platform, &config, &LayoutSet::builtin()).unwrap();
        // Active `ru` matches `ru-mac`, so nothing to switch.
        assert!(platform.selected.lock().unwrap().is_none());
    }

    #[test]
    fn falls_back_to_the_opposite_direction() {
        // The OS reports English, but the word was typed in Russian: the
        // chosen direction is a no-op, so the reverse one is used.
        let platform = Mock::new(Capture::Prefix("привет".into()), "en");
        let outcome = convert_once(&platform, &config(), &LayoutSet::builtin()).unwrap();
        assert!(matches!(outcome, Outcome::Converted { .. }));
        assert_eq!(
            platform.prefix.lock().unwrap().clone(),
            Some((6, "ghbdtn".to_string()))
        );
        // The active layout is already the target, so no switch is requested.
        assert!(platform.selected.lock().unwrap().is_none());
    }

    #[test]
    fn skips_words_that_map_in_neither_direction() {
        let platform = Mock::new(Capture::Prefix("12345".into()), "en");
        let outcome = convert_once(&platform, &config(), &LayoutSet::builtin()).unwrap();
        assert!(matches!(outcome, Outcome::Skipped(_)));
        assert!(platform.prefix.lock().unwrap().is_none());
    }

    #[test]
    fn paste_only_option_is_propagated() {
        let platform = Mock::new(Capture::Prefix("ghbdtn".into()), "en");
        let mut config = config();
        config.behavior.insert_method = InsertMethod::Paste;
        convert_once(&platform, &config, &LayoutSet::builtin()).unwrap();
        assert_eq!(
            platform.prefix.lock().unwrap().as_ref().map(|(n, _)| *n),
            Some(6)
        );
    }
}
