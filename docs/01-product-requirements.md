# 1. Product requirements

The name is **Silken**, chosen on 27 December 2026 and final. The project folder is still called Windows Shell Layer, a name we can't publish under because "Windows" is Microsoft's trademark. See [name options](06-open-source.md#name).

## The product

A light, polished desktop layer for Windows 11: a dock, top bar, launcher, control center and window overview that look and behave like one product. It runs on top of Windows and replaces no system files. It is free and [open source](06-open-source.md).

**Promise to the user:** your PC looks and feels better one minute after installing, and doesn't get slower.

## Who it is for

| User | What they want |
|---|---|
| **Looks-first user** | A beautiful desktop without assembling several tools |
| **Mac switcher** | A dock, quick search and window overview that feel familiar |
| **User with a modest laptop** | Polish that doesn't cost memory or battery |

It is not aimed at people who want tiling windows, scripting or deep theming. Seelen UI already serves them well.

## Goals

1. Install to working dock in under one minute, with no manual configuration.
2. Meet the [performance limits](03-architecture.md#performance-limits) in every release.
3. Never leave the user stuck: exiting puts the desktop back as it was.
4. Be free and open source, with code that others can understand, check and improve.

## Features by release

| Release | Contents |
|---|---|
| **1.0 (first public release)** | Dock, top bar, launcher, Control Center, window overview and settings |
| **1.1** | Themes |
| **1.2** | The new notch, a launcher that finds files, Codex |
| **1.3** | Ambient mode, the companion, answering notifications, a notch that can be moved |
| **Later** | A cleaner Windows, as far as it isn't built yet, and file preview |

## Requirements

"Must" items block their release. "Should" items can move to the next one.

### Dock

| ID | Requirement | Priority |
|---|---|---|
| D1 | Show pinned apps and running apps, with a dot under running ones | Must |
| D2 | Click to launch, focus or minimise. If an app has several windows, show a list to choose from | Must |
| D3 | Magnify icons smoothly under the pointer; can be turned off | Must |
| D4 | Pin, unpin and reorder by dragging | Must |
| D5 | Right-click menu: open windows, new window, pin or unpin, close | Must |
| D6 | Position at the bottom, left or right | Must |
| D7 | Always visible, always hiding, or hiding only while a window covers it | Must |
| D8 | Hide while a fullscreen app is in front | Must |
| D9 | Show the Recycle Bin, and open it on click | Should |
| D10 | Open a file by dropping it on an app icon | Should |
| D11 | Show live window previews on hover | Should |
| D12 | Show which app wants attention, also while the dock hides itself | Should |
| D13 | At the bottom, move up while a hidden Windows taskbar shows itself, and back afterwards | Should |
| D14 | While the Windows taskbar is hidden, a button that lists the apps with an icon there, opens and quits them, and shows the taskbar | Should |
| D15 | Quit an app that stays open behind such an icon from its own menu in the dock, too | Should |

### Top bar

| ID | Requirement | Priority |
|---|---|---|
| B1 | Show the active app's name, and the clock and date | Must |
| B2 | Show battery, network and volume status | Must |
| B3 | Hide while nobody uses it, so apps get the whole screen, and come when the pointer touches the top edge. As a choice, stay and reserve its own space | Must |
| B4 | Clicking a status item opens our Control Center, the clock our calendar, and what's playing our music card. With the Control Center turned off, the matching Windows control opens instead | Must |
| B5 | Menu with Settings, Lock, Sleep, Restart, Shut down and Exit | Must |
| B6 | Show on the main monitor or on all monitors | Must |
| B7 | Show the current track with play and pause. On the main monitor the notch does this while it is on | Should |
| B8 | Show which apps have notifications, if the user allows it | Should |

### Notch

| ID | Requirement | Priority |
|---|---|---|
| N1 | A notch in the middle of the top edge that shows what is playing, opens for the track, and is hidden while it has nothing to show. The pointer at the top edge then brings it out with the user's first name | Should |
| N2 | Say for a moment when the PC charges, the battery is low, or headphones connect | Should |
| N3 | Take files, say when something was copied, show new screenshots and downloads, hand them out again by dragging or copying, and pack them into an archive | Should |
| N4 | Clipboard history for texts, links, colors, files and pictures, with search and pins, off until the user turns it on. A focus timer with breaks, and a stopwatch | Should |
| N5 | Receive files from a phone over Wi-Fi with a QR code. Left out at your request on 26 December 2026 | Could |
| N6 | Show when Claude Code or Codex waits or is done, and allow or deny what it asks for. Only once the user has connected it, each on its own | Should |
| N7 | A click on what is playing goes to its window or browser tab. A cross hides the notch while it plays, and the pointer at the top edge brings it back | Should |
| N8 | Say which app wants attention when it flashes, and go to its window with a click | Should |
| N9 | A first page with the track, the timer and the next tasks, and buttons for all pages below the open notch | Should |
| N10 | Tasks with a day and a length, which the focus timer can work on, and notes with headings and checklists. Both stay on this PC | Should |
| N11 | Show how much of the plan of Claude Code and Codex is used, as far as they tell | Could |
| N12 | Keep the PC awake as long as the user wants | Could |
| N13 | Move the notch to the left or right along the top bar, by dragging or from a menu, and keep it there | Should |

### Launcher

| ID | Requirement | Priority |
|---|---|---|
| L1 | Open with a shortcut the user can change | Must |
| L2 | Find and open installed apps, tolerating small typos | Must |
| L3 | Find any file on the drives of this PC by any part of its name, without administrator rights | Must |
| L4 | Do calculations and unit conversions offline | Must |
| L5 | Offer web search in the default browser, only when the user picks it | Must |
| L6 | Rank frequently used results higher, storing history only on the PC | Must |
| L7 | Work fully from the keyboard | Must |
| L8 | Find Windows settings pages | Should |
| L9 | Offer what else Windows can do with an app: run it as administrator, open a new window, show where it is, open what was used in it lately, pin and uninstall. Start offers the same | Should |
| L10 | Show only one kind: apps, folders, documents, pictures, videos, music or code | Should |
| L11 | Find documents by the words in them, through the existing Windows Search index | Should |
| L12 | Open a web address that was typed | Should |
| L13 | Show what is in the chosen file or folder | Should |
| L14 | Copy, rename, drag out and recycle a file that was found, without ever replacing or losing one | Should |
| L15 | Find open windows, and texts that were copied while the user has the clipboard page on | Should |
| L16 | Carry out commands such as dark look, lock, mute and restart, and ask before anything that could lose work | Should |

### Ambient mode

| ID | Requirement | Priority |
|---|---|---|
| A1 | While nobody uses the PC, for as long as the user chooses, show the time and what they want to see on every monitor. Off until they turn it on | Must |
| A2 | The first key, click or real movement of the mouse brings the desktop back, with the keyboard where it was | Must |
| A3 | Never over a video, a call, a fullscreen app or the lock screen | Must |
| A4 | Three layouts, in the wallpaper and the colours of each of the 16 themes, and a dark one late in the evening | Must |
| A5 | Choose what is shown: battery, music, tasks, calendar, timer and agents | Must |
| A6 | Say so when Windows turns the screen off before it would come | Should |

### Companion

| ID | Requirement | Priority |
|---|---|---|
| K1 | A small figure at the bottom of the main screen, one of four, in the colour of the theme. Off until the user turns it on | Must |
| K2 | It shows what goes on: it watches the pointer, types along, listens to music, focuses, calls when an agent waits, runs dry with the battery, is glad about what is done, and sleeps | Must |
| K3 | It says who waits and goes there with a click, and can be told not to speak | Must |
| K4 | It can be dragged along the bottom, and stands on the dock where that is | Should |
| K5 | It knows that something is typed, never what, and costs nothing while nothing happens | Must |

### Settings

| ID | Requirement | Priority |
|---|---|---|
| S1 | Turn each piece on or off. A disabled piece isn't loaded | Must |
| S2 | Change size, position, accent colour and light, dark or automatic mode | Must |
| S3 | Turn on "start with Windows". Then we are there right after signing in, without the Windows taskbar showing first where that can be avoided | Must |
| S4 | At first run, ask before setting the Windows taskbar to auto-hide | Must |
| S5 | Restore the taskbar's original state on exit | Must |
| S6 | ~~Enter, view and deactivate a licence~~ Dropped: the app is free. About says so, and links to the source code | - |
| S7 | Turn on crash reports; off by default | Must |
| S8 | Take the accent colour and a little of the glass from the wallpaper, as a choice | Should |
| S9 | Choose a theme from pictures, in Settings and at first run. Each has a light and a dark side and a wallpaper, and is readable over any other | Must for 1.1 |

### Control Center, overview and preview

All of these are "Must" for the release shown.

| ID | Requirement | Release |
|---|---|---|
| C1 | Control Center: volume, laptop screen brightness, Wi-Fi, Bluetooth and media controls | 1.0 |
| C2 | Links to the Windows settings page for anything without a supported API, such as night light and focus | 1.0 |
| C3 | Volume of each app that plays sound, the sound devices, Wi-Fi networks to join, and Bluetooth devices to pair and connect, with their battery where Windows reports it | 1.0 |
| C4 | Music card in the colours of the cover: play, skip, move within the track, shuffle and repeat, as far as the player allows | 1.0 |
| C5 | Month calendar | 1.0 |
| C6 | Read, open, dismiss and clear notifications, and copy a sign-in code with one click. Off until the user turns it on | 1.0 |
| C7 | Answer a notification of any app that takes answers, and press its other buttons, in our own panel | 1.3 |
| C8 | A new notification comes as a card at the top in the user's theme, or only as the icon on the bar while "Do not disturb" is on | 1.3 |
| C9 | Ten tiles that the user chooses, four in sight and the rest by scrolling | 1.3 |
| O1 | Overview: all open windows as live previews; click to switch, with keyboard support | 1.0 |
| O2 | Close a window from the overview | 1.0 |
| P1 | Preview the file selected in File Explorer with a shortcut: images, text, PDF, audio and video | Later |
| P2 | Use the arrow keys to move to the next file | Later |

### Quality, for every release

| ID | Requirement |
|---|---|
| Q1 | Support screen readers, full keyboard use, high contrast and reduced motion |
| Q2 | Handle multiple monitors with different scaling, including plugging and unplugging |
| Q3 | Work offline, except for web search. Send nothing by itself |
| Q4 | English only at first, with all text kept in one place for later translation |

## What we are not building

| Excluded | Why |
|---|---|
| **App menus in the top bar** | Most Windows apps don't expose their menus in a common way, so it would work for a few apps and look broken for the rest |
| **Traffic-light buttons on other apps** | Needs code injected into other programs. That can crash them, alarm antivirus or anti-cheat software |
| **AI in the launcher** | Has a running cost for every user, and a free app has no income to pay it |
| **Plugins, and themes that contain code** | Large security and support burden. Themes made only of colours and other values are planned for 1.1 |
| **Windows 10** | Different visuals and double the testing |
| **Copies of Apple's icons, fonts, wallpapers or names** | Legal risk |
| **Switching the speakers or headphones in use** | Windows has no supported way for apps. We show them and open its page |
| **The menus of other apps' tray icons** | No supported API. We list the apps and can quit them, but for example a VPN's "Connect" is only in the taskbar, which "Show Windows taskbar" brings up |

## Success measures

These are targets, not forecasts.

| Measure | Target |
|---|---|
| Downloads in the first year, from GitHub | 5,000 |
| People other than us whose code went in, in the first year | 5 |
| Reported crashes still open after a month | None |

We don't collect usage analytics. These numbers come from GitHub.
