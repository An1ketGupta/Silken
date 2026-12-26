# 6. Business and licensing

Competitors were checked on 24 December 2026, and Dodo's fees and the names again on 25 December. Check them again before the launch.

## Competitors

| Product | Price | What it offers | What it means for us |
|---|---|---|---|
| **[Muelle](https://github.com/crafter-station/Muelle)** | Free, open source (MIT) | Native Rust dock, top bar, search, window previews, genie effect. Claims 3.1 MB idle memory and over 124,000 downloads | **The biggest threat.** Covers our dock, top bar and launcher, for free |
| **[MyDockFinder](https://store.steampowered.com/app/1787090/MyDockFinder/)** | About $4.99 on Steam | Dock, top bar, system panel, animations. 84% positive from 964 English reviews | Shows that people pay for this. Its page acknowledges occasional crashes |
| **[Seelen UI](https://github.com/eythaann/Seelen-UI)** | Free, open source (AGPL-3.0) | Dock, toolbar, launcher, tiling and themes, in 70+ languages. Needs WebView2 | Very flexible, but aimed at people who enjoy configuring |
| **[Smooth](https://github.com/fursonek/smooth)** | Free, open source (GPL-3.0; three of its crates MIT or Apache-2.0) | Native Rust replacement for the taskbar, Start, Alt+Tab and quick settings: a bar of glass islands, and a pill for media, timers, notifications and the clipboard. Version 0.4, called early by its author | The strongest on motion and look. We must not copy code from the GPL parts. It replaces more of Windows than we do, which is also its risk |

### Can we still charge?

Not on "a light, native dock" alone, because Muelle gives that away. A paid product needs a reason such as:

1. **The complete set:** Control Center, window overview and file preview, designed together. We didn't see these three as features on Muelle's pages.
2. **Reliability:** tested on many setups, with real support.
3. **Accessibility:** full keyboard and Narrator support.
4. **Its own look,** rather than a macOS copy.
5. **Easy, trusted installation** from the Store.

The first is the strongest, which is why Control Center and the window overview are in the first paid version.

Muelle's MIT licence also lets anyone reuse its code, even in a paid product, if its copyright and licence notice are kept. Building on it would save work, but then the paid parts must clearly go beyond the free original.

## Price

- **$3.99 once**, for one PC, with all future updates.
- **7-day free trial** with every feature and no payment details.

"All updates forever" for one payment means income depends on new customers. That is fine for a small project, but we shouldn't promise services that cost money every month.

## What you keep from each sale

At $3.99, before payout fees, refunds and your own income tax:

| Provider | Fee | You keep | Licence keys | Notes |
|---|---|---|---|---|
| **[Dodo Payments](https://dodopayments.com/pricing)** | 4% + $0.40; +1.5% outside the US | **$3.37-3.43** | Built in | $5 fee on payouts under $1,000, $1 for each refund, $30 for each dispute. Your country needs checking |
| **[Polar](https://polar.sh/docs/merchant-of-record/fees)** | 5% + $0.50; +1.5% for non-US cards | $3.23-3.29 | Built in | Publishes its payout countries |
| [Paddle](https://www.paddle.com/pricing) | 5% + $0.50 | $3.29 | Not confirmed | Asks sellers under $10 to contact them for pricing |
| Microsoft Store payments | 15% | $3.39 | Not needed | Handles purchases itself, but isn't your own website |
| [Lemon Squeezy](https://docs.lemonsqueezy.com/help/getting-started/fees) | - | - | - | **Ruled out:** no new sign-ups, and closing on 31 March 2027 |

**Recommendation: Dodo Payments**, with Polar as the backup. Both act as merchant of record, so they handle sales tax, and both provide licence keys, so we don't need our own server. The provider must first confirm that it accepts sellers in your country.

Sales tax included in the price would lower the amount you keep. Fee tables above assume tax is added on top.

### Example

| Sales | You keep, at about $3.37 each |
|---|---|
| 100 | $337 |
| 1,000 | $3,370 |
| 5,000 | $16,850 |

These show the arithmetic, not a forecast.

## Costs before the first sale

| Item | Cost | Needed? |
|---|---|---|
| Rust, Build Tools and other tools | Free | Yes, already installed |
| Microsoft Store individual account | Free in most markets | Yes |
| Code signing through the Store | Free | Yes |
| Website hosting | Free tier | Yes |
| Domain name | Roughly $10-15 a year (estimate) | Recommended |
| Trademark registration | Varies by country | Not at first |

**Total: about $15.** It could be zero using a free website address.

## How licensing works

1. **Trial:** starts at the first launch of a version that is for sale, and is stored on the PC. Reinstalling could reset it. We accept that, because stopping it would need tracking and a server.
2. **Buy:** a button opens the checkout on your website. The provider emails a key.
3. **Activate:** the app sends the key and a random device ID. It never sends the PC's name.
4. **Afterwards:** it works offline. About once a month, when online, it checks that the key hasn't been refunded. A refusal counts only if it is repeated at least 3 days later. Having no internet never locks anyone out.
5. **Move to another PC:** deactivate in Settings. If the old PC is lost, support resets the key. Dodo's guide shows no button for that, so [try it before selling](08-launch-guide.md#4-set-up-the-shop).

One PC per key will create some support requests. If they become a burden, raising the limit to two is a small change.

## Name

The name must not contain "Windows", "Mac" or an Apple product name. These are ideas, not legally cleared names:

| Name | Idea |
|---|---|
| ~~Tidebar~~ | **Already used** by [a free macOS menu bar app](https://apps.apple.com/us/app/tidebar/id6532619378) |
| **Quayside** (our pick now) | Where things dock |
| **Skerry** | A small rocky island, like the floating pieces |
| **Halden** | Neutral and easy to turn into a brand |

One web search each found no conflicting software named Quayside, Skerry or Halden. Before choosing, check trademark databases, the Store, Steam, GitHub and domain names.

## Launch plan

1. **During M1:** post short clips of the dock to see whether people care.
2. **Before M6:** put up a simple page with a waiting list, and recruit beta testers from it.
3. **Launch:** a 30-second video, the website, the Store listing, and posts in Windows customisation communities that allow them.
4. **After:** each free feature update is a new reason to post.

## Policies to publish

- **Refunds:** 14 days, no questions asked. This is cheaper than payment disputes, which cost $15 at Polar and $30 at Dodo.
- **Privacy:** what the licence check sends, and that crash reports are optional.
- **Licence terms:** one PC, personal or work use.

The drafts are in `site/`, and `tools\make-site.ps1` builds them. Have the final wording checked against the laws of the country you sell from.
