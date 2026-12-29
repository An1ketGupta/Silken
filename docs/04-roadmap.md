# 4. Roadmap

Each milestone ends with something you can run. The next one starts only when its "done when" list is met. M9 is the exception: it starts on the first day, because it waits for other people. From M7 on, [the time each part takes](#time) is an estimate.

| Milestone | Result | Size | Release |
|---|---|---|---|
| **M0** | Risky ideas proven, direction confirmed | Small | - |
| **M1** | Working dock | Large | Private |
| **M2** | Top bar | Medium | Private |
| **M3** | Launcher and complete settings | Large | Private |
| **M4** | Control Center | Medium | Private |
| **M5** | Window overview | Medium | Private |
| **M6** | Crash reports, packaging and website | Medium | Private |
| **M7** | The look: as good as the approved mockup, or better | Large | Beta |
| **M8** | Performance and reliability: measured, not assumed | Medium | Beta |
| **M9** | Setup program, public repository, test and launch | Medium | **1.0, first public release** |
| **M10** | A choice of themes | Medium | 1.1 |
| **M11** | A cleaner Windows around our pieces | Medium | 1.2 |
| **M12** | File preview | Medium | Later |

Control Center and the window overview come before the first release because [another project](06-open-source.md#similar-projects) already offers a dock, top bar and search.

**On 26 December 2026 the app became [free and open source](06-open-source.md).** The trial, licence keys and shop that M6 had built were taken out again. Results below from before that day still mention them.

## Progress

As of 2026-12-26, M0 to M8 are built and nothing is released. You approved the look, so M7 is done. M8 waits for a PC with 8 GB, and for a 24-hour run once the look and behaviour are final. A shorter run found no leak. See [M7 and M8](#m7-and-m8-results). As of 2026-12-24, every "Must" and "Should" requirement for the dock and bar is built. The launcher, settings and first-run setup (M3) are also built and pass their tests on screen. M0 to M2 are not finished by their "done when" lists, because the remaining items need the user or other hardware.

### M7 and M8 results

Measured on 25 December 2026 on the release build, on the same PC (24 GB, Windows 11 26H2, 1920 x 1080 at 125%).

| Measure | Result | Limit |
|---|---|---|
| Idle memory after five minutes, everything on | 11 MB | 60 MB |
| Idle processor, over five minutes | 0.0005% of the PC | 0.1% |
| Startup to visible dock | 0.45-0.48 s for a new copy, 0.20-0.34 s later | 1 s |
| Dock icons complete | 0.3 s after the dock, from the second start on. The first time ever, over a second | - |
| Late frames while hovering | None of 581. Our own processor use: 3.3% of one core | 1% |
| Late frames of the overview, over the last runs | 1.2-1.8%. With the new cards 3.6%, in one run on the `fast` build on 26 December | 5% |
| Launcher shortcut to visible | 5-15 ms | 100 ms |
| Launcher work per key press | At most 4.7 ms | 50 ms |
| Memory after using dock, bar and launcher | 26 MB | 60 MB |
| Memory after 50 openings of Settings | 25.9 MB after 7, 26.4 MB after 50, so it levels off | Level |
| Memory over 120 openings of the overview with 20 windows | 13-16 MB, level. With the new cards 19-21 MB, level, on the `fast` build on 26 December | Level |
| Program size, with 0.7 MB of wallpaper | 2.7 MB; the package is 1.8 MB | 15 MB |

**What the glass costs** (`tools\measure-glass.ps1`, three rounds)

| | Without our app | Glass | Solid colour |
|---|---|---|---|
| Nothing moves: graphics processor | 0% | 0% | 0% |
| Something always moves behind the bar and dock: graphics processor | 17% | 21% | 18% |
| The same: Windows' drawing process, of one core | 6-8% | 8-9% | 5-8% |

The chip's own power meter showed no difference between them beyond its usual swings of about 2 W. Battery life itself was not measured, because the PC was plugged in.

| Item | State |
|---|---|
| V1 to V10 | Done. You approved the look on 25 December 2026 |
| F1 | Done, with a limit of 8% extra |
| F2, F3, F5, F8 | Done |
| F4 | **Open: 24 hours on the final build.** A [shorter run](#the-run-of-25-and-26-december) found no leak |
| F6 | Done. After a fault or panic the app is gone within 0.1 s instead of 10 to 17 s |
| F7 | Done, 37 checks in `test-taskbar`. Before, our bar covered a taskbar at the top |
| F9 | Done, except that turning the screens off was not tried for real |
| F10 | Not built, because there is nothing to gain: background work takes 0.9 s of processor time after a start, then none |
| F11 | **Open: needs another PC** |

Found on the way: the hidden launcher had a blinking text cursor that never stopped, so Windows drew the whole screen 60 times a second all the time. Without it, Windows' drawing process went from about 5.5% of a core to under 0.6% at rest.

All desktop tests pass on this build: `test-dock` 25, `test-bar` 18, `test-looks` 6, `test-safety` 22, `test-status` 4, `test-extras` 14, `test-media` 7, `test-launcher` 25, `test-settings` 39, `test-panel` 13, `test-overview` 23, `test-control` 18, `test-wallpaper` 7, `test-taskbar` 37, and `test-licence` 30. Some needed a second try, because the pointer slipped or another window had the keyboard.

**Not tested:** the installed package (`test-package` needs Developer Mode, which is off), the dock coming back once nothing covers it (your own maximised window was always there), Narrator, a real second monitor, a real Explorer restart, and switching Wi-Fi. After a real sleep the app ran on with everything in place, but nobody looked at the screen for faults.

### The run of 25 and 26 December

Stopped early at your request. It covers 13.8 hours on the clock, of which the PC was awake for 8.7. At 07:31 it went onto battery, slept, and hibernated until 12:37. The app was used between about 00:15 and 01:45.

| | Result | Limit |
|---|---|---|
| Memory, five minutes after the start | 13.9 MB | 60 MB |
| Highest, while in use | 29.1 MB | 60 MB |
| Left alone, 02:24 to 07:24 | Level at 12.5-12.6 MB | Under 5 MB of growth in 24 hours |
| Processor while awake, use included | 0.004% of the PC | 0.1% |
| Windows handles | 700 at the start, then level at 877-879 after use | None |

- The extra handles are Windows parts that load once, for file search, the app list and icons. Repeating the same searches and readings added none.
- `tools\soak.ps1` needs two changes before the final run. It counts hours asleep as part of the 24, and it compares only the first and last reading, so using the app near the end can fail the run without a leak.
- The Settings leak check fails on "redrawing in bursts", twice out of two. It is too short: over 1,680 bursts, memory rose to 28 MB for a while and ended at 18 MB. The Control Center check failed once beside another build, then passed twice alone.

### After M8: feel

Built on the branch `feel` on 2026-12-26, after looking at [Smooth](https://github.com/fursonek/smooth) and trying the app with six others: an attention mark in the dock (D12), a way to keep the taskbar down, colours from the wallpaper (S8, taken from M10), and livelier motion.

Lint, unit tests and the release build pass; the program is 2.8 MB. The dock's marks and hop, a menu growing and a bar piece changing its width were checked frame by frame in windows outside the screen. 960 hidden openings of the Control Center left no memory behind. The new accent was tried on one real wallpaper.

It was also photographed on the real desktop for under a minute, beside the 24-hour run (F4): the glass with the wallpaper's colour in light and dark, the Control Center growing from its button, the menu, the new choice in Settings, and the attention mark. The pictures show that Windows' hidden taskbar starts to come up about 0.1 s after an app flashes, and covers the lower half of a dock at the bottom, with the mark.

So the dock now moves up above the taskbar and back (D13). How Windows moves its taskbar was measured, and the rule has a unit test.

It was then filmed on the desktop: the dock went up 60 pixels with the taskbar, stayed clear of it with its mark in view, and came back to the same place. On the way back it was ahead of the taskbar and lay over it for a moment, so it now takes 400 ms.

The desktop tests of every piece this changed pass on the `fast` build: `test-dock` 29, with the new checks for attention and for moving above the taskbar, `test-bar` 18, `test-looks` 6, `test-panel` 13, `test-settings` 39, `test-launcher` 25, `test-overview` 23 and `test-wallpaper` 7. While the overview opened, 1.7% of the frames were late. `test-dock` skipped the dock coming back once nothing covers it, as a maximised window of the user's was there. `test-bar` needed a second try, because the pointer slipped.

**Open:** the slower way back hasn't been seen yet. The 24-hour run (F4) must be repeated with this version: the last one ended after 14 hours, and the PC slept for part of it. Also open: how smooth it is, what the shell messages cost over a day, and whether the Windows option really keeps the taskbar down here. One user on Microsoft's forum says so.

### After M8: cards

Built on `feel` on 2026-12-26, after looking at [Refract](https://x.com/ffddxx15931/status/2136638052982259911): a more solid look with clear cards, the music card (C4), pages for sound and Bluetooth (C3), separate groups on the bar, the calendar (C5), and notifications with sign-in codes (C6, B8).

Lint, unit tests and the release build pass; the program is now 3.2 MB. 720 hidden fillings of the panels, through all five views, left no memory behind. With a silent track, moving it, repeat and the volume of an app worked, and the paired devices were found in 0.1 s. The panels and the bar were drawn to pictures without a window, in light and dark.

On the desktop, 137 checks pass in all eight tests: `test-cards` 23, `test-bar` 18, `test-panel` 15, `test-control` 18, `test-looks` 6, `test-status` 4, `test-extras` 14 and `test-settings` 39. Their pictures showed the Control Center cut off, although every check passed: a panel whose contents changed while it opened stopped growing. The fault came with the springs. It was filmed outside the screen in 24 cases, fixed, and `test-panel` now looks for it and passes.

`test-cards` found that Backspace didn't return from a page: windows without a text field never got that key. That is fixed, with a unit test that sends the key to a hidden window. The test now runs to its end: music, Sound, Bluetooth, "Dark look", the calendar, and a notification with a code.

**Open:** `test-bar`, `test-control`, `test-looks`, `test-status`, `test-extras` and `test-settings` ran before the last two fixes. Whether Windows announces new notifications to the installed package, as its documentation says; outside a package it doesn't, and we look once a minute instead. The battery of a real Bluetooth device, as none was connected.

**Two branches in one:** on 2026-12-26 the lists of networks and devices and the guarded taskbar edge, built on `taskbar-and-nearby`, were put together with this on `combined`. Both had a Bluetooth page. Now there is one, in the new look, which pairs, connects and shows the battery, and a Wi-Fi page like it. Reading both lists works on the development PC. Both pages were drawn to pictures, also with a password being typed and a device asking a question. Lint, 169 unit tests and the release build pass.

The memory test of the panels compared only two rounds, which differ by up to 13 MB by chance, so it failed now and then. It now takes the trend through 22 rounds, with the same limit of 20 KB. It gives 1.5 KB for opening and 6.6 KB for changing, and 31 KB for a copy that leaves 30 KB behind on purpose.

On the desktop, `test-control` 22, `test-cards` 25 and `test-edge` 18 pass on the combined version. `test-cards` needed a second try, because the pointer slipped back a step by itself.

**Open after that:** the other desktop tests on the combined version. Joining a network, a wrong password, pairing, connecting headphones, and the package with its new permissions.

### After the merge: everything together

On 26 December 2026 the overview, the cards, the taskbar work and the notes of the long run came together in `main`. The desktop tests ran on the release build, in two parts:

| Version | Tests | Result |
|---|---|---|
| `695901d` | `test-overview` 31, `test-dock` 29, `test-bar` 18, `test-panel` 15, `test-taskbar` 37 | All 130 checks pass. While the overview opened, 1.9% of the frames were late |
| The same, with the trial and licence taken out | `test-settings` 38, `test-looks` 6, `test-status` 4, `test-extras` 12 of 14, `test-launcher` 25, `test-wallpaper` 7, `test-safety` 22, `test-media` 7 | 121 pass, 2 fail |

The two failures are both about dropping a file on an icon, and no file was dropped: the test stalled for about two minutes, and its drag window had closed by then. What stalled isn't known. The test now refuses to drag without that window and says when listing our controls takes long.

**Open:** `test-extras` again, for dropping files. Two more tries stopped after a few seconds, because the test took its own pointer for a person's before its first click. That is fixed, but not proven in a run yet. `test-control`, `test-cards` and `test-edge` last ran before the overview was merged. `test-dock` skipped the dock coming back, because a maximised window covered it.

### After the merge: the notch

Built on the branch `notch` on 26 December 2026. You asked for it after seeing [Pipnotch](https://x.com/lukecodez/status/2136748479871607226) and approved these stages. We took ideas from Pipnotch and similar apps, and no code or artwork.

| Stage | Result | State |
|---|---|---|
| **1. The notch** | The shape, opening and closing, its first page with music, battery and switches, news about the battery and headphones, and its page in Settings | Built. You approved its look on 28 December 2026, with the new first page |
| **2. Files and screenshots** | Drop files in and drag them out, and new screenshots appear. PDFs, converting, resizing and shrinking pictures were left out at your request | Built |
| **3. Clipboard and timer** | History with search and pins, a focus timer and a stopwatch | Built |
| **4. Files from a phone** | A QR code opens a page on the phone, which sends files over Wi-Fi | Left out at your request |
| **5. AI agents** | See when Claude Code waits, and allow or deny from the notch | Built |

`tools\test-notch.ps1` ran on 26 December 2026 with the `fast` build: all 18 checks pass. Its pictures showed that the ring for the keyboard couldn't be seen on the white play button. It now lies around it, and in the music card and the Control Center too. The second run, with the files, passed all 26 checks and showed that ring on the screen. It dragged a file out to another window and one in from there, and noticed a new picture in the Screenshots folder.

The third run, with the timer, passed 33 of 34 checks. While the timer counted, the notch came in front of the overview each second and took the pointer there. It now keeps its place among the windows, which a unit test checks; the fourth run stopped before it got there. It stopped early at the search field: after the click, another window still had the keyboard. The field now takes it the way the launcher does. The run also showed that the bar came in front of the notch just after starting, so the notch didn't open; the bar keeps its place now. The fifth run passed all 41 checks, with all three fixes and the copied texts.

**Changed on 26 December 2026** at your request, on the branch `flexible-bar`: the top bar hides while nobody uses it, the notch is hidden while it has nothing to show and follows the light or dark look, it has the vertical music card again, and the switches, the battery and Settings are gone from it. Unit tests, hidden windows and pictures in all looks pass. On the `fast` build all 29 checks of `test-bar` pass, among them the bar coming, staying and going, and its corner beside a maximised window. `test-notch` passed 31 of 35. The pictures showed that the four others were mistakes of the test: its resting place lay on the music card, which is higher now, and it expected the files where the notch opens on the running timer. Both are corrected, and the second run passed all 36 checks. Both runs skipped the copied texts, because there was more than text on the clipboard, and nobody has seen the light notch on a real screen yet. `test-cards` and the others haven't run with these changes.

Stage 5 was tried with a real Claude Code 2.1.354 on 26 December 2026, without the notch on screen: its request came in, "deny" went back, and it didn't run the command. That session had our hooks only on its command line, so the user's settings weren't touched.

The sixth run, on 27 December 2026 with the new page, passed all 45 checks. A made-up Claude Code got "allow" and "deny" from real clicks, and a double click didn't allow the next request. The part with copied texts was skipped, because the clipboard held more than text; it passed in the fifth run.

**Added on 28 December 2026** at your request: Codex beside Claude Code, a new page for both, and the notch says which app flashes. Tried with a real Codex 0.179.0 and a made-up model, without the notch on screen: its requests came in, and "deny" went back and stopped the command. It also said when it began, used a tool, was done and ended. `test-control`, `test-bar`, `test-dock` and `test-notch` pass on the `fast` build, the last one together with the launcher's changes of the same day. It needs nothing else to be playing. **Open:** the notch naming an app that flashes on a real screen, connected without the internet, a connected Bluetooth device, Codex in a terminal window, and starting right after a restart.

**Open for stage 5:** "allow" with a real Claude Code; whether its own question can be answered in the terminal while the notch shows it, which its documentation doesn't say; and finding its window in Windows Terminal and VS Code.

Both came together on 27 December 2026: the page for Claude Code has its button beside the others at the top, and a request brings the hidden notch out. Unit tests, hidden windows and pictures pass.

**Added on 27 December 2026** at your request: a click on what is playing goes to its window or tab, and a cross hides the notch (N7). A test chooses tabs in Edge, Chrome and Brave on a desktop that nobody sees. `test-notch` passed 56 of 57 checks on the `fast` build, among them all the new ones and the page for Claude Code on the combined version. The other one was a mistake of the test: it expected the copied texts where the notch opens on the running timer. It is corrected, but hasn't run again. **Open:** going to a player hasn't been tried on the real desktop, nor with Firefox, Spotify or a second virtual desktop.

**Added on 27 December 2026** at your request, on the branch `notch-idle`: the hidden notch comes out with your first name when the pointer is at the top edge or the bar slides in, and it says "Copied" when you copy something. Unit tests, hidden windows and pictures in all looks pass. **Open:** `test-notch`, which now checks both, hasn't run with these changes.

**Open for stage 3:** the menu of a copied text, and a timer that ends while the PC sleeps. The test for noticing copies runs on a hidden clipboard of its own, so it never touches the user's. Pinned texts are gone after exiting, because nothing copied is stored; whether they should stay is up to you.

**Open for stage 2:** a real screenshot with the Snipping Tool, dragging from and to Explorer and onto a dock icon, the menu of a file, and copying and pasting files.

**Open for stage 1:** the short messages about the battery and headphones and the floating shape on a real screen, and a second monitor. `test-bar` and `test-cards` now turn the notch off first and haven't run since.

**Changed on 28 December 2026** at your request, on the branch `notch-redesign`, after you saw [Yado Notch](https://github.com/odaynoman/Yado): a first page, buttons for the pages below the notch, a taller notch with one kind of tile, a closed notch in three parts, a ruler for the timer, more kinds in the clipboard, tasks, notes, breaks, downloads, archives, keeping the PC awake, past alerts and how much of a plan is used. We took ideas from it, and no code or artwork. Unit tests, hidden windows and pictures in all looks pass. **Open:** `test-notch`, adapted to the new pages, hasn't run yet; the limits of a real Claude Code and Codex; and the moving picture in the README, which still shows the old notch.

**Added on 28 December 2026** at your request, on the branch `notch-desktop-fixes`: the notch can be moved along the top edge (N13). Unit tests and a hidden notch that is dragged pass. `test-notch` ran on the `fast` build the same day: 73 of 74 checks pass, among them those for dragging it. The other one expects the page of the running timer, but the notch opens on the page used last if there is something on it, as the design says. **Open:** correcting that check, dragging the open notch on a real screen, and what the wider picture window costs.

**Corrected on 28 December 2026:** a click on a Codex session now goes to its window. Tried with two windows of VS Code and a hook whose parent had ended, as in Codex's background program. **Open:** a click with a real Codex session, and Codex in Windows Terminal. In an editor the click brings the window to the front, not the terminal inside it.

**Changed on 29 December 2026** at your request: all pages of the notch are as high as Home, 268 px. Unit tests, hidden windows and pictures in all looks pass, and opening it again and again leaves no memory behind. The outdated check of `test-notch` is corrected. **Open:** `test-notch` with these pages on a real screen.

**Measured on 29 December 2026** on the installed 1.3.0, a few minutes after starting and with the dock, bar, launcher, notch and ambient mode on: 32 MB (private working set) and 0.1% of one core while the PC was in use. The README said 13 MB, which was the dock and the bar alone. `test-setup` passes all 17 checks with this version.

**Version 1.3.1, 29 December 2026:** clears notifications at once and is lighter. The installed copy with the same pieces on used 18 MB after 15 minutes of use. On the real screen, `tools\measure.ps1` gave the same frames as before (typical 16.7 ms, 99% within 18.0 ms, one late in 482), and 14.3 MB instead of 16.5 after four rounds of use. **Open:** hiding a covered dock with the new listener on a real screen, and `test-notes`.

**Version 1.3.2, 29 December 2026:** a step for the dock and the top bar in the first run. Unit tests and pictures pass, and you tried the installed copy. It is the latest version on GitHub and in the Microsoft Store, both checked the same day. The program that the Store installs is the one from our package, byte for byte. **Open:** `test-settings`, which walks through the new step.

### After the notch: ambient mode and the companion

Built on 28 December 2026 at your request, on the branch `notch-desktop-fixes`, after you approved the drawings (A1 to A6, K1 to K5). Unit tests, hidden windows and pictures of everything pass: the ambient screen in all 16 themes and three layouts, and the companion in four designs, eight moods and all themes. Opening the ambient screen 120 times leaves no memory behind. `tools\test-ambient.ps1` ran on the real screen the same day, with all 15 checks passing. Its pictures and results still showed two flaws: the companion covered the last icon of the dock, and took mouse use for typing while a terminal printed text. Both are corrected, and the repeated test passes all 18 checks, three of them new. You tried it on your PC that evening and approved it. **Open:** several real monitors, typing in different apps, and the cost of following the pointer.

### After the notch: background apps

Built on 27 December 2026, because apps such as WhatsApp and Tailscale could only be closed from the hidden taskbar. An arrow in the dock lists them (D14), and they can be quit from there or from their menu in the dock (D15).

Unit tests start small programs that quit when asked, only hide, refuse, or hang: the first is gone in 0.05 s, and the others stay until they are ended by force.

`test-edge` ran twice on 27 December with the release build. The first run failed a check about Ctrl+Esc and stopped before it reached the arrow. In the second, all 10 checks of the arrow pass, 5 with the dock at the left and 5 at the bottom, and 3 about Ctrl+Esc fail. From the log, our Start seems to have come back once after Windows reported its own late, and once the second press of Win+. seems to have opened ours, so the next presses did the opposite. Neither cause is confirmed.

**Open:** those two, in the code for the Windows key, and quitting real apps.

### After background apps: ready for GitHub

Built on 27 December 2026 on the branch `release-setup`, after you decided against the Store, the website and the MIT licence.

- **The program didn't start on a PC without Microsoft's C runtime.** It now holds it. The setup program is 3.6 MB and the program 3.9 MB.
- `test-setup` installs, updates and uninstalls a test version beside your own copy: all 15 checks pass.
- Lint and all unit tests pass.

- `test-leave` puts the real taskbar and wallpaper back, also after a crash: all 8 checks pass on the release build, both with a taskbar that was shown before and with one that was hidden.

- All 19 desktop tests ran on the release build on 27 December 2026. 18 pass. `test-settings` first failed 4 checks because it didn't know the Notch page; corrected, it passes all 39.
- `test-overview` fails one of 31 checks: 2.6 MB more after 20 further openings, and 2 MB are allowed. With hidden windows, memory stays level over 225 openings (0.9 MB). The long run on screen, `test-overview.ps1 -Rounds 24`, was interrupted.

- **The hidden taskbar came up after the last window was minimised or closed,** and after minimising from the dock it often stayed. Fixed on the branch `last-window`. The new `test-last` fails on the version before. The same now holds for a fullscreen app as the last window. On the release build, `test-last` 16, `test-edge` 58 and `test-dock` 28 pass, and `test-startmenu` 23 passed before the fullscreen part. One run of `test-edge` stopped early, as the app had to ask for the taskbar twice (see the architecture). A taskbar that was already stuck before the app starts isn't brought down; using it once, for example with Ctrl+Esc, does that.

- The first run's step about the taskbar also says how to turn off "Show flashing on taskbar apps". Seen in pictures (`setup-taskbar.bmp`), and `test-settings` walks through the step. The button to the page in Windows hasn't been pressed in a test.

**Open:** that long run. Whether "Show Windows taskbar" needs its second request more often than before. The 24-hour test hasn't run on this version. GitHub's builds haven't run, because nothing is public yet. Nobody has installed it on a clean PC.

### M10: themes

Built on 27 December 2026 on the branch `themes`: 15 more themes, a page of pictures in Settings, a step in the setup, and a wallpaper for each.

- The contrast tests pass for all 16 themes, light and dark, over black, white and every pure colour. Lint and all unit tests pass.
- Drawing a wallpaper of 2560 x 1440 takes 50 to 225 ms on the worker thread. The program is 4.4 MB.
- Opening Settings 375 times, with all pictures, left no memory behind.

- `test-wallpaper` passes, 10 of 10, on the branch before it was merged with the taskbar changes.

- On the release build of the merged version, `test-settings` 42 and `test-looks` 6 pass. `test-settings` now scrolls to what it clicks, as the accents are below the visible part since the page has 16 pictures.

**Open:** the other desktop tests haven't run since the merge, and the time that switching takes on screen hasn't been measured.

### Earlier results

| Measured on the release build | Result | Limit |
|---|---|---|
| Idle memory, dock and bar | 10-13 MB | 60 MB, launcher included |
| Idle CPU over 5 minutes (before previews and file drop were added) | 0.016% of one core | 0.1% |
| Startup to visible dock, new copy of the program | 0.6-0.8 s; 1.1 and 1.7 s in one run made while Windows was still settling | 1 s |
| Startup to visible dock, later starts | 0.4 s; 1.0-1.1 s in that same unsettled run | 1 s |
| Frames while hovering | 60 per second, none of 600 late, 99% within 19.1 ms | 99% under 16.7 ms |
| Memory over 4 equal rounds of heavy use | Level at 12 MB | Under 5 MB growth in 24 hours |
| Program size, with M3 and M4 | 1.6 MB | 15 MB |
| Launcher shortcut to visible | 7-13 ms over 5 tries | 100 ms |
| Launcher work per key press | At most 7.1 ms | 50 ms |
| Memory after using dock, bar and launcher | 23 MB | 60 MB |
| Memory after opening and closing Settings (test build) | 22.4 MB, 22.6 after one more round, 23.3 after five | Under 2 MB growth over the last four |
| Mute to bar update | 0.3 s | 1 s |
| New track to bar update | Under 0.3 s | 1 s |

Frames and memory were measured before the last changes to window marks, media and space handling.

Measured on one PC with 24 GB of memory, not the 8 GB PC the limits describe. At 60 Hz a frame lasts 16.7 ms, so timing jitter alone breaks the frame limit as written; an idle desktop also measures 17-18 ms. The limit needs rewording.

When screen space is reserved or released, Windows freezes every window for about half a second, sometimes over a second. A bare script without our app causes the same freeze, so we can't avoid it. It happens at start, on exit, and when the dock moves or its auto-hide changes.

| Desktop suite, 24 December 2026, release build with M3 and M4 | Result |
|---|---|
| `test-launcher`, `test-extras`, `test-dock`, `test-bar`, `test-looks`, `test-safety` | All 97 checks pass |
| `test-settings` | All 36 checks pass, with the memory fix. Memory after closing Settings: 22.4 MB, 23.1 after one more round, 23.9 after five. Before the fix: 23.1, 25.7 and 28.9 |
| `test-status` | All 4 pass |
| `test-media` | All 7 pass. A track shows 27-44 ms after Windows has it |
| `test-control -Bluetooth` | All 21 checks pass, including switching Bluetooth from the panel, the keyboard, and turning the Control Center off in Settings. Changes made elsewhere show after 6-131 ms over four runs |
| `test-panel` | All 13 checks pass (25 December 2026). Dark, light and high contrast are readable, also with a track playing and a title too long to fit. The keyboard keeps its place under a resting pointer |

**M4** is built on the branch `m4-control-center`, together with M3. `test-control` passed all 16 checks on the release build on 24 December 2026, before M3 was added. Its figures are from that build too.

| Measured on one laptop | Result |
|---|---|
| Wi-Fi, Bluetooth, brightness and volume | Match Windows |
| Brightness changed by another program | Shown in 5-90 ms |
| 40 brightness changes in 0.6 s, like dragging | The last one always stays |
| Memory with radios and brightness watched | 13.4 MB, no measurable increase |
| Memory after using the panel | 16.4 MB; 17.3 MB with M3 |

**Still open for M4**

- Memory still grows by about 0.1 MB each time Settings is opened, over 15 openings on the release build (`tools\leak-settings.ps1`): 0.08 MB with everything on, 0.13 without the Control Center and 0.13 without the dock. So the Control Center is not the cause
- Switching Wi-Fi. Only its current state was checked
- Joining and leaving a network, a wrong password, and pairing or connecting a Bluetooth device (added on 26 December). Reading both lists works on the development PC
- The `radios` capability inside a package, and Narrator

**M5** is built and in `main`. `test-overview` passed all 23 checks on 25 December 2026, with 20 windows on two pretend monitors, on the `fast` build. An earlier run that day showed 13 windows shrunk to 34 pixels wide on the narrow monitor, which is fixed: they are now 180 pixels wide.

| Checked | Result |
|---|---|
| Shortcut until 20 windows on two monitors are visible, on screen | 8-13 ms |
| Late frames while opening and closing it 10 times, on screen | 1.5%, the longest 30 ms (at rest none, 19 ms). A short script of another project may have used the processor for a few seconds of the test |
| Memory of the whole app after opening it 15 more times, on screen | 16.8 to 17.1 MB |
| Laying out and drawing 20 windows on two monitors | 14-20 ms |
| Every window can be reached with Tab, and with the arrow keys alone | Yes, across monitors too |
| Memory after opening it 225 times | Level at 13-16 MB |
| Any number of windows up to 60, then 100 and 250 | Fit without overlapping |

The dock, bar, launcher and Settings tests passed again with it on 25 December 2026, on the `fast` build.

**Still open for M5**

- Narrator, and a real second monitor

**M6** is built on the branch `m6-first-sale`, which includes `main` with M5. What only you can do is now [M9](#m9-launch).

| Part | State |
|---|---|
| ~~Trial, activation, moving and refunds~~ | **Removed on 26 December**, because the app is free. It was built, and `test-licence` passed all 30 checks against a pretend shop, in about half a minute. A made-up key sent to Dodo's own test server got the answers we expect |
| Crash reports | Built. A deliberate panic and a deliberate fault both leave a report, and `read-crash` finds the source lines. Their test is now `test-crash` |
| Logo and icons | Built, readable at 16 px. You chose "Calm water" on 27 December 2026 |
| Store package | In the Microsoft Store since 29 December 2026, see [M9](#m9-launch) |
| Website, help and policies | Built, and looked at in light, dark and phone size. Since 26 December without prices, terms or refunds. The privacy policy needs a legal check |
| Crates | 41, all under licences we may use, none with a known hole on 25 December 2026. Without the licence code 37, checked again on 26 December |
| Name, accounts, Store submission | Done |
| Beta | **Needs you** |

| Desktop tests with M6, 25 December 2026, `fast` build | Result |
|---|---|
| `test-licence`, `test-dock`, `test-bar`, `test-settings`, `test-launcher`, `test-panel`, `test-control`, `test-looks`, `test-extras`, `test-status`, `test-media` | All 194 checks pass |
| `test-safety` | All 13 pass, after its check of an Explorer restart was repaired |
| `test-overview` | 22 of 23 pass, twice, with a different failure each time. It passes since M7 and M8, see below |

**Still open for M6**

- `test-overview` failed one check in each of two runs on the version before M7: 5.1% late frames on the `fast` build, and the keyboard on another window than expected on the release build. A media player from another project was in use around then. On the release build with M7 and M8 and a quiet PC, all 23 checks passed twice in a row, with 1.7% and 1.9% of frames late. The version before was not run again, so it is not known whether the quiet PC or the newer code made the difference. The test now says which window was in front
- After an Explorer restart, simulated three times, the bar's space is back after 1.0, 1.0 and 1.7 seconds
- `test-package` with the new package, and Narrator on the new pages

**Still open**

- M3: repeating the other desktop tests after the memory fix (`test-settings` passed), and Narrator
- Memory: growth on the combined version is small now, but not shown to stop. Closing Settings leaves 22.4, 23.1, then 23.9 MB after one and five more rounds; before the drawing fix it was 23.1, 25.7 and 28.9. The old build was not measured again, so the fix is likely but not proven to be the reason. Over 15 openings on screen, growth after the third was 0.07 MB each with everything on, 0.12 without the Control Center and 0.13 without the dock, so neither causes it. With hidden windows, 660 openings stay level
- Desktop tests: sometimes the pointer goes back by itself to exactly the test's previous step: three times in `test-control`, at least once in `test-looks`. Windows had received no input then, so it was not a person or a device. The cause is not known. The guard in `tools\desk.ps1` now puts it back and says so, but only at exactly that step, with no input other than the test's own, and after the test's first click or key press. Any other movement still stops the test
- No test covers icons moving under a file held still over the dock. Drops are refused then until the pointer moves
- M0: trying Muelle and MyDockFinder
- M1: a week of daily use
- M2: a real second monitor. Mixed scaling was only simulated on one screen
- Needs the user present: Narrator, sleep and wake, a real Explorer restart (it closes open folder windows; only its message was simulated), and the Lock, Sleep, Restart and Shut down actions
- Needs time: 24-hour memory growth, on the final build
- High contrast and no-animation modes were tested with our own colours, not by switching Windows

## M0: Prove the risky parts

Small throwaway prototypes that answer:

1. Does blur stay visible while our window is inactive?
2. Do clicks beside a magnified dock reach the app behind it?
3. How much does an auto-hidden taskbar interfere with a bottom dock?
4. How much memory does an empty window with GPU drawing use?
5. Can Narrator read a control we draw ourselves?
6. Do all of these also work inside an MSIX package?

**Done when:** each question has a written answer in the [decision log](07-risks-and-decisions.md#decision-log), limits are adjusted to match, and you have tried Muelle and MyDockFinder and written down what ours will do better.

**Stop or change direction if** you can't name a clear reason to use ours, or if there is no acceptable way to do 1, 2 or 3.

## M1: Dock

- Project structure, automated build and tests
- `platform`, `core` and `ui` foundations
- Dock requirements D1 to D8, plus basic settings
- Taskbar auto-hide and restore

**Done when:**
- all "Must" dock requirements pass their tests
- it meets the idle CPU, memory and animation limits
- you have used it as your daily dock for a week with no blocking problem

## M2: Top bar

- Bar requirements B1 to B6
- Multiple monitors and mixed scaling, for both the bar and dock

**Done when:** bar tests pass, maximised windows never go under the bar, and status changes appear within a second without regular polling.

## M3: Launcher and settings

- Launcher requirements L1 to L7
- Settings requirements S1 to S5, and first-run setup
- Full accessibility pass across everything so far

**Done when:** launcher speed limits are met with at least 200 apps and a large file index, and every piece can be used with only a keyboard and with Narrator.

## M4: Control Center

Requirements C1 and C2. **Done when:** every switch shows the true system state, including when it is changed elsewhere in Windows.

## M5: Window overview

Requirements O1 and O2. **Done when:** it opens smoothly with 20 windows across two monitors, and minimised windows are handled sensibly.

## M6: What a release needs

- Logo, website, and a draft of the privacy policy
- ~~Trial, licence activation and deactivation~~ Built, then removed when the app became free
- Opt-in crash reports
- MSIX package

**Done when:** all of it is built and passes its tests. What needs accounts or other people moved to M9.

## M7: The look

On 25 December 2026 we compared screenshots of the app with the approved [mockup](../mockup/index.html). The app has the right shapes, but it is flatter, greyer and heavier than the mockup.

| ID | Now | Goal | Priority |
|---|---|---|---|
| V1 | Colours are in one file, but corners, text sizes, spacing and timings are spread over every piece | One theme holds them all. The screen doesn't change yet. M10 builds on this | Must |
| V2 | Glass is a blur under a 72% tint. Light panels turn flat grey over a dark window | Livelier glass, like the mockup's: stronger colours, and light panels that stay light. Text keeps its 4.5:1 contrast | Must |
| V3 | One faint shadow, the same on every side | Two soft shadows that fall downwards, a smaller one for the bar, and a fine light line on the top edge | Must |
| V4 | App icons have mixed shapes and sizes, and old ones look out of place | Equal visual size and a soft shadow. A switch puts every icon on the same rounded tile | Must |
| V5 | The selected row is a solid block of accent colour, equally strong in dark mode | A soft accent tint with a small marker, and an accent adjusted for light and dark | Must |
| V6 | A music note stands in for the cover | The real cover in the Control Center, and a small one in the bar | Must |
| V7 | The launcher jumps to its new size. Menus only fade. Buttons don't react to being pressed | The launcher grows smoothly, everything opens the same way, and buttons respond to a press | Must |
| V8 | Settings and first-run setup are plain lists | Grouped cards, a small live picture of the look, and light, dark and accent as a step of the setup | Must |
| V9 | Whatever wallpaper the user has | Our own light and dark wallpaper, offered in the setup and in Settings. Never changed without asking, and the old one can be put back | Should |
| V10 | The dock is always visible or always hides | A third choice: hide only while a window covers it | Should |

**Rules for this milestone**

- V2 starts with a small prototype. If the livelier glass costs too much on the graphics side (F1), we keep the present blur and only tune its colours.
- Live window pictures in the overview still can't be animated, for the reason in the [design spec](02-design-spec.md#window-overview).
- App icons stay the apps' own. V4 changes only what is around them.
- Sizes that reserve screen space don't change while the app runs, because every change freezes all windows for about half a second.

**Done when:** you have compared the app with the mockup side by side, in light and dark, and approve it. Every desktop test passes, and no limit is broken.

## M8: Performance and reliability

| ID | What is open | Done when | Priority |
|---|---|---|---|
| F1 | Windows draws our blur in its own process, so our figures leave that cost out | Graphics and battery use are measured with the app off, with glass and with solid colour, and a limit is set | Must |
| F2 | Idle CPU was measured before the launcher, previews, Control Center and overview existed | Everything is measured again on the release build, after M7 | Must |
| F3 | Memory grows about 0.1 MB each time Settings is opened | The cause is found, or 50 openings are shown to level off | Must |
| F4 | Under 5 MB of growth in 24 hours was never tested | A 24-hour run passes on the final build | Must |
| F5 | Between 1.5% and 7.4% of the overview's frames were late. The limit is 5% | Under 5% in three runs on a quiet PC, and `test-overview` passes completely | Must |
| F6 | Safe mode after repeated crashes was never built. After a fault, the pieces stay frozen on screen for 10 to 17 seconds | Three crashes in five minutes start only Settings, and the frozen time is as short as Windows allows | Must |
| F7 | Windows 11 26H2 can move the taskbar to another edge and make it small. Its auto-hide is reported to work only at the bottom | Tested at all four edges and in both sizes. Our bar and dock stay usable, and exiting restores everything | Must |
| F8 | The frame limit can't be met as written, because an idle desktop breaks it too | It is reworded as a share of late frames, in the [limits](03-architecture.md#performance-limits) | Must |
| F9 | Nothing in the code reacts to locking the PC or the screen turning off, although the architecture promises to stop drawing then | It is measured whether anything still runs. If so, it stops | Should |
| F10 | Background work runs at normal priority | Icons, file search and the app list use Windows' efficiency mode, if measuring shows a gain and nothing gets slower | Should |
| F11 | Everything was measured on one PC with 24 GB | The same figures from a PC with 8 GB and integrated graphics, yours or a beta tester's | Should |

These also need you, for a few minutes each: Narrator, a real second monitor, sleep and wake, a real Explorer restart, and switching Wi-Fi.

**Done when:** every "Must" is met on the final build and the results are written under [Progress](#progress).

## M9: Launch

Your steps are in the [launch guide](08-launch-guide.md).

| Step | Who |
|---|---|
| Name | Silken, final. The logo is done |
| Setup program that puts everything back, help, privacy, GitHub builds | Done |
| All desktop tests on the final version, then the 24-hour test | Us, while you leave the PC alone |
| What a script can't try: Narrator, a second monitor, sleep, Wi-Fi, headphones | You |
| Public repository | Done: `Silken` on GitHub |
| Microsoft Store | Done: ["Silken Desktop"](https://apps.microsoft.com/detail/9N2DFXK44B7D), since 29 December 2026 |
| Test with 5 to 10 people | You find them, we fix what they report |

**Done when:** the [release checklist](05-test-and-release.md#release-checklist) is complete, and a stranger can go from the GitHub page to a working dock without help, uninstall it without a trace, and build it from a fresh clone.

## M10: Themes

- 15 more themes, each with a light and a dark version, a wallpaper and an accent colour: eight with palettes that developers know, and seven made by us
- A page in Settings that shows them as pictures and switches at once
- ~~An accent colour taken from the user's wallpaper, as a choice~~ Built early, see [feel](#after-m8-feel)

**A theme is data, never code.** It sets colours, transparency, corners, shadows, the dock's marker and the feel of the animations. It is read once when chosen, so it can't slow drawing down. It doesn't set the height of the bar or the size of the dock. If its text would be hard to read, the glass becomes more solid.

**Done when:** switching takes under 200 ms without freezing other windows, every theme passes the contrast test, and memory and frames stay the same as with the first theme.

## M11: A cleaner Windows

Each starts with a small prototype, because it depends on what Windows supports. What doesn't work with supported methods is dropped.

- Notifications in the Control Center, with the user's permission
- A "clean desktop" switch that hides the desktop icons, and brings them back on exit
- Wallpaper, light or dark mode and accent of Windows itself changed together with the theme, after asking
- Shortcuts for the overview, Control Center, dock and bar that the user can change

**Not possible with supported methods, as far as we found:** restyling File Explorer, Windows' own Start menu (ours opens in its place), other apps' title bars or the lock screen, and replacing the volume pop-up.

**Done when:** each works from the setup program, and exiting puts Windows back as it was.

## M12: File preview

Requirements P1 and P2. **Done when:** supported files open within 300 ms on the reference PC, and damaged or huge files can't crash the app.

## Time

Estimates from 25 December 2026. For comparison, M0 to M6 took about 38 hours from the first commit to the last, with breaks. Writing the code was the short part, and testing and fixing the long one.

| Milestone | Claude | You | Waiting |
|---|---|---|---|
| **M7** | 3-5 hours | About 1 hour, to look and decide two or three times | - |
| **M8** | 3-4 hours | 1-2 hours. Also leave the PC alone for about 15 minutes per test round | 24 hours for F4 |
| **M10** | 2-4 hours | About 1 hour, to choose the themes | - |
| **M11** | 3-5 hours | About 1 hour | - |
| **M12** | 2-4 hours | Half an hour | - |

## Later ideas, not promised

- ARM64 version
- More languages
- Themes that users make and share
- Desktop widgets
- The own menus of tray icons, if Windows ever offers a supported way

## Who does what

| Work | Claude | You |
|---|---|---|
| Code, tests, measurements and docs | Yes | Review when you like |
| How it looks and feels | Proposes | **Decides** |
| Daily use on a real PC | - | Yes |
| Accounts and identity checks | Explains the steps | **Must be you** |
| Issues and pull requests from others | Reads, tests and suggests an answer when you ask | **Decides** what goes in |
| Final say on each release | - | Yes |
