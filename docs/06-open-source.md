# 6. Open source

Since 26 December 2026 the app is **free and open source**, instead of a paid app for $3.99. Nothing is sold: there is no trial, no licence key, no shop and no paid extra. The earlier plan is in the history of this file (`docs/06-business-and-licensing.md`) and in the [decision log](07-risks-and-decisions.md#decision-log).

## What people get

- Every feature, on as many PCs as they like, at home or at work.
- The whole source code, with the right to read, change and share it.
- No account, no advertising and no usage analytics.
- Help and fixes as time allows. Nothing is promised, and the licence says so.

## The licence

The code is under the **[MIT licence](../LICENSE)**. This was our pick, because you hadn't named one. It is easy to change until the code is public.

| | MIT (chosen) | GPL-3.0 |
|---|---|---|
| Others may use, change and share it | Yes | Yes |
| Others may put it in a closed or paid product | Yes, if they keep our notice | No. Changed copies they pass on must stay open |
| We could use code from Smooth (GPL-3.0) | No | Yes |
| We could use code from Muelle (MIT) | Yes, with its notice | Yes, with its notice |
| Can be read in a minute | Yes | No |

- **Choose GPL-3.0 instead** if it would bother you that a company sells a closed copy.
- Once a version is out under MIT, that version stays under MIT. Later ones could change, but only if everyone who contributed code agrees.
- The licence covers the code, not the name. Whoever publishes a changed copy should give it another name, so that nobody mistakes it for ours.
- The parts others wrote keep their own licences. The app lists them under Settings, About, and `tools\check-release.ps1` checks that each one fits.

## Similar projects

Checked on 24 December 2026. Check them again before the first release.

| Project | Price and licence | What it offers | What it means for us |
|---|---|---|---|
| **[Muelle](https://github.com/crafter-station/Muelle)** | Free, open source (MIT) | Native Rust dock, top bar, search, window previews, genie effect. Claims 3.1 MB idle memory and over 124,000 downloads | **The closest to ours.** It covers our dock, top bar and launcher, and we may learn from its code or reuse it, with its notice |
| **[Seelen UI](https://github.com/eythaann/Seelen-UI)** | Free, open source (AGPL-3.0) | Dock, toolbar, launcher, tiling and themes, in 70+ languages. Needs WebView2 | Very flexible, but aimed at people who enjoy configuring |
| **[Smooth](https://github.com/fursonek/smooth)** | Free, open source (GPL-3.0; three of its crates MIT or Apache-2.0) | Native Rust replacement for the taskbar, Start, Alt+Tab and quick settings: a bar of glass islands, and a pill for media, timers, notifications and the clipboard. Version 0.4, called early by its author | The strongest on motion and look. We must not copy code from the GPL parts. It replaces more of Windows than we do, which is also its risk |
| **[MyDockFinder](https://store.steampowered.com/app/1787090/MyDockFinder/)** | About $4.99 on Steam, closed | Dock, top bar, system panel, animations. 84% positive from 964 English reviews | Shows how many people want this. Its page acknowledges occasional crashes |

### Why choose ours?

Free is no longer the difference, so these are:

1. **The complete set:** Control Center, window overview and file preview, designed together with the dock, bar and launcher.
2. **Reliability:** limits that are measured, and a desktop that always goes back to how it was.
3. **Accessibility:** full keyboard and Narrator support.
4. **Its own look,** rather than a macOS copy.
5. **Easy, trusted installation** from the Store.

## Costs

| Item | Cost | Needed? |
|---|---|---|
| Rust, Build Tools and other tools | Free | Yes, already installed |
| GitHub for the code, issues and downloads | Free for public projects | Yes |
| Microsoft Store individual account | [Free](https://blogs.windows.com/windowsdeveloper/2025/09/10/free-developer-registration-for-individual-developers-on-microsoft-store/) in most markets | For the Store |
| Code signing | Free through the Store, or from the [SignPath Foundation](https://signpath.org/terms) if it accepts the project | For a download without warnings |
| Website hosting | Free tier | Yes |
| Domain name | Roughly $10-15 a year (estimate) | No. A free address works too |

**Total: nothing, or about $15 with your own web address.** Because no money comes in, we don't add anything that costs money for every user, such as a server.

## How others take part

- **Issues** for problems and ideas, **pull requests** for changes. The rules are in [CONTRIBUTING.md](../CONTRIBUTING.md).
- **You decide** what goes in and when a version is released. A "no" is easier when the reason is written down, which is what the [list of what we don't build](01-product-requirements.md#what-we-are-not-building) and the decision log are for.
- **Security problems** are reported in private, not as an issue.

## Name

The name must not contain "Windows", "Mac" or an Apple product name. These are ideas, not legally cleared names:

| Name | Idea |
|---|---|
| ~~Tidebar~~ | **Already used** by [a free macOS menu bar app](https://apps.apple.com/us/app/tidebar/id6532619378) |
| **Quayside** | Where things dock |
| **Skerry** (used for now) | A small rocky island, like the floating pieces |
| **Halden** | Neutral and easy to turn into a brand |

One web search each on 25 December found no conflicting software named Quayside, Skerry or Halden. Before choosing, check trademark databases, the Store, Steam, GitHub and domain names. A free app can infringe a trademark just as a paid one can. The repository is still called `Floww-Shell_Layer`; rename it together with the app.

## Launch plan

1. **Make the repository public,** after the check in the [launch guide](08-launch-guide.md#2-make-the-code-public).
2. **Beta** with 10 to 20 people.
3. **Launch:** a 30-second video, the website, the Store listing, and posts in Windows customisation and Rust communities that allow them.
4. **After:** each feature update is a new reason to post.
