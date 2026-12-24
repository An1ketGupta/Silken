# Developer guide

A desktop layer for Windows 11 in native Rust. Requirements, design, limits and decisions are in `docs/`. Read the relevant one before changing behaviour, and add a row to the decision log in `docs/07-risks-and-decisions.md` when a decision changes.

## Commands (PowerShell)

| Task | Command |
|---|---|
| Lint, unit tests and release build | `tools\check.ps1` |
| Quick build for trying things | `cargo build --profile fast` |
| Run | `target\release\shell-layer.exe` |
| Stop, and restore the desktop | `target\release\shell-layer.exe --quit` |
| Desktop tests | `tools\test-dock.ps1`, `test-bar.ps1`, `test-looks.ps1`, `test-safety.ps1`, `test-status.ps1`, `test-extras.ps1`, `test-media.ps1`, `test-launcher.ps1`, `test-settings.ps1`, `test-panel.ps1`, `test-overview.ps1`, `test-control.ps1` (`-Bluetooth` also switches Bluetooth) |
| Radios, brightness and volume without the desktop; moves the last two by 1% and back | `cargo test -p platform live -- --ignored --nocapture` |
| Desktop tests from an installed package (needs Developer Mode) | `tools\test-package.ps1` |
| Memory left behind by closed windows (about a minute, shows nothing on screen) | `cargo test --profile fast -p settings leaks -- --ignored --nocapture`, or `-p control-center`, or `-p overview` |
| Cost of idling and hovering | `tools\stress-dock.ps1` |
| Memory after opening Settings again and again on screen; takes the focus | `tools\leak-settings.ps1` |
| Smoothness and memory growth, starting time | `tools\measure.ps1`, `tools\test-start.ps1` |

The desktop tests move the real mouse, so run them one at a time and leave the PC alone. **Ask the user first, every time.** They refuse to start during a call or while the PC is in use, and stop if someone moves the mouse. Don't work around that. They use the `fast` build unless `$env:SHELL_PROFILE = 'release'`.
`--data <dir>` keeps settings elsewhere, and `--split` treats one screen as two monitors with different scaling. `--look contrast,still` pretends Windows uses high contrast and no animations. `--timing` logs each step of starting and how long the launcher and overview take. `--only <text>` limits the overview to windows whose title starts with it, so tests never touch the user's windows. `--no-setup` skips the first-run questions.

## Rules

- `platform` is the only crate that calls Windows or uses `unsafe`. `core` holds rules that can be unit-tested. `dock`, `bar`, `launcher`, `control-center`, `overview` and `settings` don't depend on each other.
- Supported Windows APIs only. No code injection, keyboard hooks or forced hiding of the taskbar.
- Every callback posts an `Event`, and `platform::run` delivers them one at a time. Never do slow work in a handler; use `Worker` or the status thread.
- React to events; don't poll. The clock's one-minute timer is the only regular one.
- Always give back what we take from the desktop: reserved space and the taskbar setting, including after a crash.
- Animations run in the compositor. Don't drive them from timers.
- Every control needs a name and role through `Access`, and must work from the keyboard.
- Logs never contain file names, window titles or media titles.
