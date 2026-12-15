use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use easy_lang_switch_core::config::{Config, InsertMethod, Target};
use easy_lang_switch_core::layout::LayoutSet;
use easy_lang_switch_core::{convert, split_trailing_word};
use easy_lang_switch_platform::Options;
use tracing_subscriber::EnvFilter;

mod flow;
mod i18n;
mod install;
#[cfg(feature = "tray")]
mod tray;

use i18n::{t, Lang};

#[derive(Debug, Parser)]
#[command(
    name = "easy_lang_switch",
    version,
    about = "Convert the last typed word to another keyboard layout"
)]
struct Cli {
    /// Config file path (default: ~/.config/easy_lang_switch/config.toml).
    #[arg(long, global = true, env = "EASY_LANG_SWITCH_CONFIG")]
    config: Option<PathBuf>,

    /// Do not show the tray icon (the hotkey still works).
    #[arg(long, global = true)]
    no_tray: bool,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Run the hotkey daemon (default).
    Run,
    /// Convert a string offline, without touching any application.
    Convert {
        text: String,
        /// Source layout id.
        #[arg(long)]
        from: Option<String>,
        /// Target layout id.
        #[arg(long)]
        to: Option<String>,
        /// Convert only the last word of the input.
        #[arg(long)]
        word: bool,
    },
    /// Check permissions, layouts and config.
    Doctor,
    /// Convert once right now (bind it to a shortcut in your desktop).
    Toggle,
    /// Install as a login service (LaunchAgent / systemd user unit).
    Install,
    /// Remove the login service.
    Uninstall,
}

fn main() -> std::process::ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_target(false)
        .with_writer(std::io::stderr)
        .init();

    i18n::set(Lang::detect());
    let cli = Cli::parse();
    let result = match cli.command.unwrap_or(Command::Run) {
        Command::Run => run(cli.config, cli.no_tray),
        Command::Convert {
            text,
            from,
            to,
            word,
        } => convert_cmd(cli.config, &text, from, to, word),
        Command::Doctor => doctor(cli.config),
        Command::Toggle => toggle(cli.config),
        Command::Install => install::install(),
        Command::Uninstall => install::uninstall(),
    };

    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn config_path(cli: &Option<PathBuf>) -> PathBuf {
    cli.clone().unwrap_or_else(Config::default_path)
}

fn load(cli: &Option<PathBuf>) -> Result<(Config, PathBuf, LayoutSet)> {
    let path = config_path(cli);
    let (config, created) =
        Config::load_or_create(&path).with_context(|| format!("loading {}", path.display()))?;
    if created {
        tracing::info!(path = %path.display(), "created default config");
    }
    config.validate().context("invalid config")?;
    i18n::set(Lang::from_config(&config.ui.language));

    let mut layouts = LayoutSet::builtin();
    if let Some(dir) = path.parent() {
        for (file, err) in layouts.load_dir(&dir.join("layouts")) {
            tracing::warn!(file = %file.display(), "skipping layout: {err}");
        }
    }
    for id in &config.layouts.pair {
        anyhow::ensure!(
            layouts.contains(id),
            "layout `{id}` from config is not known (known: {})",
            layouts.ids().collect::<Vec<_>>().join(", ")
        );
    }
    Ok((config, path, layouts))
}

fn run(cli: Option<PathBuf>, no_tray: bool) -> Result<()> {
    let (config, path, layouts) = load(&cli)?;
    let combo = config.combo()?;
    let _lock = match instance_lock(&path)? {
        Some(lock) => lock,
        None => {
            tracing::info!("another easy_lang_switch instance is already running; exiting");
            return Ok(());
        }
    };
    let platform = easy_lang_switch_platform::create()?;

    tracing::info!(
        platform = platform.name(),
        hotkey = %combo,
        pair = ?config.layouts.pair,
        config = %path.display(),
        tray = !no_tray,
        "easy_lang_switch is running"
    );
    for check in platform.checks() {
        if check.ok {
            tracing::debug!(check = check.name, "{}", check.detail);
        } else {
            tracing::warn!(check = check.name, "{}", check.detail);
        }
    }

    flow::run(
        platform,
        config,
        layouts,
        combo,
        path,
        flow::RunOptions { tray: !no_tray },
    )
}

/// Holds an exclusive lock next to the config for the lifetime of the daemon.
///
/// Prevents a manually started instance and the login service from both
/// reacting to the hotkey.
fn instance_lock(config_path: &Path) -> Result<Option<std::fs::File>> {
    use std::io::Write;

    let dir = config_path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(dir)?;
    let path = dir.join("easy_lang_switch.lock");
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(&path)
        .with_context(|| format!("opening {}", path.display()))?;
    match file.try_lock() {
        Ok(()) => {
            let _ = file.set_len(0);
            let _ = writeln!(file, "{}", std::process::id());
            Ok(Some(file))
        }
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(err)) => {
            Err(err).with_context(|| format!("locking {}", path.display()))
        }
    }
}

