# 3. Technical architecture

Items marked **(prove in M0)** are assumptions to test in small prototypes before anything is built on them.

## Overview

- **Language:** Rust, using Microsoft's `windows` crate.
- **Shape:** one process and one executable. No browser engine, background service, driver or code injected into other apps.
- **Platform:** Windows 11 version 22H2 (build 22621) or later, 64-bit x86. ARM64 can follow after 1.0.
- **Rights:** runs as a normal user and never asks for administrator access.

```
                 +--------------------------------+
                 | app: startup, message loop     |
                 +---------------+----------------+
                                 |
   +--------+-----+----------+----------+---------+----------+
   | dock   | bar | launcher | control- | overview| settings |   features
   |        |     |          | center   |         |          |
   | notch  |start| ambient  | companion|         |          |
   +--------+-----+----------+----------+---------+----------+
                 |                         |
        +--------+--------+       +--------+--------+
        | ui: layout,     |       | core: state,    |
        | drawing, motion |       | rules, ranking  |
        +--------+--------+       +-----------------+
                 |
        +--------+---------------------------+
        | platform: every Windows API call   |
        +------------------------------------+
```

## Modules

| Crate | Responsibility | Rules |
|---|---|---|
| `platform` | Windows API wrappers | The only crate allowed to use `unsafe` |
| `core` | App state, window grouping, search ranking, settings | No Windows calls, so it can be fully unit-tested |
| `ui` | Layout, drawing, input, animation, accessibility | Knows nothing about docks or launchers |
| `dock`, `bar`, `notch`, `launcher`, `start`, `control-center`, `overview`, `ambient`, `companion`, `settings` | One feature each | Don't depend on each other. What the notch knows reaches `ambient` and `companion` through `app`, as a `Glance` |
| `app` | Starts and stops the enabled features | Contains no feature logic |

`preview` is added in M12 in the same way.

## How it runs

- **UI thread:** owns all windows and the message loop. It never waits on disk or network.
- **Worker threads:** load icons, search files and draw themes' wallpapers, then post results back. While someone looks through the themes, only the last wallpaper asked for is drawn.
- **Animation:** runs in the Windows compositor, so it stays smooth even if our UI thread is briefly busy.
- **Updates:** Windows events change the state in `core`, and only the parts that changed are redrawn.

## Drawing

**Windows.UI.Composition** handles layers, transparency, blur and animation. **Direct2D** and **DirectWrite** draw icons and text into those layers. This refines the earlier DirectComposition idea: it is the higher-level API over the same compositor, and adds springs and backdrop effects.

### Blur (proven in M0)

| Option | Concern |
|---|---|
| Host backdrop brush (`DWMWA_USE_HOSTBACKDROPBRUSH`) **(first choice)** | Needs our own tint and effects |
| `DWMWA_SYSTEMBACKDROP_TYPE` with Desktop Acrylic | Covers the whole window, and may turn solid when the window is inactive. A dock is almost always inactive |
| Solid tint | Always works; this is the fallback |

### Clicks around the dock (proven in M0)

Magnified icons need empty space above the dock, and that space must not swallow clicks meant for other apps. We use two windows: a larger **picture window** that ignores all input, and an invisible **input window** that covers only the dock and the icon under the pointer.

The notch does the same. Its picture window reaches across the whole screen and is as high as the largest page, so nothing has to be moved or resized while the shape springs from one size or place to another, and its input window has the size of the shape. While the user drags the notch, only the shape moves. The input window holds the pointer and follows once it lets go, because places in a window that moves along would jump. Open, it also covers the row of buttons below, and a region leaves out what is beside them, so clicks there go to the window behind. The bar does it, too. Its picture window reaches across the whole screen, so the notch comes to the front whenever the bar may have. Its input window exists only where a group is, up to the edge of the screen. If the bar hides itself, the strip described next stays part of it, so the pointer that brought the bar also keeps it.

While the bar or the notch is hidden, its input window is a strip of 2 px along the edge of the screen. That one feels the pointer, so nothing has to watch where it is. The hidden notch lies over the bar's strip and tells `app` when the pointer is on it, and `app` tells the bar to come.

Both music cards, the tall one of the Control Center and the wide one of the notch, are in `ui::player`. They share their controls, colours and drawing, and the two crates don't depend on each other.

### Dragging files out of the notch

While something is dragged, Windows runs a message loop of its own inside `SHDoDragDrop`. If a handler called it, no event would be delivered until the drag ends, and the dock couldn't take the file. So `platform::run` starts the drag after the handler has returned, and sends its wake-up to a window instead of the thread. That window delivers the events as they come.

## Windows features we rely on

