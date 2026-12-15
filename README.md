# Easy lang switch

**Переключатель раскладки уже набранного текста для macOS и Linux.** Нажали глобальный
хоткей — последнее слово перед курсором (или выделение) превращается в текст в другой
раскладке, а системная раскладка переключается вслед за ним.

```
ghbdtn → привет     Ghbdtn → Привет     Rf;ljt → Каждое     O ывфв → sdad
```

Техническое имя проекта — `easy_lang_switch` (бинарь, крейты, конфиг).

Демон с иконкой в системном трее, автозапуском, конфигом TOML и CLI.
Работает **только по хоткею**: не следит за набором, не хранит набранный текст и не
переключает раскладку автоматически. Интерфейс — на русском и английском.

## Возможности

- Глобальный хоткей (по умолчанию `Ctrl+Alt+Z` / `⌃⌥Z`) в любом приложении.
- Конвертация выделения или слова перед курсором; при необходимости — обратное
  направление и переключение системной раскладки.
- Конвертация по *физическим* клавишам: переносятся не только буквы, но и регистр,
  цифры и пунктуация (`?` → `,`, `;` → `ж`).
- Раскладки `en`, `ru` (PC/xkb/RussianWin) и `ru-mac` (macOS Russian); свои раскладки
  добавляются JSON-файлами.
- Иконка в трее: «Преобразовать слово», «Запускать при входе», «Открыть конфиг…», «Выход».
- Автозапуск: LaunchAgent на macOS, systemd user unit на Linux.
- Язык интерфейса: русский / английский (авто по локали системы или вручную).
- macOS-приложение `Easy lang switch.app` с иконкой для «Программ» и Launchpad.
- Один экземпляр на пользователя (блокировка `easy_lang_switch.lock`).

## Установка

Нужен Rust stable 1.92+. Сборка:

```sh
cargo build --release
cargo test
```

Бинарь: `target/release/easy_lang_switch`.

### macOS

Готовое приложение с иконкой (рекомендуется):

```sh
./tools/make-app.sh ~/Applications     # или: sudo ./tools/make-app.sh /Applications
open "$HOME/Applications/Easy lang switch.app"
```

`Easy lang switch.app` — `LSUIElement`-приложение: в Dock иконки нет, в строке меню
появляется иконка `⇄`. При первом запуске двойным кликом macOS попросит выдать
разрешение **«Управление устройством и доступ к данным»** (в старых macOS —
Accessibility / «Универсальный доступ»): System Settings → Privacy & Security →
Accessibility → `+` → `Easy lang switch.app` → включить переключатель. Пункт трея с
предупреждением открывает нужную панель сам; демон повторяет попытку запустить хоткей
каждые 2 секунды, поэтому перезапуск после выдачи разрешения не нужен.

Автозапуск — галочка «Запускать при входе» в трее либо:

```sh
"$HOME/Applications/Easy lang switch.app/Contents/MacOS/easy_lang_switch" install
```

Удаление автозапуска — снять галочку в трее или `easy_lang_switch uninstall`.

<details>
<summary>Запуск без .app (просто бинарь)</summary>

```sh
sudo install -m 0755 target/release/easy_lang_switch /usr/local/bin/easy_lang_switch
easy_lang_switch doctor
easy_lang_switch run
```

Для LaunchAgent (`easy_lang_switch install`) разрешение нужно выдать самому бинарю
`easy_lang_switch`; при запуске из Терминала разрешение берётся у Терминала. После
пересборки неподписанного бинаря старую запись в списке разрешений нужно удалить (`−`)
и добавить заново. Лог агента: `~/Library/Logs/easy_lang_switch.log`.

</details>

### Linux

Нужны `pkg-config` и `libudev-dev`, а для работы — доступ к `/dev/input/event*` и
`/dev/uinput`:

```sh
cargo build --release
sudo install -m 0755 target/release/easy_lang_switch /usr/local/bin/easy_lang_switch
easy_lang_switch install          # systemd user unit + подсказки по udev
sudo install -m 0644 ~/.config/easy_lang_switch/99-easy_lang_switch.rules /etc/udev/rules.d/99-easy_lang_switch.rules
sudo udevadm control --reload-rules && sudo udevadm trigger
# затем перелогиньтесь
easy_lang_switch doctor
easy_lang_switch run
```

