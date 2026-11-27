# Contributing to Tasker

Thanks for helping! Issues and pull requests may be written in English or Russian.

## Reporting a bug

Open an issue with:
- Tasker version (`tasker --version` or Settings, bottom line) and OS (Windows 10/11, distro + desktop, X11/Wayland);
- what you did, what you expected, what happened;
- the log file if possible: `%APPDATA%\Tasker\logs` or `~/.local/share/tasker/logs` (`panic.log` if the app crashed).

Please do not attach your `tasker.db` — it contains your tasks.

## Pull requests

1. Keep the principles: local-only, offline, no telemetry, small binary (each package ≤ 15 MiB).
2. Business logic goes into `crates/core` with unit tests; GUI and OS code into `crates/app`.
3. UI strings go into **all** files in `locales/` (CI checks that every language has the same keys). Edit `sr-Latn.ftl` and run `python tools/gen_sr_cyrl.py` for the Cyrillic file.
4. Before pushing: `cargo fmt --all`, `cargo clippy --workspace --all-targets`, `cargo test --workspace`.
5. Use [Conventional Commits](https://www.conventionalcommits.org/) (`fix: …`, `feat: …`, `docs: …`) and add a line to `CHANGELOG.md` under "Unreleased".
6. Larger changes or deviations from the design: add an ADR to `docs/DECISIONS.md`.

By contributing you agree that your contribution is licensed under GPL-3.0-or-later.
