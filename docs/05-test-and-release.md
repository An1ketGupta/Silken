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

From GitHub, and since 29 December 2026 also from the [Microsoft Store](https://apps.microsoft.com/detail/9N2DFXK44B7D), as "Silken Desktop". On GitHub it is a setup program on the releases page of the public repository. `.github/workflows/release.yml` builds it from the tag, so everyone can see which code it came from. The Store package is built with `tools\package.ps1` on the maintainer's PC. Build it from the commit of the tag, so that both are the same version.

| Path | Cost | What users see | Decision |
|---|---|---|---|
| **Setup program from GitHub, not signed** | Free | "Windows protected your PC" on every new version, until enough people have used it. Smart App Control can block it completely | **For the first release.** The README explains the warning |
| The same, signed through the [SignPath Foundation](https://signpath.org/terms) | Free for open source, if it accepts the project | The foundation as the publisher. Warnings at first, but the reputation carries over to new versions | **Later.** It wants a project that is already known. It turned down three small ones in 2026 whose answers we found, for too few users, stars and articles |
| Signed with an OV certificate | About $150-300 a year | The same early warnings | Not worth it for a free app |
| MSIX through the Microsoft Store | Free, also the account | No warning | **In use** since 29 December 2026, beside the setup program. `tools\package.ps1` builds it |
| Building it from the source code | Free | Needs Rust and the Windows SDK | Always possible |

The app never looks for new versions by itself. "See the latest version" in Settings opens the releases page, and the new setup goes over the old version. The Store updates its own copies.

**To see whether both have the same version:** the releases page shows the one on GitHub. The Store's page shows only a date and what is new, so install it from there and run `Get-AppxPackage *SilkenDesktop | Select-Object Version, SignatureKind`. `SignatureKind` must be `Store`.

## Versions

- `1.2.3`: 1 is a major version, 2 adds features, 3 fixes problems.
- Every release has a tag such as `v1.2.3` and short, plain release notes.
- If a release goes wrong, mark it as a pre-release so that it is no longer the latest, and publish a fixed version with a higher number.

## Release checklist

Nothing is ticked until it has been checked on the version that is released. `tools\check-release.ps1` checks the parts a script can see. The steps only you can do are in the [launch guide](08-launch-guide.md).

**Quality**
- [ ] All automated and manual tests pass
- [ ] Every performance limit is met, including the 24-hour run
- [ ] No known crash, and no bug that leaves the desktop unusable
- [ ] `tools\test-setup.ps1` and `tools\test-leave.ps1` pass
- [ ] `tools\test-package.ps1` passes, if the version also goes to the Store
- [ ] Install, update and uninstall tested on a clean PC, with the file downloaded from GitHub
- [ ] A fresh clone builds with only the steps in the README

**Open source**
- [ ] The repository is public, with `LICENSE`, `README.md` and `CONTRIBUTING.md`
- [ ] Nothing private is in the code or its history
- [ ] Security problems can be reported in private
- [ ] The release has its tag, its notes, the SHA-256 and the symbols
- [ ] If the version also goes to the Store, the Store delivers it

**Legal**
- [ ] No Apple or Microsoft artwork, fonts or names used as ours
- [ ] The privacy policy is published
- [ ] The licences of the parts others wrote are listed in the app

**Support**
- [ ] The help page covers taskbar restore and uninstalling
- [ ] Issues and private security reports are turned on

## Sources

- [Code signing options](https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options)
- [SmartScreen reputation](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation)

Checked 24 December 2026, SignPath, SmartScreen and the Store again on 28 December.
