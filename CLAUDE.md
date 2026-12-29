# Developer guide

A desktop layer for Windows 11 in native Rust, free and open source under the GPL-3.0. Requirements, design, limits and decisions are in `docs/`. Read the relevant one before changing behaviour, and add a row to the decision log in `docs/07-risks-and-decisions.md` when a decision changes.

## Commands (PowerShell)

| Task | Command |
|---|---|
| Lint, unit tests and release build | `tools\check.ps1` |
| Quick build for trying things | `cargo build --profile fast` |
| Run | `target\release\shell-layer.exe` |
| Stop, and restore the desktop | `target\release\shell-layer.exe --quit` |
| Desktop tests | `tools\test-dock.ps1`, `test-bar.ps1`, `test-looks.ps1`, `test-safety.ps1`, `test-notch.ps1`, `test-status.ps1`, `test-extras.ps1`, `test-media.ps1`, `test-launcher.ps1`, `test-startmenu.ps1` (our Start, and the Windows key), `test-settings.ps1`, `test-panel.ps1`, `test-overview.ps1`, `test-wallpaper.ps1` (changes the wallpaper for a few seconds), `test-taskbar.ps1` (moves the Windows taskbar and puts it back), `test-control.ps1` (`-Bluetooth` also switches Bluetooth), `test-cards.ps1` (sends itself a silent notification), `test-notes.ps1` (answers its own silent notifications and chooses tiles; runs beside your own copy), `test-power.ps1` (asks to restart and shut down, and cancels; `-Lock` also locks the PC), `test-edge.ps1` (the hidden taskbar stays away), `test-last.ps1` (also after the last window; minimises your windows for half a minute), `test-ambient.ps1` (the ambient screen and the companion; waits a minute for the PC to be idle) |
| Reads the Wi-Fi networks and Bluetooth devices around, prints no names | `cargo test -p platform nearby_live -- --ignored --nocapture` |
| Radios, brightness and volume without the desktop; moves the last two by 1% and back | `cargo test -p platform live -- --ignored --nocapture` |
| Counts the apps with an icon on the taskbar, prints no names | `cargo test -p platform live_background -- --ignored --nocapture` |
| Tracks, apps' volume, sound devices and Bluetooth without the desktop; plays a silent track | `cargo test -p platform live_lists -- --ignored --nocapture` |
| How long drawing takes, also after giving memory back, and what the pointer's movements cost us. Shows nothing | `cargo test --profile fast -p platform live_speed -- --ignored --nocapture`, or `live_moves` |
| Lists the names on your drives and follows changes in a folder of its own, prints only numbers | `cargo test --profile fast -p platform live_drives -- --ignored --nocapture` |
| Moves a tiny file of its own to the Recycle Bin, where it stays | `cargo test -p platform live_bin -- --ignored` |
| What the notifications in Windows' list offer, prints numbers and the apps' ids, no texts | `cargo test -p platform live_offers -- --ignored --nocapture` |
| Sends itself a silent notification that never pops up, and answers it; undoes what it registered | `cargo test -p platform live_press -- --ignored --nocapture` |
| What the installed apps offer in their menus, prints no names | `cargo test -p platform live_options -- --ignored --nocapture` |
| Finds and chooses a tab in a browser that nobody sees; `$env:SHELL_BROWSER` names another than Edge | `cargo test -p platform live_tab -- --ignored --nocapture` |
| Pictures of the bar and every panel in `target\pictures`, without showing a window | `cargo test -p bar -p notch -p control-center -p dock -p launcher -p start -p settings -p ui -p ambient -p companion pictures -- --ignored` |
| A real Claude Code against our hooks: listens for 100 seconds and denies every request. Start Claude Code yourself, with the hooks in a file for `--settings` and the same `SHELL_COPY` | `cargo test -p platform live_denies -- --ignored --nocapture` |
| Crash reports and their page in Settings (about a minute; shows a window and takes the focus, but doesn't use the mouse) | `tools\test-crash.ps1` |
| The pictures for the README and the Microsoft Store (`target\store-pictures`), from the ones above | `python tools\make-pictures.py` |
| The film of the notch for the README, from the same pictures in several themes (`$env:SHELL_THEME`). Says at its top what it needs | `python tools\make-film.py` |
| The companions in all moods, and their movements as strips of film, in `target\pictures` | `cargo test -p ui -p companion drawn_ -- --ignored` |
| Installs, updates and uninstalls a test version; shows nothing on screen and leaves your own copy alone | `tools\test-setup.ps1` |
| Uninstalling puts the real taskbar and wallpaper back, also after a crash (exit your own copy first) | `tools\test-leave.ps1` |
| Uninstalling the Microsoft Store package puts the desktop back too: installs a test package and removes it, about a minute (needs Developer Mode; exit your own copy first) | `tools\test-package.ps1` |
| The package for the Microsoft Store, or `-Test` for the files of a local one | `tools\package.ps1` |
| The setup program that people download, or `-Test` for a separate test version | `tools\setup.ps1` |
| What still stands in the way of a release | `tools\check-release.ps1` |
| The maintainer's page: problems, ideas, downloads and visitors, read from GitHub. `--token`, `--daily` and `--remove` set it up and undo that | `tools\admin.ps1` |
| Its tests, against a made-up GitHub; `--demo` shows it with made-up data | `python tools\admin\test_admin.py` |
| Source lines for a crash report | `tools\read-crash.ps1 <report.txt>` |
| After changing a dependency: the licence list in the app | `tools\make-licences.ps1` |
| Memory left behind by closed windows (about a minute, up to three for the control center and the notch, shows nothing on screen) | `cargo test --profile fast -p settings leaks -- --ignored --nocapture`, or `-p control-center`, or `-p overview`, or `-p notch`, or `-p ambient` |
| Cost of idling and hovering | `tools\stress-dock.ps1` |
| Memory after opening Settings again and again on screen; takes the focus | `tools\leak-settings.ps1` |
| What the glass costs in graphics and power | `tools\measure-glass.ps1` |
| Memory and processor over hours; doesn't use the mouse | `tools\soak.ps1 -Hours 24` |
| Smoothness and memory growth, starting time | `tools\measure.ps1`, `tools\test-start.ps1` |

Tests that use hidden windows skip themselves while a copy of the app runs. With `$env:SHELL_COPY = 'test'`, test builds go by another name and run beside it.
The desktop tests move the real mouse, so run them one at a time and leave the PC alone. **Ask the user first, every time.** They refuse to start during a call or while the PC is in use, and stop if someone moves the mouse. Don't work around that. They use the `fast` build unless `$env:SHELL_PROFILE = 'release'`.
`--data <dir>` keeps settings elsewhere, and `--split` treats one screen as two monitors with different scaling. `--look contrast,still` pretends Windows uses high contrast and no animations, and `--look solid` that transparency is off. `--timing` logs each step of starting and how long the launcher and overview take. `--only <text>` limits the overview to windows whose title starts with it, so tests never touch the user's windows. `--no-setup` skips the first-run questions. `--crash panic` or `fault` crashes on purpose. `--close` exits and waits, and `--uninstall` also undoes and deletes everything of ours: **without `--data` that means the user's own settings.** `--agent-hook` is what Claude Code starts, `--agent-hook codex` what Codex does, and `--agent-line` Claude Code's status line; with `--data`, their settings are only touched if `CLAUDE_CONFIG_DIR` or `CODEX_HOME` says where they are. `--startup` is what Windows starts, and leaves at once unless starting with Windows is on.

## Rules

- The name and addresses are only in `product.toml`. Use `shell_core::product`, never the text itself. Only README.md, HELP.md and PRIVACY.md repeat the name.
- The app sends nothing by itself. A web search or an email opens in the user's own program, and only when they choose it.
- Never copy code from projects without a licence, or under one that doesn't fit the GPL-3.0. Say where copied code is from, and keep its notice.
- What the app stores or sends is promised in `PRIVACY.md`. Change both together.
- `platform` is the only crate that calls Windows or uses `unsafe`. `core` holds rules that can be unit-tested. `dock`, `bar`, `notch`, `launcher`, `start`, `control-center`, `overview`, `ambient`, `companion` and `settings` don't depend on each other.
- Supported Windows APIs only. No code injection, keyboard hooks or forced hiding of the taskbar.
- Every callback posts an `Event`, and `platform::run` delivers them one at a time. Never do slow work in a handler; use `Worker` or the status thread.
- React to events; don't poll. The clock's one-minute timer is the only regular one, plus one a second while the music card or the notch is open and something plays, and the notch's own while its focus timer or stopwatch runs: once a minute, or once a second on their page, on Home and in the last minute. The ambient screen has one that waits as long as the user chose and one a minute while it is seen, and the companion looks at the pointer 20 times a second, but only while that moves, and blinks four times after it has come to rest.
- Always give back what we take from the desktop: reserved space and the taskbar setting, including after a crash. Whatever we change or store outside the program's folder must also be undone in `crates\app\src\leave.rs`, which uninstalling runs.
- Animations run in the compositor. Don't drive them from timers, and never let one repeat without an end: even unseen, it makes Windows draw all the time.
- Every control needs a name and role through `Access`, and must work from the keyboard.
- Logs never contain file names, window titles, media titles, device names, anything from notifications or anything from Claude Code or Codex.
