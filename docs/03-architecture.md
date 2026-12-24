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
   +--------+---------+----------+---------+-----------+
   | dock   | bar     | launcher | settings| licence   |   features
   +--------+---------+----------+---------+-----------+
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
| `dock`, `bar`, `launcher`, `control-center`, `overview`, `settings` | One feature each | Don't depend on each other |
| `licence` | Trial, activation, validation | The only crate that contacts the payment provider |
| `app` | Starts and stops the enabled features | Contains no feature logic |

`preview` is added in M7 in the same way.

## How it runs

- **UI thread:** owns all windows and the message loop. It never waits on disk or network.
- **Worker threads:** load icons, search files and contact the licence API, then post results back.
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

## Windows features we rely on

| Need | API | Notes |
|---|---|---|
| Reserve space for the bar and dock | `SHAppBarMessage` | Must handle Explorer restarting |
| Auto-hide the taskbar | `ABM_GETSTATE`, `ABM_SETSTATE` | Save the original state first |
| Detect window changes | `SetWinEventHook`, out-of-context | No code enters other apps |
| List windows | `EnumWindows`, plus cloaked and owner checks | Rules must filter out hidden and helper windows |
| Group windows by app | AppUserModelID, then executable path | Packaged apps need special handling |
| List and launch apps | `shell:AppsFolder`, `IApplicationActivationManager`, `ShellExecuteEx` | Covers desktop and Store apps |
| Live previews | `DwmRegisterThumbnail` | Drawn above everything else in our window, can't fade, and has nothing for a minimised window, which gets its icon instead |
| Shortcuts | `RegisterHotKey` | Fails cleanly if already taken |
| File search | Windows Search through OLE DB | Finds only indexed locations. 0.1-0.4 s per search on the development PC |
| Start with Windows | `StartupTask` in a package, otherwise the `Run` registry key | If the user turned it off in Windows, only Windows can turn it back on |
| Volume | Core Audio | Sends change events |
| Battery | Power setting notifications | Sends change events |
| Network status | Network List Manager | Sends change events |
| Now playing | `GlobalSystemMediaTransportControlsSessionManager` | Check the package capability |
| Wi-Fi and Bluetooth switches | `Windows.Devices.Radios` | Sends change events. Needs the `radios` package capability |
| Laptop brightness | WMI brightness methods | Sends change events. Laptop screens only; external monitors are out of scope. A change made about 15 ms after another can be lost although Windows reports success, so we read it back and repeat it |
| Fullscreen detection | AppBar notifications and foreground window size | Test with games |
| Accessibility | UI Automation through the AccessKit crate | **(prove in M0)** |
| Input for Asian languages | IME window messages | Needed in the launcher |

### Supported APIs only

Store policy 10.2.8 requires supported methods, and the user's consent, for changes to the Windows experience. So we don't:

- use undocumented calls, such as `SetWindowCompositionAttribute` or the internal virtual desktop interfaces
- inject code, patch Explorer, or hide the taskbar window by force
- use accessibility APIs to control other apps

### Taskbar and dock on the same edge (proven in M0)

An auto-hidden taskbar appears when the pointer touches its screen edge, so it can slide over a dock at the bottom. Extending the input window to the screen edge prevents this. The taskbar still opens when the pointer touches the edge beside the dock.

## Data on the PC

| File | Contents |
|---|---|
| `settings.toml` | User settings, with a version number for upgrades |
| `pins.toml` | Dock pins and their order |
| `history.toml` | What was opened from the launcher, for ranking: app names and file paths, never searches. Can be cleared in Settings |
| `apps.toml` | The last list of installed apps, because Windows can take 1 to 11 seconds to make one |
| `licence.bin` | Trial start or activation, encrypted with Windows DPAPI |
| `logs/` | Up to 5 MB, with no file names, window titles or searches |

Files are written to a temporary copy and then swapped in, so a crash can't corrupt them. A damaged settings file is set aside and replaced by defaults.

## Failure handling

| Failure | Result |
|---|---|
| Our app crashes | The taskbar is at worst left on auto-hide, so it is still reachable. The original state is saved on disk and restored at the next normal exit |
| Repeated crashes at startup | After three in five minutes, start in safe mode with only Settings |
| Explorer restarts | Listen for `TaskbarCreated` and register again |
| Graphics device is lost | Recreate it and redraw |
| An app runs as administrator | We can show it, but Windows may block some actions on it |
| Uninstalled while running | An MSIX package can't run its own cleanup, so auto-hide may remain. Settings and the help page explain how to turn it off |

## Performance limits

Measured on a PC with 8 GB of memory and integrated graphics, using a release build, five minutes after startup.

| Measure | Limit |
|---|---|
| Idle memory (private working set): dock, bar and launcher | 60 MB |
| Idle CPU | Under 0.1% averaged over 5 minutes |
| Dock animation | 60 fps, with 99% of frames under 16.7 ms |
| Startup to visible dock | Under 1 second |
| Launcher shortcut to visible | Under 100 ms |
| App results after a key press | Under 50 ms |
| Memory growth over 24 hours | Under 5 MB |
| Download size | Under 15 MB |

How we meet them:

- React to events. The only regular timer is the clock, once a minute.
- Decode icons at the size shown, in a cache with a fixed limit.
- Load Settings and other panels on demand, and free them after closing.
- Stop all drawing while hidden, locked or behind a fullscreen app.

Loading the graphics driver costs about 28 MB, so we draw icons and text in software (WARP) and let the Windows compositor animate them on the GPU. In M0, a window built this way used 4.3 MB.

## Security and privacy

- Contact only the payment provider's licence API, and the crash report address if the user opts in. Everything uses HTTPS.
- Ship no secret keys in the app.
- Show the user a crash report before it is sent. It holds the error, call stack, app version and Windows build, and no memory dump.
- Review new dependencies, and run `cargo audit` and `cargo deny` before each release.

## References

- [SHAppBarMessage](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shappbarmessage) and [ABM_SETSTATE](https://learn.microsoft.com/en-us/windows/win32/shell/abm-setstate)
- [DWM_SYSTEMBACKDROP_TYPE](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwm_systembackdrop_type)
- [Microsoft Store policies](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies)
- [How packaged desktop apps run](https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-behind-the-scenes)
