# Privacy policy of Silken

*Last changed on 28 December 2026*

Silken doesn't record how you use it, shows no advertising and needs no account. What it knows about you stays on your PC. It sends nothing by itself.

This policy covers the Silken app. An1ket Gupta publishes it. Questions go to the [issues on GitHub](../../issues), where everyone can read them, or [in private](../../security/advisories/new).

## What stays on your PC

| | |
|---|---|
| Your settings | What you chose in Settings and the apps in your dock. |
| Your wallpaper | Only if you use ours: where your own is, and a copy of it if needed, to put it back. |
| One colour | The main colour of your wallpaper, only if you take the accent colour from it. Silken reads the picture for this and doesn't copy it. |
| Launcher history | The apps, settings pages and paths of the files you opened from the launcher and from Start, and when, so the launcher can list them and put favourites first. Never what you typed. You can clear it in Settings, under Launcher. |
| A list of your files | The names of the files and folders on the drives in your PC, where they are and when they changed, so the launcher can find them. Never what is in them. Turn off “Search the whole PC” in Settings, under Launcher, and the list is deleted. |
| Apps you pinned | To the dock and to Start. |
| A list of your apps | So the launcher opens quickly. |
| A log | Technical notes for solving problems, without file names, window titles or searches. |
| The last crash report | Only if you turned crash reports on. |

To do its work, Silken reads the names and pictures of your open windows, which apps have an icon on the Windows taskbar, what is playing and which apps play sound, the names, state and battery of your sound and Bluetooth devices, and the state of your network, battery, brightness and volume. It shows them to you and neither stores nor sends them. When you click what is playing in the notch, it also reads the names of the tabs in the browser that plays it, to find the right one. It keeps none of them and never looks inside a page.

If you let Silken hide the Windows taskbar, the Windows key opens our Start. While you hold that key, Silken checks whether you press another one with it, so that Windows' own shortcuts keep working. It doesn't note which one.

Start and the notch show your name, and Start also the files you opened lately. Silken reads both from Windows when it needs them and doesn't store them. You can turn the files off in Settings, under Launcher.

When you choose “Inside files” in the launcher, Silken asks Windows which documents have your words in them. Windows keeps that index itself, on your PC. Silken doesn't open the documents and stores nothing of this.

A preview in the launcher reads the file you chose, or the names in a folder, to show you. Silken stores nothing of it. For pictures and documents it asks Windows, which keeps small pictures of files itself, as it does for Explorer. A file that is only in the cloud isn't downloaded for this.

The menu of an app, in the launcher and in Start, also lists the files and folders you opened in that app lately. Silken asks Windows for them when you open the menu and doesn't store them. The launcher leaves them out if you turn off “Show what you opened lately”, and Start if you turn off “Recent files in Start”.

The notch remembers which files you dropped on it, and shows new pictures from your Screenshots folder and new files from your Downloads folder. It keeps only where they are, in memory, until you exit Silken. It never stores or sends them. Only when you choose Zip does it read files, to write an archive beside them. You can turn the screenshots and the downloads off in Settings, under Notch.

Tasks and notes you write in the notch are stored in two files in Silken's folder on this PC, `tasks.toml` and `notes.toml`. They aren't encrypted. Silken never logs or sends them, and uninstalling deletes them.

If you turn on the clipboard page of the notch, Silken reads what you copy from then on and keeps the last 50 texts, links, files and pictures, and those you pin, to show them to you. Of files it keeps only where they are. This is off until you turn it on. It leaves out what an app marks as private, as most password managers do; an app that doesn't mark a password can't be told from others. All of it stays in memory until you exit Silken or turn it off. It never stores, logs or sends them. The launcher looks through the same texts when you search, and through the titles of your open windows. It doesn't store those either, nor which of them you chose.

If you connect Claude Code or Codex to the notch, it tells Silken when it starts, stops, uses a tool or asks for permission. Each is off until you turn it on. Silken then adds its hooks to the settings of that program, and takes them out when you turn it off. It keeps the name of the folder the program works in, what it asks for, and what it did last, such as a command, a web address or the name of a file, to show it to you. To take you to the right window, it also compares the path of that folder with the titles of your open windows, and keeps neither. It leaves out what you write to the program, what it writes back and what is in your files. All of this stays in memory until you exit Silken or turn it off. Silken never stores, logs or sends it. The only thing that goes back is your answer, to that program on this PC.

