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

As of 2026-12-25, everything planned for 1.0 is built, and nothing is on sale. As of 2026-12-24, every "Must" and "Should" requirement for the dock and bar is built. The launcher, settings and first-run setup (M3) are also built and pass their tests on screen. M0 to M2 are not finished by their "done when" lists, because the remaining items need the user or other hardware.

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

**M6** is built on the branch `m6-first-sale`, which includes `main` with M5. What only you can do is in the [launch guide](08-launch-guide.md).

| Part | State |
|---|---|
| Trial, activation, moving and refunds | Built. `test-licence` passes all 30 checks against a pretend shop, in about half a minute. A made-up key sent to Dodo's own test server got the answers we expect. **No real purchase yet** |
| Crash reports | Built. A deliberate panic and a deliberate fault both leave a report, and `read-crash` finds the source lines |
| Logo and icons | Built, readable at 16 px. Yours to approve |
| Store package | Builds, 1.1 MB. **Not installed, certified or submitted yet** |
| Website, help and policies | Built, and looked at in light, dark and phone size. The policies need a legal check |
| Crates | 41, all under licences we may use, none with a known hole on 25 December 2026 |
| Name, accounts, Store submission, beta | **Need you** |

| Desktop tests with M6, 25 December 2026, `fast` build | Result |
|---|---|
| `test-licence`, `test-dock`, `test-bar`, `test-settings`, `test-launcher`, `test-panel`, `test-control`, `test-looks`, `test-extras`, `test-status`, `test-media` | All 194 checks pass |
| `test-safety` | 12 of 13 pass, see below |
| `test-overview` | 22 of 23 pass, see below |

**Still open for M6**

- `test-safety`: its check of an Explorer restart proved nothing before, because the message went to no window. Now it arrives, and the bar's space was not back after the 0.6 seconds the test allowed. Measured three times, it is back after 1.0, 1.0 and 1.7 seconds. The test now waits for that, and has to run once more
- Smoothness of the overview: 5.1% of frames were late while opening and closing it, and the limit is 5%. M5's build had 7.4% the same day, after 1.5% in an earlier run, so M6 is not shown to be the cause, and the figure varies a lot. To be measured again, also on the release build
- `test-package` with the new package, and Narrator on the new pages
- Safe mode after repeated crashes, which the [architecture](03-architecture.md#failure-handling) describes, was never built
- Windows holds a program for 10 to 17 seconds after a fault while it writes its own report. Until then the frozen pieces stay on screen, and starting the app again does nothing

**Still open**

- M3: repeating the other desktop tests after the memory fix (`test-settings` passed), and Narrator
- Memory: growth on the combined version is small now, but not shown to stop. Closing Settings leaves 22.4, 23.1, then 23.9 MB after one and five more rounds; before the drawing fix it was 23.1, 25.7 and 28.9. The old build was not measured again, so the fix is likely but not proven to be the reason. Over 15 openings on screen, growth after the third was 0.07 MB each with everything on, 0.12 without the Control Center and 0.13 without the dock, so neither causes it. With hidden windows, 660 openings stay level
- Desktop tests: sometimes the pointer goes back by itself to exactly the test's previous step: three times in `test-control`, at least once in `test-looks`. Windows had received no input then, so it was not a person or a device. The cause is not known. The guard in `tools\desk.ps1` now puts it back and says so, but only at exactly that step, with no input other than the test's own, and after the test's first click or key press. Any other movement still stops the test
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
