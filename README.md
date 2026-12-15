# easy_lang_switch

Кроссплатформенный (macOS + Linux) переключатель раскладки уже написанного текста.
Нажал хоткей — последнее слово перед курсором (или выделение) конвертируется в другую
раскладку: `ghbdtn` → `привет`, `Ghbdtn` → `Привет`, `Rf;ljt` → `Каждое`.

MVP: демон с глобальным хоткеем, трей-иконкой, автозапуском, конфигом в TOML и CLI.
Автопереключение по словарю — следующий этап.

## Как это работает

1. Глобальный хоткей (по умолчанию `ctrl+alt+z`) перехватывается на уровне ОС.
2. Из активного приложения читается выделение или текст перед курсором.
3. Каждый символ прогоняется через *физическую* клавишу: символ ищется в исходной
   раскладке, затем с той же клавиши считывается символ целевой раскладки. Поэтому
   конвертируются не только буквы, но и пунктуация (`?` → `,`, `;` → `ж`).
4. Замена вставляется одним действием (AX на macOS, paste на Linux), опционально
   переключается системная раскладка.
5. Если в выбранном направлении текст не меняется (системная раскладка «отстала» от
   того, что реально набрано), пробуется обратное направление.
6. Повторное нажатие возвращает исходный текст — таблица обратима.

Раскладки лежат в `assets/layouts/*.json` (ключ → [без shift, с shift]). На macOS
русская раскладка отличается от PC в верхнем цифровом ряду и положении `ё`, поэтому
есть `ru` (PC/xkb, он же `com.apple.keylayout.RussianWin`) и `ru-mac`
(`com.apple.keylayout.Russian`). Таблица `ru-mac` проверена через системный
`UCKeyTranslate` (`tools/dump-layout.c`).

## Сборка

Нужен Rust stable (1.92+).

```sh
cargo build --release
cargo test
```

Бинарь: `target/release/easy_lang_switch`.

### macOS

1. Скопируйте бинарь в стабильный путь (важно: разрешение Accessibility привязано к
   бинарю):
   ```sh
   sudo install -m 0755 target/release/easy_lang_switch /usr/local/bin/easy_lang_switch
   ```
2. Запустите `easy_lang_switch doctor` — он покажет, чего не хватает.
3. Выдайте разрешение на управление компьютером (Accessibility):
   System Settings → Privacy & Security → Accessibility → «+» → `/usr/local/bin/easy_lang_switch` →
   включите переключатель. В русской локали это «Конфиденциальность и безопасность →
   Универсальный доступ», а в macOS 27 раздел переименован в «Управление устройством и
   доступ к данным» (Device Control and Data Access) — пункт трея с предупреждением
   открывает нужную панель сам. При первом `easy_lang_switch run` система также сама предложит
   добавить бинарь.
   Важно: при запуске `easy_lang_switch run` из Терминала разрешение берётся у Терминала; для
   автозапуска (LaunchAgent) разрешение нужно выдать самому бинарю `easy_lang_switch`. После
   пересборки неподписанного бинаря старую запись в списке нужно удалить (`−`) и
   добавить заново. Демон сам повторяет попытку запустить хоткей каждые 2 секунды,
   так что перезапуск после выдачи разрешения не обязателен.
4. `easy_lang_switch run` — в строке меню появляется иконка `⇄`, а хоткей `⌃⌥Z` конвертирует слово
   под курсором.
5. Автозапуск: пункт «Запускать при входе» в меню трея или `easy_lang_switch install` (создаёт
   `~/Library/LaunchAgents/dev.easylangswitch.agent.plist` и сразу запускает демон, логи в
   `~/Library/Logs/easy_lang_switch.log`). Удаление: `easy_lang_switch uninstall` или снять галочку в трее.

### Приложение с иконкой (macOS)

Чтобы easy_lang_switch был обычным приложением в «Программах» / Launchpad, со своей иконкой:

```sh
./tools/make-app.sh                # соберёт dist/easy_lang_switch.app
./tools/make-app.sh ~/Applications # установит в ~/Applications (без sudo)
sudo ./tools/make-app.sh /Applications
open ~/Applications/easy_lang_switch.app      # или двойной клик в Launchpad
```

`easy_lang_switch.app` — это `LSUIElement`-приложение: в Dock иконки нет, при запуске появляется
только иконка `⇄` в строке меню. Перед запуском остановите `easy_lang_switch run` из терминала
(`Ctrl+C`), иначе второй экземпляр увидит `easy_lang_switch.lock` и сразу выйдет. Приложение
подписано ad-hoc с идентификатором `dev.easylangswitch.app`, поэтому при первом запуске
двойным кликом (не из терминала) macOS попросит выдать ему разрешение в
«Конфиденциальность и безопасность → Управление устройством и доступ к данным»
(пункт трея с предупреждением открывает эту панель). Автозапуск из трея или:

```sh
~/Applications/easy_lang_switch.app/Contents/MacOS/easy_lang_switch install
```

Иконка рисуется скриптом `tools/make-icon.py` (исходник —
`assets/icons/easy_lang_switch-1024.png`, готовый `assets/AppIcon.icns` уже в репозитории;
пересобрать: `python3 tools/make-icon.py assets/icons/easy_lang_switch-1024.png --icns assets/AppIcon.icns`).

### Linux

Сборка требует `pkg-config` и `libudev-dev` (evdev). Для работы нужен доступ к
`/dev/input/event*` и `/dev/uinput`:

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

Wayland: хоткей и ввод работают через evdev/uinput (не через X11-only API).
Чтение и запись клипборда — через `wl-clipboard-rs` (нужна поддержка
`wlr-data-control`/`ext-data-control` в композиторе, есть в wlroots, KDE, свежем
GNOME); иначе фолбэк на X11/XWayland-клипборд.

Трей на Linux работает через StatusNotifierItem (KSNI, без GTK): нужен хост
StatusNotifier (KDE, XFCE, Cinnamon, GNOME с расширением AppIndicator). Если трея
нет, демон не падает, а работает без иконки — хоткей и автозапуск доступны через
CLI.

Смена раскладки: рекомендуется поставить `xkb-switch` (`xkb-switch -s ru`).
Без него на GNOME используется штатная комбинация переключения (Super+Space),
в остальных окружениях переключение пропускается с предупреждением — тогда
поставьте `switch_after = false`.

## Конфиг

`~/.config/easy_lang_switch/config.toml` (или `$XDG_CONFIG_HOME/easy_lang_switch/config.toml`, путь из
`--config` / `EASY_LANG_SWITCH_CONFIG`):

```toml
[hotkey]
combo = "ctrl+alt+z"        # ctrl/alt/shift/meta (+ cmd, opt, super), буквы, цифры, f1..f12, space, pause и т.п.

[layouts]
pair = ["en", "ru-mac"]     # на Linux по умолчанию ["en", "ru"]
switch_after = true         # переключать системную раскладку после конвертации

[behavior]
target = "auto"             # auto | selection | word
max_word_len = 64
insert_method = "auto"      # auto/ax — через Accessibility, paste — всегда вставка
restore_clipboard = true    # возвращать прежнее содержимое клипборда

[exceptions]
words = ["npm", "git", "ssh"]  # не конвертировать (без учёта регистра)

[ui]
language = "auto"           # auto (язык системы) | ru | en
```

Интерфейс переведён на русский и английский: меню трея, предупреждение о разрешении,
вывод `doctor`, `install`/`uninstall`, `toggle` и установщика. Язык по умолчанию
`auto` — берётся системная локаль (macOS `AppleLanguages`, Linux `LC_ALL`/
`LC_MESSAGES`/`LANG`); принудительно: `language = "ru"` или `"en"`. Технические
логи и тексты ошибок остаются на английском.

Свои раскладки кладутся в `~/.config/easy_lang_switch/layouts/*.json` (тот же формат, что в
`assets/layouts/`); файл с существующим `id` заменяет встроенную раскладку.

## Трей и автозапуск

Меню иконки в системном трее:

- **Преобразовать слово** — то же, что хоткей (удобно, когда хоткей занят или не
  назначается).
- **Запускать при входе** — галочка: создаёт/удаляет LaunchAgent (macOS) или
  systemd user unit (Linux). Включение только регистрирует автозапуск на следующий
  вход и не запускает второй экземпляр; выключение не убивает текущий процесс.
- **Открыть конфиг…** — открывает `config.toml` в редакторе по умолчанию.
- **Выход** — завершает демон.

`easy_lang_switch run --no-tray` запускает демон без иконки. Второй экземпляр `easy_lang_switch run`
(например, при одновременном ручном запуске и LaunchAgent) обнаруживает блокировку
`easy_lang_switch.lock` рядом с конфигом и сразу выходит, поэтому хоткей не срабатывает дважды.

Трей можно отключить при сборке: `cargo build --release --no-default-features`
(останется только CLI и хоткей).

## CLI