To show how much of your plan is used, Silken looks through the end of Codex's file for the session, which also holds your conversation. It takes only the percentages and when they start again. Claude Code tells its status line the same, along with other details of the session. Silken adds one only if you turn on “Show Claude Code's limits”, takes only the same numbers and the name of the model from it, and removes it when you turn that off. The numbers stay in memory, too.

If you turn on ambient mode, it shows what you chose on your screens while nobody uses the PC: for example what is playing, your next tasks, and that Claude Code or Codex waits. Anyone who sees the screen can read it, so choose in Settings what it shows. It isn't a lock screen. Silken asks Windows how long nobody has touched the PC and stores nothing of this.

If you turn on the companion, Silken follows where the pointer is, so its eyes can look there, and notices that the text cursor moves in the app you use, so it can type along. It never knows which keys you press or what you write. None of this is stored or sent. It can say in which folder's project Claude Code or Codex waits, what your next task is and what is playing. “Hide it when sharing the screen”, under Notch, also keeps what it says out of shared screens.

When an app wants your attention, the notch shows the app's name for a few seconds. Silken doesn't store that. The Control Center shows the names of the Wi-Fi network and the Bluetooth devices you are connected to, which Silken asks Windows for and doesn't store either.

If you turn on notifications, Silken also reads the notifications in Windows, to list them for you and to find sign-in codes in them. This is off until you turn it on, and Windows asks you too. To show their buttons and answer boxes, it also looks them up in the file where Windows keeps them, in your own user folder, and changes nothing there. They stay in memory while Silken runs. It never stores, logs or sends them. When you write an answer or press a button, Silken hands that to the app the notification came from, on this PC, and the app does the rest, such as sending your message. An answer you haven't sent stays in memory until its notification is gone. A code goes to the clipboard only when you choose Copy, and is kept out of the clipboard history and other devices.

When you open the list of Wi-Fi networks or Bluetooth devices, Silken asks Windows for the names of those around you. Windows may ask whether Silken may use your location, because nearby networks could reveal it. Silken uses this only to show the list, and never works out, stores or sends where you are. A Wi-Fi password you type goes to Windows, which saves it like any other network's. Silken doesn't keep it.

## What leaves your PC, and when

Only what you choose to send, in these two cases.

### When you search the web

If you choose a web search in the launcher, your browser opens the search engine you picked, with the words you typed. If you type a web address and choose to open it, your browser opens that page. Until you choose one of these, nothing you type is sent.

### When you send a crash report

Crash reports are off until you turn them on. A report holds the kind of error, where in our program it happened, and the versions of Silken and Windows. It is shown to you, and leaves your PC only if you send it yourself. If you copy it into a report on GitHub, everyone can read it there.

## GitHub

You get Silken, its help and this page from GitHub, and what you write to us there is public. GitHub sees your internet address and shows us totals, such as the number of downloads. Its own privacy statement applies. Silken opens these pages in your browser only when you choose them, and never looks for new versions by itself.

## Microsoft Store

If you get Silken from the Microsoft Store, Microsoft delivers it and its new versions, and its privacy statement applies. Microsoft shows us totals, such as the number of installs, and what you write in a review. If Windows sends Microsoft diagnostic data, it may also show us where in Silken a crash happened. You choose that in Windows Settings, under Privacy & security.

## Changed copies

Silken is open source, so others may publish changed versions. This policy covers only the one we publish.

## Your choices

- Uninstalling Silken deletes what it stored on your PC, and takes its hooks out of the settings of Claude Code and Codex. The copy from the Microsoft Store needs its own **Uninstall** button for the second part, in Settings under About.
- We hold nothing about you, except what you write to us. You can ask us to delete that.
- We don't sell or rent information about you to anyone.
- If you think we handle your information wrongly, please tell us. You can also complain to the data protection authority where you live.

## Changes

If this policy changes, the new version appears here with a new date. A change that sends more than is listed above will also be announced in the app's release notes before it takes effect.
