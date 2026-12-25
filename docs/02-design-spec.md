# 2. Design spec

The [interactive mockup](../mockup/index.html) shows this design in a browser. The values here are starting points. They get tuned by eye during each milestone, and this file is updated to match.

## Principles

1. **Calm by default.** Nothing moves unless the user does something.
2. **One material, one motion.** Every piece shares the same glass, corners, spacing and springs.
3. **Inspired by macOS, not copied.** We take the ideas of polish and consistency. Icons, colours, sounds, names and layouts are our own.
4. **Native to Windows.** Use Windows fonts, accent colour and accessibility settings.

## Our own identity

- **Floating pieces:** the top bar is a set of rounded groups (left, centre, right), not a full-width strip.
- **Accent glow:** a running app is marked with a short accent-coloured pill, which widens for the active app.
- **Launcher that grows:** it opens as a single search line and expands only when there are results.

## Tokens

### Shape and space

| Token | Value |
|---|---|
| Spacing unit | 4 px; use multiples of it |
| Corner radius: small / medium / large | 8 / 14 / 22 px |
| Dock icon at rest | 48 px (user range 32-72) |
| Dock icon at full magnification | 1.5x |
| Dock padding / gap between icons | 8 px / 6 px |
| Dock distance from the screen edge | 8 px |
| Top bar height | 32 px |
| Launcher width | 640 px, about a quarter of the way down the screen |
| Smallest click target | 28 px |

All sizes are at 100% scaling.

### Colour

| Token | Light | Dark |
|---|---|---|
| Glass tint | `#F6F7F9` at 72% | `#1B1D22` at 72% |
| Glass border | `#FFFFFF` at 50% | `#FFFFFF` at 12% |
| Solid fallback | `#F1F2F5` | `#202228` |
| Primary text | `#16181D` | `#F3F4F6` |
| Secondary text | `#4B5160` | `#B4B9C4` |
| Accent | Windows accent colour, or the user's choice | Same |

Text over glass must keep a contrast of at least 4.5:1 on both a white and a black wallpaper. If the tint can't achieve that, it becomes more opaque.

### Type and icons

- **Font:** Segoe UI Variable. It comes with Windows 11, so nothing needs bundling or licensing.
- **Sizes:** 12 px secondary, 13 px bar and lists, 20 px launcher input.
- **Interface icons:** Segoe Fluent Icons, also included with Windows 11.
- **App icons:** each app's own icon, unmodified.

### Motion

| Action | Motion |
|---|---|
| Dock magnification | Follows the pointer directly; a spring settles it when the pointer leaves |
| Launching an app | One small bounce, repeated at most three times until its window appears |
| Opening a panel | 160 ms: fade, and scale from 97% to 100% |
| Closing a panel | 110 ms fade |
| Dock auto-hide | 200 ms slide, after a 300 ms delay |

If "Animation effects" is off in Windows, magnification and movement are replaced by short fades.

## Behaviour by piece

### Dock

- **Order:** pinned apps, a divider, running apps that aren't pinned, a divider, then the Recycle Bin.
- **Click:** not running → launch. In the background → focus. Already in front → minimise. Several windows → show the window list.
- **Too many icons:** shrink to 32 px first, then scroll.
- **Neighbours:** magnification affects about two icons on each side of the pointer.
- **Clicks outside the visible dock** must always reach the app behind it.

### Top bar

- **Left:** menu button and active app name.
- **Centre:** now playing, when there is something playing.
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
- **Tiles:** Wi-Fi and Bluetooth are switches, with an arrow that opens the matching Windows page. Focus and Night light only open Windows settings. Without Wi-Fi hardware, a Network link takes its place.
- **Sliders:** brightness, on laptop screens only, and volume. The speaker icon mutes. Arrow keys and the wheel move a slider by 2%.
- **Media:** title, artist, previous, play or pause, and next, when something is playing.
- **Footer:** battery and all Windows settings.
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
2. Choose which pieces to turn on.
3. "Set the Windows taskbar to auto-hide?" with **Yes** and **Keep it visible**, and a note that exiting restores it.
4. Choose the launcher shortcut.
5. Ask whether to start with Windows.

The user can skip the setup at any step. Skipping leaves the taskbar unchanged.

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
