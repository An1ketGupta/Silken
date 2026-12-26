# 5. Test and release plan

## Automated tests, on every change

| Type | Covers |
|---|---|
| Unit tests | Window grouping, search ranking, calculator, settings upgrades, crash reports |
| Integration tests | Taskbar save and restore, window detection using test windows, damaged data files |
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
| Building it from the source code | Free | Needs Rust and the Windows SDK | Always possible |
| Download from GitHub, signed through the [SignPath Foundation](https://signpath.org/terms) | Free for open source, if it accepts the project | The publisher shown is the foundation | **Second choice**, for people without the Store. Apply once the code is public |
| Installer signed with an OV certificate | About $150-300 a year | A warning at first, until enough people install it | Not worth it for a free app |
| Installer signed with Azure Artifact Signing | About $10 a month | Same early warnings | Individuals in the USA and Canada only |
| Unsigned installer | Free | A warning on every version. Smart App Control can block it completely | **Not recommended.** People would learn to ignore the warning |

**Recommended flow:** the website and the README present the app. Their button opens the free Store listing. Every release is also a tag on GitHub, so anyone can see which code it was built from.

Microsoft [allows free and open-source apps](https://www.windowscentral.com/microsoft/microsoft-removes-restrictions-on-generally-free-and-open-source-apps-in-microsoft-store) in the Store if the people who made them list them.

Updates come through the Store, so we don't need to build an updater. Copies from GitHub or built from the source don't update by themselves.

## Versions

- `1.2.3`: 1 is a major version, 2 adds features, 3 fixes problems.
- Every release has a tag such as `v1.2.3` and short, plain release notes.
- Where the Store allows it, roll out in stages: 10%, then 50%, then everyone.
- If a release goes wrong, stop the rollout and publish a fixed version with a higher number.

## Release checklist

Nothing is ticked until it has been checked on the version that is released. `tools\check-release.ps1` checks the parts a script can see. The steps only you can do are in the [launch guide](08-launch-guide.md).

**Quality**
- [ ] All automated and manual tests pass
- [ ] Every performance limit is met, including the 24-hour run
- [ ] No known crash, and no bug that leaves the desktop unusable
- [ ] Install, update and uninstall tested on a clean PC
- [ ] A fresh clone builds with only the steps in the README

**Open source**
- [ ] The repository is public, with `LICENSE`, `README.md` and `CONTRIBUTING.md`
- [ ] Nothing private is in the code or its history
- [ ] Security problems can be reported in private
- [ ] The release has its tag, and its `.pdb` is kept

**Legal and store**
- [ ] The final name has been checked for trademarks
- [ ] No Apple or Microsoft artwork, fonts or names used as ours
- [ ] The privacy policy is published
- [ ] The licences of the parts others wrote are listed in the app
- [ ] The Store listing says that it is free and open source, and links to the code

**Support**
- [ ] The help page covers taskbar restore and uninstalling
- [ ] The support email works

## Sources

- [Code signing options](https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options)
- [SmartScreen reputation](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation)
- [Microsoft Store FAQ](https://learn.microsoft.com/en-us/windows/apps/publish/faq/get-started-with-the-microsoft-store)

Checked 24 December 2026, SignPath and the rules for open-source apps on 26 December, and the [Store policies](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies) (version 7.20) on 25 December 2026.
