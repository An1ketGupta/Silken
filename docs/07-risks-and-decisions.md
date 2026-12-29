# 7. Risks and decisions

## Decisions you need to make

None are open. Questions 2 and 4 were about selling and are gone. The others were decided on 27 December 2026: GitHub, GPL-3.0, the name Silken, and one public repository.

## Main risks

| Risk | Likelihood | Impact | What we do |
|---|---|---|---|
| **Few people notice it beside similar free projects** | High | Medium | Offer the complete set, compare honestly, and show short clips |
| **Windows warns about the download, and people give up** | High | High | Explain it in the README, list the SHA-256, let GitHub build it, and apply for free signing after the release |
| **Uninstalling leaves the desktop changed** | Low | High | The uninstaller runs our own `--uninstall` first. Two tests check it, also after a crash |
| **A Windows update breaks something** | High | Medium | Avoid undocumented APIs, test Windows preview builds, keep fallbacks |
| **Someone publishes a changed or harmful copy under our name** | Low | High | One official place for downloads, named in the README and on the website. Releases built by GitHub from a tag, with their SHA-256. Ask copies to use another name |
| **A contribution brings in code we may not use** | Low | High | [CONTRIBUTING.md](../CONTRIBUTING.md) forbids it. Ask where larger pieces come from |
| **Hidden taskbar slides over the bottom dock** | Low | Medium | Solved in M0 by extending the input window to the screen edge |
| **Blur turns solid when inactive** | Low | Medium | Solved in M0; the solid look remains as a fallback |
| **Custom drawing takes longer than expected** | Medium | High | Build only the controls we need, and prove accessibility in M0 |
| **Problems on hardware we don't have** | High | Medium | Varied beta testers and optional crash reports |
| **Legal complaint about similarity to macOS** | Low | High | Our own icons, look and name; no Apple assets or wording |
| **Antivirus false alarms** | Low | Medium | No code injection or keyboard hooks, and signing later |
| **Issues and pull requests take too much time** | Medium | Medium | Clear help page and contribution rules. No promise to answer, and written reasons for what we don't build |

## Decision log