| Need | API | Notes |
|---|---|---|
| Reserve space for the bar and dock | `SHAppBarMessage` | Must handle Explorer restarting |
| Auto-hide the taskbar | `ABM_GETSTATE`, `ABM_SETSTATE` | Save the original state first |
| Detect window changes | `SetWinEventHook`, out-of-context | No code enters other apps |
| Notice flashing windows | `RegisterShellHookWindow`, `HSHELL_REDRAW` with the high bit | Sent at every blink. Windows doesn't say when an app stops by itself, so the mark stays until the window is looked at. Microsoft documents it but may change it; the dock would then only miss the marks |
| Wallpaper's main colour | `IDesktopWallpaper`, `WM_SETTINGCHANGE` | Reads the picture of the main monitor, small, on the worker thread. 42 ms on the development PC, 2 ms if it is the same file as before |
| List windows | `EnumWindows`, plus cloaked and owner checks | Rules must filter out hidden and helper windows |
| Group windows by app | AppUserModelID, then executable path | Packaged apps need special handling |
| Apps with an icon on the taskbar | `Shell_NotifyIconGetRect`, and the list in `HKCU\Control Panel\NotifyIconSettings` | Windows has no list for other programs. The key holds every program that ever had an icon, for Windows' own page in Settings, and the function tells which icons are there now. The key isn't documented and we only read it; without it the list would stay empty. On build 26300 the two found exactly the icons on the taskbar, in 0.07 s on the worker thread of a debug build. Looked at each time the dock comes into use |
| Quitting an app | Restart Manager (`RmShutdown`) without force, then `TerminateProcess` if the user confirms | An ordinary close message often only hides such an app. For one that stays, `RmShutdown` waits 30 s and `RmCancelCurrentTask` doesn't shorten that, so it gets a thread of its own and we answer after 6 s |
| List and launch apps | `shell:AppsFolder`, `IApplicationActivationManager`, `ShellExecuteEx` | Covers desktop and Store apps |
| Live previews | `DwmRegisterThumbnail` | Drawn above everything else in our window, can't fade, and has nothing for a minimised window, which gets its icon instead |
| Shortcuts | `RegisterHotKey` | Fails cleanly if already taken |
| Files by name | `GetFileInformationByHandleEx` for the first walk, `FSCTL_READ_UNPRIVILEGED_USN_JOURNAL` for what changes | See "Finding files" below |
| Words in documents | Windows Search through OLE DB | Finds only indexed locations. 0.02-0.4 s per search on the development PC |
| Start with Windows | The `Run` registry key, `StartupApproved` to see whether the user turned it off, and a task in the Task Scheduler | See "Starting with Windows" below. If they turned it off in Windows Settings or Task Manager, only they can turn it back on there |
| Volume | Core Audio | Sends change events |
| Battery | Power setting notifications | Sends change events |
| Network status | `NetworkInformation` | Sends change events. Says whether the internet can be reached, and the name of the network, which needs no permission for the location |
| Now playing | `GlobalSystemMediaTransportControlsSessionManager` | Works without a package |
| Going to what plays | The player's `SourceAppUserModelId`, window titles, and UI Automation for the tabs of a browser | Windows names the app, but neither window nor tab, so the title of the track decides. Only after a click, and on a thread of its own. It reads the names of tabs and never looks inside a page. Finding one takes about 0.05 s in Edge, Chrome and Brave. `AutoSetFocus` has to be off, or choosing a tab may wait 2 s for the keyboard |
| Wi-Fi and Bluetooth switches | `Windows.Devices.Radios` | Sends change events |
| Headphones that take over the sound | `IMMNotificationClient` | Also works for headphones with a cable. Windows only says it for the output in use |
| New screenshots | `FindFirstChangeNotification` on the folder for screenshots | Works for Win+PrtScn, and for the Snipping Tool while it saves by itself, as it does by default. Nothing is read from the clipboard |
| New downloads | The same, on the folder for downloads | Only files that are complete: browsers write under another name first |
| Keeping the PC awake | `PowerCreateRequest`, `PowerSetRequest` | Only while the user wants it. Windows ends it with our program |
| Whether nobody uses the PC | `GetLastInputInfo` | Windows doesn't say when. A timer waits for the time that is left, and looks again |
| Whether something needs the screen | `CallNtPowerInformation(SystemExecutionState)` | Players and calls ask Windows to keep the screen on. It doesn't say who does, so our own "Keep the PC awake" also keeps ambient mode away |
| Whether the PC is locked | `WTSQuerySessionInformationW` with `WTSSessionInfoEx` | |
| When Windows turns the screens off | `PowerReadACValueIndex`, `PowerReadDCValueIndex` | Only read, to warn in Settings |
| Where the pointer goes, for the companion's eyes | `RegisterRawInputDevices` for the mouse, `GetCursorPos` | The message only says that the mouse moved. Then we stop listening and look 20 times a second until it has rested for 0.3 seconds. No hook |
| That something is typed | `SetWinEventHook` for the text cursor of the app in front, out-of-context | Together with input in the last 0.3 seconds that came after the mouse was at rest. It can't know which key. Apps that draw a text cursor of their own may not report it |
| Dragging files in and out | `RegisterDragDrop`, `SHDoDragDrop` | Files only. A picture dragged from a web page often isn't a file |
| Copied texts | `AddClipboardFormatListener` | Only while the user wants it. A thread of its own reads them, because the app that copied may be slow to answer. Texts with `ExcludeClipboardContentFromMonitorProcessing`, `Clipboard Viewer Ignore` or a 0 in `CanIncludeInClipboardHistory` aren't read at all. For pictures and files it only asks whether there are any |
| Focus timer and stopwatch | `GetTickCount64` | Also counts while the PC sleeps, and changing the clock doesn't matter |
| Hearing Claude Code and Codex | Their hooks, for [Claude Code](https://code.claude.com/docs/en/hooks) and for [Codex](https://learn.chatgpt.com/docs/hooks), and a named pipe | See "Coding agents" below |
| Pictures of files | `IShellItemImageFactory` | On the finder's thread |
| Keeping the notch out of shared screens | `SetWindowDisplayAffinity` | Also keeps it out of screenshots |
| Volume of each app | Core Audio sessions | Sends change events. Watched only while the Sound page is open |
| Sound devices | Core Audio endpoints | Can be listed and watched, but there is no supported way to switch between them |
| Battery and state of paired Bluetooth devices | `DeviceInformation` with the filters that `BluetoothDevice` and `BluetoothLEDevice` make | 0.1 s. A filter of our own that asks for both kinds at once searches the air for 30 s |
| Battery of a Bluetooth device | The standard battery service of low energy devices | Many headphones report theirs only in ways Windows doesn't document. They show no number |
| Notifications | `UserNotificationListener` | The user allows it in Windows. Needs the `userNotificationListener` package capability. Outside a package its change event fails with "element not found", so we then watch the folder of the file below, and look once a minute only if that isn't possible. Windows also writes to that file whenever someone asks for its list, us included, so a change there only counts if the numbers, times or lengths in it are different. What the user removes goes before all else that waits, and leaves the screen at once |
| Buttons and reply boxes of notifications | `wpndatabase.db` in `%LOCALAPPDATA%\Microsoft\Windows\Notifications`, opened read-only with Windows' own `winsqlite3.dll` | The listener gives only the text. The file holds each notification as its app wrote it, and its numbers are those of the listener. It isn't documented: without it, notifications have no buttons here, and nothing else breaks. Beyond the numbers, times and lengths of all, only what the listener already lists is looked up. The shortcuts in Start, which say how to reach some apps, take seconds to read, so a thread of its own does that |
| Pressing them | `INotificationActivationCallback` | The documented way in which Windows itself tells an app, so it works without a pop-up and while "Do not disturb" is on. The class comes from `CustomActivator` in the registry, the package's manifest, or the shortcut in Start. Apps without one, such as Telegram and Phone Link from the Store, get no buttons, except those that open an address |
| "Do not disturb" | `ToastNotificationManagerForUser.NotificationMode` | Read when a notification comes and when the Control Center opens. `SHQueryUserNotificationState` doesn't know it, but knows games and presentations |
| List and join Wi-Fi networks | WLAN functions such as `WlanGetAvailableNetworkList` and `WlanSetProfile` | Windows first asks the user whether we may use the location. Sends change events |
| List and pair Bluetooth devices | `DeviceWatcher` for association endpoints, `DeviceInformationCustomPairing` | Many devices show up twice, once for each kind of Bluetooth |
| Connect paired headphones | `KSPROPERTY_ONESHOT_RECONNECT` through `IKsControl` | Only for sound. Says that it tried, not that it worked, so we wait for the device's own report |
| Laptop brightness | WMI brightness methods | Sends change events. Laptop screens only; external monitors are out of scope. A change made about 15 ms after another can be lost although Windows reports success, so we read it back and repeat it |
| Fullscreen detection | AppBar notifications and foreground window size | Test with games |
| Accessibility | UI Automation through the AccessKit crate | **(prove in M0)** |
| Input for Asian languages | IME window messages | Needed in the launcher |

### Finding files

`platform::drives` lists the names, and `core::index` holds the file format and the search.

- **The first time** a few threads of the lowest priority read every folder of each fixed drive. On the development PC that takes 2 to 8 seconds, for 800,000 names and a file of 29 MB. Until then, Windows' index answers.
- **After that** we ask the drive's journal, when the launcher opens, in which folders something changed, and read only those again. An ordinary user gets no names from the journal, but the number of the folder is enough. This takes a few milliseconds, and nothing runs in between.
- **The changes** stay in memory. They go into the file when there are more than 40,000 or when the journal would soon forget them. After a restart they are read from the journal once more.
- **A new walk** happens after a week, if the journal doesn't reach back far enough, and for drives without a journal when the launcher opens, at most every ten minutes.
- **Searching** goes through all names from start to end. That takes 1 to 15 ms on the development PC. The file is mapped into memory only while the launcher is open, and doesn't count as our own memory.
- **Left out** is what is in folders such as `node_modules`, `.git`, caches and temporary folders, and in any folder with a `CACHEDIR.TAG`. The folders themselves are found. Files that belong to Windows or to programs come after the user's own.
- **Links** to other folders aren't followed, and folders that are only in the cloud aren't opened, because that would make their program ask the internet.

### Windows, copied texts and commands in the launcher

The launcher gets the list of windows that the dock and overview also use, and asks for a new one when it opens, because titles change without notice. The notch keeps the copied texts. `app` lends them to the launcher for as long as that is open, so neither crate knows the other. `core::commands` says what can be done and what it is called; the launcher locks, sleeps and shuts down itself, and asks `app` for the rest.

### Changing files

`platform::changes` is the only place that changes the user's files, and only when they chose it in the launcher.

- **Renaming** uses `MoveFileExW` without the flag that lets it replace a file, so Windows itself refuses, even if the other file came a moment ago.
- **The Recycle Bin** uses `IFileOperation`. Before each file, Windows says whether it would go to the bin. If not, we stop it. If it is too large for the bin, Windows asks the user.
- **Main folders** such as the user's profile, Documents and Windows, and every folder around them, are refused before anything is touched.
- **The list of names** is told at once which folder to read again, because some drives have no journal.
- **Previews** are read on a thread of their own: 16 KB of a text, the names in a folder, or the picture that Windows has for Explorer. Files that are only in the cloud or on another computer aren't opened.

### Starting with Windows

- **The `Run` key** is the switch that the user sees in Windows and can turn off there. Windows goes through it late: on the development PC it began 17 seconds after signing in and reached us after 20. Until then the Windows desktop is there.
- **A task** starts the same program at signing in. It needs no administrator, runs without more rights, also on battery, and has the user's number in its name because all users share the list. If it can't be made, the key still starts us, only later.
- **Both start it with `--startup`.** Such a copy first looks at the key, and leaves if the user turned it off. If another copy runs, it leaves without a word.
- **Each start** brings the key and the task up to date, if the key names this program. So an update of the app gets the task, and a copy that is only being tried out changes nothing.
- **We may be there before Explorer.** Then there is no taskbar to note the state of, no reserved space and nobody to show a wallpaper. All of that is done when Explorer says `TaskbarCreated`.
- **At signing out** the taskbar stays on auto-hide if we start with Windows, or it would be on screen until we are there. Its own state stays in `restore.toml`.

### Coding agents

Claude Code starts our program with `--agent-hook`, and Codex with `--agent-hook codex`, when it asks for permission, begins or ends a turn, has used a tool, or ends. This second copy shows nothing. It takes what the notch needs, passes it on through a named pipe and leaves; only for a request it waits for the answer and prints it.

- **What is passed on:** the session, the name of its folder, its window, the kind of event, and for a tool its name and what it is asked to do. Prompts, the agent's answers, and the contents of files are dropped before that. The app makes a few words of what a tool did, such as "Ran npm test", and keeps only the last for each session.
- **Its window** is that of the nearest program above the hook that shows one (`core::whose`). An editor shows several from one program. Then the one in front counts if the user has just sent something, or else the one whose title names the project's folder or one around it. Codex may run its sessions in a background program that nobody above it shows. Then the windows of all other running `codex.exe` are looked at in the same way, and if nothing tells which it is, there is none. A window that is only likely never replaces one that is certain. The folder's path and the titles stay in the second copy.
- **The pipe** can only be opened by the same Windows user and not from another PC. The second copy checks that this user made it, so nobody else can answer. There is no network port.
- **How much of a plan is used:** Claude Code gives it only to its status line, as JSON on its input. Once the user turned that on, Claude Code starts our program with `--agent-line`, which passes the numbers on and prints a short line. For Codex, the second copy looks through the last part of the session file that the hook names, for the numbers only. That file's form isn't documented.
- **If anything goes wrong,** the second copy prints nothing, and the agent asks as always. That takes about 0.3 seconds with the app not running.
- **The settings** are in `settings.json` for Claude Code and in `hooks.json` for Codex, which only holds hooks. If ours were the only ones, that file goes away again. Either is only changed when the user connects or disconnects, or when our program has moved. Anything in it that isn't ours stays, in its order. If we can't read it as it should be, we leave it alone. Hooks taken out by hand aren't put back.
- **Hooks that decide nothing** run in the background, so they don't hold the agent up. Only Codex's `Stop` is waited for, as a run that ends at once would take a hook in the background with it.
- **An answer can take ten minutes,** which is their own limit for hooks. Then the request leaves the notch, and only the agent's own question is left. A run without a window, as with `claude -p`, is otherwise refused at once and now waits that long, too.
- **Codex runs a hook in PowerShell,** so the command is `& 'path' --agent-hook codex | Write-Output`. A path in quotes alone would only be a text. Without the last part PowerShell doesn't wait for a program with windows, and the answer is lost.
- **Codex runs no hook that the user hasn't trusted.** It notes that by the hook's content, so they have to do it again if our program moves.

### Supported APIs only

We change the Windows experience only with supported methods and the user's consent, so that a Windows update breaks little and everything can be put back. So we don't:

- use undocumented calls, such as `SetWindowCompositionAttribute` or the internal virtual desktop interfaces
- inject code, patch Explorer, or hide the taskbar window by force
- use accessibility APIs to control other apps, except to choose the browser tab that plays, after a click on it

### What an app offers

The launcher and Start show a menu for each app (`core::options`, `ui::options`).

- **What Windows can do with it** comes from the app's own menu in Windows (`IContextMenu`), by the names `runas`, `opennewwindow` and `openfilelocation`, which are the same in every language. So "Run as administrator" is missing where Windows doesn't offer it. This takes about 0.1 s, so it happens on a thread of its own, and the menu opens with the answer.
- **What was opened in it lately** comes from `IApplicationDocumentLists`. An app's own additions to its taskbar menu, such as VS Code's "Agents Window", are kept in a format that Microsoft doesn't document, so we leave them out.
- **Running as administrator:** Windows asks, not we, and the app itself keeps running as a normal user. The question only comes to the front if the window that asked is still there, so the launcher and Start stay open until it is answered. After a no, they stay.
- **For a file,** only programs and lists of commands get "Run as administrator", by their ending. Asking Windows for a file's menu would load the extensions of other programs into ours.

### Taskbar and dock on the same edge (proven in M0)

An auto-hidden taskbar appears when the pointer touches its screen edge, so it can slide over a dock at the bottom. Extending the input window to the screen edge prevents this. Along the whole edge, `shell::Guard` does the same with an invisible strip, but only if the user lets us hide the taskbar.

- A hidden taskbar leaves 2 physical pixels on the screen, at any scaling, so the strip is that high.
- Using the taskbar, for example with "Show Windows taskbar" in our menus, puts it in front of the strip. The strip goes back whenever another window comes to the front, to the place just in front of the taskbar. Reserving space also makes Windows lift the taskbar several times, for about half a second and without an event, so the strip goes back once more a second later. A dock that is in front, too, keeps its edge.
- The taskbar can also end up in front of the dock. The strip then notices the pointer first and brings the dock forward, but not while the taskbar is open.
- While a fullscreen app is in front, the strip waits outside the screen, so the app has all of its own. While the taskbar is at another edge, there is no strip.

**When the last open window is minimised or closed,** Windows gives the keyboard to the first window from the front that takes it, and that was the taskbar. Measured on build 26300: we gave it to the desktop 16 ms later, but the taskbar slid in all the same and stayed for 1.1 seconds. After minimising from the dock, it often stayed for good, even once other windows were open. No supported call brought it down then: not `ABM_SETSTATE`, `ABM_ACTIVATE` or `ABM_WINDOWPOSCHANGED`.

So Windows must not choose the taskbar at all. The strip lies just in front of it and takes the keyboard instead (`Kind::Edge`), says `Event::NobodyLeft`, and the desktop gets it about 15 ms later. As the strip has the keyboard at that moment, Windows doesn't refuse that. A click on the strip still doesn't take the keyboard from an app. While a fullscreen app is in front, the strip can still take the keyboard from its place outside the screen. Windows moves the taskbar behind such an app, and when a window closes, it takes the next one behind it, not the first from the front. So the strip has to follow the taskbar there: in front of everything, it worked for minimising but not for closing.

### Our Start instead of Windows' own

Only while the user lets us hide the taskbar. We don't use keyboard hooks.

**The Windows key by itself** never opens Windows' Start, so the taskbar doesn't come up with it either (`window::WinKey`):

- `RegisterHotKey` accepts the Windows key itself as a key, with `MOD_WIN`. The message comes as soon as the key goes down.
- Windows opens its Start when the key comes up, unless another key was pressed in between. So we press one that no keyboard has. Measured on build 26300: without this, the whole taskbar shows, 60 pixels high; with it, only the 2 pixels that a hidden taskbar always leaves.
- Windows has no message for letting the key go. While it is held, a timer asks every 10 to 16 ms whether it is still down and whether any other key was pressed. Which one isn't kept. The timer ends with the key or with the first other key, so combinations such as Win+E stay with Windows.
- Windows says of each key whether it is down, and whether it went down since the last look, which it then forgets. So the first look, when the message comes, must count as well: the other key can be down by then and up again before the timer looks. At that look only keys that are down count, because the rest can be from earlier typing. The rules are in `winkey` in `core`.
- If we are too slow, if an app that runs as administrator is in front, or if another app already took the key, Windows' Start opens, and the way below replaces it.

**Ctrl+Esc and Win+S** belong to Windows, which refuses to share them. So Windows opens its own first, with the taskbar, and we answer:

- `Watcher` already reports every window that comes to the front. `shell::native` recognises Start, Search and the taskbar by window class and program name. On build 26300 Windows Search gets the keyboard for Start, too, so `StartWatch` asks `IAppVisibility`, which also announces Start about 20 ms after that. Search is therefore replaced 90 ms later, when it is certain. If Start was closed less than about half a second before, the announcement takes longer: 234 ms was measured, and in other cases none came at all. So what closes our Start counts as Start, too, unless the Windows key went down since ours opened, as for Win+S (`winkey::is_start`). Esc can't be asked for: Windows doesn't say afterwards that it went down as part of Ctrl+Esc. These names aren't documented. If they change, Windows' own simply stays.
- While its Start or Search is open, Windows lets no other program come to the front. Tried on build 26300: asking plainly, after an empty mouse movement, after a shortcut of our own, and with joined input queues. All were refused. So `shell::dismiss` presses Ctrl+Esc for Start, which closes it in 16 ms, or Esc for Search, which takes about 200, and only while one of the two really has the keyboard. Once Windows reports another window in front, ours opens. If that doesn't happen within 300 ms for Start or a second for Search, Windows' own stays.
- To give the keyboard back from the taskbar, `window::to_front` registers a shortcut on a key code that no keyboard has, presses it, and lets it go again, because Windows lets a program come to the front after its shortcut was pressed. This doesn't always work: after Win+T, Windows sometimes refuses although the shortcut arrived. Trying again for half a second, going through a window of ours, and a shortcut with Alt were refused too. Then the taskbar keeps the keyboard until the user goes elsewhere.
- If ours was open, the key press was meant to close it, so the app from before gets the keyboard. Windows' Search looks like an ordinary window, so `apps::front` leaves it out by name: remembered as that app, it got the keyboard back, and the taskbar stayed up.
- Windows can report the Start that closed ours late or more than once. For 0.4 s after ours closed that way, what comes up is taken for the same press, and for 1.5 s if Windows' own has been in front without a break (`winkey::Left`). It is then closed, and ours stays closed. The launcher does the same for Windows Search. That takes about 200 ms to close, and sometimes Windows brings the app from before to the front a moment after the launcher took the keyboard. Within 0.3 s of opening that way, the launcher takes it back once (`winkey::Instead`). If Ctrl+Esc comes within about 0.4 s of its Start closing, Windows gives Search the keyboard for about 2.3 s without opening anything, and then gives it back. Our Esc doesn't shorten that. `--timing` logs what Windows reports.
- If the taskbar itself gets the keyboard, for example with Win+T, the app from before gets it back, which hides the taskbar again. After "Show Windows taskbar" we leave it alone until an app comes to the front.
- "Show Windows taskbar" gives the taskbar the keyboard, and Windows then slides it in. Seen once, on 27 December 2026: it got the keyboard and stayed hidden. So 400 ms later we look once. If it is in front and still hidden, the app from before gets the keyboard and the taskbar is asked for a second time, but never a third (`layout::ask_again`). `--timing` logs that. The cause isn't known: in 107 further tries on build 26300, in different orders and with different delays, it always came. The key press of `to_front` isn't needed for it. That is only pressed because Windows says for about 10 ms after a successful call that nothing is in front; now and then it doesn't, and the taskbar comes all the same. Since the strip takes the keyboard (see above), the second request was logged in one of four runs of `test-edge`, and a run before that stopped at the same place, because the test takes our key press for a person's. Whether the strip makes this more frequent isn't known.
- Nothing of Windows' is closed, moved or hidden by us, so nothing has to be undone after a crash.

### Taskbar while an app flashes

Windows brings a hidden taskbar up while an app wants attention, over a dock at the bottom, and keeps it there. Only the user can stop this, with "Show flashing on taskbar apps" on the Windows taskbar page. There is no supported way to change it for them, so we only link to the page. With the choice off, a flashing window left the taskbar down in a test on build 26300. We read where Windows keeps the choice (`TaskbarFlashing`) to know whether to show the link, and change nothing there.

For everyone else, the dock makes way. Windows really moves the taskbar's window, in about 8 steps over 0.2 s to show it and 13 over 0.4 s to hide it, and announces each step (`EVENT_OBJECT_LOCATIONCHANGE`, from the taskbar's thread only). `Slides` passes these on, and `layout::lift` turns the first step in each direction into one movement of the dock. While the taskbar stands still, nothing is sent. The names of the taskbar's windows aren't documented; if they change, the dock just stays where it is.

