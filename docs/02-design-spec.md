# 2. Design spec

The [interactive mockup](../mockup/index.html) shows this design in a browser. The values here are starting points. They get tuned by eye during each milestone, and this file is updated to match.

## Principles

1. **Calm by default.** Nothing moves unless the user does something.
2. **One material, one motion.** Every piece shares the same glass, corners, spacing and springs.
3. **Inspired by macOS, not copied.** We take the ideas of polish and consistency. Icons, colours, sounds, names and layouts are our own.
4. **Native to Windows.** Use Windows fonts and accessibility settings. The accent colour is the theme's own, and Settings offers the Windows one.

## Our own identity

- **Floating pieces:** the top bar is a set of rounded groups (left, centre, right), not a full-width strip.
- **Accent glow:** a running app is marked with a short accent-coloured pill, which widens for the active app.
- **Launcher that grows:** it opens as a single search line and expands only when there are results.

## Tokens

### Shape and space

| Token | Value |
|---|---|
| Spacing unit | 4 px; use multiples of it |
| Corner radius: small / medium / large | 8 / 13 / 22 px |
| Dock icon at rest | 48 px (user range 32-72) |
| Dock icon at full magnification | 1.5x |
| Dock padding / gap between icons | 8 px / 6 px |
| Dock distance from the screen edge | 8 px |
| Top bar height | 32 px, and it reserves 46 px with its margin and shadow |
| Launcher | 660 px wide, a fifth of the way down the screen, a 64 px search line and 46 px rows |
| Smallest click target | 28 px |

All sizes are at 100% scaling.

### Colour

These belong to **Tide**, the theme of version 1.0. A theme is only values, in `crates/ui/src/look.rs`.

| Token | Light | Dark |
|---|---|---|
| Glass | 19% of the blurred desktop with its colours 2.6 times as strong, on a light base | 15%, 2.4 times as strong, on a dark base |
| Glass border, and the line along the top | `#FFFFFF` at 45% and 95% | `#FFFFFF` at 10% and 24% |
| Shadow | Falls downwards, `#122130` at 30%; smaller for the bar | Black at 50% |
| Solid fallback | `#F4F5F7` | `#1C1F24` |
| Primary text | `#15181D` | `#F4F5F7` |
| Secondary text | `#474E5B` | `#BCC1CB` |
| Accent | `#0B7A75` | `#63D4C8` |
| Selected row | 16% accent, with a small marker | 24% accent, with a small marker |

The user can choose the Windows accent or one of eight colours instead. Each is made lighter or darker until it stands out from the panel by 4.5:1.

Text over glass must keep a contrast of at least 4.5:1 on both a white and a black wallpaper. Tests check this over black, white and every pure colour. The light base is what keeps light panels light over a dark window.

### Type and icons

- **Font:** Segoe UI Variable. It comes with Windows 11, so nothing needs bundling or licensing.
- **Sizes:** 12 px secondary, 13 px bar and lists, 14 px launcher rows, 20 px launcher input, 22 px page titles.
- **Interface icons:** Segoe Fluent Icons, also included with Windows 11.
- **App icons:** each app's own icon, brought to the same visual size, on a matching rounded tile. A switch under Appearance removes the tiles. Icons that already fill a square become the tile themselves.

### Motion

| Action | Motion |
|---|---|
| Dock magnification | Follows the pointer directly; a spring settles it when the pointer leaves |
| Launching an app | One small bounce, repeated at most three times until its window appears |
| Opening a panel or menu | 180 ms: fade, and scale from 97% to 100% |
| The launcher's list growing or shrinking | 200 ms |
| Pressing a button or dock icon | It darkens or shrinks a little at once |
| Closing a panel | 110 ms fade |
| Dock auto-hide | 200 ms slide, after a 300 ms delay |
| The text cursor | Blinks for five seconds, then stays, as in Windows |

Nothing may keep moving on its own, not even unseen: while anything moves, Windows draws the whole screen 60 times a second.

If "Animation effects" is off in Windows, magnification and movement are replaced by short fades.

## Behaviour by piece

### Dock

- **Order:** pinned apps, a divider, running apps that aren't pinned, a divider, then the Recycle Bin.
- **Click:** not running → launch. In the background → focus. Already in front → minimise. Several windows → show the window list.
- **Too many icons:** shrink to 32 px first, then scroll.
- **Neighbours:** magnification affects about two icons on each side of the pointer.
- **Hiding:** never, always, or only while a window covers its place. The last two reserve no space.
- **Clicks outside the visible dock** must always reach the app behind it.
- **Windows taskbar:** if it is visible, at any edge, the dock and the bar sit beside it, never on it.

### Top bar

- **Left:** menu button and active app name.
- **Centre:** the cover, title and artist, when something is playing.
- **Right:** network, volume, battery, then date and time.
- The bar follows the user's Windows regional format for the clock.

### Launcher

- **Default shortcut:** `Alt+Space`. If another app already uses it, first-run setup asks for a different one.
- **Keys:** Up and Down to move, Enter to open, Ctrl+Enter to open the file's folder, Esc to clear and then close.
- **Order:** calculator answer, apps, settings pages, files, web search.
- **No results:** offer web search. Never show a blank panel.
- **Slow file results** appear below the apps and never move the item already selected. If only a web search is left while files may still turn up, nothing is selected yet, so Enter can't send a search by accident.
- **Room:** at most four apps, two settings pages and four files, and fewer files on a low screen. The list never scrolls.

