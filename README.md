# Easy lang switch

**Convert already-typed text to another keyboard layout on macOS and Linux.** Press a
global hotkey and the last word before the caret (or the current selection) is converted
to the other layout, optionally switching the system keyboard layout to match.

```
ghbdtn → привет     Ghbdtn → Привет     Rf;ljt → Каждое     O ывфв → sdad
```

The technical project name is `easy_lang_switch` (binary, crates, config directory).

A daemon with a system tray icon, autostart, a TOML config and a CLI. It works **only on
the hotkey**: it does not watch what you type, does not store typed text and has no
automatic layout switching. The interface is available in English and Russian.

## Features

- Global hotkey (`Ctrl+Alt+Z` / `⌃⌥Z` by default) in any application.
- Converts the selection or the word before the caret; falls back to the opposite
  direction when needed and switches the system layout afterwards.
- Converts by *physical* keys: letters, case, digits and punctuation (`?` → `,`,
  `;` → `ж`) are all mapped correctly.
- Layouts: `en`, `ru` (PC/xkb/RussianWin) and `ru-mac` (macOS Russian); custom layouts
  can be added as JSON files.
- Tray menu: “Convert word”, “Start at login”, “Open config…”, “Quit”.
- Autostart: LaunchAgent on macOS, systemd user unit on Linux.
- Interface language: English / Russian (auto-detected from the system locale or set
  manually).
- A macOS app bundle, `Easy lang switch.app`, with its own icon for Applications and
  Launchpad.
- A single instance per user (guarded by `easy_lang_switch.lock`).

## Installation

Requires Rust stable 1.92+. Build and collect ready-to-run files in `dist/`:

```sh
./tools/build.sh
```

| Platform | Ready to run | Archive |
| --- | --- | --- |
| macOS | `dist/Easy lang switch.app` | `dist/easy_lang_switch-macos.zip` |
| Linux | `dist/easy_lang_switch-linux-<arch>` | `dist/easy_lang_switch-linux-<arch>.tar.gz` |

Plain `cargo build --release` still produces `target/release/easy_lang_switch`; run
`cargo test` to run the test suite.