### Taskbar at another edge (Windows 11 26H2)

`Monitor::free` is the monitor without any taskbar that is always visible. The dock, the bar and their menus and panels go inside it, and move when it changes. Windows can only hide its taskbar at the bottom, so elsewhere our switch for that is off.

## Data on the PC

| File | Contents |
|---|---|
| `settings.toml` | User settings, with a version number for upgrades |
| `pins.toml` | Dock pins and their order |
| `icons/` | The dock's finished icons, under names that say nothing about the app, so the dock is complete at once. Compared with Windows' own soon after starting |
| `start.toml` | Apps pinned to Start, once the user changes them |
| `history.toml` | What was opened from the launcher and Start, and when, for ranking and for the list of what was opened lately: app names, settings pages and file paths, never searches. Can be cleared in Settings |
| `index/` | For each drive, the names of its files and folders, when they changed, and where they are. Never what is in them. Deleted when "Search the whole PC" is turned off |
| `apps.toml` | The last list of installed apps, because Windows can take 1 to 11 seconds to make one |
| `runs.toml` | Starts that have not ended properly yet, for safe mode |
| `wallpaper.toml`, `wallpaper-*.jpg` | The user's own wallpaper, to put it back, and the current theme's. Only if ours was turned on. Each theme's files have names of their own, because Windows wouldn't notice a new picture under the old name. Those of the theme before are deleted |
| `wallpaper-colour.toml` | The main colour of the wallpaper, so starting doesn't show another accent first. Only if the accent is taken from it |
| `crash.txt`, `last-crash.txt` | The latest crash report, only if the user turned them on |
| `logs/` | Up to 5 MB, with no file names, window titles or searches |

