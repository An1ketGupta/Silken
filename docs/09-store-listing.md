# 9. Microsoft Store listing

What goes into each page of a submission in [Partner Center](https://partner.microsoft.com/dashboard), ready to copy. The steps before it are in the [launch guide](08-launch-guide.md#6-the-microsoft-store).

- **Package:** `tools\package.ps1` makes `target\package\Silken-Desktop-<version>.msix`
- **Pictures:** `python tools\make-pictures.py` makes `target\store-pictures`, after the pictures tests in [CLAUDE.md](../CLAUDE.md#commands-powershell)

## Pricing and availability

| | |
|---|---|
| Markets | All |
| Audience | Public |
| Discoverability | Available and discoverable |
| Schedule | As soon as possible, never stop |
| Price | Free, no trial |

## Properties

| | |
|---|---|
| Category | Utilities & tools |
| Does it access, collect or transmit personal information? | Yes. It reads things such as file names, only on the PC |
| Privacy policy | `https://github.com/An1ketGupta/Silken/blob/main/PRIVACY.md` |
| Website | `https://github.com/An1ketGupta/Silken` |
| Support contact | `https://github.com/An1ketGupta/Silken/issues` |
| Backups to OneDrive, and recording clips | Off. The privacy policy says that the data stays on the PC, and clips are for games |
| Accessibility declaration | Leave it off. We haven't tested against a guideline from start to end |
| System requirements | Leave them empty. The package itself asks for Windows 11, version 22H2, on x64 |

## Age ratings

Choose the group for utilities and other apps that aren't games. The true answers:

- No violence, fear, sex, nudity, bad language, drugs, alcohol, tobacco or gambling.
- People can't talk to each other or share content in it.
- It doesn't share where someone is, or other personal information, with anyone.
- It sells nothing.
- It isn't a web browser. A web search opens in the user's own.

## Packages

Upload the `.msix`. Tick only **Windows 10/11 Desktop**, and not the box for future device families.

## Store listing, English (United States)

**Product name:** Silken Desktop

**Description**

```text
Silken is a calm, polished layer for your Windows 11 desktop: a dock, a top bar, a notch, Start, a launcher, a Control Center and an overview of your windows, designed as one. Use all of them, or only the ones you like.

THE NOTCH
It comes out of the top edge when it has something to say, and goes away again. It shows what is playing, holds files you drop on it, runs a focus timer and a stopwatch, keeps your tasks and notes, and can keep the last things you copied. It can also tell you when Claude Code or Codex waits for your answer. The clipboard page and coding agents are off until you turn them on.

THE LAUNCHER
Press Alt+Space and type. It opens apps, finds any file on the drives in your PC, words inside documents and open windows, works out sums, and takes commands such as "lock" or "mute". Preview a file, rename it, or drag it out.

THE DOCK AND TOP BAR
Your apps are at the bottom, left or right, with live previews. The bar slides in at the top edge with the network, volume, battery and time.

THE CONTROL CENTER AND OVERVIEW
Wi-Fi, Bluetooth, brightness, the volume of each app, music, and a calendar with your notifications, which you can answer there. You choose the tiles. The overview shows every open window at once.

AMBIENT MODE AND A COMPANION
While you're away, your screens can show a clock on your theme's wallpaper, with your music, tasks or battery at a glance. A small friend at the bottom of the screen can follow the pointer and tell you when something waits. Both are off until you turn them on.

16 THEMES
Each has a light and a dark side, and a wallpaper to go with it if you want it.

SMALL AND QUICK
Silken is written in Rust, without a web view. It reacts to events instead of asking again and again, so it uses almost no processor time while you don't use it.

PRIVATE
No account, no advertising and no record of how you use it. What it knows stays on your PC, and it sends nothing by itself.

FREE AND OPEN SOURCE
The code is public under the GNU General Public License, version 3.

GOOD TO KNOW
- Silken hides the Windows taskbar only if you choose it. Exiting puts it back.
- To uninstall it, start in Silken's Settings, under About. That puts your taskbar and wallpaper back first.
- It is in English only, and needs Windows 11, version 22H2 or later, on a PC with an Intel or AMD processor.

Silken isn't made by or connected to Microsoft, Anthropic or OpenAI.
```

**What's new in this version:** leave it empty the first time. Later, take it from `docs\releases`.

**Product features**, one per field

```text
A dock with live previews of your windows
A top bar that slides in when you need it
A notch for music, files, tasks, notes and timers
A launcher that finds apps, files, documents, windows and settings
A Control Center for Wi-Fi, Bluetooth, brightness and the volume of each app
An overview of all open windows
An ambient mode with a clock, your music and your tasks
A companion in the color of your theme
Replies to notifications, right where they appear
A Start of its own, with pinned apps and recent files
16 themes, each light and dark
Everything works from the keyboard
No account, no advertising, and nothing is sent by itself
Free and open source
```

**Screenshots** from `target\store-pictures`, with their captions

| File | Caption |
|---|---|
| `1-desktop.png` | The dock, the top bar and the notch, with the Neon theme |
| `2-notch.png` | The notch: its first page, music, files, the clipboard, tasks and coding agents |
| `3-panels-dark.png` | The Control Center, the music card and the calendar with notifications |
| `4-themes.png` | 16 themes, each with a wallpaper of its own |
| `5-settings.png` | Choose a theme, a light or dark look and an accent colour |
| `6-panels-light.png` | The same panels in the light look |

**Store logos:** `poster-720x1080.png` as the 9:16 poster art, `box-1080x1080.png` as the 1:1 box art, `tile-300.png` as the 1:1 app tile icon, and `hero-1920.png` as the 16:9 super hero art.

**Short description**

```text
A dock, a top bar, a notch, Start, a launcher, a Control Center and an overview of your windows for Windows 11, designed as one. Free, open source, and nothing is sent by itself.
```

**Search terms**, one per field

```text
dock
launcher
notch
start menu
desktop customization
focus timer
clipboard history
```

**Copyright and trademark info**

```text
Copyright (C) 2026 An1ket Gupta and contributors. Windows is a trademark of Microsoft. Other names belong to their owners.
```

**Additional license terms**

```text
Silken is free software under the GNU General Public License, version 3: https://www.gnu.org/licenses/gpl-3.0.html. The source code is at https://github.com/An1ketGupta/Silken. You may use, study, change and share it under that license, which takes precedence over the Standard Application License Terms.
```

**Developed by:** An1ket Gupta

## Submission options

**Publishing hold:** "Don't publish this submission until I select Publish now". Microsoft can then check it while we test, and it goes live only when you choose **Publish now**.

**Why it needs `runFullTrust`**, at most 500 characters

```text
Silken is a classic desktop app (Win32, written in Rust). It shows a dock, a top bar and a launcher beside the user's other apps. For that it lists the open windows and switches between them, starts installed desktop apps, finds the user's files by name, and reserves space at the screen edge with the documented SHAppBarMessage. This is only available to an app with full trust. It never asks for administrator rights, installs no driver or service, and puts no code into other programs.
```

**Notes for certification**, on a page of their own: *Supplemental info*, *Additional Testing Information*

```text
No account or sign-in is needed, and nothing has to be online.

1. At the first start the dock appears at the bottom, and seven short questions open. "Skip" leaves them.
2. One question is whether to hide the Windows taskbar. It uses Windows' own auto-hide setting, only if the user chooses it, and exiting puts it back.
3. Alt+Space opens the launcher. Resting the pointer at the middle of the top edge opens the notch, and anywhere along the top edge brings the top bar in.
4. The menu at the left of the top bar has Settings and Exit. The dock's own menu (right-click) has Settings too.

Uninstalling: Settings, About, has an "Uninstall" button. It puts the taskbar and wallpaper back, exits, and opens Installed apps in Windows Settings. Uninstalling from Windows directly while the app runs puts them back too.

Starting with Windows is off until the user turns it on (StartupTask). Reading notifications (userNotificationListener) is off until the user turns it on, and Windows asks as well. The Wi-Fi and Bluetooth lists in the Control Center use wiFiControl, radios and bluetooth. The app sends nothing over the network by itself.
```

## Order of steps

1. In the submission, fill in the pages above and upload the package. The first one can't be sent by a script.
2. Under *Submission options*, choose the hold. Then **Submit for certification**. Microsoft says it takes up to three business days.
3. When it has passed and you are happy with the app, choose **Publish now**. Microsoft says it is visible after about 15 minutes.
4. If you find a problem first, cancel the submission, build a package with a higher version and send that.
