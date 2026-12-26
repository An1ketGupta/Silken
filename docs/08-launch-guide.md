# 8. Launch guide

The steps from here to the first public release that **only you can do**, in order. Most values you collect go into [product.toml](../product.toml), which the app, the package and the website all read.

To see what is still missing at any time:

```powershell
tools\check-release.ps1
```

Everything in this project becomes public. Never put a password, a key or a private address in it.

## 1. Choose the name

Our first pick, **Tidebar, is already used** by [a free macOS menu bar app](https://apps.apple.com/us/app/tidebar/id6532619378). One web search each for **Quayside**, **Skerry** and **Halden** found no conflicting software. That is a first look, not a trademark check.

1. Search your favourite in the trademark databases of the USA (USPTO), the EU (EUIPO) and your own country, for software (class 9).
2. Look for it in the Microsoft Store, Steam and GitHub.
3. See whether a web address with it is free.
4. Fill in `name`, and set `name_final` to `yes`. Everything the user sees changes with it. Until then the app is called Skerry. The program file stays `shell-layer.exe`, which users rarely see.

## 2. Make the code public

The repository is private now. Before you change that:

1. **Confirm the licence.** It is MIT, because you hadn't named one. [How it compares with GPL-3.0](06-open-source.md#the-licence). It names "An1ket Gupta and contributors", as in your commits. Change the name in `LICENSE` if you want another one there.
2. **Decide about the history.** All earlier versions become public too, with the email address in every commit. A search for typical passwords, keys and private folder names on 26 December found none in it. If you don't want the address seen, publish one fresh commit instead, and set GitHub to [hide your email](https://docs.github.com/en/account-and-profile/setting-up-and-managing-your-personal-account-on-github/managing-email-preferences/setting-your-commit-email-address) from then on.
3. **Rename the repository** once the name is chosen, and change `source` in `product.toml` and `repository` in `Cargo.toml`.
4. On GitHub, open *Settings*, *General*, and change the visibility at the bottom of the page.
5. Turn on *Issues*, and *Private vulnerability reporting* under the security settings. [CONTRIBUTING.md](../CONTRIBUTING.md) sends people there.
6. Add a short description, the website's address and topics such as `windows-11`, `dock` and `rust`.

You also need these:

| What | Why | Fill in |
|---|---|---|
| Web address. A free one, such as GitHub Pages, is enough | The app and the Store link to it | `site`, starting with `https://` |
| Email address that may be public | Security problems, crash reports, questions about privacy | `support` |
| [Partner Center](https://partner.microsoft.com/dashboard) as an individual, free in most markets | Delivers the app | `author`, exactly as shown there |

## 3. Reserve the app in the Store, and send an early build

1. In Partner Center, create an app and reserve the name.
2. Copy **Package/Identity/Name** and **Package/Identity/Publisher** from *Product identity* into `store_identity` and `store_publisher`.
3. Set `version` in `Cargo.toml` to `1.0.0`. The Store refuses versions that start with 0.
4. Build the package. It ends up in `target\package`:

   ```powershell
   tools\package.ps1
   ```

5. Run the **Windows App Certification Kit** from the Start menu on it. It comes with the Windows SDK.
6. Upload it with a limited audience, so only people you choose can see it. Send it early: a rejection would change our plan.

Partner Center asks for these:

| Question | Answer |
|---|---|
| Why does it need `runFullTrust`? | It is a desktop program that draws a dock and a top bar, lists open windows and reserves screen space through documented Windows functions |
| Why `radios`? | The Control Center has switches for Wi-Fi and Bluetooth |
| Why `userNotificationListener`? | If the user turns it on, the calendar panel lists their notifications and offers to copy a sign-in code. They stay in memory on the PC |
| Why `wiFiControl` and `bluetooth`? | It lists Wi-Fi networks and Bluetooth devices, and connects to the one the user chooses. Windows asks for the location, because networks could reveal it. We don't use it for anything else |
| Notes for the testers | It asks before setting the taskbar to auto-hide and keeping it from sliding in at the screen edge. While it is hidden, the Windows key opens our own Start: we register that key as a shortcut, and press an unused key so that Windows' own stays closed. For Ctrl+Esc and Win+S, we bring our window to the front after Windows has opened its own. A button in the dock, and "Show Windows taskbar" in the menu at the top left, bring the taskbar up. It restores the taskbar on Exit, which is in the menu at the top left. It injects no code, hooks no keyboard and changes no system file |
| Price in the Store | Free, with no purchases inside. The description says that it is open source and links to the code |
| Privacy policy | The address of `privacy.html` on your website |

**Keep a copy of `target\symbols`** for every version you send out. Without it, crash reports from that version can't be read.

## 4. Put up the website

```powershell
tools\make-site.ps1
```

This builds the finished site into `target\site`. Upload that folder to any host for static files, such as Cloudflare Pages or GitHub Pages. To look at it before everything is filled in, add `-Preview -Complete`.

- Without a Store link, its main button leads to the source code. You can put it up as soon as the code is public.
- Once the Store page is public, fill in `store_link`, build it again and upload it.

**The privacy policy is a draft.** It describes what the app really does, but nobody has checked it against the law. Have someone who knows the law of your country read it, and check the date at the top.

## 5. Beta with 10 to 20 people

Look for a mix: Intel, AMD and NVIDIA graphics, a laptop, two monitors with different scaling, someone who uses a screen reader, and someone whose keyboard isn't English.

Send them the Store link for the limited audience, and ask after a week:

1. What did you try to do that didn't work, or surprised you?
2. Did anything feel slow or jumpy? What were you doing?
3. Did your taskbar and windows go back to normal after Exit?
4. Which pieces did you turn off, and why?
5. Would you keep using it? If not, what is missing?
6. Which Windows version, graphics card, monitors and scaling do you have?

Ask them to turn on crash reports. To read one, save it as a text file:

```powershell
tools\read-crash.ps1 report.txt
```

## 6. Release

1. Go through the [release checklist](05-test-and-release.md#release-checklist). `tools\check-release.ps1` must say "0 open".
2. Ask someone who has never seen the app to go from the website to a working dock, without helping them.
3. Make the Store page public, 10% of users first, then 50%, then everyone.
4. Tag the commit it was built from, such as `v1.0.0`, and write the release notes on GitHub.
