# 8. Launch guide

The steps to the first public release that **only you can do**, in order. To see what is still missing at any time:

```powershell
tools\check-release.ps1
```

Everything in the public repository can be read by anyone. Never put a password, a key or a private address in it.

## 1. Name

The name is Silken and the logo is "Calm water". Both are in the app, and the version is `1.0.0`.

1. Search for "Silken", for software (class 9), in the trademark databases of [India](https://tmrsearch.ipindia.gov.in/eregister/), the USA (USPTO) and the EU (EUIPO). In India, look at application 6927064 first: what exactly does it cover, and is it still alive?
2. You made the name final on 27 December 2026, so `name_final` is `yes` and GitHub can build a release. If the search finds something in the way, choose another name before the release, while it costs nothing.

## 2. Try what a script can't

Note anything that looks wrong, feels slow or surprises you.

- [ ] Narrator (Windows+Ctrl+Enter): dock, top bar, Settings
- [ ] A second monitor, also unplugged while the app runs
- [ ] Sleep and wake, lock and unlock
- [ ] Restarting Explorer from Task Manager
- [ ] Joining a Wi-Fi network, also with a wrong password
- [ ] Pairing and connecting headphones
- [ ] Quitting a real background app, such as WhatsApp, from the arrow in the dock
- [ ] Lock, Sleep, Restart and Shut down in our menu
- [ ] Clicking what plays in the notch, with Spotify and a browser

## 3. The public repository

This repository stays private, because every commit in it shows your email address. The public one starts with a single new commit.

1. On GitHub, open *Settings*, *Emails*. Turn on **Keep my email addresses private** and **Block command line pushes that expose my email**.
2. Create an empty **private** repository called `Silken`, without a README or licence.
3. If you call it something else, put its address into `source` in `product.toml`, and into `repository` in `Cargo.toml`.
4. Make the public version, look through the folder, and upload it:

   ```powershell
   tools\make-public.ps1 -To C:\My_Folder\Projects\public
   ```

5. Under *Settings*, *General*, make it public. Under the security settings, turn on **Private vulnerability reporting**.
6. Add a short description and topics such as `windows-11`, `dock` and `rust`.

From then on, work goes on in the public copy.

## 4. Test with 5 to 10 people

Release `1.0.0` as a **pre-release** first. Look for a mix: Intel, AMD and NVIDIA graphics, a PC with 8 GB of memory, two monitors with different scaling, a keyboard that isn't English, and **a PC that never had developer tools**. Ask after a few days:

1. Did it install? What did Windows say?
2. What surprised you, or didn't work?
3. Did anything feel slow or jumpy?
4. Uninstall it. Were your taskbar and wallpaper as before? Install it again if you like it.
5. Which Windows version, graphics card, monitors and scaling do you have?

`tools\read-crash.ps1 report.txt` turns a crash report into source lines. It needs the `.pdb` from the release's `symbols` file, in `target\symbols\<version>`.

## 5. Release

1. Go through the [release checklist](05-test-and-release.md#release-checklist). `tools\check-release.ps1` must say "0 open".
2. Upload the tag, and GitHub builds the setup program:

   ```powershell
   git tag v1.0.0; git push origin v1.0.0
   ```

3. After about 15 minutes there is a draft under *Releases*. Download its setup program, try it, and publish the draft.

## 6. Afterwards

Apply to the [SignPath Foundation](https://signpath.org/apply) for free signing. It wants two-factor sign-in on GitHub and SignPath, and a section called "Code signing policy" in the README.
