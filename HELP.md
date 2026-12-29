# Help with Silken

Something missing here? [Ask or report it on GitHub](../../issues), where everyone can read it. **Report a problem** and **Suggest an idea** in Settings, under About, open the forms for it. Security problems can be reported [in private](../../security/advisories/new).

## Installing

There are two ways, and both give you the same app. From the Microsoft Store, get [Silken Desktop](https://apps.microsoft.com/detail/9N2DFXK44B7D): Windows shows no warning, and the Store brings new versions. Or use the setup program from GitHub:

1. Download the file that ends in `-setup.exe` from the [latest version](../../releases/latest), and open it. It installs only for you and doesn't ask for administrator rights.
2. Windows may say "Windows protected your PC", because the file isn't signed yet. Get the setup program only from the page above. Then choose **More info** and **Run anyway**.

If Windows says that Smart App Control blocked it, there is no such button. Turning Smart App Control off makes your PC less safe, so we don't recommend it for this. Get Silken from the Microsoft Store instead.

## Updating

Silken never looks for new versions by itself. Settings, About, **See the latest version** opens the page. Run the new setup over the old one: it closes Silken, puts the new version in its place, and your settings stay.

If you got it from the Microsoft Store, the Store brings new versions.

## Getting started

Start Silken from the Start menu. The dock appears at once, the top bar slides in when you rest the pointer at the top edge of the screen, and a short setup asks which pieces you want. You can skip it and change everything later in Settings.

Settings is in the menu at the left of the top bar, and in the menu you get by right-clicking the dock's background. If you turned both off, start Silken again and Settings opens.

## Shortcuts

| | |
|---|---|
| `Alt+Space` | Launcher. You can choose another shortcut in Settings, under Launcher. |
| `Windows` | Start, if you let Silken hide the Windows taskbar. Otherwise use the first button in the dock |
| `Ctrl+Alt+D` | Move the keyboard to the dock |
| `Ctrl+Alt+B` | Move the keyboard to the top bar |
| `Ctrl+Alt+N` | Open the notch in the middle of the top edge |
| `Ctrl+Alt+C` | Control Center |
| `Ctrl+Alt+W` | Overview of your windows. Type to find one |
| `Alt+key above Tab` | Switch windows. Hold `Alt`, press the key above `Tab` until the right one is chosen, and let go. Add `Shift` to go back |

On some keyboards, the right Alt key with one of these letters types a character, such as ć on a Polish keyboard. You can't type that character this way while Silken is running. Only the launcher's shortcut can be changed so far.

## Finding files

The launcher finds any file on the drives in your PC by any part of its name. Several words narrow it down, in any order: `invoice 2024`. Press `Tab` to see only apps, folders, documents, pictures, videos, music or code, and `Shift+Tab` to go back. With nothing typed, these list the latest files.

**Inside files** finds documents by the words in them. Windows does this part, and only for the folders it has indexed. To add some, open Windows Settings, Privacy and security, Searching Windows.

The first time, listing your files takes from a few seconds to a few minutes. What is in caches, temporary folders and folders such as `node_modules` is left out, and so are drives in other computers and USB sticks.

Type an address such as `github.com` to open it in your browser.

The launcher also finds:

- **Open windows**, by their title or app. `Enter` brings the window to the front.
- **Texts and links you copied**, if you turned on the clipboard page of the notch. `Enter` copies the text again, so you can paste it. It looks through the beginning of long texts only.
- **Commands.** Type `dark mode`, `lock`, `sleep`, `restart`, `shut down`, `sign out`, `mute`, `pause`, `next track`, `show desktop`, `overview` or `settings`. Restarting, shutting down and signing out ask you first. “Dark mode” changes the bar, the dock and our panels, like the switch in the Control Center. Windows and your other apps keep their own look.

## Doing something with a file

Choose a file or folder in the launcher, then:

| | |
|---|---|
| `Enter` | Open it. `Ctrl+Enter` shows it in its folder |
| `Ctrl+Space` | Show what is in it, or close that again. The preview follows the file you choose |
| `Ctrl+C` | Copy the file, to paste it in a folder or an email |
| `Ctrl+Shift+C` | Copy its path |
| `F2` | Rename it. Type the new name and press `Enter`, or `Esc` to leave it as it is |

The menu with the three dots has all of these, and **Move to the Recycle Bin**. To put the file into another app or folder, drag it out of the launcher. That makes a copy or a link, and the file stays where it is.

Silken never replaces another file when you rename one, and never deletes anything for good by itself. If a file doesn't fit into the Recycle Bin, Windows asks you first. Main folders such as Documents, and those that belong to Windows, can't be renamed or moved from here.

With some Chinese keyboards, Windows uses `Ctrl+Space` itself. Use the menu there.

## More than opening an app

When you search, the chosen app or file has a button with three dots. Click it, right-click the result, or press the right arrow at the end of what you typed. In Start, right-click an app. The menu has what Windows offers for that app:

- **Run as administrator.** Windows asks you before it starts. While searching, `Ctrl+Shift+Enter` does the same without the menu.
- **New window** and **Open file location**
- **Recent**: the files and folders you opened in that app lately. In Settings, under Launcher, you can turn this off together with “Show what you opened lately” and “Recent files in Start”.
- **Pin to Start**, **Pin to dock** and **Uninstall or change**

Not every app has all of them. Those from the Microsoft Store often can't run as administrator, for example.

## The top bar

The top bar hides while you don't use it, so your apps get the whole screen. Rest the pointer at the top edge, and it slides in. In the top right corner it leaves the edge to the close button of a maximised window. If you want it to stay, turn off **Hide it when it isn't used** in Settings, under Top bar. Maximised windows then end below it.

## The notch

The notch comes out of the middle of the top edge when you play something, and goes away when there is nothing to show. Rest the pointer on it, and it opens. While it is hidden, rest the pointer at the middle of the top edge, and it comes out with your name. Click it to open it. The buttons below the open notch lead to its pages, and `Ctrl+Tab` goes through them. For a few seconds it also says when your PC charges, the battery is low, headphones connect, you took a screenshot or a download is done.

Home has a little of everything: what is playing, your next tasks and the focus timer. For a calendar, click the clock. The cup at the top keeps your PC and its screens on until you click it again, exit Silken or the battery is low.

To move the notch, drag it to the left or right along the top edge. When it is open, take it where there is no button. It stays where you put it, and stops before the app name and the clock on the top bar. Near the middle it goes back exactly there. You can also right-click it and choose **At the left**, **In the middle** or **At the right**. Wherever this page says the middle of the top edge, use the place you chose.

On the music page, click the cover or the title to go to what is playing. In a browser, the right tab opens, too. The cross hides the notch, so it isn’t in the way of a video. Rest the pointer at the middle of the top edge to bring it back. It also comes back when another app plays.

Drop files on it to keep them at hand, and drag them out where you need them. New screenshots and downloads show up there by themselves. Your files stay where they are; the notch only remembers where, until you exit Silken. A right-click on a file has more, such as taking it off the list. **Select** lets you choose several, to copy, remove or pack them into a ZIP archive, which is put beside the first one.

**Clipboard** keeps the last 50 things you copied, once you turn it on: texts, links, colors, files and pictures. From then on the notch also says “Copied” each time you copy something. Click one to copy it again, or type to find it. Pinned ones stay when others go, but everything is gone when you exit Silken or turn it off. It keeps no more than 12 pictures, and nothing that an app marks as private, as most password managers do.

**Timer** has a focus timer, breaks and a stopwatch. Drag the ruler or scroll on it to choose how long. While one of them runs, the closed notch shows the minutes, and it tells you when the time is up.

**Tasks** understands a day and a length at the end, such as “Call Ada tomorrow 30m”. The triangle starts the focus timer for a task and adds the time you worked. The three dots change its day and length, or delete it.

**Notes** saves while you write. Start a line with `#` and a space for a heading, `-` for a list, or `[]` for a box to tick. Tasks and notes are kept in Silken's folder on this PC. Uninstalling Silken deletes them, so copy what you want to keep first.

When an app wants your attention, the notch shows its name for a few seconds. Click it to go to its window. To stop this, turn off “Say when something changes” in Settings, under Notch.

**Agents** is for Claude Code and Codex. Once you connect one, the notch tells you when it asks for permission or is done after a while, and you can allow or deny from there. Allow counts only this once, and is missing when a command is too long to show whole; go to the agent's window then. If you don't answer, nothing is allowed. A script that uses `claude -p` waits up to ten minutes for your answer instead of being refused at once.

**Usage** on that page shows how much of your plan's session and week is used. Claude Code tells this only to its status line, so you turn it on there. If you have a status line of your own, it stays, and the notch can't show Claude Code's numbers. Codex's show up after it has finished something.

### A click on a session doesn't go to its window

The click brings the window to the front, but can't choose a terminal or a chat inside it. Codex may run in the background, where only the title of a window tells which one it belongs to. If several windows are open and none names the project's folder, the click does nothing until you send something in that session again.

### Codex is connected, but the notch stays quiet

Codex only runs hooks that you trust. Type `/hooks` in Codex, look at the new ones, which end with `--agent-hook codex | Write-Output`, and trust them. Sessions that were already open may have to be started again.

### Taking Claude Code or Codex out again

Turn off “Say when Claude Code waits” or “Say when Codex waits” in Settings, under Notch. Uninstalling Silken does the same. If our hooks are still there afterwards, delete the entries with `--agent-hook` and `--agent-line` from the file `.claude\settings.json` or `.codex\hooks.json` in your user folder.

### My screenshot doesn't show up

Silken shows the ones that Windows saves in your Screenshots folder. In the Snipping Tool’s settings, turn on saving original screenshots automatically.

In Settings, under Notch, you can let it float, open it only with a click, keep it out of shared screens and screenshots, or turn it off. The top bar then shows what is playing again.

## Ambient mode

Turn it on in Settings, under Ambient mode. When nobody has touched the PC for the time you choose, your screens show a clock on your theme's wallpaper, with what you want to see at a glance. Press any key or move the mouse, and you are back where you were. **Show it now** in Settings lets you look at it.

It isn't a lock screen. Your PC locks when Windows is set to do so.

### It never comes

- Windows may turn the screen off first. Settings then says so. Choose a shorter time, turn on **Keep the screen on meanwhile**, or change the time in Windows.
- It stays away while something keeps the screen on, such as a video or a call. “Keep the PC awake” in the notch counts too.
- With **Only while plugged in**, it doesn't come on battery.

## The companion

Turn it on in Settings, under Companion, and choose who it is: Drop, Cat, Ghost or Robot. It has the colour of your theme and is as full as your battery. Drag it along the bottom of the screen, click it to hear something, or right-click it for its menu.

### It doesn't type along

It notices when the text cursor moves in the app you use, and never which keys you press. Some apps draw a text cursor of their own and don't tell Windows, so it can't notice there.

## Themes

Settings, under Appearance, shows a picture of every theme. Click one, or go through them with the arrow keys, and everything changes at once. Below them you choose light, dark or the same as Windows, and an accent colour of your own if you don't want the theme's.

**Use our wallpaper** shows the one that belongs to the theme. Yours is kept, and comes back when you turn this off or exit Silken. Themes change Silken only, not your other apps or Windows itself.

## The Windows taskbar

If you agree during setup, Silken sets the taskbar to hide itself. It no longer slides in when the pointer touches its edge of the screen. The Windows key then opens Silken’s own Start, and Windows Search is replaced by the launcher. To see the taskbar, click the arrow in the dock, or open the menu at the left of the top bar, and choose **Show Windows taskbar**. Choosing **Exit** from the menu puts it back the way it was.

### Closing apps that run in the background

Some apps, such as messengers, stay open after you close their window and keep an icon on the Windows taskbar. The arrow in the dock lists them while the taskbar is hidden. Click an app there, then **Quit**. If it doesn't quit within a few seconds, the arrow gets an amber line, and the app's menu also offers **Force quit**. Work you haven't saved in that app is then lost. Silken can't end apps that run as administrator; use Task Manager for those.

### The taskbar comes up by itself

Windows does this while an app wants your attention. The dock marks that app with a wide amber line, so you can turn it off: open Windows Settings, then Personalisation, then Taskbar, then Taskbar behaviours, and clear “Show flashing on taskbar apps”.

### My taskbar is still hidden

This can happen if Silken was ended from Task Manager. Start it again and choose **Exit**, or change it back in Windows:

1. Open Windows Settings, then Personalisation, then Taskbar.
2. Open Taskbar behaviours.
3. Clear “Automatically hide the taskbar”.

## Uninstalling

Open Windows Settings, then Apps, then Installed apps. Find Silken, open its menu and choose **Uninstall**. You don't have to exit it first. This

- closes Silken and puts back your taskbar and your wallpaper, also if it crashed before,
- takes it out of the apps that start with Windows, and out of the settings of Claude Code and Codex,
- deletes its settings, history, log and everything else it stored.

What you did in Windows with its help stays, such as Wi-Fi networks you joined and devices you paired. If something can't be put back, the uninstaller says what, and how to do it yourself.

If you only delete the program's file, none of this happens. Install Silken again and then uninstall it.

### If you got it from the Microsoft Store

Open Silken's Settings, then About, and choose **Uninstall** at the bottom. That puts back your taskbar and your wallpaper, takes Silken out of the settings of Claude Code and Codex, and closes it. Then the list of apps in Windows opens. Find Silken there and choose **Uninstall**, which deletes everything it stored.

Apps from the Store can't clean up after themselves once Windows removes them. If you uninstalled it another way and something stayed:

- **The taskbar hides itself:** open Windows Settings, Personalisation, Taskbar, Taskbar behaviours, and clear “Automatically hide the taskbar”.
- **The wallpaper is ours:** choose yours again in Windows Settings, Personalisation, Background.
- **Claude Code or Codex reports a hook that fails:** delete the entries with `--agent-hook` from the files `.claude\settings.json` and `.codex\hooks.json` in your user folder.

## Problems

### It crashed

Start it again from the Start menu. To help us fix it, open Settings, then Privacy, and turn on crash reports. After the next crash, a report waits there for you to read, and you decide whether to paste it into [a report on GitHub](../../issues).

### How do I see my notifications?

Click the clock, then choose Turn on. Windows may ask whether Silken may read them. If you said no, you can change it in Windows Settings, under Privacy & security, Notifications. You can turn it off again in Settings, under Top bar.

After that, new ones pop up below the top bar, and an icon on the bar opens the list. While “Do not disturb” is on in Windows, they only go to the list.

### How do I answer a message?

Choose Reply on the notification, write, and press Enter. The other buttons are the app's own, such as “Mark as read”. Silken shows only the buttons that it can hand to the app, so some apps have none here. Choose the notification to open the app instead.

### Why do notifications come twice?

Windows shows its own at the bottom right as well, and Silken can't turn those off for you. To see only Silken's, turn on “Do not disturb” in Windows, then choose “Always pop up” in Silken's Settings, under Top bar. Windows then also leaves out its sounds.

### Can I choose the tiles in the Control Center?

Yes. Choose the pencil at its top. You can have up to ten, in the order in which you choose them. Four are in sight, and the rest come when you scroll.

### My headphones show no battery

Silken shows it if the device reports it to Windows in the standard way. Many headphones only tell their own app.

### Wi-Fi or Bluetooth can't be switched from the Control Center

Open Windows Settings, then Privacy & security, then Radios, and allow access for apps.

### The list of Wi-Fi networks stays empty

Windows shows networks only to apps that may use your location. Open Windows Settings, then Privacy & security, then Location, and allow it for Silken, or for desktop apps.

## What it can't do

- Show the menus of other apps in the top bar. Most Windows apps don't share them.
- Show the menus of other apps' tray icons, such as a VPN's list of servers. They stay in the Windows taskbar, which “Show Windows taskbar” in the menus brings up.
- Run on Windows 10, or on PCs with an ARM processor.
