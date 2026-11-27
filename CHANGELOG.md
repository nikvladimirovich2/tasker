# Changelog

## [1.0.0] — 2026-11-28

First full release.

### Fixed
- Pasting into text fields did not work: neither Ctrl+V nor the right mouse button (#1). The clipboard is now enabled, and every text field has a right-click menu: Cut / Copy / Paste / Select all. Pasting into one-line fields joins the lines into one.

### Added
- `.rpm` package for Fedora/openSUSE (in addition to `.deb`, AppImage, `.tar.gz`).
- CI measures idle memory and CPU of the minimized app on Windows and Linux (see docs/STATUS.md).
- Release notes are taken from this file.

### Decided (questions from section 10 of the spec)
- A repeating task's next due date is counted from the planned due date, not from the completion time.
- Windows: action buttons stay in Tasker's reminder window; toasts are informational (ADR-001).
- Linux packages: `.deb`, `.rpm`, AppImage, `.tar.gz`; x86_64 only.

## [0.1.0] — 2026-11-27

MVP per the specification: tasks, statuses, priorities, due dates, repeat rules, notifications with snooze, tray, autostart, single instance, global hotkey, SQLite with backups and JSON export/import, four UI languages, packages for Windows and Linux.