Prebuilt files for tagged versions are attached to
[GitHub Releases](https://github.com/asmxaker/easy_lang_switch/releases):

| Asset | Platform |
| --- | --- |
| `easy_lang_switch-macos.zip` | macOS app bundle (`Easy lang switch.app`, arm64) |
| `easy_lang_switch-linux-x86_64` | Linux x86_64 binary |
| `easy_lang_switch-linux-x86_64.tar.gz` | the same Linux binary, archived |

### macOS

The app bundle (recommended; `./tools/build.sh` puts it in `dist/`):

```sh
./tools/make-app.sh ~/Applications     # or: sudo ./tools/make-app.sh /Applications
open "$HOME/Applications/Easy lang switch.app"
```

`Easy lang switch.app` is an `LSUIElement` app: it has no Dock icon and only shows the
`⇄` icon in the menu bar. On first launch from Finder macOS will ask for the
**“Device Control and Data Access”** permission (called Accessibility on older macOS
versions): System Settings → Privacy & Security → Accessibility → `+` → `Easy lang
switch.app` → enable the toggle. The warning item in the tray menu opens that pane; the
daemon retries starting the hotkey every 2 seconds, so no restart is needed after
granting permission.

Autostart: tick “Start at login” in the tray menu, or:

```sh
"$HOME/Applications/Easy lang switch.app/Contents/MacOS/easy_lang_switch" install
```

To remove autostart, untick the tray item or run `easy_lang_switch uninstall`.

<details>
<summary>Running the bare binary without the .app bundle</summary>

```sh
sudo install -m 0755 target/release/easy_lang_switch /usr/local/bin/easy_lang_switch
easy_lang_switch doctor
easy_lang_switch run
```

When run from Terminal, the permission is attributed to Terminal; for the LaunchAgent
(`easy_lang_switch install`) the `easy_lang_switch` binary itself needs the permission.
After rebuilding an unsigned binary, remove the old entry (`−`) and add it again. Agent
log: `~/Library/Logs/easy_lang_switch.log`.

</details>

### Linux

Needs `pkg-config` and `libudev-dev` to build, and access to `/dev/input/event*` and
`/dev/uinput` at runtime:

```sh
cargo build --release
sudo install -m 0755 target/release/easy_lang_switch /usr/local/bin/easy_lang_switch
easy_lang_switch install          # systemd user unit + udev hints
sudo install -m 0644 ~/.config/easy_lang_switch/99-easy_lang_switch.rules /etc/udev/rules.d/99-easy_lang_switch.rules
sudo udevadm control --reload-rules && sudo udevadm trigger
# then log out and back in
easy_lang_switch doctor
easy_lang_switch run
```

- The hotkey and input injection use evdev/uinput, so they work on both X11 and Wayland.
- Clipboard: `wl-clipboard-rs` on Wayland (requires `wlr-data-control` /
  `ext-data-control` in the compositor), otherwise the X11/XWayland clipboard.
- Tray: StatusNotifierItem (KSNI, no GTK). A StatusNotifier host is required (KDE,
  XFCE, Cinnamon, GNOME with the AppIndicator extension); without one the daemon runs
  headless.
- Layout switching: `xkb-switch` is recommended (`xkb-switch -s ru`); on GNOME it falls
  back to `Super+Space`, elsewhere switching is skipped with a warning — set
  `switch_after = false` in that case.

## Configuration

`~/.config/easy_lang_switch/config.toml` (or `$XDG_CONFIG_HOME/easy_lang_switch/config.toml`,
or the path from `--config` / `EASY_LANG_SWITCH_CONFIG`). A default file is created on
first run.

```toml
[hotkey]
combo = "ctrl+alt+z"        # ctrl/alt/shift/meta (+ cmd, opt, super), letters, digits, f1..f12, space, pause, etc.

[layouts]
pair = ["en", "ru-mac"]     # Linux default: ["en", "ru"]
switch_after = true         # switch the system layout to the target after conversion

[behavior]
target = "auto"             # auto | selection | word
max_word_len = 64
insert_method = "auto"      # auto/ax — read via Accessibility, paste — always paste
restore_clipboard = true    # restore the previous clipboard contents afterwards

[exceptions]
words = ["npm", "git", "ssh"]  # never convert (case-insensitive)

[ui]
language = "auto"           # auto (system locale) | ru | en
```

- Custom layouts go to `~/.config/easy_lang_switch/layouts/*.json` (same format as
  `assets/layouts/`); a file with an existing `id` replaces the built-in layout.
- `ru` is the PC/xkb layout (`com.apple.keylayout.RussianWin`), `ru-mac` is
  `com.apple.keylayout.Russian`; the `ru-mac` table was verified against the system
  `UCKeyTranslate`.
- UI language covers the tray menu, the permission warning, `doctor`, `install` /
  `uninstall` and `toggle` output. `auto` uses the system locale (`AppleLanguages` on
  macOS, `LC_ALL`/`LC_MESSAGES`/`LANG` on Linux). Technical logs and error messages stay
  in English.

## CLI

```
easy_lang_switch [--config PATH] [--no-tray] [run]  # daemon with tray (default)
easy_lang_switch convert "ghbdtn"                   # offline conversion
easy_lang_switch convert "hello ghbdtn" --word
easy_lang_switch convert "привет" --from ru-mac --to en
easy_lang_switch doctor                             # permissions, clipboard, layouts, config, autostart
easy_lang_switch toggle                             # convert once (for a desktop shortcut)
easy_lang_switch install | uninstall                # LaunchAgent / systemd user unit
```

- `RUST_LOG=debug easy_lang_switch run` shows what was read, converted and pasted.
- `--no-tray` runs the daemon without an icon. The tray can also be compiled out:
  `cargo build --release --no-default-features`.
- `toggle` is handy when the daemon cannot get `/dev/input` access: bind it to a
  shortcut in your desktop settings (GNOME: Settings → Keyboard → Custom Shortcuts;
  KDE: System Settings → Shortcuts).
- A second `run` instance (e.g. a manual start while the LaunchAgent is running) sees
  the `easy_lang_switch.lock` next to the config and exits immediately.

## How it works

1. The global hotkey is captured at the OS level (CGEventTap on macOS, evdev on Linux).
2. The selection or text before the caret is read from the focused application: via
   the Accessibility API on macOS, via `Ctrl+Insert`/`Ctrl+C` and the clipboard on
   Linux.
3. Every character is mapped through its *physical* key: it is looked up in the source
   layout and replaced with the character on the same key in the target layout, so
   punctuation and case are preserved.
4. Replacement is done by pasting through the clipboard, saving and restoring its
   previous contents: `⌘V` on macOS, `Ctrl+V` via uinput on Linux. On macOS the word
   before the caret is first selected via AX (verified by reading the selection back),
   otherwise deleted with Backspaces; on Linux it is Backspace × N plus paste.
5. If the chosen direction leaves the text unchanged (the system layout lags behind
   what was actually typed), the opposite direction is tried.
6. After a successful conversion the system layout switches to the target
   (`switch_after`). Pressing the hotkey again converts the text back.

## Limitations

- Apps that do not expose their text through Accessibility (some Electron/Java apps,
  some terminals) use a clipboard fallback (`⌥⇧←` + `⌘C` + paste). Completely closed
  apps cannot be read.
- On macOS the hotkey is swallowed; on Linux, without `EVIOCGRAB`, the key press also
  reaches the app, so pick a free combination.
- On Linux, copying for capture tries `Ctrl+Insert` first and falls back to `Ctrl+C`
  (GNOME/GTK, browsers, Electron); terminals that do not handle `Ctrl+Insert` may
  receive `Ctrl+C` (SIGINT) when the hotkey is pressed there.
- Large documents on macOS: `AXValue` is read in full on every hotkey press; very long
  texts may cause delays.
- When there is nothing to convert, the word may stay selected after the macOS
  clipboard fallback.
- Digits and symbols shared by both layouts stay as they are; mixed words are converted
  character by character.
- With an unsigned macOS binary the permission is tied to its path and signature;
  after reinstalling elsewhere (or rebuilding) it has to be granted again.
- Automatic layout correction while typing (without the hotkey) is not implemented.

## Development

```sh
cargo test                              # 47 tests: core, flow, keys, i18n, LaunchAgent
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check

# check the Linux code without a Linux machine (needs a pkg-config shim for libudev):
rustup target add x86_64-unknown-linux-gnu
cargo check --target x86_64-unknown-linux-gnu

# verify the macOS Russian layout against the system one:
cc -framework Carbon tools/dump-layout.c -o /tmp/dump-layout && /tmp/dump-layout

# app icon:
python3 tools/make-icon.py assets/icons/easy_lang_switch-1024.png --icns assets/AppIcon.icns
```

CI (`.github/workflows/ci.yml`): on every push/PR — `fmt`, `clippy -D warnings`, tests
and `./tools/build.sh` on macOS and Linux; artifacts are `easy_lang_switch-macos.zip`
and the Linux binary with its `.tar.gz`.

Release (`.github/workflows/release.yml`): on a `v*` tag (or manually via
`workflow_dispatch` with a tag name) builds the same files and uploads them as assets
of the GitHub release: `easy_lang_switch-macos.zip`,
`easy_lang_switch-linux-x86_64` and `easy_lang_switch-linux-x86_64.tar.gz`.

### Layout

```
crates/easy-lang-switch-core       layouts, converter, word splitting, config, hotkey parsing
crates/easy-lang-switch-platform   Platform trait + macOS (AX/CGEvent/TIS) and Linux (evdev/uinput)
crates/easy-lang-switch-daemon     CLI (clap), conversion flow, tray, i18n, service installation
assets/                            layouts, LaunchAgent/systemd/udev templates, app icon
tools/dump-layout.c                macOS layout dump via UCKeyTranslate
tools/build.sh                     builds release + ready-to-run files in dist/
tools/make-app.sh                  builds Easy lang switch.app
tools/make-icon.py                 generates the app icon
```

### What has been verified

- `cargo test`: 47 tests — conversion (punctuation, case, reversibility), hotkey
  parsing, config, word boundaries, conversion flow on a mock platform, key tables,
  macOS input source mapping, LaunchAgent write/remove and language selection.
- On macOS: `convert`, `toggle`, `doctor`, `run` (with and without tray) and the
  `Easy lang switch.app` build were exercised; a second instance exits via the lock.
- The Linux code compiles and passes clippy (`--target x86_64-unknown-linux-gnu`),
  including the KSNI tray.

Not yet verified live on real applications or on Linux hardware: hotkey delivery,
pasting in specific apps, tray menu clicks and LaunchAgent/systemd startup at login.
`easy_lang_switch doctor` reports what is missing.
