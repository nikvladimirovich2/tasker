# Tasker

**English** · [Русский](README.ru.md)

A small, local, offline task manager for **Windows 10/11** and **Linux**, written in Rust with [egui](https://github.com/emilk/egui).
No accounts, no cloud, no telemetry, no network requests — your tasks live in one SQLite file on your computer.

![Tasker on Windows](docs/screenshots/windows-en.png)

## Features

- **Tasks:** title, description, 7 statuses (to do, in progress, waiting, paused, postponed, done, cancelled), priority, due date, repeat rule. A task without a due date is a *background* task.
- **Lists:** Today (including overdue), Upcoming, Background, On hold, Completed; search in titles and descriptions; overdue tasks are highlighted.
- **Quick add** with a tiny syntax: `Buy milk !1 @tomorrow 18:30`, `@in 2h`, `@31.12 10:00`, `@18:30`. Date keywords follow the UI language (English ones always work).
- **Repeating tasks** (RFC 5545 RRULE subset): daily, weekdays, chosen days of the week, monthly (day N or last day), yearly, every N days/weeks/months/years. "Done" moves the due date to the next occurrence — no copies; missed occurrences never pile up.
- **Reminders:** an early reminder X minutes before, at the due time, then every N minutes at most M times. After sleep or when the app was closed you get **one** summary instead of a flood.
- **Snooze buttons** "Done / +15 min / +1 hour / Tomorrow" in an always-on-top reminder window; on Linux also inside the desktop notification when the notification server supports actions.
- **Background:** system tray, autostart (minimized), single instance, global hotkey `Ctrl+Alt+N`, command line `tasker --add "text"` and `tasker --show`.
- **Data safety:** SQLite in WAL mode, daily backups (last 7 kept), JSON export/import, change history, recovery from a damaged database.
- **Languages:** English, Русский, Srpski (latinica / ћирилица), 中文（简体）— switch without restart. Chinese uses a system font, so the download stays small.

| | |
|---|---|
| ![Editor](docs/screenshots/windows-editor-sr.png) | ![Reminder](docs/screenshots/linux-reminder-ru.png) |
| ![Chinese UI](docs/screenshots/linux-zh.png) | ![Settings](docs/screenshots/linux-settings-ru.png) |

## Install

Download a package from [Releases](../../releases):

| System | Package |
|---|---|
| Windows 10/11 (x64) | `Tasker-<version>-setup.exe` (per-user, no admin rights) or `…-windows-x64-portable.zip` |
| Windows 10 1809+ / 11 | **Microsoft Store** as *Tasks schedule* (coming soon; how it is published: [docs/MICROSOFT_STORE.md](docs/MICROSOFT_STORE.md)) |
| Debian / Ubuntu 22.04+ | `sudo apt install ./tasker_<version>_amd64.deb` |
| Fedora / openSUSE | `sudo dnf install ./tasker-<version>-1.x86_64.rpm` |
| Any Linux x86_64 | `Tasker-<version>-x86_64.AppImage` (make it executable) or `.tar.gz` |

Uninstalling keeps your data. Chinese text on Linux needs a CJK font (e.g. `fonts-noto-cjk`).

## Where data lives

| | Windows | Linux |
|---|---|---|
| Database | `%APPDATA%\Tasker\tasker.db` | `~/.local/share/tasker/tasker.db` |
| Backups | `%APPDATA%\Tasker\backups\` | `~/.local/share/tasker/backups/` |
| Logs (7 days) | `%APPDATA%\Tasker\logs\` | `~/.local/share/tasker/logs/` |
| JSON export | Documents | `~/Documents` |

Settings are stored in the same database. `TASKER_DATA_DIR` overrides the data folder.

## Keyboard

| Keys | Action |
|---|---|
| `Ctrl+N` | Quick add |
| `Ctrl+F` | Search |
| `Ctrl+D` | Mark the selected task done |
| `Ctrl+1/2/3`, `Ctrl+0` | Priority high / medium / low / none |
| `Delete` | Delete (with confirmation) |
| `Esc` | Clear selection |
| Right click on a task | Status, priority, snooze, delete |
| Right click in a text field | Cut, copy, paste, select all |

## Build from source

```sh
# Linux build dependencies
sudo apt install libxkbcommon-dev libxkbcommon-x11-0 libwayland-dev libgl1-mesa-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev
cargo test --workspace
cargo build --release          # -> target/release/tasker(.exe)
```

Windows needs the MSVC Rust toolchain (Visual Studio Build Tools). SQLite is compiled from source (`rusqlite` with `bundled`).

Layout:

- `crates/core` — domain model, SQLite repository and migrations, RRULE, notification schedule, quick-add parser. No GUI or OS dependencies; fully unit-tested.
- `crates/app` — egui GUI, scheduler thread, tray, notifications, autostart, hotkey, IPC; OS-specific code in `platform::{windows,linux}`.
- `locales/*.ftl` — UI strings ([Fluent](https://projectfluent.org/)). `sr-Cyrl.ftl` is generated from `sr-Latn.ftl` by `python tools/gen_sr_cyrl.py`.
- `packaging/` — icons, `.desktop` file, Inno Setup script, AppImage `AppRun`, MSIX manifest and build script for the Microsoft Store (`packaging/msix`).
- `docs/` — design decisions (ADR), spec status, manual test checklist, roadmap (in Russian).

Developer flags: `tasker --lang zh --screenshot out.png [--view settings|editor|reminder]` opens the window with demo tasks in an empty data folder, saves a screenshot and quits — CI uses it on both platforms.

## Contributing

Bug reports and pull requests are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md). Security issues: [SECURITY.md](SECURITY.md).

## License

Copyright © 2026 nikvladimirovic.

Tasker is free software: you can redistribute it and/or modify it under the terms of the [GNU General Public License](LICENSE) as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version (`GPL-3.0-or-later`). It is distributed WITHOUT ANY WARRANTY.

Licenses of the bundled third-party libraries are listed in `THIRD_PARTY_LICENSES.html`, shipped in every package and generated in CI with `cargo-about`.