- Хоткей и ввод работают через evdev/uinput, поэтому это не зависит от X11/Wayland.
- Клипборд: `wl-clipboard-rs` на Wayland (нужен `wlr-data-control` / `ext-data-control`
  в композиторе), иначе X11/XWayland-клипборд.
- Трей — StatusNotifierItem (KSNI, без GTK); нужен хост StatusNotifier (KDE, XFCE,
  Cinnamon, GNOME с расширением AppIndicator). Без него демон работает без иконки.
- Смена раскладки: рекомендуется `xkb-switch` (`xkb-switch -s ru`); на GNOME без него
  используется `Super+Space`; в остальных окружениях переключение пропускается — тогда
  поставьте `switch_after = false`.

## Конфиг

`~/.config/easy_lang_switch/config.toml` (или `$XDG_CONFIG_HOME/easy_lang_switch/config.toml`,
путь из `--config` / `EASY_LANG_SWITCH_CONFIG`). Файл создаётся с настройками по
умолчанию при первом запуске.

```toml
[hotkey]
combo = "ctrl+alt+z"        # ctrl/alt/shift/meta (+ cmd, opt, super), буквы, цифры, f1..f12, space, pause и т.п.

[layouts]
pair = ["en", "ru-mac"]     # на Linux по умолчанию ["en", "ru"]
switch_after = true         # переключать системную раскладку после конвертации

[behavior]
target = "auto"             # auto | selection | word
max_word_len = 64
insert_method = "auto"      # auto/ax — читать через Accessibility, paste — всегда вставка
restore_clipboard = true    # возвращать прежнее содержимое клипборда

[exceptions]
words = ["npm", "git", "ssh"]  # не конвертировать (без учёта регистра)

[ui]
language = "auto"           # auto (язык системы) | ru | en
```

- Свои раскладки — в `~/.config/easy_lang_switch/layouts/*.json` (формат как в
  `assets/layouts/`); файл с существующим `id` заменяет встроенную раскладку.
- `ru` — PC/xkb (он же `com.apple.keylayout.RussianWin`), `ru-mac` —
  `com.apple.keylayout.Russian`; таблица `ru-mac` сверена с системным `UCKeyTranslate`.
- Язык интерфейса: меню трея, предупреждение о разрешении, вывод `doctor`,
  `install`/`uninstall`, `toggle`. По умолчанию `auto` — системная локаль (macOS
  `AppleLanguages`, Linux `LC_ALL`/`LC_MESSAGES`/`LANG`). Технические логи и тексты
  ошибок остаются на английском.

## CLI

```
easy_lang_switch [--config PATH] [--no-tray] [run]  # демон с треем (по умолчанию)
easy_lang_switch convert "ghbdtn"                   # офлайн-конвертация
easy_lang_switch convert "hello ghbdtn" --word
easy_lang_switch convert "привет" --from ru-mac --to en
easy_lang_switch doctor                             # разрешения, клипборд, раскладки, конфиг, автозапуск
easy_lang_switch toggle                             # конвертировать один раз (для хоткея DE)
easy_lang_switch install | uninstall                # LaunchAgent / systemd user unit
```

- `RUST_LOG=debug easy_lang_switch run` показывает, что прочитано, сконвертировано и
  куда вставлено (полезно, если хоткей «молчит»).
- `--no-tray` запускает демон без иконки. Трей можно отключить и при сборке:
  `cargo build --release --no-default-features`.
- `toggle` пригодится, если демону не выдают доступ к `/dev/input`: привяжите его к
  комбинации в настройках рабочего стола (GNOME: Settings → Keyboard → Custom
  Shortcuts; KDE: System Settings → Shortcuts).
- Второй экземпляр `run` (например, ручной запуск при работающем LaunchAgent)
  обнаруживает блокировку `easy_lang_switch.lock` рядом с конфигом и сразу выходит.

## Как это работает

1. Глобальный хоткей перехватывается на уровне ОС (CGEventTap на macOS, evdev на Linux).
2. Из активного приложения читается выделение или текст перед курсором: на macOS —
   через Accessibility API, на Linux — через `Ctrl+Insert`/`Ctrl+C` (на X11/Wayland) и
   запись в клипборд.
3. Каждый символ прогоняется через *физическую* клавишу: ищется в исходной раскладке и
   заменяется символом с той же клавиши в целевой. Поэтому конвертируются и пунктуация,
   и регистр.