Files are written to a temporary copy and then swapped in, so a crash can't corrupt them. A damaged settings file is set aside and replaced by defaults.

## Failure handling

| Failure | Result |
|---|---|
| Our app crashes | It is gone within a tenth of a second, without waiting for the Windows report. The taskbar is at worst left on auto-hide, so it is still reachable. The original state is saved on disk and restored at the next normal exit |
| Repeated crashes at startup | After three in five minutes, start in safe mode with only Settings. Every start is noted in `runs.toml` and removed at a proper exit, so crashes that nothing else notices count too |
| Explorer restarts | Listen for `TaskbarCreated` and register again |
| Graphics device is lost | Recreate it and redraw |
| An app runs as administrator | We can show it, but Windows may block some actions on it |
| Uninstalled while running, or after a crash | The uninstaller first starts `shell-layer --uninstall`, see [below](#installing-and-uninstalling). If that can't close the running copy, nothing is removed |
| The Store package is uninstalled while running, or after a crash | Windows starts nothing of ours then, see [below](#the-package-for-the-microsoft-store) |

## Installing and uninstalling

`tools\setup.ps1` builds one setup program with Inno Setup. It installs into `%LOCALAPPDATA%\Programs` for one user, without administrator rights. The program holds Microsoft's C runtime (`.cargo\config.toml`), because a new Windows doesn't bring `VCRUNTIME140.dll` along.

- **Updating:** the setup runs the new program with `--close`. That asks the running copy to exit, waits, and after 10 seconds ends it. Settings stay.
- **Uninstalling** runs `--uninstall` (`leave.rs`) before any file goes:

| What we changed | How it goes back |
|---|---|
| A running copy | Closed first, or it would write its files again |
| Taskbar on auto-hide | From `restore.toml`, which is on the disk since before the change, so a crash doesn't matter |
| Wallpaper | From `wallpaper.toml`, for each monitor. One that the user chose since stays. If they had deleted their picture, our copy of it is the one on the desktop, so that file is kept |
| Starting with Windows | The `Run` value, Windows' note on whether it may, and our task |
| The settings of Claude Code and Codex | Only our hooks are taken out |
| `%LOCALAPPDATA%\ShellLayer` | Only files we know are deleted. Anything else stays, with the folder |

Its exit code says what couldn't be put back, and the uninstaller tells the user how to do that by hand. Reserved screen space, shortcuts and the strip over the taskbar's edge end with the program. Wi-Fi networks and paired devices stay, as the user added them to Windows.

`tools\test-setup.ps1` and `tools\test-leave.ps1` check all of this.

### The package for the Microsoft Store

`tools\package.ps1` builds an MSIX package, which the Store signs. Windows installs, updates and removes it, so it has no uninstaller that could start `--uninstall`. `platform::package` holds what is different:

| | Setup program | Package |
|---|---|---|
| Files | `%LOCALAPPDATA%\ShellLayer` | The package's `LocalState`, which Windows deletes with it. Explorer can read our wallpaper there, unlike in the rest of a package's AppData |
| Starting with Windows | The `Run` value and a task in the Task Scheduler | A startup task in the manifest. A task of our own would stay behind |
| Signing out | The taskbar stays hidden if we start with Windows | It always comes back, as Windows ends us the same way to remove us |
| What Claude Code and Codex start | The program's path | The package's alias, because the program's folder has another name in every version |
| New versions | The user gets them | The Store brings them |

What we changed goes back in one of these ways:

1. **Exiting** puts the taskbar and wallpaper back, as always.
2. **Uninstall** in Settings, About, also takes our hooks out of the settings of Claude Code and Codex, and then opens the list of apps in Windows. This is the way we tell people to use, because nothing can end us halfway.
3. **Uninstalled in Windows while it runs:** Windows announces it (`PackageCatalog.PackageUninstalling`), and we put everything back and exit. At the same moment it tells our windows that the session ends, so both can ask for the same thing. On 28 December 2026 this worked in four runs out of four and took one to two seconds. Windows doesn't promise any time for it, though, so this is only a second net.

Nothing helps if it is uninstalled after a crash without being started again. The taskbar then stays on auto-hide and the wallpaper stays ours until the user changes them. The help says how.

`tools\test-package.ps1` checks the three ways.

## Performance limits

Measured on a PC with 8 GB of memory and integrated graphics, using a release build, five minutes after startup.

| Measure | Limit |
|---|---|
| Idle memory (private working set): dock, bar and launcher | 60 MB |
| Idle CPU | Under 0.1% averaged over 5 minutes |
| Late frames while the dock, a panel or the overview moves | Under 1% for the dock, under 5% for the overview. A frame is late when it takes over one and a half times as long as usual |
| Drawing by Windows while nothing moves | No more than without our app |
| Extra graphics use of our glass, with something always moving behind it | Under 8% of the graphics processor |
| Startup to visible dock | Under 1 second |
| Launcher shortcut to visible | Under 100 ms |
| App results after a key press | Under 50 ms |
| Memory growth over 24 hours | Under 5 MB |
| Download size | Under 15 MB |

How we meet them:

- Ambient mode has one timer that fires after the time the user chose, looks whether anybody was there, and waits again. While it is seen it draws once a minute. If the time is up but a video or a call needs the screen, it looks again each minute.
- The companion looks at the pointer 20 times a second while that moves, and not at all while it rests or while the companion can't be seen. Its movements are lists of keys that the compositor plays. The longest takes 10 seconds, and four single timers let it blink after the pointer has come to rest.
- React to events. The only regular timer is the clock, once a minute. While the music card is open and something plays, one more moves the time each second. The notch has the same for its music page and its first page, and one for its focus timer and stopwatch: it fires when a time that can be seen changes, and otherwise only at the end.
- Save tasks and notes 0.7 seconds after the last change and on closing, not with each letter.
- Decode icons at the size shown, in a cache with a fixed limit.
- The program asks Windows for the segment heap, in its manifest (`crates/app/build.rs`). Windows' own apps use it, and Microsoft recommends it for all.
- Five seconds after the last drawing, Direct3D gives back the memory it keeps for the next one (`Gfx::rest`). One timer that fires once does this, and only after something was drawn.
- The dock's listener for moved windows pauses 80 ms after each thing it hears, because Windows reports every step of the pointer there, too. The dock waits 120 ms for windows to come to rest anyway.
- A finished list of a drive's files is taken over at the next start if the app ended before the launcher was opened.
- Load Settings and other panels on demand, and free them after closing.
- Stop all drawing while hidden or behind a fullscreen app. The clock stops while the screens are off, which also covers a locked PC.
- Never let an animation repeat without an end. Even an invisible one makes Windows draw the whole screen 60 times a second.

Loading the graphics driver costs about 28 MB, so we draw icons and text in software (WARP) and let the Windows compositor animate them on the GPU. In M0, a window built this way used 4.3 MB.

## Security and privacy

- The app opens no internet connection of its own. Web searches, the help, the source code and new versions open in the user's own programs, when they choose it.
- The code is public, so nothing in it may be secret, and no protection may depend on others not knowing it.
- Crash reports have no server. The user reads the report in Settings and copies it into an issue. It holds the error with everything in quotes removed, the call stack as `module+offset`, the app version and the Windows build. There is no memory dump. `tools\read-crash.ps1` turns the offsets into source lines, using the `.pdb` file kept for each version.
- The released program contains no folder names of the PC it was built on. `tools\setup.ps1` refuses to continue if it does.
- Review new dependencies. `tools\check-release.ps1` checks their licences, and asks osv.dev, which includes the RustSec list, about known holes.

## References

- [SHAppBarMessage](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shappbarmessage) and [ABM_SETSTATE](https://learn.microsoft.com/en-us/windows/win32/shell/abm-setstate)
- [DWM_SYSTEMBACKDROP_TYPE](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwm_systembackdrop_type)
