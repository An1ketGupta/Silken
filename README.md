<img alt="" src="docs/pictures/logo.png" width="96">

# Silken

A calm, polished desktop for Windows 11: a dock, a top bar, a notch, Start, a launcher, a Control Center and an overview of your windows, designed as one. Free and open source, in native Rust.

**[Download the latest version](../../releases/latest)** for Windows 11 (22H2 or later) on a PC with an Intel or AMD processor. Choose the file that ends in `-setup.exe`.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/panels-dark.png">
  <img alt="The Control Center, the music card, and the calendar with notifications" src="docs/pictures/panels-light.png">
</picture>

## What you get

| | |
|---|---|
| **Dock** | Your apps at the bottom, left or right, with live previews. Drop a file on an icon to open it. An arrow lists the apps that run in the background, so you can quit them |
| **Top bar** | The app in front, what's playing, network, volume, battery and time. It slides in at the top edge and hides again |
| **Notch** | What's playing, files and screenshots to keep at hand, copied texts, a focus timer, and Claude Code's questions |
| **Launcher** | `Alt+Space`: open an app, find a file or a setting, or work out a sum |
| **Control Center** | Wi-Fi, Bluetooth, brightness, the volume of each app, music, and a calendar with your notifications |
| **Overview** | `Ctrl+Alt+W`: every open window at once, as live pictures |

**16 themes**, each light and dark: Tide, Catppuccin, Tokyo Night, Dracula, Nord, Gruvbox, Rosé Pine, Solarized, One, Graphite, Eclipse, Phosphor, Neon, Blossom, Dune and Fern. Each has a wallpaper to go with it, if you want it.

Use all of them, or only the ones you like. Everything works from the keyboard, and follows your Windows settings for dark mode, contrast, transparency and animations.

## Installing

Open the file you downloaded. It installs only for you and doesn't ask for administrator rights.

**Windows may say "Windows protected your PC".** It does that with every new program that isn't signed by a publisher it knows, and ours isn't signed yet. If you got the file from [this page](../../releases/latest), choose **More info** and **Run anyway**. To check it first, compare its SHA-256 with the one listed beside it:

```powershell
Get-FileHash .\Silken-1.0.0-setup.exe
```

GitHub builds each setup program from the code you see here. More is in the [help](HELP.md).

## Leaving

**Exit**, in the menu at the top left, puts your taskbar and wallpaper back. **Uninstalling**, in Windows Settings under Installed apps, does that too, and deletes everything the app stored. It replaces no Windows files.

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
