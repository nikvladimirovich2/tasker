# Changelog

## [1.0.2] — 2026-12-03

### Added
- Microsoft Store version **"Tasks schedule"** (MSIX). In the package: autostart through the package's startup task (the Settings checkbox controls it; if Windows' startup apps switched it off, the app says where to turn it back on), data in the package's `LocalState` folder (the tasks of an installed setup.exe version are copied on first start), toasts from the package, `tasker` command-line alias, the Store name in the window title and tray.
- CI builds the Store package (`msstore-msix` artifact), installs a test-signed copy and checks it runs as a package; renders 1920×1080 store screenshots in every language. Publishing guide: `docs/MICROSOFT_STORE.md`.
- Developer flags `--size WxH`, `--zoom F` (screenshots) and `--diag <file>` (packaging facts).

## [1.0.1] — 2026-11-28

### Fixed
- On a PC without OpenGL 2.0 (virtual machines, Remote Desktop, old graphics drivers) Tasker exited silently. It now shows an error message explaining what to do (Windows message box; zenity/kdialog or a notification on Linux).

## [1.0.0] — 2026-11-28

First full release.

### Changed
- License: **GPL-3.0-or-later** (0.1.0 was MIT). Third-party licenses ship as `THIRD_PARTY_LICENSES.html` in every package; the Windows installer shows the license.
- English README (Russian: `README.ru.md`), CONTRIBUTING, SECURITY, issue templates.

### Fixed
- Pasting into text fields did not work: neither Ctrl+V nor the right mouse button (#1). The clipboard is now enabled, and every text field has a right-click menu: Cut / Copy / Paste / Select all. Pasting into one-line fields joins the lines into one.

### Verified on a real PC (Windows 10, Russian keyboard layout)
- Ctrl+V and the right-click «Вставить» both paste into the quick-add field (Cyrillic and Chinese text).
- Second launch hands `--add "…"` / `--show` to the running instance; only one process stays.
- Minimized to the tray: ~50 MB working set, 0 ms CPU per minute; window appears in 0.8–1.0 s.

### Added
- Startup milestones and panics are written to the log (`logs/panic.log`); `TASKER_DISABLE=tray,hotkey,scheduler` for diagnostics.
- `.rpm` package for Fedora/openSUSE (in addition to `.deb`, AppImage, `.tar.gz`).
- CI measures idle memory and CPU of the minimized app on Windows and Linux (see docs/STATUS.md).
- Release notes are taken from this file.

### Decided (questions from section 10 of the spec)
- A repeating task's next due date is counted from the planned due date, not from the completion time.
- Windows: action buttons stay in Tasker's reminder window; toasts are informational (ADR-001).
- Linux packages: `.deb`, `.rpm`, AppImage, `.tar.gz`; x86_64 only.

## [0.1.0] — 2026-11-27

MVP per the specification: tasks, statuses, priorities, due dates, repeat rules, notifications with snooze, tray, autostart, single instance, global hotkey, SQLite with backups and JSON export/import, four UI languages, packages for Windows and Linux.