4. Текст заменяется вставкой через буфер обмена с сохранением и восстановлением
   клипборда: `⌘V` на macOS, `Ctrl+V` через uinput на Linux. На macOS слово перед
   курсором предварительно выделяется через AX (с проверкой, что приложение выделение
   применило), иначе удаляется Backspace'ами; на Linux — Backspace × N + вставка.
5. Если в выбранном направлении текст не меняется (системная раскладка «отстала» от
   набранного), пробуется обратное направление.
6. После конвертации системная раскладка переключается на целевую (`switch_after`).
   Повторное нажатие возвращает исходный текст.

## Ограничения

- Приложения, не отдающие текст через Accessibility (часть Electron/Java, некоторые
  терминалы), обслуживаются фолбэком: `⌥⇧←` + `⌘C` + вставка. В совсем закрытых
  приложениях текст прочитать нельзя.
- На macOS хоткей перехватывается и «съедается»; на Linux без `EVIOCGRAB` событие
  доходит и до приложения — выбирайте свободную комбинацию.
- На Linux копирование для чтения текста идёт через `Ctrl+Insert` (а не `Ctrl+C`,
  который в терминале посылает SIGINT); в приложениях без поддержки `Ctrl+Insert`
  хоткей ничего не сделает.
- Большие документы на macOS: `AXValue` читается целиком при каждом нажатии; для очень
  длинных текстов возможны задержки.
- Если конвертировать нечего, при фолбэке на macOS слово может остаться выделенным.
- Цифры и символы, одинаковые в обеих раскладках, остаются как есть; «смешанные» слова
  конвертируются посимвольно.
- На неподписанном macOS-бинаре разрешение привязано к пути и подписи: после
  переустановки в другой путь (или пересборки) его нужно выдать заново.
- Автопереключение при наборе (без хоткея) не реализовано.

## Разработка

```sh
cargo test                              # 47 тестов: ядро, поток, клавиши, i18n, LaunchAgent
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check

# проверка Linux-кода без Linux-машины (нужен pkg-config-шим для libudev):
rustup target add x86_64-unknown-linux-gnu
cargo check --target x86_64-unknown-linux-gnu

# сверка русской раскладки macOS с системной:
cc -framework Carbon tools/dump-layout.c -o /tmp/dump-layout && /tmp/dump-layout

# иконка приложения:
python3 tools/make-icon.py assets/icons/easy_lang_switch-1024.png --icns assets/AppIcon.icns
```

CI (`.github/workflows/ci.yml`): на каждый push/PR — `fmt`, `clippy -D warnings`, тесты
и release-сборка на macOS и Linux; артефакты — `easy_lang_switch.app.zip` и
Linux-бинарь.

### Структура

```
crates/easy-lang-switch-core       раскладки, конвертер, границы слов, конфиг, парсинг хоткея
crates/easy-lang-switch-platform   trait Platform + macOS (AX/CGEvent/TIS) и Linux (evdev/uinput)
crates/easy-lang-switch-daemon     CLI (clap), поток конвертации, трей, i18n, установка сервиса
assets/                            раскладки, шаблоны LaunchAgent/systemd/udev, иконка
tools/dump-layout.c                дамп раскладок macOS через UCKeyTranslate
tools/make-app.sh                  сборка Easy lang switch.app
tools/make-icon.py                 генерация иконки приложения
```

### Что проверено

- `cargo test`: 47 тестов — конвертация (пунктуация, регистр, обратимость), разбор
  хоткея, конфиг, границы слов, поток конвертации на mock-платформе, таблица клавиш,
  сопоставление macOS input source, запись/удаление LaunchAgent и выбор языка.
- На macOS запускались `convert`, `toggle`, `doctor`, `run` (с треем и без), сборка
  `Easy lang switch.app`; второй экземпляр корректно выходит по блокировке.
- Linux-код собирается и проходит clippy (`--target x86_64-unknown-linux-gnu`),
  включая трей на KSNI.

Живьём на реальных приложениях и на Linux-железе ещё не проверялись: доставка хоткея,
вставка в конкретных приложениях, клики по меню трея и старт LaunchAgent/systemd-юнита
при входе в систему. `easy_lang_switch doctor` показывает, чего не хватает.
