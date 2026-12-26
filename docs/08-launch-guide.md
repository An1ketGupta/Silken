# 8. Launch guide

The steps from here to the first sale that **only you can do**, in order. Most values you collect go into [product.toml](../product.toml), which the app, the package and the website all read.

To see what is still missing at any time:

```powershell
tools\check-release.ps1
```

Nothing in `product.toml` is secret. Never put a password or a secret API key in it, or anywhere else in this project. The app doesn't need one.

## 1. Choose the name

Our first pick, **Tidebar, is already used** by [a free macOS menu bar app](https://apps.apple.com/us/app/tidebar/id6532619378). One web search each for **Quayside**, **Skerry** and **Halden** found no conflicting software. That is a first look, not a trademark check.

1. Search your favourite in the trademark databases of the USA (USPTO), the EU (EUIPO) and your own country, for software (class 9).
2. Look for it in the Microsoft Store, Steam and GitHub.
3. See whether a web address with it is free.
4. Fill in `name`, and set `name_final` to `yes`. Everything the user sees changes with it. Until then the app is called Skerry. The program file stays `shell-layer.exe`, which users rarely see.

## 2. Open the accounts

| Account | Why | Fill in |
|---|---|---|
| Web address, about $10-15 a year | The app, the shop and the Store link to it | `site`, starting with `https://` |
| Email address for customers | Refunds, lost PCs, crash reports | `support` |
| [Partner Center](https://partner.microsoft.com/dashboard) as an individual | Delivers the app | `seller`, exactly as shown there, and `country` |
| [Dodo Payments](https://dodopayments.com) | Takes the payments | See step 4 |

Ask Dodo Payments to confirm two things before you rely on it: that it pays out to your country, and that it accepts a desktop utility like this one.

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
| Notes for the testers | It asks before setting the taskbar to auto-hide and keeping it from sliding in at the screen edge. While it is hidden, the Windows key opens our own Start: we bring our window to the front after Windows has opened its own. "Show Windows taskbar" in the menu at the top left brings the taskbar up. It restores the taskbar on Exit, which is in the menu at the top left. It injects no code, hooks no keyboard and changes no system file |
| Price in the Store | Free. The description must say: "Free for 7 days. After that, a licence costs $3.99 once, bought on our website." Microsoft's policies 10.8.1 and 10.8.4 allow this if it is stated clearly |
| Privacy policy | The address of `privacy.html` on your website |

**Keep a copy of `target\symbols`** for every version you send out. Without it, crash reports from that version can't be read.

## 4. Set up the shop

Do all of this in Dodo's **test mode** first, then again in live mode. The two have separate products and keys.

1. Under *Entitlements*, create a **License Key**: automatic, **Activations limit 1**, **License length: No expiration**.
2. Create a product at $3.99, one-time, and attach that entitlement to it.
3. Fill in `shop_business` and `shop_product`, and set `shop_mode` to `test`.
4. Build, then buy with [Dodo's test card](https://docs.dodopayments.com/miscellaneous/testing-process). Go through the whole path: buy, activate, deactivate, activate elsewhere, refund.
5. Find out **how to free a key whose PC is lost**. Dodo's guide describes turning a key off and changing its limit, but no button that clears its activations. If you can't do it from the dashboard, raise the limit to 2. The help page promises that support can do this.
6. Set `shop_mode` back to `live`, with the live product.

**When the shop values are filled in, the trial starts counting.** Until then the app says it is a free test version and never stops working. Testers of that version still get their full 7 days later.

## 5. Put up the website

```powershell
tools\make-site.ps1
```

This builds the finished site into `target\site`. Upload that folder to any host for static files, such as Cloudflare Pages or GitHub Pages. To look at it before everything is filled in, add `-Preview -Complete`.

- Without a shop and Store link, it is a "coming soon" page where people can ask to be told. You can put it up as soon as you have an address and an email.
- Once the Store page is public, fill in `store_link`, build it again and upload it.

**The privacy policy, licence terms and refund policy are drafts.** They describe what the app really does, but nobody has checked them against the law. Have someone who knows the law of your country read them, and check the dates at the top.

## 6. Beta with 10 to 20 people

Look for a mix: Intel, AMD and NVIDIA graphics, a laptop, two monitors with different scaling, someone who uses a screen reader, and someone whose keyboard isn't English.

Send them the Store link for the limited audience, and ask after a week:

1. What did you try to do that didn't work, or surprised you?
2. Did anything feel slow or jumpy? What were you doing?
3. Did your taskbar and windows go back to normal after Exit?
4. Which pieces did you turn off, and why?
5. Would you pay $3.99 for it? If not, what is missing?
6. Which Windows version, graphics card, monitors and scaling do you have?

Ask them to turn on crash reports. To read one, save it as a text file:

```powershell
tools\read-crash.ps1 report.txt
```

## 7. Release

1. Go through the [release checklist](05-test-and-release.md#release-checklist). `tools\check-release.ps1` must say "0 open".
2. Ask someone who has never seen the app to go from the website to an activated licence, without helping them.
3. Make the Store page public, 10% of users first, then 50%, then everyone.