### Control Center

- **Opens** below the top bar at the right, from the network, volume or battery item, or with `Ctrl+Alt+C`. The same click, Esc or a click elsewhere closes it.
- **Width:** 360 px. The mockup's 336 px was too narrow for "Not connected" beside the arrow.
- **Tiles:** Wi-Fi and Bluetooth are switches, with an arrow that opens the list of networks or devices. Focus and Night light only open Windows settings. Without Wi-Fi hardware, a Network link takes its place.
- **Sliders:** brightness, on laptop screens only, and volume. The speaker icon mutes. Arrow keys and the wheel move a slider by 2%.
- **Media:** cover, title, artist, previous, play or pause, and next, when something is playing.
- **Footer:** battery and all Windows settings.
- **Lists:** take the panel's place, with a way back, the switch, and a link to the Windows page. The height never changes while things are found, and nothing found earlier moves, so a click can't hit something else.
- **A network:** a saved one connects at once. A new one opens its row for the password, or for Connect if it has none. A connected one opens its row for Disconnect. A wrong password can be corrected, and isn't kept.
- **A device:** a new one pairs at once, and its row opens if it has a question, such as a number to compare. Paired headphones connect. Other paired devices can only be read, because they connect by themselves.
- **Passwords** are shown as dots, can be made visible, and then copied. Assistive tools are given the dots.
- **Esc** closes the open row, then the list, then the panel.
- **Turning it off** is in Settings, under General. The three bar items then open the Windows controls.
- A switch shows what Windows reports, never what the click hoped for. While a radio is changing, it says "Turning on" or "Turning off".

### Window overview

- **Opens** with `Ctrl+Alt+W`, or from the menu in the top bar or the dock. It covers every monitor with the blurred, tinted desktop.
- **Each window is on its own monitor.** Those you can see come first, the most recent at the front, and minimised ones follow as a card with the app's icon, because Windows has no picture of them.
- **One scale for all,** so a large window still looks larger. Small ones shrink less, or they would be unreadable.
- **Titles and the close button are beside a picture,** never on it: Windows draws live pictures above everything else. For the same reason pictures appear at once, while the background fades in.
- **Keys:** arrows to move, across monitors too, Enter to switch, Delete to close, Tab for the close buttons, Esc to go back.
- **While it is open** windows keep their places. New ones go to the end, and closing one moves on to its neighbour.
- **If a closing window asks something** in a dialog, the overview steps aside for it.
- **Only the current virtual desktop's windows** are shown, as in the dock.

### Settings

One window with these pages: General, Dock, Top bar, Launcher, Appearance, Licence, Privacy and About. Changes apply immediately, with no Save button.

It is an ordinary window with a title bar, and is in the dock like any other app. It opens from the bar's menu, the dock's menu, or by starting the program again. The last piece that is on can't be turned off.

While a shortcut is being recorded, our own shortcuts are let go so they can be recognised as taken. Windows gives a shortcut held by another app to that app, so pressing one of those does nothing here.

**Licence** shows the days left, a Buy button and a field for the key, or with a licence, the end of the key with **Copy the key** and **Deactivate on this PC**. **Privacy** says what is sent, has the switch for crash reports, and shows the last report with **Send by email**, **Copy** and **Delete**. **About** has the version, Help, the open-source licences and Exit.

### First run

1. Welcome, with a live dock already visible.
2. Choose light or dark, an accent, and whether to use our wallpaper. It is off unless chosen.
3. Choose which pieces to turn on.
4. "Hide the Windows taskbar?" with **Yes** and **Keep it visible**, and a note that exiting restores it.
5. Choose the launcher shortcut.
6. Ask whether to start with Windows.

The user can skip the setup at any step. Skipping leaves the taskbar unchanged.

### Wallpaper

Ours is only shown if the user turns it on. Theirs is noted first and comes back when they turn ours off or exit, also after a crash. If they choose another one meanwhile, that one stays. With a slideshow or Windows Spotlight the switch is off, because we couldn't bring those back.

### Safe mode

After three crashes within five minutes, only Settings opens, with a **Start normally** button and all switches, so the user can turn off what causes it.

### When the trial ends

- With two days left, show one quiet reminder.
- The reminder is a silent Windows notification, so Windows can hold it back while the user is busy. Choosing it opens the Licence page.
- On day 8, the pieces close, the taskbar is restored, and one window offers **Buy a licence**, a field for the key and **Quit**.
- That window opens by itself once. If Windows then starts the app at sign-in, it closes again without showing anything. Starting it by hand always opens the window.
- Entering a key brings everything back at once, with the same settings.
- Until there is something to buy, there is no trial: the Licence page says it is a free test version.
- No countdowns, fake discounts or repeated pop-ups.

## States every piece must handle

| State | Behaviour |
|---|---|
| Fullscreen app or game | Hide everything and stop drawing |
| Battery saver | Solid background, no magnification spring |
| Transparency effects off | Solid fallback colour |
| High contrast | Windows system colours, solid borders, no glass |
| Monitor added, removed or rescaled | Re-lay out without a restart |
| Explorer restarts | Register again and return to the correct position |

## Accessibility

- Every control has a name, role and state that Narrator can read.
- A shortcut moves keyboard focus into the dock and the top bar, and focus is always visible.
- Anything done by dragging also has a menu item, such as **Move left** for a pinned app.
- Nothing is conveyed by colour alone: the active app has a wider pill as well as an accent colour.
