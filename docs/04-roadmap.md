# 4. Roadmap

Each milestone ends with something you can run. The next one starts only when its "done when" list is met. There are no dates, because the pace depends mostly on your testing and feedback.

| Milestone | Result | Size | Release |
|---|---|---|---|
| **M0** | Risky ideas proven, direction confirmed | Small | - |
| **M1** | Working dock | Large | Private |
| **M2** | Top bar | Medium | Private |
| **M3** | Launcher and complete settings | Large | Private |
| **M4** | Control Center | Medium | Private |
| **M5** | Window overview | Medium | Private |
| **M6** | Trial, licensing, packaging, website and beta | Medium | **1.0, first sale** |
| **M7** | File preview | Medium | 1.1, free update |

Control Center and the window overview come before the first sale because a [free competitor](06-business-and-licensing.md#competitors) already offers a dock, top bar and search. The cost is a longer wait before the first income, so we test interest with short clips from M1 onwards.

## Progress

As of 2026-12-24, every "Must" and "Should" requirement for the dock and bar is built. The launcher, settings and first-run setup (M3) are also built and pass their tests on screen. M0 to M2 are not finished by their "done when" lists, because the remaining items need the user or other hardware.

| Measured on the release build | Result | Limit |
|---|---|---|
| Idle memory, dock and bar | 10-13 MB | 60 MB, launcher included |
| Idle CPU over 5 minutes (before previews and file drop were added) | 0.016% of one core | 0.1% |
| Startup to visible dock, new copy of the program | 0.6-0.8 s; 1.1 and 1.7 s in one run made while Windows was still settling | 1 s |
| Startup to visible dock, later starts | 0.4 s; 1.0-1.1 s in that same unsettled run | 1 s |
| Frames while hovering | 60 per second, none of 600 late, 99% within 19.1 ms | 99% under 16.7 ms |
| Memory over 4 equal rounds of heavy use | Level at 12 MB | Under 5 MB growth in 24 hours |
| Program size | 1.5 MB | 15 MB |
| Launcher shortcut to visible | 7-13 ms over 5 tries | 100 ms |
| Launcher work per key press | At most 7.1 ms | 50 ms |
| Memory after using dock, bar and launcher | 23 MB | 60 MB |
| Memory after opening and closing Settings (test build) | 22.4 MB, 22.6 after one more round, 23.3 after five | Under 2 MB growth over the last four |
| Mute to bar update | 0.3 s | 1 s |
| New track to bar update | Under 0.3 s | 1 s |

Frames and memory were measured before the last changes to window marks, media and space handling.

Measured on one PC with 24 GB of memory, not the 8 GB PC the limits describe. At 60 Hz a frame lasts 16.7 ms, so timing jitter alone breaks the frame limit as written; an idle desktop also measures 17-18 ms. The limit needs rewording.

When screen space is reserved or released, Windows freezes every window for about half a second, sometimes over a second. A bare script without our app causes the same freeze, so we can't avoid it. It happens at start, on exit, and when the dock moves or its auto-hide changes.

| Desktop suite, 24 December 2026 | Result on M3 combined with the M4 branch, release build |
|---|---|
| `test-launcher`, `test-dock`, `test-bar`, `test-looks`, `test-safety`, `test-extras` | All 97 checks pass (25, 21, 18, 6, 13 and 14) |
| `test-settings` | All 36 pass on M3 alone, test build. The combined version passes too since the drawing fix, release build |
| `test-status` | 1 check passed, then the mouse was moved. Last full pass was before M3 |
| `test-media` | Not run since before M3 |

**Still open**

- M3: repeating the desktop tests after the memory fix, and Narrator. `test-status` (4) and `test-media` (7) passed on the combined version before the fix
- Memory: growth on the combined version is small now, but not shown to stop. Closing Settings leaves 22.4, 23.1, then 23.9 MB after one and five more rounds; before the drawing fix it was 23.1, 25.7 and 28.9. The old build was not measured again, so the fix is likely but not proven to be the reason. Over 15 openings on screen, growth after the third was 0.07 MB each with everything on, 0.12 without the Control Center and 0.13 without the dock, so neither causes it. With hidden windows, 660 openings stay level
- Desktop tests: at least one stop for "someone else used the mouse" had the pointer exactly one step behind our own movement, and M4 saw the same twice. The cause is not known. The "last input" time in the message does not help, because the guard releases the mouse button just before reading it. The guard is unchanged
- No test covers icons moving under a file held still over the dock. Drops are refused then until the pointer moves
- M0: trying Muelle and MyDockFinder
- M1: a week of daily use
- M2: a real second monitor. Mixed scaling was only simulated on one screen
- Needs the user present: Narrator, sleep and wake, a real Explorer restart (it closes open folder windows; only its message was simulated), and the Lock, Sleep, Restart and Shut down actions
- Needs time: 24-hour memory growth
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

**Stop or change direction if** you can't name a clear reason to pay for ours, or if there is no acceptable way to do 1, 2 or 3.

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

## M6: First sale

- Final name, logo and website
- Trial, licence activation and deactivation
- Opt-in crash reports
- MSIX package submitted to the Store. Send an early build for certification **at the start** of M6, since a rejection here changes the plan
- Privacy policy, licence terms and refund policy
- Closed beta with 10 to 20 people on different PCs

**Done when:** the [release checklist](05-test-and-release.md#release-checklist) is complete, and a stranger can go from the website to a paid, activated app without help.

## M7: File preview

Requirements P1 and P2. **Done when:** supported files open within 300 ms on the reference PC, and damaged or huge files can't crash the app.

## Later ideas, not promised

- ARM64 version
- More languages
- Extra looks for the same pieces

## Who does what

| Work | Claude | You |
|---|---|---|
| Code, tests, measurements and docs | Yes | Review when you like |
| How it looks and feels | Proposes | **Decides** |
| Daily use on a real PC | - | Yes |
| Accounts, identity checks, payments and taxes | Explains the steps | **Must be you** |
| Final say on each release | - | Yes |