```
easy_lang_switch [--config PATH] [--no-tray] [run]  # демон с треем (по умолчанию)
easy_lang_switch convert "ghbdtn"             # офлайн-конвертация, без приложений
easy_lang_switch convert "hello ghbdtn" --word
easy_lang_switch convert "привет" --from ru-mac --to en
easy_lang_switch doctor                       # разрешения, клипборд, раскладки, конфиг, автозапуск
easy_lang_switch toggle                       # конвертировать один раз (для хоткея DE)
easy_lang_switch install | uninstall          # LaunchAgent / systemd user unit (+ запуск/остановка)
```

`RUST_LOG=debug easy_lang_switch run` показывает, что именно прочитано, сконвертировано и куда
вставлено (полезно, если хоткей «молчит»).

`easy_lang_switch toggle` пригодится, если демону не выдают доступ к `/dev/input` (Wayland,
GNOME/KDE): привяжите его к собственной комбинации в настройках рабочего стола
(GNOME: Settings → Keyboard → Custom Shortcuts; KDE: System Settings → Shortcuts) —
фокус остаётся в приложении, и замена работает как обычно.

## Ограничения

- Приложения, не отдающие текст через Accessibility (часть Electron/Java, некоторые
  терминалы), обслуживаются фолбэком: `⌥⇧←` + `⌘C` + вставка. В совсем закрытых
  приложениях текст прочитать нельзя.
- На macOS хоткей перехватывается и «съедается» (до приложения не доходит). На Linux
  событие не подавляется без `EVIOCGRAB`, поэтому комбинация может сработать ещё и в
  приложении — выбирайте свободную.
- Смена раскладки на Linux зависит от окружения (см. выше).
- Большие документы на macOS: `AXValue` читается целиком при каждом нажатии; для очень
  длинных текстов возможны задержки.
- Если конвертировать нечего, при фолбэке на macOS слово может остаться выделенным.
- На Linux копирование для чтения текста идёт через `Ctrl+Insert` (а не `Ctrl+C`,
  который в терминале посылает SIGINT). В приложениях, где `Ctrl+Insert` не
  поддерживается, хоткей ничего не сделает.
- Цифры и символы, одинаковые в обеих раскладках, остаются как есть; «смешанные»
  слова конвертируются посимвольно.
- На неподписанном macOS-бинаре разрешение Accessibility привязано к пути и подписи:
  после переустановки в другой путь его нужно выдать заново (иногда помогает
  `tccutil reset Accessibility`).

## Что проверено

- `cargo test`: 47 тестов — конвертация (включая пунктуацию, регистр и обратимость),
  разбор хоткея, конфиг, границы слов, поток конвертации на mock-платформе, таблица
  клавиш, сопоставление macOS input source, запись/удаление LaunchAgent и выбор языка
  интерфейса.
- `easy_lang_switch convert`, `easy_lang_switch toggle`, `easy_lang_switch doctor` и `easy_lang_switch run` (с треем и без)
  запускались на macOS; второй экземпляр корректно выходит по блокировке.
- Linux-код собирается и проходит clippy (`cargo check/clippy --target
  x86_64-unknown-linux-gnu`), включая трей на KSNI.

Живьём (с выданными разрешениями и реальными приложениями) ещё не проверялись:
хоткей, чтение текста через AX/клипборд, вставка, клики по меню трея и запуск
LaunchAgent/systemd-юнита при реальном входе в систему — это требует ручной проверки
на целевой машине; `easy_lang_switch doctor` показывает, чего не хватает.

## Разработка

```sh
cargo test                              # ядро + поток конвертации + таблица клавиш
cargo clippy --all-targets
cargo fmt

# проверка Linux-кода без Linux-машины (нужен pkg-config-шим для libudev):
rustup target add x86_64-unknown-linux-gnu
cargo check --target x86_64-unknown-linux-gnu

# сверка русской раскладки macOS с системной:
cc -framework Carbon tools/dump-layout.c -o /tmp/dump-layout && /tmp/dump-layout
```

Структура:

```
crates/easy-lang-switch-core       раскладки, конвертер, границы слов, конфиг, парсинг хоткея
crates/easy-lang-switch-platform   trait Platform + macOS (AX/CGEvent/TIS) и Linux (evdev/uinput)
crates/easy-lang-switch-daemon     CLI (clap), поток конвертации, трей, i18n, установка сервиса
assets/                 раскладки, шаблоны сервисов, иконка приложения
tools/dump-layout.c     дамп раскладок macOS через UCKeyTranslate
tools/make-app.sh       сборка easy_lang_switch.app (macOS)
tools/make-icon.py      генерация иконки приложения
```
