# 5. Test and release plan

## Automated tests, on every change

| Type | Covers |
|---|---|
| Unit tests | Window grouping, search ranking, calculator, settings upgrades, trial and licence rules |
| Integration tests | Taskbar save and restore, window detection using test windows, damaged data files |
| Licence tests | The payment provider's test mode, including offline, refunded and already-used keys |
| Code checks | `clippy`, and `tools\check-release.ps1` for known holes and licences of the crates we use |

## Performance tests, on every milestone and release

A script records memory, CPU and startup time against the [limits](03-architecture.md#performance-limits). Frame times are recorded with Windows Performance Recorder. A 24-hour run checks for memory growth. **A release that breaks a limit doesn't ship** until it is fixed, or the limit is deliberately changed in the decision log.

## Manual tests, before every release

### Setups

| Area | Cases |
|---|---|
| Windows | 22H2 or the oldest version still supported by Microsoft, plus the current version |
| Graphics | Intel, AMD and NVIDIA |
| Displays | One; two with different scaling; portrait; unplugging while running |
| Scaling | 100%, 125%, 150%, 200% |
| Modes | Light, dark, high contrast, reduced motion, battery saver |

### Situations most likely to break

- Restart Explorer while the app is running
- End our app from Task Manager, then start it again
- Sleep and wake, lock and unlock, switch users
- Fullscreen game, borderless game, fullscreen video
- An app running as administrator in front
- An app with 10 windows; Store apps; web apps installed from a browser
- Taskbar already on auto-hide before our first run: it must stay that way after exit
- Another dock or bar running at the same time
- Remote Desktop connecting and disconnecting

### Feel

You use each build for normal work and note anything that feels slow, jumpy or surprising. These notes count as bugs.

## How users get the app

| Path | Cost | What users see | Decision |
|---|---|---|---|
| **MSIX through the Microsoft Store** | Free signing | No SmartScreen warning | **Recommended** |
| Installer signed with an OV certificate | About $150-300 a year | A warning at first, until enough people install it | Later, if there is demand |
| Installer signed with Azure Artifact Signing | About $10 a month | Same early warnings | Individuals in the USA and Canada only |
| Unsigned installer | Free | A warning on every version. Smart App Control can block it completely | **Not suitable for a paid app** |

**Recommended flow:** your website presents the product and sells the licence. Its Download button opens the free Store listing, and the app is unlocked with the licence key. This keeps sales on your own website with no signing cost.

Microsoft's documentation says non-game apps can use their own commerce platform and keep 100% of the revenue. The Store listing must state the price and the trial terms.

Updates come through the Store, so we don't need to build an updater.

## Versions

- `1.2.3`: 1 is a major version, 2 adds features, 3 fixes problems.
- Every release has short, plain release notes.
- Where the Store allows it, roll out in stages: 10%, then 50%, then everyone.
- If a release goes wrong, stop the rollout and publish a fixed version with a higher number.

## Release checklist

Nothing is ticked until it has been checked on the version that is released. `tools\check-release.ps1` checks the parts a script can see. The steps only you can do are in the [launch guide](08-launch-guide.md).

**Quality**
- [ ] All automated and manual tests pass
- [ ] Every performance limit is met, including the 24-hour run
- [ ] No known crash, and no bug that leaves the desktop unusable
- [ ] Install, update and uninstall tested on a clean PC

**Licensing**
- [ ] A real purchase, activation, move to another PC, and refund all work
- [ ] The trial starts, warns and ends correctly
- [ ] The app keeps working offline after activation

**Legal and store**
- [ ] The final name has been checked for trademarks
- [ ] No Apple or Microsoft artwork, fonts or names used as ours
- [ ] Privacy policy, licence terms and refund policy are published
- [ ] Open-source licences are listed in the app
- [ ] Price and trial terms are in the Store listing

**Support**
- [ ] The help page covers taskbar restore, uninstalling and moving a licence
- [ ] The support email works

## Sources

- [Code signing options](https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options)
- [SmartScreen reputation](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation)
- [Microsoft Store FAQ](https://learn.microsoft.com/en-us/windows/apps/publish/faq/get-started-with-the-microsoft-store)

Checked 24 December 2026, and the [Store policies](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies) (version 7.20) on 25 December 2026.