fn convert_cmd(
    cli: Option<PathBuf>,
    text: &str,
    from: Option<String>,
    to: Option<String>,
    only_word: bool,
) -> Result<()> {
    let path = config_path(&cli);
    let (config, layouts) = if path.exists() {
        let (config, _, layouts) = load(&cli)?;
        (config, layouts)
    } else {
        let config = Config::default();
        i18n::set(Lang::from_config(&config.ui.language));
        (config, LayoutSet::builtin())
    };

    let from_id = from.unwrap_or_else(|| config.layouts.pair[0].clone());
    let to_id = to.unwrap_or_else(|| config.layouts.pair[1].clone());
    let source = layouts
        .get(&from_id)
        .with_context(|| format!("unknown layout `{from_id}`"))?;
    let target = layouts
        .get(&to_id)
        .with_context(|| format!("unknown layout `{to_id}`"))?;

    let fragment = if only_word {
        split_trailing_word(text, config.behavior.max_word_len).1
    } else {
        text
    };
    let result = convert(fragment, source, target);
    println!("{}", result.text);
    if !result.changed {
        tracing::warn!("nothing was converted");
    }
    Ok(())
}

/// Converts once, for binding `easy_lang_switch toggle` to a desktop shortcut.
fn toggle(cli: Option<PathBuf>) -> Result<()> {
    let (config, _path, layouts) = load(&cli)?;
    let platform = easy_lang_switch_platform::create()?;
    platform.configure(Options {
        restore_clipboard: config.behavior.restore_clipboard,
        paste_only: matches!(config.behavior.insert_method, InsertMethod::Paste),
    });
    platform.request_permissions();
    let outcome = flow::convert_once(platform.as_ref(), &config, &layouts)?;
    println!("{outcome}");
    Ok(())
}

fn doctor(cli: Option<PathBuf>) -> Result<()> {
    let mut failed = 0usize;
    let path = config_path(&cli);
    let loaded = Config::load_or_create(&path);
    if let Ok((config, _)) = &loaded {
        i18n::set(Lang::from_config(&config.ui.language));
    }
    println!("{}: {}", t("конфиг", "config"), path.display());

    match loaded {
        Ok((config, created)) => {
            if created {
                println!(
                    "  {}",
                    t("создан конфиг по умолчанию", "created default config")
                );
            }
            match config.validate() {
                Ok(()) => println!(
                    "  ok    {} {}, {} {:?}",
                    t("хоткей", "hotkey"),
                    config.hotkey.combo,
                    t("пара", "pair"),
                    config.layouts.pair
                ),
                Err(err) => {
                    failed += 1;
                    println!("  FAIL  {err}");
                }
            }
            if config.behavior.target == Target::Selection {
                println!(
                    "  {}  {}",
                    t("примечание", "note"),
                    t(
                        "будут конвертироваться только выделения (target = selection)",
                        "only selections will be converted (target = selection)"
                    )
                );
            }
        }
        Err(err) => {
            failed += 1;
            println!("  FAIL  {err:#}");
        }
    }

    if install::autostart_enabled() {
        println!(
            "{}: {}",
            t("автозапуск", "autostart"),
            t("включён", "enabled")
        );
    } else {
        println!(
            "{}: {} ({}, {})",
            t("автозапуск", "autostart"),
            t("выключен", "disabled"),
            t(
                "команда easy_lang_switch install",
                "easy_lang_switch install"
            ),
            t("или меню трея", "or the tray menu")
        );
    }

    let mut layouts = LayoutSet::builtin();
    if let Some(dir) = path.parent() {
        for (file, err) in layouts.load_dir(&dir.join("layouts")) {
            println!("  WARN  {}: {err}", file.display());
        }
    }
    println!(
        "{}: {}",
        t("раскладки", "layouts"),
        layouts.ids().collect::<Vec<_>>().join(", ")
    );

    match easy_lang_switch_platform::create() {
        Ok(platform) => {
            println!("{}: {}", t("платформа", "platform"), platform.name());
            for check in platform.checks() {
                let status = if check.ok { "ok  " } else { "FAIL" };
                if !check.ok {
                    failed += 1;
                }
                println!("  {status}  {}: {}", check.name, check.detail);
            }
            let active = match platform.active_layout() {
                Some(id) => id,
                None => t("неизвестно", "unknown").to_string(),
            };
            println!("  {}: {active}", t("активная раскладка", "active layout"));
        }
        Err(err) => {
            failed += 1;
            println!("{}: FAIL ({err:#})", t("платформа", "platform"));
        }
    }

    if failed == 0 {
        println!("\n{}", t("все проверки пройдены", "all checks passed"));
        Ok(())
    } else {
        if i18n::lang() == Lang::Ru {
            anyhow::bail!("провалено проверок: {failed}");
        }
        anyhow::bail!("{failed} check(s) failed")
    }
}
