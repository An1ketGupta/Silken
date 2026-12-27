# 6. Open source

Since 26 December 2026 the app is **free and open source**, instead of a paid app for $3.99. Nothing is sold: there is no trial, no licence key, no shop and no paid extra. The earlier plan is in the history of this file (`docs/06-business-and-licensing.md`) and in the [decision log](07-risks-and-decisions.md#decision-log).

## What people get

- Every feature, on as many PCs as they like, at home or at work.
- The whole source code, with the right to read, change and share it.
- No account, no advertising and no usage analytics.
- Help and fixes as time allows. Nothing is promised, and the licence says so.

## The licence

The code is under the **[GPL-3.0](../LICENSE)** (`GPL-3.0-only`) since 27 December 2026. You chose it because you don't want others to make closed copies. Before, it was MIT, but no version was ever public under it.

- Others may use, study, change and share it. Whoever passes on a changed version must do so under the same licence, with its source code.
- **It doesn't forbid copies.** No open-source licence does. It only keeps them open.
- We may use code under MIT, Apache-2.0, BSD and similar licences, and under the GPL-3.0, such as Smooth's, with its notice. Code under the AGPL-3.0, such as Seelen UI's, would put its extra terms on the whole program, so we leave it.
- Changing the licence later needs the agreement of everyone who contributed code.
- The licence covers the code, not the name. The README asks changed versions to use another one.
- The parts others wrote keep their own licences. The app lists them under Settings, About, and `tools\check-release.ps1` checks that each one fits.

## Similar projects

Checked on 24 December 2026. Check them again before the first release.

| Project | Price and licence | What it offers | What it means for us |
|---|---|---|---|
| **[Muelle](https://github.com/crafter-station/Muelle)** | Free, open source (MIT) | Native Rust dock, top bar, search, window previews, genie effect. Claims 3.1 MB idle memory and over 124,000 downloads | **The closest to ours.** It covers our dock, top bar and launcher, and we may learn from its code or reuse it, with its notice |
| **[Seelen UI](https://github.com/eythaann/Seelen-UI)** | Free, open source (AGPL-3.0) | Dock, toolbar, launcher, tiling and themes, in 70+ languages. Needs WebView2 | Very flexible, but aimed at people who enjoy configuring |
| **[Smooth](https://github.com/fursonek/smooth)** | Free, open source (GPL-3.0; three of its crates MIT or Apache-2.0) | Native Rust replacement for the taskbar, Start, Alt+Tab and quick settings: a bar of glass islands, and a pill for media, timers, notifications and the clipboard. Version 0.4, called early by its author | The strongest on motion and look. It replaces more of Windows than we do, which is also its risk |
| **[MyDockFinder](https://store.steampowered.com/app/1787090/MyDockFinder/)** | About $4.99 on Steam, closed | Dock, top bar, system panel, animations. 84% positive from 964 English reviews | Shows how many people want this. Its page acknowledges occasional crashes |

### Why choose ours?

Free is no longer the difference, so these are:

1. **The complete set:** Control Center, notch and window overview, designed together with the dock, bar and launcher.
2. **Reliability:** limits that are measured, and a desktop that always goes back to how it was.
3. **Accessibility:** full keyboard and Narrator support.
4. **Its own look,** rather than a macOS copy.
5. **Leaves no trace:** uninstalling puts everything back.

## Costs

| Item | Cost | Needed? |
|---|---|---|
| Rust, Build Tools and other tools | Free | Yes, already installed |
| GitHub for the code, issues and downloads | Free for public projects | Yes |
| Code signing | Free from the [SignPath Foundation](https://signpath.org/terms), if it accepts the project | Not for the first release |

**Total: nothing.** Because no money comes in, we don't add anything that costs money for every user, such as a server.

## How others take part

- **Issues** for problems and ideas, **pull requests** for changes. The rules are in [CONTRIBUTING.md](../CONTRIBUTING.md).
- **You decide** what goes in and when a version is released. A "no" is easier when the reason is written down, which is what the [list of what we don't build](01-product-requirements.md#what-we-are-not-building) and the decision log are for.
- **Security problems** are reported in private, not as an issue.

## Name

The name must not contain "Windows", "Mac" or an Apple product name.

| Name | Result |
|---|---|
| **Silken** | **Chosen** on 27 December 2026. No desktop app with this name found in the Microsoft Store, on winget, on GitHub or by a web search. **To check:** an [application for SILKEN in India](https://www.registerkaro.in/trademark-search/silken-6927064), number 6927064 of March 2025, in class 9, which also covers software. The entry comes from a search result; the official register hasn't been read |
| ~~Tidebar~~ | **Taken** by [a free macOS menu bar app](https://apps.apple.com/us/app/tidebar/id6532619378) |
| ~~Skerry~~ (used until 27 December 2026) | **Taken** by [Skerry Island](https://github.com/ahmad-maqsood/skerry-island), a notch for Windows that is on GitHub and in the Microsoft Store. Found on 27 December 2026 |
| ~~Quayside~~ | **Taken** by [several container apps](https://github.com/IEvangelist/quayside) |

Before the first release, look for Silken in the trademark databases of the USA, the EU and your own country. A free app can infringe a trademark just as a paid one can. The repository gets the name, too.

## Launch plan

1. **Test** with 5 to 10 people, with a pre-release.
2. **Launch:** a 30-second video, the release on GitHub, and posts in Windows customisation and Rust communities that allow them.
3. **After:** apply for signing. Each feature update is a new reason to post.
