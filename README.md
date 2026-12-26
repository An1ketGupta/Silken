# Skerry (temporary name)

A light, polished desktop layer for Windows 11: dock, top bar, launcher, Control Center, window overview and file preview, all designed as one. Free and open source, in native Rust.

**Status:** everything for 1.0 is built: dock, top bar, launcher, settings, Control Center, window overview, Store package and website. Not released yet. See [what is still open](docs/04-roadmap.md#progress) and the [launch guide](docs/08-launch-guide.md).

## Try it

You need Windows 11 (22H2 or later), [Rust](https://rustup.rs) with the MSVC tools, and the Windows SDK. Build once, then start it:

```powershell
cargo build --release
```
```powershell
.\target\release\shell-layer.exe
```

To stop it, choose **Exit** from the wave menu at the top left, or run:

```powershell
.\target\release\shell-layer.exe --quit
```

Right-click the dock's background for its settings. `Ctrl+Alt+D` moves the keyboard to the dock and `Ctrl+Alt+B` to the bar. `Ctrl+Alt+C` opens the Control Center and `Ctrl+Alt+W` the window overview. Hold Alt and press the key above Tab to switch windows. Developer notes are in [CLAUDE.md](CLAUDE.md).

## Docs

| Doc | Answers |
|---|---|
| [1. Product requirements](docs/01-product-requirements.md) | What are we building, for whom, and what are we leaving out? |
| [2. Design spec](docs/02-design-spec.md) | How does it look, move and behave? |
| [3. Technical architecture](docs/03-architecture.md) | How is it built, and how fast must it be? |
| [4. Roadmap](docs/04-roadmap.md) | In what order, and when is each part done? |
| [5. Test and release plan](docs/05-test-and-release.md) | How do we check it and get it to users? |
| [6. Open source](docs/06-open-source.md) | Which licence, why, and what else is out there? |
| [7. Risks and decisions](docs/07-risks-and-decisions.md) | What could go wrong, and what has been decided? |
| [8. Launch guide](docs/08-launch-guide.md) | What must the maintainer do before the first release? |

To see the design, open the [interactive mockup](mockup/index.html) in a browser.

## Taking part

Bug reports, ideas and code are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) says how, and the [open decisions](docs/07-risks-and-decisions.md#decisions-you-need-to-make) show what isn't settled yet.

## Licence

[MIT](LICENSE). Use it, change it and share it, also at work, as long as the notice stays. The parts others wrote are listed with their licences in [licences.txt](crates/app/licences.txt).

Windows is a trademark of Microsoft, which has no part in this project.
