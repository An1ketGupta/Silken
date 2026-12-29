<div align="center">

<img alt="" src="docs/pictures/logo.png" width="96">

# Silken

**A calm, polished desktop for Windows 11, written in Rust.**

A dock, a top bar, a notch, Start, a launcher, a Control Center and an overview of your windows, designed as one.

[![Check](../../actions/workflows/check.yml/badge.svg)](../../actions/workflows/check.yml)

### [Get it from the Microsoft Store](https://apps.microsoft.com/detail/9N2DFXK44B7D) · [Download the setup program](../../releases/latest/download/Silken-setup.exe)

For Windows 11 · about 4 MB · free · no administrator rights · [all versions](../../releases)

In the Microsoft Store it is called "Silken Desktop". Windows shows no warning for it, and the Store keeps it up to date.

<img alt="The desktop with the Neon theme: the top bar with the notch, and the dock with an icon growing under the pointer" src="docs/pictures/desktop.jpg">

</div>

## The notch

It comes out of the top edge when it has something to say, and goes away again. Drag it along the edge to where you like it.

<img alt="The notch shows music, a focus timer and tasks on its first page, then the track, tasks, notes, the clipboard, files, the timer and a question from Claude Code" src="docs/pictures/notch.webp">

- **Music:** what's playing, with its cover. A click goes to the app, or to the right tab in the browser.
- **Files:** drop them on it, and drag them out where you need them. New screenshots and downloads show up by themselves, and several can be packed into a ZIP archive.
- **Clipboard:** the last 50 texts, links, colors, files and pictures, with search. Off until you turn it on.
- **Focus timer, breaks and a stopwatch**
- **Tasks and notes:** with a day and a length, headings and checklists. They stay on your PC.
- **Claude Code and Codex:** see what they do, and allow or deny what they ask for, without changing windows, and how much of your plan is used. Off until you connect them.
- **Apps that want your attention:** the notch names them, and a click takes you there.

## Ambient mode and a companion

<img alt="Ambient mode in three themes: a clock with the date, and on one of them the music, the next tasks, the month and the battery" src="docs/pictures/ambient.webp">

While you're away, your screens show a clock on your theme's wallpaper, with your music, tasks, month or battery at a glance. You choose the layout, what it shows and after how many minutes.

<img alt="Two companions on the desktop: a drop is glad that a task is done, and a cat says that Codex waits, with a button that goes there" src="docs/pictures/companion.webp">

A small friend at the bottom of the screen follows the pointer, types along, and tells you when a task is done or Claude Code or Codex waits. A drop, a cat, a ghost or a robot, in the color of your theme.

Both are off until you turn them on in Settings.

## 16 themes, each light and dark

<img alt="The 16 themes: Tokyo Night, Dracula, Gruvbox, Nord, Blossom, Catppuccin, Solarized, Phosphor, Rosé Pine, One, Eclipse, Dune, Graphite, Fern, Tide and Neon" src="docs/pictures/themes.jpg">

Each has a wallpaper to go with it, if you want it.

## Everything else

| | |
|---|---|
| **Dock** | Your apps at the bottom, left or right, with live previews. Drop a file on an icon to open it. An arrow lists the apps that run in the background, so you can quit them |
| **Top bar** | The app in front, what's playing, network, volume, battery and time. It slides in at the top edge and hides again |
| **Start** | Your pinned apps, all apps and recent files. It can open with the Windows key |
| **Launcher** | Open an app, find any file on your PC, a word in a document or a setting, or work out a sum. Preview, rename or drag out what you found, switch to an open window, or type a command such as `lock` |
| **Control Center** | Wi-Fi, Bluetooth, brightness, the volume of each app, music, and a calendar with your notifications. You choose the tiles |
| **Notifications** | A new one comes as a card at the top, in your theme. Reply to a message there, or press the app's own buttons |
| **Overview** | Every open window at once, as live pictures |

Use all of them, or only the ones you like. Everything works from the keyboard, and follows your Windows settings for dark mode, contrast, transparency and animations.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/panels-dark.png">
  <img alt="The Control Center, the music card, and the calendar with notifications" src="docs/pictures/panels-light.png">
</picture>

<sub>The pictures show made-up music, files and messages, and example app icons. Your dock shows your own apps.</sub>

## Small and quick

It is native Rust, with no Electron and no web view. It reacts to events instead of asking again and again, and Windows' own compositor runs the animations.

| | |
|---|---|
| Download | About 4 MB |
| Memory at rest, with everything on but the companion | About 20 MB |
| Processor at rest | 0% |
| Launcher, from the shortcut to the screen | 5 to 15 ms |
| Dock, from starting the app to the screen | 0.2 to 0.5 s |

Measured in December 2026 on one Windows 11 PC with 24 GB of memory. [How, and what is still open](docs/04-roadmap.md).

## Shortcuts

| | |
|---|---|
| `Alt+Space` | Launcher |
| `Windows` | Start, if you let Silken hide the Windows taskbar |
| `Ctrl+Alt+N` | Notch |
| `Ctrl+Alt+C` | Control Center |
| `Ctrl+Alt+W` | Overview |
| `Ctrl+Alt+D` | Dock |
| `Ctrl+Alt+B` | Top bar |

## Installing

You need Windows 11, version 22H2 or later, on a PC with an Intel or AMD processor.

[Download the setup program](../../releases/latest/download/Silken-setup.exe) and open it. It installs only for you and doesn't ask for administrator rights.

Or get [Silken Desktop from the Microsoft Store](https://apps.microsoft.com/detail/9N2DFXK44B7D). It is the same app under a longer name. Windows shows no warning for it, and the Store brings new versions.

**With the setup program, Windows may say "Windows protected your PC".** It does that with every new program that isn't signed by a publisher it knows, and ours isn't signed yet. If you got the file from [this page](../../releases/latest), choose **More info** and **Run anyway**. To check it first, compare its SHA-256 with the one listed beside it:

```powershell
Get-FileHash .\Silken-setup.exe
```

GitHub builds each setup program from the code you see here. More is in the [help](HELP.md).

## Leaving

**Exit**, in the menu at the top left, puts your taskbar and wallpaper back. **Uninstalling**, in Windows Settings under Installed apps, does that too, and deletes everything the app stored. If you got it from the Microsoft Store, start with **Uninstall** in Silken's own Settings, under About ([why](HELP.md#if-you-got-it-from-the-microsoft-store)). It replaces no Windows files.

## Privacy

There is no account, no advertising and no record of how you use it. It sends nothing by itself and doesn't even look for updates. The [privacy policy](PRIVACY.md) lists everything it reads and stores.

## Building it yourself

You need Windows 11, [Rust](https://rustup.rs) with the MSVC tools, and the Windows SDK.

```powershell
cargo build --release
.\target\release\shell-layer.exe
```

`tools\setup.ps1` builds the setup program. Developer notes are in [CLAUDE.md](CLAUDE.md), and the plans and decisions in [docs](docs/07-risks-and-decisions.md).

## Taking part

Bug reports, ideas and code are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) says how, and [SECURITY.md](SECURITY.md) where security problems go.

## Licence

Copyright (C) 2026 An1ket Gupta and contributors. This program is free software under the [GNU General Public License, version 3](LICENSE). You may use, study, change and share it. If you pass on a changed version, it must stay under the same licence, with its source code. It comes without any warranty. Please give a changed version another name.

The parts others wrote are listed with their licences in [licences.txt](crates/app/licences.txt). Windows is a trademark of Microsoft, which has no part in this project.
