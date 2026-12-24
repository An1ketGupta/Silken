# Windows Shell Layer (working title)

A light, polished desktop layer for Windows 11: dock, top bar, launcher, Control Center, window overview and file preview, all designed as one product. Built in native Rust.

**Status:** the dock (M1), top bar (M2), launcher and settings (M3) and Control Center (M4) are built. See [what is still open](docs/04-roadmap.md#progress).

## Try it

Build once, then start it:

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

Right-click the dock's background for its settings. `Ctrl+Alt+D` moves the keyboard to the dock and `Ctrl+Alt+B` to the bar. `Ctrl+Alt+C` opens the Control Center. Developer notes are in [CLAUDE.md](CLAUDE.md).

## Docs

| Doc | Answers |
|---|---|
| [1. Product requirements](docs/01-product-requirements.md) | What are we building, for whom, and what are we leaving out? |
| [2. Design spec](docs/02-design-spec.md) | How does it look, move and behave? |
| [3. Technical architecture](docs/03-architecture.md) | How is it built, and how fast must it be? |
| [4. Roadmap](docs/04-roadmap.md) | In what order, and when is each part done? |
| [5. Test and release plan](docs/05-test-and-release.md) | How do we check it and get it to users? |
| [6. Business and licensing](docs/06-business-and-licensing.md) | Who are the competitors, and how does selling work? |
| [7. Risks and decisions](docs/07-risks-and-decisions.md) | What could go wrong, and what has been decided? |

To see the design, open the [interactive mockup](mockup/index.html) in a browser.

Start with the [decisions you need to make](docs/07-risks-and-decisions.md#decisions-you-need-to-make).