| Date | Decision | Why | Status |
|---|---|---|---|
| 2026-12-24 | Paid app at $3-4, one-time, with a 7-day trial | Your choice | Replaced on 26 December: the app is free |
| 2026-12-24 | One PC per licence, all updates included | Your choice | Replaced on 26 December: the app is free |
| 2026-12-24 | Sell through your own website | Your choice | Replaced on 26 December: the app is free |
| 2026-12-24 | Use a merchant of record | Your choice; it handles sales tax | Replaced on 26 December: the app is free |
| 2026-12-24 | Windows 11 only | Consistent visuals and less testing | Agreed |
| 2026-12-24 | Build everything in milestones; first sale after dock, bar and launcher | Your choice | Replaced by the row below |
| 2026-12-24 | First sale also includes Control Center and window overview | Muelle already offers a dock, bar and search for free | Agreed. The first sale is now the first public release |
| 2026-12-24 | Offer to auto-hide the taskbar, and restore it on exit | Your choice | Agreed. It also stays away from the pointer since 26 December |
| 2026-12-24 | Inspired by macOS, with its own identity | Safer to sell | Agreed |
| 2026-12-24 | Core customisation only | Keeps it polished and small | Agreed |
| 2026-12-24 | Opt-in crash reports, no usage analytics | Your choice | Agreed |
| 2026-12-24 | Spend as little as possible before the first sale | Your choice | Agreed, now for the first release |
| 2026-12-24 | No app menus, traffic-light buttons or AI | You asked for our recommendation. They add fragility or running costs | Agreed |
| 2026-12-24 | Native Rust, without a browser engine | Lowest memory use, and Claude writes the code | Proposed |
| 2026-12-24 | Windows.UI.Composition with Direct2D | Smooth animation and blur with less custom code | Confirmed in [M0](../prototypes/m0/README.md) |
| 2026-12-24 | Deliver as MSIX through the Store | Free signing and no SmartScreen warnings | Replaced on 27 December: only from GitHub |
| 2026-12-24 | Dodo Payments, with Polar as backup | Lowest fees found, with licence keys included | Replaced on 26 December: the app is free |
| 2026-12-24 | Visual design approved from the [mockup](../mockup/index.html) | You said you were happy with the look | Agreed |
| 2026-12-24 | Glass uses the host backdrop brush | Desktop Acrylic turned solid while inactive | Confirmed in M0 |
| 2026-12-24 | Dock uses a click-through picture window and a separate input window that reaches the screen edge | Clicks pass through beside the dock, and the hidden taskbar no longer slides over it | Confirmed in M0 |
| 2026-12-24 | Draw icons and text in software (WARP), animate on the GPU | 4 MB instead of 32 MB | Confirmed in M0 |
| 2026-12-24 | `windows` crate 0.62 rather than 0.101 | AccessKit depends on 0.62; two copies would add size | Agreed |
| 2026-12-24 | Glass tint is 72% in both modes, not 65% and 60% | Text needs 4.5:1 contrast on any wallpaper | Proposed |
| 2026-12-24 | The now-playing group hides when the screen is too narrow for it | It would overlap the other groups | Proposed |
| 2026-12-24 | Start M1 and M2 before the package test and the competitor comparison | You asked to continue overnight. Both still need you | Open |
| 2026-12-24 | The dock and bar work inside an MSIX package | All desktop checks passed from a locally registered package | Confirmed in M0 |
| 2026-12-24 | Draw first, then reserve screen space on a separate thread | Windows freezes every window for about half a second when reserved space changes | Confirmed by measurement |
| 2026-12-24 | Open dropped files in Store apps through the Windows "Open with" list | Direct activation fails for Store apps such as Paint. Files an app doesn't support are ignored | Proposed |
| 2026-12-24 | Window previews are on by default, with a switch in the dock's menu | Same live pictures as the taskbar, and no extra memory was measured | Proposed |
| 2026-12-24 | Keep the last list of installed apps on disk and refresh it in the background | Windows took between 1 and 11 seconds to list 228 apps | Confirmed by measurement |
| 2026-12-24 | Launcher history is a readable text file, `history.toml` | Same format as the other files, and the user can see what is kept | Proposed |
| 2026-12-24 | The user picks the web search engine: Google (default), Bing or DuckDuckGo | Windows has no supported way to ask which one the browser uses | Proposed |
| 2026-12-24 | Settings is an ordinary window, and starting the program again opens it | Works with Alt+Tab and Narrator like any app, and is a way in if the dock and bar are off | Proposed |
| 2026-12-24 | Pieces only redraw and ask for screen space when something they use changed | Each request freezes all windows for half a second, which would make Settings unpleasant | Proposed |
| 2026-12-24 | The network, volume and battery items open the Control Center; its arrows and links lead to the Windows pages they used to open | Requirement B4, without losing the way to Windows' own pages | Replaced for Wi-Fi and Bluetooth on 26 December |
| 2026-12-24 | Never show a switch or slider value until Windows confirms it, except for up to 0.7 seconds after the user moves a slider | Windows can report success for a brightness change it then loses | Proposed |
| 2026-12-24 | Focus opens `ms-settings:quiethours` | It is the documented link; Microsoft lists none for the newer Focus page | Proposed |
| 2026-12-24 | `Ctrl+Alt+C` opens the Control Center | Matches `Ctrl+Alt+D` and `Ctrl+Alt+B`, and works without the bar | Proposed |
| 2026-12-24 | Flush Direct3D after every drawing | The drawings of a window that closes before Windows has shown them piled up without limit, about 13 MB for a Settings window. That is rare in real use; at a normal pace nothing piled up even before. Drawing did not get slower | Confirmed by measurement with hidden windows |
| 2026-12-24 | Menus ignore a pointer that has not moved | A menu opened from the keyboard under a resting pointer chose the row under it. Pressing Enter could then restart the PC although Cancel had been chosen | Confirmed by a test with a hidden menu, not yet on screen |
| 2026-12-24 | The overview opens with Ctrl+Alt+W | Like our other fixed shortcuts. On some keyboards Ctrl+Alt equals AltGr, so these can block a letter: Ctrl+Alt+C is "ć" on a Polish one. Choose changeable shortcuts before selling outside English-speaking countries | Open |
| 2026-12-24 | The overview shows minimised windows as cards with an icon, and doesn't animate the live pictures | Windows has no picture of a minimised window. Moving live pictures would need a timer, which our own rules forbid | Seen on screen |
| 2026-12-25 | The name, price, addresses and shop are in one file, `product.toml` | The name isn't decided, and the app, package and website must agree | Agreed. Since 26 December without price and shop |
| 2026-12-25 | Tidebar is no longer the recommended name | A macOS menu bar app already uses it. Quayside is our next pick | Open, see question 3 |
| 2026-12-25 | There is no trial until there is something to buy, and it then starts from the beginning | Testers would otherwise be locked out with no way to pay, or find their trial used up on the first day of sale | Replaced on 26 December: the app is free |
| 2026-12-25 | A refund counts only after the shop refuses the key twice, at least 3 days apart | A mistake at the shop must not lock out someone who paid | Replaced on 26 December: the app is free |
| 2026-12-25 | A licence belongs to one Windows account, not to the whole PC | Sharing it between accounts needs administrator rights or a shared file. Two people on one PC would each need a licence | Replaced on 26 December: the app is free |
| 2026-12-25 | Crash reports are shown in Settings and sent by the user's own email program | No server to pay for or protect, and the user sees exactly what is sent | Proposed |
| 2026-12-25 | The reminder is a silent Windows notification | Windows holds it back when the user doesn't want to be disturbed | Replaced on 26 December for the trial. The notice after a crash still works this way |
| 2026-12-25 | After the trial, the last window opens by itself only once | A window at every sign-in would be the repeated pop-up our design forbids | Replaced on 26 December: the app is free |
| 2026-12-25 | Keep debugging information in a separate file for each release, and never ship it | Crash reports can't be read without it | Proposed |
| 2026-12-25 | Ask osv.dev instead of using `cargo audit` and `cargo deny` | Same list of known holes, with nothing to install | Proposed |
| 2026-12-25 | The logo is a white wave over three dots on teal | The menu's wave, and running apps in a dock. Readable at 16 px | Proposed |
| 2026-12-25 | Before the first sale, improve the look (M7) and prove the performance (M8). File preview moves from M7 to M12 | Your choice. The app looks flatter and greyer than the approved mockup | Agreed |
| 2026-12-25 | One theme in 1.0, a choice of themes in 1.1 | Your choice | Agreed |
| 2026-12-25 | Themes contain only values, never code. This changes "Core customisation only" and the exclusion of full themes | Themes with code are a security and support burden, and can slow drawing down | Proposed |
| 2026-12-25 | The accent colour is the theme's own unless the user picks another. Replaces the Windows accent as the default | The look is designed around it. The Windows accent is one choice in Settings | Agreed |
| 2026-12-25 | App icons sit on matching tiles by default, with a switch | Old and new icons otherwise have very different shapes and sizes | Agreed |
| 2026-12-25 | Our wallpaper is off unless chosen, and the user's own comes back on exit | We give back whatever we take from the desktop | Proposed |
| 2026-12-25 | The bar reserves 46 px instead of 40 | Room for its shadow. A maximised window would otherwise cut it off | Proposed |
| 2026-12-25 | Glass is made by one effect of ours on Windows' blurred backdrop | Stronger colours, and light panels that stay light. It costs about 4% more graphics use, and only while something moves behind it | Confirmed by measurement |
| 2026-12-25 | No animation may repeat without an end | An invisible blinking cursor kept Windows drawing 60 times a second | Confirmed by measurement |
| 2026-12-25 | After a fault, end the process at once instead of letting Windows write its report | Windows held our frozen pieces on screen for 10 to 17 seconds. Our own report is written first. Windows' crash statistics no longer see these faults | Proposed |
| 2026-12-25 | Safe mode counts starts that never ended properly, not reported crashes | It also catches a program that was killed or never got as far as a report | Proposed |
| 2026-12-25 | Our pieces sit beside a visible Windows taskbar at any edge | Windows 11 26H2 lets the user move it, and our bar covered it | Confirmed by test |
| 2026-12-25 | Keep finished dock icons on disk, and fetch new ones one at a time | Windows takes 15 to 130 ms for each. Asked for several at once, it sometimes answered with a blank icon | Confirmed on screen |
| 2026-12-25 | No efficiency mode for background work | It uses 0.9 s of processor time per start, then nothing | Confirmed by measurement |
| 2026-12-25 | The look of M7 is approved: the Tide theme in light and dark | Your choice | Agreed |
| 2026-12-25 | The app is called Skerry for now | You want one real word, and will choose the final name later. It is one line in `product.toml` | Agreed, temporary |
| 2026-12-26 | The dock marks apps that want attention, and comes out for four seconds if hidden | The hidden taskbar was the only thing that showed it, and it covered our dock | Proposed |
| 2026-12-26 | Don't change "Show flashing on taskbar apps" ourselves; explain it and link to the Windows page | Without it the taskbar would stay down, but Windows has no supported way for apps to set it | Proposed |
| 2026-12-26 | The wallpaper's colour is a third choice for the accent, and colours the glass a little. The theme's own stays the default | Asked for with "start all three". It comes from M10 | Agreed |
| 2026-12-26 | Every chosen accent must also stand out by 3:1 on glass over any wallpaper | A test showed that a colour could disappear on dark glass over green. This makes the eight colours slightly lighter in dark mode, and changes nothing in light mode | Confirmed by unit test |
| 2026-12-26 | Panels grow out of what opened them, with springs that go slightly too far. Replaces the 180 ms fade and scale | Asked for with "start all three". Closing never goes too far, so it feels quick | Seen on the desktop, waiting for approval |
| 2026-12-26 | Test builds can run under another name with `SHELL_COPY` | Tests with hidden windows skipped themselves during the 24-hour run. Released builds ignore it | Proposed |
| 2026-12-26 | Learn from Smooth's ideas, but write our own code | Its program is GPL-3.0, which a paid closed app can't use | Replaced on the same day: the app is open now, but GPL code still doesn't fit our MIT licence |
| 2026-12-26 | A dock at the bottom moves up while a hidden Windows taskbar shows itself | Pictures showed the taskbar covering the dock and its attention mark. We follow the taskbar's own movement and don't touch it | Agreed |
| 2026-12-26 | Panels are almost solid, with clear cards, larger titles and less accent colour. The overview keeps the clearer glass | The user found Refract's look far better than ours | Agreed, look waiting for approval |
| 2026-12-26 | The Control Center's crate holds every card below the bar: its pages, music and Today | They share layout, drawing, keyboard and screen reader support, and only one is open at a time | Proposed |
| 2026-12-26 | A second timer, once a second, only while the music card is open and something plays | Players report the position rarely, so the time would stand still | Proposed |
| 2026-12-26 | Don't switch the sound device or list Wi-Fi networks ourselves | The first has no supported way, the second needs access to the location. Both open Windows' own page | Replaced for Wi-Fi on the same day: it is listed after all, and Windows asks for the location |
| 2026-12-26 | Show a Bluetooth device's battery only if it has the standard service | The other way is an undocumented property | Proposed |
| 2026-12-26 | Notifications are off until the user turns them on, stay in memory, and are never logged | They are private. The privacy page says so | Agreed |
| 2026-12-26 | Look for sign-in codes with fixed rules on this PC, and copy them without the clipboard history | Nothing may leave the PC, and a code shouldn't stay behind | Proposed |
| 2026-12-26 | The Dark look switch changes only our pieces | Windows has no supported way for apps to change its own | Proposed |
| 2026-12-26 | Put a panel somewhere at once with a 1 ms animation if it may still be moving | A value that is simply set during an animation gets lost, so a panel whose contents changed while it opened stayed cut off. Filmed outside the screen in 24 cases | Confirmed by test |
| 2026-12-26 | Alt with the key above Tab switches windows, and letting go of Alt chooses | You asked for a better Alt+Tab, which Windows keeps for itself. This is the nearest free key. Our window has the keyboard while it is open, so Windows tells it about Alt without a hook | Agreed |
| 2026-12-26 | Keep our own list of which window was used last | Windows' order starts with windows that always stay on top, so the one before would often be wrong | Proposed |
| 2026-12-26 | Windows in the overview are cards in the look of the panels, and typing narrows them down | You asked for a better look. It replaces plain pictures with a title below | Agreed, look waiting for approval |
| 2026-12-26 | While our setting hides the taskbar, an invisible strip of 2 px covers the bottom edge | You want the taskbar to stay away. The strip only keeps the pointer from it: the Windows key still shows it, and nothing is left behind after a crash. Hiding its window by force stays forbidden | Agreed. Passed test-edge.ps1 on 26 December. Replaced on the same day for the Windows key, which now opens our Start |
| 2026-12-26 | Wi-Fi networks and Bluetooth devices are listed inside the Control Center | You asked for it. Windows has supported functions for both | Agreed |
| 2026-12-26 | Use the WLAN functions of Windows, not `Windows.Devices.WiFi` | They tell us which networks are saved and why a connection failed, and a wrong password can be undone | Proposed |
| 2026-12-26 | Look around only while a list is open, once, on a thread that ends with it | Searching uses the radio, and Windows shows it as use of the location | Proposed |
| 2026-12-26 | Only headphones and speakers get a connect button | Windows has no supported way to connect other paired devices. They connect by themselves when used | Proposed |
| 2026-12-26 | Company networks (802.1X), WEP and hidden networks are left to Windows | They need certificates, accounts or typing a name. Rare at home | Proposed |
| 2026-12-26 | Alt+Tab stays with Windows | It refuses to give that shortcut to an app, and we don't use keyboard hooks | Confirmed by test |
| 2026-12-26 | One Bluetooth page: the list that can pair and connect, in the new look, with the battery from the other one | Two branches had each built a page. The user asked to combine them | Agreed |
| 2026-12-26 | Esc closes what was opened last, on every page | One branch closed the panel, the other went back a step. The second loses less by accident | Proposed |
| 2026-12-26 | The 24-hour run waits until the look and behaviour are final | A shorter run found no leak, and later changes would make a full run now worthless | Agreed |
| 2026-12-26 | The app is free and open source. No price, trial, licence keys or paid extras | Your choice | Agreed |
| 2026-12-26 | The licence is MIT | Short, widely understood, and fits every part we use. You hadn't named one | Proposed, see question 5 |
| 2026-12-26 | Take the trial, keys and shop out of the code, instead of switching them off | Unused code must still be read, tested and trusted. Without it the app opens no internet connection at all | Proposed |
| 2026-12-26 | Learn from Smooth's ideas, but still write our own code | Using its GPL-3.0 code would put our whole program under that licence | Proposed |
| 2026-12-26 | Crash reports still go nowhere by themselves. The user sends them by email or pastes them into an issue | Issues are public, so the user must read the report first and choose | Proposed |
| 2026-12-26 | Our own Start, and the launcher lists what was opened lately | You asked to redesign both screens of Windows. Windows' own can't be restyled, so ours open in their place | Agreed, look waiting for approval |
| 2026-12-26 | While our setting hides the taskbar, the Windows key opens our Start, and the taskbar gives the keyboard back | You want the taskbar out of reach. We answer after Windows has opened its own, because taking the key needs a keyboard hook. Its Start may be seen for a moment. Tried on build 26300: works for Start and Search. After Win+T, Windows sometimes leaves the keyboard with the taskbar | Agreed. Replaced on the same day for the Windows key by itself, see below |
| 2026-12-26 | The Windows key is registered as a shortcut, and a press of an unused key keeps Windows' own Start closed | You saw the taskbar for a moment with every press. It came with Windows' Start, so that must not open. Both calls are supported, and no hook is needed. Ctrl+Esc and Win+S can't be taken this way and still show it | Passed test-edge.ps1 on 26 December: 12 presses, and never more of the taskbar than the 2 pixels that always show, instead of 60 |
| 2026-12-26 | The dock has a button for the hidden taskbar, on by default | You asked for one. Before, it was only in menus | Replaced on 27 December by the button for background apps |
| 2026-12-26 | "Show Windows taskbar" stays in the menus of the Start button and the top bar | Some apps are only reachable through their icon there | Proposed |
| 2026-12-26 | The Start button has our own sign, not the Windows logo | It is Microsoft's trademark | Proposed |
| 2026-12-26 | Store when something was opened, and the file's path as written | The list needs both. It stays on this PC, can be cleared, and the privacy page says so | Proposed |
| 2026-12-26 | Leave the lock screen, the volume pop-up, Alt+Tab and Windows' own notifications as they are | We know of no supported way to replace them | Proposed |
| 2026-12-26 | A notch in the middle of the top edge, in five stages | You asked for it and approved the stages | Agreed. You approved the look on 28 December 2026 |
| 2026-12-26 | On the main monitor the notch takes the place of what's playing on the bar | Both would show the same, in the same place | Agreed |
| 2026-12-26 | Without the top bar, only a thin line of the closed notch stays | Nothing reserves space then, and it would lie on browser tabs and title bars | Replaced: it is hidden while it has nothing to show |
| 2026-12-26 | The bars beside the track don't move | You saw them move in the video. While anything moves, Windows draws the whole screen 60 times a second, for hours of music | Agreed |
| 2026-12-26 | No processor and memory meters, song lyrics or volume pop-up in the notch | Meters need polling, lyrics need an internet service, and Windows' own volume pop-up can't be replaced in a supported way | Agreed |
| 2026-12-26 | `Ctrl+Alt+N` opens the notch | Like our other fixed shortcuts. It blocks "ń" on a Polish keyboard, which adds to the open question about changeable shortcuts | Proposed |
| 2026-12-26 | The notch keeps files at hand, but doesn't make PDFs or convert, resize or shrink pictures | You asked to leave out PDFs and conversion. Resizing and shrinking are the same kind of tool, so they are left out too | Agreed, resizing and shrinking proposed |
| 2026-12-26 | Screenshots are noticed in their folder, not on the clipboard | The clipboard also holds private things, and a picture from it would have to be saved a second time | Proposed |
| 2026-12-26 | Files are never moved, and the list is gone after exiting | Nothing can get lost, and nothing about the user's files is stored | Proposed |
| 2026-12-26 | Copied texts are kept only if the user turns it on, only in memory, and without what apps mark as private | The clipboard often holds passwords. The marks are the ones that Windows' own history and other clipboard apps respect | Agreed |
| 2026-12-26 | Pinned texts are gone after exiting, too | Storing them would put copied text on the disk | Proposed |
| 2026-12-26 | Choosing a copied text puts it on the clipboard, and the user pastes it | Pasting for them means sending keys to another app, which may be the wrong one by then | Proposed |
| 2026-12-26 | A timer for the focus timer and the stopwatch, once a minute on the closed notch and once a second on their page and in the last minute | The time would stand still otherwise. It runs only while one of them does | Proposed |
| 2026-12-26 | "Clear all" removes the listed notifications one by one, not with `ClearNotifications` | Clicking it left them there, while dismissing one worked. It also spares one that came in unseen | Confirmed with three test notifications |
| 2026-12-26 | The top bar hides while nobody uses it, and comes at the top edge. As a choice it stays | You want apps to have the whole screen. It then reserves no space | Agreed |
| 2026-12-26 | The hidden bar leaves the last 140 px of the edge to a maximised window | Throwing the pointer into the corner to close a window is a habit, and the bar would get in the way | Proposed |
| 2026-12-26 | The notch is hidden while it has nothing to show | You asked for it. Files or copied texts that wait don't count, or it would hardly ever hide | Agreed, what counts is proposed |
| 2026-12-26 | A paused track stays in the notch for ten seconds | Long enough to go on with it, and a player left open doesn't keep the notch there for hours | Proposed |
| 2026-12-26 | The notch is light or dark like everything else | You asked for it. It was black in both | Agreed |
| 2026-12-26 | The notch has the vertical music card, shared with the Control Center in `ui` | You found it better than the wide page. One piece of code draws both | Replaced: the notch has a wide card of its own |
| 2026-12-26 | No Wi-Fi, Bluetooth, mute, look, battery or settings in the notch | You asked for it. The Control Center has them. Short news about the battery and headphones stay, and can be turned off | Agreed |
| 2026-12-26 | No files from a phone for now | You asked to skip stage 4 | Agreed |
| 2026-12-26 | Claude Code's hooks start our own program, which uses a named pipe | The plan was a small web server on this PC. That needs a port and a secret in Claude Code's settings, and any program or web page could try to reach it. Only the same user can open the pipe | Proposed |
| 2026-12-26 | We change Claude Code's settings file only when the user connects or disconnects it, or when our program has moved | It belongs to another program, and also decides what Claude Code may do | Proposed |
| 2026-12-26 | Allow only for what shows whole, only once, and only after 0.7 seconds in sight. Changes to files can be allowed without seeing the text, and the page says so | What a click allows can't be undone. A lasting permission belongs in Claude Code | Proposed |
| 2026-12-26 | Use `serde_json` | Editing someone else's settings file needs a complete JSON library that keeps the order. It is under the MIT licence | Proposed |
| 2026-12-27 | The first look at the other keys counts, when the Windows key goes down | It made Windows forget a key that was already down, and its answer was thrown away. If that key was up again before the timer looked, Win+. passed for the Windows key alone and opened our Start. Confirmed with a key code that no keyboard has | Proposed |
| 2026-12-27 | What closes our Start counts as Windows' Start, unless the Windows key went down since ours opened | Windows gives Search the keyboard for both, and announces its Start late if that was open a moment ago. We waited 90 ms, took it for Search, and opened the launcher. Seen in the log of 1 of 20 closings. Asking whether Esc was pressed was tried and doesn't work with Ctrl+Esc | Proposed |
| 2026-12-27 | What closed our Start is remembered for 1.5 s instead of 0.4, while Windows' own stays in front without a break | A late announcement passed for a new request, which fits Start opening again 0.45 s after Ctrl+Esc had closed it. If Windows' own was gone in between, pressing the key again opens ours after 0.4 s, as before | Proposed |
| 2026-12-27 | A click on what is playing in the notch goes to its window, and in a browser to its tab | You asked for it. The tab is found by its name through UI Automation, only after the click | Agreed. Tested with tabs in Edge, Chrome and Brave |
| 2026-12-27 | A cross hides the notch until the pointer rests at the top edge. Then it stays | You asked for it. Hiding again by itself would need another way to bring it back for good | Agreed, staying proposed |
| 2026-12-27 | It stays hidden while the same app plays, not only for one title | With the next video or song it would be in the way again | Proposed |
| 2026-12-27 | An arrow in the dock lists the apps that have an icon on the hidden taskbar, and takes the place of the taskbar button | You asked for a way to close apps such as WhatsApp and Tailscale without the taskbar. "Show Windows taskbar" is in the same list | Agreed |
| 2026-12-27 | Find these apps in a list that Windows keeps for its own Settings page, although it isn't documented | We only read it, and the function that says which icons are there now is documented. If the list goes away, ours is empty and nothing else breaks | Proposed |
| 2026-12-27 | Quit goes through the Restart Manager. Ending an app by force is offered only after it didn't quit, and asks first | A close message only hides most of these apps, and force can lose unsaved work | Agreed. Tested on programs of our own that quit, hide, refuse and hang; not yet on other apps |
| 2026-12-27 | Parts of Windows, such as Windows Security, are listed but can't be quit | It would only take away a warning sign | Agreed |
| 2026-12-27 | The hidden notch comes out with the user's first name when the pointer is at the top edge, or when the bar slides in | You asked for it. Before, nothing showed that a notch was there | Agreed. That it comes along with the bar is proposed |
| 2026-12-27 | Resting on the name opens the notch after 1.2 seconds instead of half a second, and only if there is something on it | The name would be gone before anyone has read it. A click opens it at once | Proposed |
| 2026-12-27 | The notch says "Copied" when something is copied, but only while the clipboard page is on | You asked for it. While that page is off, we promise not to look at the clipboard. "Say when something changes" turns it off | Agreed, the condition is proposed |
| 2026-12-27 | The top bar takes clicks only on its groups, with a click-through picture and an input window like the dock | You couldn't click a browser's tabs between the groups while the bar was out, because its window reached across the whole screen | Agreed |
| 2026-12-27 | The bar leaves 0.8 seconds after the pointer left its groups, instead of 0.4 | Between the groups the pointer is no longer on the bar, and it takes a moment to go from the middle of the edge to a group | Proposed |
| 2026-12-27 | Only on GitHub, as a setup program. No Store | Your choice | Replaced on 28 December: also the Store |
| 2026-12-27 | No website for now. Help and privacy are HELP.md and PRIVACY.md in the repository | Your choice. The app's buttons open them there | Agreed |
| 2026-12-27 | GPL-3.0-only instead of MIT | You don't want closed copies | Agreed |
| 2026-12-27 | The public repository starts with one new commit and GitHub's no-reply address. This one stays private | You don't want your email address to be public, and it is in every earlier commit | Agreed |
| 2026-12-27 | Inno Setup makes the setup program | It is proven at updating and uninstalling, needs no administrator rights here, and one version of it is fixed by its hash | Proposed |
| 2026-12-27 | Uninstalling deletes the settings, too, and only files that we know | You want everything back to normal. Updating keeps them | Agreed |
| 2026-12-27 | Uninstalling stops if the running copy can't be closed | It would hide the taskbar again afterwards | Proposed |
| 2026-12-27 | Microsoft's C runtime is part of the program | A new Windows has no `VCRUNTIME140.dll`, so the program wouldn't start | Confirmed: the program no longer asks for it |
| 2026-12-27 | A choice in Task Manager against starting with Windows is respected and shown | Windows keeps it apart from the `Run` key, so our switch said "on" while nothing started. We only read that note, and delete it when uninstalling | Proposed |
| 2026-12-27 | The 24-hour test counts only hours awake, and compares the lowest memory of the first and last quarter | Sleep counted as running, and using the app near the end could fail it without a leak | Proposed |
| 2026-12-27 | Search results and the apps in Start offer "Run as administrator" and more, in a menu: "…" on the chosen result, a right-click, the Menu key or the right arrow. `Ctrl+Shift+Enter` runs as administrator at once | You asked for what Windows Search offers. A menu keeps the launcher one calm column, instead of a second pane beside it | Proposed |
| 2026-12-27 | The menu leaves out what apps add to their own taskbar menu, such as VS Code's "Agents Window" | Only an undocumented file holds these. New windows and recent files come from documented calls | Proposed |
| 2026-12-27 | The logo is "Calm water": a low sun over two waves, from our wallpaper | You chose it from six | Agreed |
| 2026-12-27 | The app is called Silken, version 1.0.0. The setting `name_final` stays "no" until the trademark checks are done | You chose it. Changing a name after the release would cost far more | Agreed, checks open |
| 2026-12-27 | If the taskbar has the keyboard but isn't there 0.4 seconds after "Show Windows taskbar", it is asked for once more | It stayed hidden once in a desktop test. We couldn't make it happen again in 107 tries, so the cause isn't known and this treats the effect. One look, no polling, and nothing is shown by force | Proposed. Asking twice works when a test build forces it, 5 of 5 times. The fault itself hasn't come back |
| 2026-12-27 | After Win+S, the launcher takes the keyboard back once if the app from before gets it within 0.3 s | Seen in 1 of 8 tries: 42 ms after the launcher was told to open, that app was in front again and the launcher closed. Nobody chose that. Once only, so that it never fights with another window | Proposed |
| 2026-12-27 | The invisible strip over the bottom edge takes the keyboard when no window is left, and passes it to the desktop | You saw the taskbar come up after minimising or closing an app. Windows gave it the keyboard, and it came even if it lost that at once, and sometimes stayed. The strip is chosen in its place, without hooks or force | Passed test-last.ps1 on 27 December |
| 2026-12-27 | While a fullscreen app is in front, the strip waits outside the screen instead of going away | You asked for this case, too. Closing the app must not bring the taskbar up, and the app keeps all of its screen | Proposed |
| 2026-12-27 | The first run says how to turn off "Show flashing on taskbar apps", in the step about hiding the taskbar | You want everyone to have both. Hiding stays a question, and flashing is only explained, because Windows has no supported way for apps to set it | Agreed |
| 2026-12-27 | 15 more themes for 1.1, instead of four to six: eight with palettes known from editors, seven of ours. Tide stays the default | You asked for about 15, for developers and others, and approved them from pictures | Agreed |
| 2026-12-27 | The known palettes keep their names, and their licences (MIT and Apache-2.0) are in the app's list | People look for them by name, and the licences ask for the notice | Agreed |
| 2026-12-27 | Where a palette's text would be hard to read on glass, its colour changes a little and the glass lets less through | An editor has a solid background, and we don't. The contrast tests run for every theme | Proposed |
| 2026-12-27 | The app draws the new wallpapers from the theme's colours when they are needed | 30 pictures would make the program several MB larger. Drawing one takes at most about a quarter of a second, on the worker thread | Proposed |
| 2026-12-27 | The setup has a step of its own for the theme | 16 pictures don't fit beside light, dark, accent and wallpaper | Proposed |
| 2026-12-27 | The notch has a wide music card, as large as its other pages. The Control Center keeps the tall one | You asked for it to be horizontal like the notch. Unlike the first wide page, it has the colours of the cover, a large cover and the whole width for the track | Agreed. You approved the look on 28 December 2026 |
| 2026-12-27 | The name Silken is final, and `name_final` is "yes". We register no trademark | You decided it: this is a free project to show, not to sell | Agreed |
| 2026-12-27 | This repository is the public one, with its history. Every commit has GitHub's no-reply address. This replaces the separate public copy | You want the project and its history to be seen, but not your email address | Agreed |
| 2026-12-27 | A tag publishes the release at once, without a draft. Beside the versioned setup program there is the same file as `Silken-setup.exe` | You want people to download it straight from the page. One link then always gives the latest version | Agreed |
| 2026-12-28 | The launcher finds every file on the drives of this PC, from a list of our own. Windows' index stays for the words inside documents, and as the fallback | You asked for a search like Better Search. Windows had 15,000 files of the development PC in its index, and our list has 800,000 | Agreed |
| 2026-12-28 | No administrator prompt, although you had agreed to one | Walking a whole drive as an ordinary user takes 2 to 8 seconds, so reading the file table directly gains little. We also only see what the user may see, and no part of us runs with more rights | Proposed |
| 2026-12-28 | The list is one flat file that is searched from start to end, not a database | A million names take 3 to 35 ms, it needs no new dependency, and Windows takes its memory back as soon as the launcher closes | Proposed |
| 2026-12-28 | Changes are read when the launcher opens, not watched for | Windows' journal keeps them for us, so nothing runs in between. Catching up takes a few milliseconds | Proposed |
| 2026-12-28 | What is in `node_modules`, `.git`, caches, temporary folders and any folder with a `CACHEDIR.TAG` is left out | It is more than half of the files on the development PC, and nobody looks for it by name | Proposed |
| 2026-12-28 | Tab goes through the kinds of files, no longer through the results | The arrow keys do that already, and the kinds need a key that works while typing | Proposed |
| 2026-12-28 | A page for the maintainer, `tools\admin.ps1`, shows problems, ideas, downloads and visitors. It runs only on your PC and reads GitHub. It isn't part of the app | You asked where to see them. GitHub has all of it, so this needs no server and no change to what the app sends | Agreed |
| 2026-12-28 | The page can't show who uses the app or how many do, and we don't count it | That would break "sends nothing by itself". Downloads include repeats and bots | Agreed |
| 2026-12-28 | Its GitHub token is for this repository only and stays in Windows Credential Manager. The page is only for this PC and needs a key that is new at every start | With the token, someone could answer and close issues in your name | Proposed |
| 2026-12-28 | An idea's stage and an issue's priority are labels on GitHub. Done and Declined are closed issues | There is no second list to keep, and everyone sees what is planned | Proposed |
| 2026-12-28 | Settings, About, has "Report a problem" and "Suggest an idea". They open the forms on GitHub with nothing filled in | Few people find the forms through "Source code". Filling in the version would send something that the privacy policy doesn't list | Agreed |
| 2026-12-28 | The preview is a card beside the launcher, shown with Ctrl+Space, and off each time | Always on, it would read every file someone passes on the way down the list. PowerToys uses the same keys | Proposed |
| 2026-12-28 | Moving to the Recycle Bin is only in the menu, without a key and without asking again | The Delete key belongs to the text. The file can be brought back, and Windows asks when it couldn't | Proposed |
| 2026-12-28 | Renaming never replaces a file, and main folders can't be renamed or recycled | A search finds folders that people don't expect there | Proposed |
| 2026-12-28 | A file dragged out of the launcher is copied or linked, never moved | The same as in the notch | Proposed |
| 2026-12-28 | A task in the Task Scheduler starts us at signing in, beside the `Run` key | Windows took 20 seconds to reach us through the key alone. The key stays as the switch that the user sees, so turning it off in Windows still works | Proposed |
| 2026-12-28 | The taskbar stays on auto-hide when signing out, if we start with Windows | It would otherwise be on screen after every start until we are there. Turning us off, exiting and uninstalling still put it back. If our program is deleted by hand, it stays hidden | Proposed |
| 2026-12-28 | Codex gets the same as Claude Code, with a switch of its own. The user has to trust our hooks in Codex once, and we don't do that for them | You asked for it. Codex asks for this on purpose, and going around it would take that choice away | Agreed |
| 2026-12-28 | The page for agents shows what each did last, in a few words, such as a command or the name of a file. Only in memory | Sessions in the same folder looked the same | Proposed |
| 2026-12-28 | The notch says which app flashes, and a click goes to its window. The dock's mark blinks five times and then stays | You asked for it. A mark that blinks without an end would make Windows draw all the time | Agreed |
| 2026-12-28 | Wide switches in the Control Center, with the names of the network and the device | You asked for the names, and there was no room below the square ones | Agreed |
| 2026-12-28 | Connected without the internet shows the globe that Windows uses, also while Windows still checks | It is what people know from the taskbar | Agreed |
| 2026-12-28 | Also in the Microsoft Store, as an MSIX package. The setup program on GitHub stays | It is the only free way to install without a Windows warning now. SignPath turns small projects down | Agreed |
| 2026-12-28 | The package has an Uninstall button in Settings, which puts everything back before Windows removes it. Windows' own signal is only a second net | A package can't run anything when it is removed, and Windows promises no time after the signal | Agreed |
| 2026-12-28 | The Store calls it "Silken Desktop". The app, GitHub and the setup program stay "Silken" | "Silken" is taken in the Store, though no published app there has the name. You wanted to keep it and add a word | Proposed |
| 2026-12-28 | The launcher finds copied texts only while the clipboard page of the notch is on, and then the same ones | One promise about the clipboard, and one switch for it | Proposed |
| 2026-12-28 | "Dark mode" in the launcher changes our own look, not that of Windows | The same as in the Control Center. Windows has no supported way for apps to change its own | Proposed |
| 2026-12-28 | Enter on Restart, Shut down or Sign out asks first, with Cancel chosen. Lock and Sleep don't ask | The first could lose work. The same as in the menu of the bar | Proposed |
| 2026-12-28 | An app comes before its open windows | Enter after an app's name has always opened the app | Proposed |
| 2026-12-28 | The notch shows the whole picture of a video, 192 px wide, instead of a square from its middle | You found it blurry. Edge gives Windows only 150 x 83 pixels, and the square used 83 of them, enlarged 2.2 times. Whole, it is enlarged 1.6 times at 125% scaling, and nothing is cut off. A larger picture would have to come from the internet, and the app sends nothing by itself | Proposed |
| 2026-12-28 | Pictures are resized once, when they are drawn, with a sharper filter (Catmull-Rom) | A small cover was first enlarged and then made smaller again, which blurred it twice | Proposed |
| 2026-12-28 | The first Store submission waits for "Publish now" after Microsoft has checked it | The check can run while you test, and it goes live within minutes of your word | Replaced on 28 December 2026: it goes live by itself |
| 2026-12-28 | The notch gets a first page, buttons for the pages below it, 324 px of height and one kind of tile | You like the look of Yado Notch better and asked for these changes. We took ideas from it, and no code or artwork | Agreed. You approved the look on 28 December 2026 |
| 2026-12-28 | The dark notch is close to black. It still follows light and dark, and hides while it has nothing to show | It should seem to belong to the edge of the screen. You asked for the other two before | Proposed |
| 2026-12-28 | A ruler sets the focus timer, instead of buttons for 5, 15, 25 and 50 minutes | You asked for it. It also works with the wheel and the arrow keys | Agreed |
| 2026-12-28 | The clipboard page keeps links, colors, files and pictures, too. Still off at first and only in memory | You asked for it. Pictures are limited to 12 and 40 MB, and of files only the paths are kept | Agreed, limits proposed |
| 2026-12-28 | Tasks and notes are saved, in two files beside the settings, and uninstalling deletes them | Unlike what is copied, the user wrote them to keep them. Uninstalling promises to leave nothing behind | Proposed |
| 2026-12-28 | How much of Claude Code's plan is used comes from a status line, and only if the user turns it on. One of their own stays | It is the documented way to get it without signing in or asking a server | Agreed, the switch is proposed |
| 2026-12-28 | How much of Codex's plan is used comes from its session file | Its hooks don't tell. The form of the file isn't documented, so it may stop working; then nothing is shown | Proposed |
| 2026-12-28 | New downloads show up among the files | You asked for it. A switch in Settings turns it off | Agreed |
| 2026-12-28 | Files can be packed into a ZIP archive, always a new one beside the first file | You asked for it. It is written by our own code, so no new library. Making PDFs and converting pictures stay out | Agreed |
| 2026-12-28 | A button keeps the PC and its screens on. A low battery ends it | You asked for it. Without an end it could empty a laptop | Agreed, the end is proposed |
| 2026-12-28 | The first Store submission is 1.2.0 instead of 1.1.0, and it goes live by itself once Microsoft has approved it. Replaces waiting for "Publish now" | Your choice, after you tried 1.2.0 | Agreed |
| 2026-12-28 | No month on the first page of the notch, and that page is lower than the others | You found that it makes the notch too big and isn't needed there. The clock opens one. The buttons for the pages move up with the lower edge | Agreed, the new layout is proposed |
| 2026-12-28 | Notifications of any app can be answered, and their buttons pressed, in our panel | You asked for it. Windows gives other programs only the text, so the buttons come from the file with Windows' own list. It isn't documented and we only read it, as with the apps on the taskbar; if it changes, the buttons go and nothing else breaks. Pressing Windows' own pop-up through UI Automation was tried instead: nothing reached the app, and it took the focus | Agreed, the way is proposed |
| 2026-12-28 | New notifications come as a card at the top in the user's theme. With "Do not disturb" on, only the icon on the bar shows them | You asked for it | Agreed |
| 2026-12-28 | Windows' own pop-up at the bottom right stays. Settings says how to see only ours: "Do not disturb" on, and "Always pop up" | We know of no supported way to replace or move it, and turning it off for each app would mean writing undocumented settings that aren't ours | Proposed |
| 2026-12-28 | The icon on the bar opens the notifications without the calendar. The clock still opens both | More of them fit, with their buttons | Proposed |
| 2026-12-28 | The Control Center has ten tiles, four in sight, chosen on a page behind a pencil. The card with Focus and Night light is gone, as both are tiles now | You asked for it | Agreed, which ten is proposed |
| 2026-12-28 | The notch can be moved along the top edge by dragging it, closed or open, and stays there | You asked for it. It opens under the pointer after 0.14 seconds, so dragging only the closed one would hardly ever work | Agreed |
| 2026-12-28 | The closed notch stops at the groups of the bar instead of covering them | It lies in front of the bar, so the app's name, the clock or the Control Center couldn't be clicked | Proposed |
| 2026-12-28 | The picture window of the notch reaches across the whole screen, like that of the bar | Only the shape moves then, in the compositor. Its cost hasn't been measured | Proposed |
| 2026-12-28 | A Codex session leads to the window of another Codex that is open, chosen by the folder in its title | Codex 0.180 runs its terminal sessions in a background program that nobody above it shows, so a click led nowhere. If several windows fit and nothing tells which, there is still none | You asked for the fix, the choice is proposed |
| 2026-12-28 | Among several windows of one program, the one where the user has just typed counts, or else the one that names the project | VS Code shows all its windows from one program, and the one in front was taken before, for Claude Code too | Proposed |
| 2026-12-28 | Alt+Tab stays with Windows, and our overview on Alt with the key above Tab | You asked again for ours in its place. Windows still refuses it (error 1409, also with Shift or Ctrl). Only a keyboard hook would work, which sees every key of every app, and you decided against that | Agreed |
| 2026-12-28 | Ambient mode with three layouts and six widgets, and a wallpaper for each of the 16 themes | You asked for it and approved the drawings. It uses the themes' own dark wallpapers, drawn at the size of each screen, so nothing is downloaded | Agreed |
| 2026-12-28 | Ambient mode and the companion are off until the user turns them on | One covers the screen and the other is always on it. Nobody should be surprised by either after an update | Proposed |
| 2026-12-28 | Ambient mode is no screen saver of Windows' own | A `.scr` file would be a second program with no way to know our tasks, timer and agents. It also means that Windows' lock settings stay as they are | Proposed |
| 2026-12-28 | "Keep the screen on meanwhile" is off, and only counts while plugged in | Windows often turns the screen off after 3 to 5 minutes, before anybody sees much of ambient mode. But that costs power, so the user decides | Proposed |
| 2026-12-28 | A companion in four designs, drawn in code from the accent colour | You asked for 3 or 4 that change with the theme. One drawing then fits all 16 themes, light and dark | Agreed |
| 2026-12-28 | The companion follows the pointer without a hook, 20 times a second and only while it moves | An exception to "don't poll", with nothing running while the mouse rests. The cost while it moves hasn't been measured | Proposed |
| 2026-12-28 | The companion notices typing by the text cursor of the app in front | It can't know which key was pressed, in line with the decision about hooks. In apps that don't report it, it won't type along | Proposed |
| 2026-12-29 | The night look is off at first, has the theme's own colour, and "Show it now" always shows the chosen layout | You saw the same dark screen with every theme: it was after 22:00, and the ring had the accent colour you had chosen for all themes | Proposed |
| 2026-12-29 | The companion is moved in layers, with a movement for each mood, instead of growing and shrinking as a whole | You didn't like how it moved. The keys are plain lists in `companion\src\moves.rs`, which a test checks for an end and which can be drawn as a strip of film | You asked for it, the movements are proposed |
| 2026-12-29 | All pages of the notch are as high as Home, 268 px. Replaces 324 px for the others | You found Home's size better. Five tasks, six copied things and ten files still show at once, but four notes instead of five. Of a command there is room for eight lines, so longer ones have to be allowed in the agent's window | Agreed, the new layouts are proposed |
| 2026-12-29 | Version 1.3.0 brings ambient mode, the companion, answers to notifications and the movable notch. File preview moves to a later version | These are done, and you asked for the release. The launcher already previews files | You asked for the release, the rest is proposed |
| 2026-12-29 | A change to Windows' notification file only counts if the list in it is different, and removing goes before looking | In 1.3.0 every look made Windows write to the file, which made us look again, without an end: 109 writes in 12 seconds while the list stayed the same. "Clear all" and the crosses waited behind it and seemed to do nothing. Now three were gone from the screen after 5 ms and from Windows after 0.1 s | You reported it, confirmed with `live_clear` |
| 2026-12-29 | The segment heap, and Direct3D gives back its memory five seconds after the last drawing | At rest 12 to 14 MB instead of 15 to 16, and 13 to 15 instead of 18 after opening panels up to 14 times (test builds on a hidden desktop). Drawing took 3 ms before and after, also right after giving memory back. We don't empty the working set: that only makes the number smaller, and Windows has to fetch the memory again | Agreed, details proposed |
| 2026-12-29 | The dock's listener for moved windows pauses 80 ms after each event, then compares where the windows are | Windows sends it every step of the pointer, which was most of what we used while the mouse moves. It now needs about 60% less. Windows has no way to leave the pointer out | Proposed |
| 2026-12-29 | A drive's finished list is taken over at the next start | It was only taken over when the launcher opened. If the app ended before that, every start read the whole drive again: 66 s of processor time, now 3 s | Confirmed by test |
| 2026-12-29 | Version 1.3.1 comes out the same day as 1.3.0, on GitHub and in the Microsoft Store | It repairs clearing notifications, which 1.3.0 broke | Agreed |
| 2026-12-29 | The first run has a step for the main settings of the dock and the top bar | You asked for it. It has only what people notice at once; the rest stays in Settings. The step is left out if both are off | Agreed |
| 2026-12-29 | The Microsoft Store gets 1.3.2 and skips 1.3.0 and 1.3.1 | The new step came before 1.3.1 was sent there, so people get one update instead of two | Agreed |
| 2026-12-29 | The README and the help offer the Microsoft Store beside the setup program, and name it first | The Store has the app now, and Windows shows no warning for it | You asked for the link in the README; the order is proposed |

Add a row whenever something here changes. Don't delete old rows; mark them "Replaced".
