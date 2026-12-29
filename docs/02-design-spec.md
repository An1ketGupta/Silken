# 2. Design spec

The [interactive mockup](../mockup/index.html) shows this design in a browser. The values here are starting points. They get tuned by eye during each milestone, and this file is updated to match.

## Principles

1. **Calm by default.** Nothing moves unless the user does something.
2. **One material, one motion.** Every piece shares the same glass, corners, spacing and springs.
3. **Inspired by macOS, not copied.** We take the ideas of polish and consistency. Icons, colours, sounds, names and layouts are our own.
4. **Native to Windows.** Use Windows fonts and accessibility settings. The accent colour is the theme's own, and Settings offers the Windows one and the wallpaper's.

## Our own identity

- **Floating pieces:** the top bar is a set of rounded groups (left, centre, right), not a full-width strip.
- **Accent glow:** a running app is marked with a short accent-coloured pill, which widens for the active app. The widest one, in amber, is an app that wants attention.
- **Launcher that grows:** it opens as a single search line and expands only when there are results.

## Tokens

### Shape and space

| Token | Value |
|---|---|
| Spacing unit | 4 px; use multiples of it |
| Corner radius: small / medium / large | 8 / 13 / 22 px |
| Dock icon at rest | 48 px (user range 32-72) |
| Dock icon at full magnification | 1.5x |
| Dock padding / gap between icons | 8 px / 6 px |
| Dock distance from the screen edge | 8 px |
| Top bar height | 38 px with fully round ends, and it reserves 52 px with its margin and shadow if it always stays |
| Corners | 26 px panels, 22 px dock and launcher, 18 px cards, 20 px square switches |
| Launcher | 660 px wide, a fifth of the way down the screen, a 64 px search line and 46 px rows |
| Smallest click target | 28 px |

All sizes are at 100% scaling.

### Colour

There are 16 themes, each with a light and a dark side. A theme is only values: colours, how much shows through the glass, corners, the dock's marks and a wallpaper. They are in `crates/ui/src/themes.rs`.

| For | Themes |
|---|---|
| Everyone, the default | Tide |
| Developers, with palettes known from editors | Catppuccin, Tokyo Night, Dracula, Nord, Gruvbox, Rosé Pine, Solarized, One |
| Ours, simple | Graphite (greys), Eclipse (black and white, with the strongest contrast) |
| Ours, with character | Phosphor (an old screen), Neon (the eighties), Blossom, Dune, Fern |

Some colours of the known palettes are a little lighter or darker here, and some glass lets less through, because text on glass must stay readable over any wallpaper. Tests check that for every theme.

The values below belong to **Tide**, the theme of version 1.0. The others have the same strength, borders and shadows.

| Token | Light | Dark |
|---|---|---|
| Panels | 8% of the blurred desktop with its colours 2.4 times as strong, on a light base | 8%, 2.2 times as strong, on a dark base |
| Overview | 19%, 2.6 times as strong | 15%, 2.4 times as strong |
| Cards on a panel | White | `#1C2228` |
| Glass border, and the line along the top | `#FFFFFF` at 45% and 95% | `#FFFFFF` at 10% and 24% |
| Shadow | Falls downwards, `#122130` at 30%; smaller for the bar | Black at 50% |
| Solid fallback | `#F1F4F5` | `#101419` |
| Primary text | `#12171B` | `#F5F7F8` |
| Secondary text | `#4A545D` | `#B5BFC8` |
| Accent | `#0B7A75` | `#63D4C8` |
| Wants attention | `#A84800` | `#FFB454` |
| Selected row | 16% accent, with a small marker | 24% accent, with a small marker |

The user can choose the Windows accent, the wallpaper's main colour or one of eight colours instead. Each is made lighter or darker until it stands out from a solid panel by 4.5:1, and from glass over any wallpaper by 3:1.

With **Wallpaper**, the glass, the solid panels and the icon tiles take a little of that hue too, without getting lighter or darker. The colour is the hue that most of the picture has. A grey wallpaper has none, so the theme's own stays.

The accent marks what is on or chosen, and the main button. Sliders are in the colour of text.

The music card takes a light paper colour and a dark ink from the cover. A cover without a clear colour, and high contrast, keep the theme's own.

Next to an orange accent, the amber mark would say nothing. It then takes the colour of text.

Text over glass must keep a contrast of at least 4.5:1 on both a white and a black wallpaper. Tests check this over black, white and every pure colour. The light base is what keeps light panels light over a dark window.

### Type and icons

- **Font:** Segoe UI Variable. It comes with Windows 11, so nothing needs bundling or licensing.
- **Sizes:** 12 px secondary, 13 px bar and lists, 14 px launcher rows, 20 px launcher input, 21 to 27 px titles in the display cut, and up to 40 px for the name of a track.
- **Interface icons:** Segoe Fluent Icons, also included with Windows 11.
- **App icons:** each app's own icon, brought to the same visual size, on a matching rounded tile. A switch under Appearance removes the tiles. Icons that already fill a square become the tile themselves.

### Motion

| Action | Motion |
|---|---|
| Dock magnification | Follows the pointer directly; a spring settles it when the pointer leaves |
| Icons making room, and pieces of the bar changing their width | A spring that goes a little too far and comes back |
| Launching an app | The icon crouches, jumps and lands softly, at most three times until its window appears |
| An app that wants attention | The same, twice. Its mark then stays until the user looks |
| Opening the Control Center or a menu | Its glass grows out of the place it was opened from, and settles in about a quarter of a second. What is on it fades in on the way |
| Opening the launcher or window previews | The same spring, from 92% of the size |
| The launcher's list growing or shrinking | 200 ms |
| Pressing a button or dock icon | It darkens or shrinks a little at once. An icon springs back |
| The notch coming, going, opening, closing or saying something | A spring that swings a little past the new size. What is on it fades in on the way and grows along |
| The top bar coming and going | A slide of 200 ms, after 0.18 seconds at the edge or 0.8 seconds without use |
| Closing the Control Center | 110 ms: it shrinks towards where it came from and fades, and never goes too far |
| Dock auto-hide | 200 ms slide, after a 300 ms delay, or 800 ms while the taskbar is up |
| Making way for the Windows taskbar | 200 ms up and 400 ms back, starting with the taskbar's first step |
| The text cursor | Blinks for five seconds, then stays, as in Windows |

Nothing may keep moving on its own, not even unseen: while anything moves, Windows draws the whole screen 60 times a second.

If "Animation effects" is off in Windows, magnification and movement are replaced by short fades.

## Behaviour by piece

### Dock

- **Order:** the Start button, a divider, pinned apps, a divider, running apps that aren't pinned, a divider, then the Recycle Bin.
- **Start button:** four shapes in the accent colour, one of them round, on the same tile as the apps. It isn't Microsoft's logo. A click opens or closes Start, and the dock stays while it is open. Right-click for tools such as Task Manager, and for "Show Windows taskbar". It can't be moved, only turned off together with Start.
- **Background apps:** an arrow in the accent colour, beside the bin. It is there while the user lets us hide the Windows taskbar. A click lists the apps with an icon on that taskbar, with "Show Windows taskbar" below them. Choosing an app leads to "Open" and "Quit"; Esc goes back to the list. Parts of Windows can only be opened. Right-click the arrow for the Windows page for the taskbar, or to remove the button, which Settings brings back.
- **Quit:** also in the menu of an app in the dock, if it has such an icon, as closing its windows leaves it running. If the app is still there after 6 seconds, the arrow hops and gets the amber mark until the list is opened. The app is then marked "didn't quit", and its menu offers "Force quit...", which asks first.
- **Click:** not running → launch. In the background → focus. Already in front → minimise. Several windows → show the window list.
- **Too many icons:** shrink to 32 px first, then scroll.
- **Neighbours:** magnification affects about two icons on each side of the pointer.
- **Attention:** an app whose window flashes gets the amber mark until that window comes to the front or closes. The icon hops twice and the mark blinks five times, then it stays still. A click goes straight to it, even if the app has several windows. A hidden dock comes out for four seconds, and the notch says which app it is. Nothing happens during a fullscreen app.
- **Hiding:** never, always, or only while a window covers its place. The last two reserve no space.
- **Clicks outside the visible dock** must always reach the app behind it.
- **Windows taskbar:** if it is visible, at any edge, the dock and the bar sit beside it, never on it. If it hides itself and slides in, for whatever reason, a dock at the bottom slides up above it, and back when it leaves. While one of the dock's menus is open, the dock stays where it is.

### Top bar

- **Hidden while nobody uses it,** so apps get the whole screen. It slides in when the pointer rests at the top edge for 0.18 seconds or clicks there, and with `Ctrl+Alt+B`. It stays while the pointer or the keyboard is on it, and while one of its menus or a card below it is open.
- **Beside a maximised window's buttons,** the last 140 px of the edge don't bring it. Throwing the pointer into the corner still closes the window.
- **Between its groups** clicks go to the app behind, such as the tabs of a browser. The bar then leaves, because the pointer isn't on it.
- **As a choice it always stays.** Then it reserves its space, and maximised windows end below it.

Separate groups, 8 px apart:

- **Left:** menu button and active app name.
- **Centre:** the notch, on the main monitor. On the others, or with the notch turned off: the cover, title and artist, when something is playing. It opens the music card. The button beside it plays and pauses.
- **Right:** notifications (up to three app icons and a count, only while there are any), then network, volume and battery, then date and time. The network is a globe with a line through it when nothing is connected, or when the internet can't be reached, as in Windows. The clock opens Today, and the notifications open their list.
- The bar follows the user's Windows regional format for the clock.

### Notch

- **Look:** light or dark like the other pieces, at the top edge of the main monitor, in the middle until the user moves it. Its dark colour is close to black, darker than that of the panels, so that it seems to belong to the edge of the screen. It hangs from the edge and flares out where it meets it, or floats below it as a pill if the user prefers that. In high contrast it has the system colours and an outline.
- **Closed, 38 px high,** in three parts. At the left the cover, or a sign for the timer or an agent. Then the title and artist, or the task that the focus timer is for. At the right what goes on beside it: the agent that waits, the time, how many agents work, and a small sign in the colour of the cover: bars while something plays, or a pause sign. The bars don't move. A thin orange line at the bottom shows how much of the focus timer is over. It gets narrower when the groups of the bar need the room, first without the artist, then without what matters least at the right.
- **Moving it:** the closed notch can be dragged to the left and right along the top edge, and the open one wherever there is nothing to press. It never leaves the edge. Closed, it stops where the groups of the bar begin, and makes way when they get wider; without the bar it can go to both ends. Open, it only has to stay on the screen, and goes back to its place when it closes. Within 12 px of the middle it goes exactly there. The place is kept as a part of the width, so it also fits another screen. While a new screenshot or download is shown, dragging takes the file instead.
- **Moving it without dragging:** a right-click where there is nothing else, or the menu key in the open notch, has At the left, In the middle and At the right.
- **Where the notch is** also means the hidden one: "the middle of the top edge" below is wherever the user put it.
- **Hidden while it has nothing to show.** It comes when something plays, while the focus timer or the stopwatch runs, while a coding agent waits for an answer, and for news. A paused track stays for ten seconds. Files or copied texts that wait don't bring it out.
- **Opening it while it is hidden:** a click at the middle of the top edge, dragging files there, or `Ctrl+Alt+N`. Resting there for 1.2 seconds does it too, if there is a track, a file, a copied text, a started timer or a session of a coding agent.
- **With the user's name:** the pointer resting at the middle of the top edge for 0.18 seconds brings the hidden notch out, together with the bar. It shows only the user's first name, as Windows knows it, or else the name of the account. It also comes when the bar slides in for another reason, and goes away with it, or 0.3 seconds after the pointer has left. With a bar that always stays, only the pointer brings it. One that was sent away with the cross stays away.
- **Opening:** resting on it for 0.14 seconds, clicking it, or `Ctrl+Alt+N`. Passing over it doesn't open it. The user can turn off opening under the pointer.
- **Closing:** 0.3 seconds after the pointer has left, unless something is being dragged. Opened with the keyboard, it stays until Esc, the same shortcut or a click elsewhere, and gives the keyboard back.
- **Open:** below the page floats a row of buttons for all of them: Home, Music, Files, Clipboard, Timer, Tasks, Notes and Agents. The open one shows its name. Files, tasks that are due and agents that work or wait have their number beside them. It opens with the agents while one waits for something, or else with what the news is about, or else with the page used last if there is something on it, or else with Home. `Ctrl+Tab` goes to the next page. Beside the row, clicks go to what is behind the notch.
- **Each page** has its title at the left and what can be done at the right. Things lie on tiles of one kind. Orange stands for time and for what waits, and for nothing else.
- **Home:** the date, the track with its buttons, beside it the next three tasks with a field for a new one, and below both the focus timer with its ruler. The month is in Today, below the clock. The cover leads to the music page. The cup keeps the PC and its screens on until it is clicked again, the battery is low or our app exits; the page says "Stays awake" meanwhile.
- **Music:** a wide card in the colours of the cover up to the top edge. The cover is at the left, whole and in its own shape: a square one is 192 px, and that of a video up to 224 px wide. Beside it are the title and artist, the track between its two times, and one row of buttons: previous, play and next at the left, shuffle, repeat and the loudspeaker at the right. What a player can't do is greyed out or left out, and what is left moves together. A title that is too long gets smaller, then two lines. The loudspeaker opens the page for sound. With nothing playing it says so.
- **Going to what plays:** a click on the cover, the title or the artist brings its window to the front and closes the notch. In a browser it also chooses the tab. Under the pointer, the cover fades and shows an arrow that leads out. If the title is in no window and no tab, the player's front window comes; if it has no window, the app is started, which brings back one that runs. The Control Center's card doesn't do this.
- **The cross** at the top right of the music page hides the notch as if nothing were going on. Resting at the middle of the top edge for half a second brings it back: open, or closed if the user turned off opening under the pointer. Anything else that opens it does, too. Then it stays, until the cross is clicked again.
- **How long the cross lasts:** while the same app goes on, also with the next video or song, when paused, and after an app was in full screen. It ends when another app plays, or 5 seconds after nothing does. Meanwhile the notch comes out only to say that the time is up, that a text was copied, that an app wants attention, or what a coding agent waits for or has done.
- **All pages** are 596 x 268 px, so the notch keeps its shape from one to the next, and the buttons stay under the pointer. The row of buttons is 36 px high, 8 px below.
- **No Wi-Fi, Bluetooth, mute, look, battery or settings.** Those are in the Control Center.
- **Files:** up to 30, the latest first, ten at once in two rows, with buttons or the wheel for the others. Files dragged onto the notch, open or closed, are added. Dragging one out copies or links it where it is dropped, and never moves it. "Drag or copy all" does it with all of them. A click opens a file. The menu key or a right-click has Open, Show in folder, Copy, Pack into a ZIP archive and Remove from notch. On the keyboard, Ctrl+C copies a file, Ctrl+V adds copied ones, and Delete takes one off the list.
- **Several files:** after Select, a click chooses files. They can be copied, dragged, packed or removed together. Zip makes a new archive beside the first of them and never replaces one. If that isn't possible, the notch says so, and no half archive stays.
- **The files stay where they are.** The notch only keeps their paths, and only until it exits. One that was moved or deleted goes away when the page opens.
- **New screenshots and downloads** come by themselves, and the last six of each stay. For five seconds the closed notch shows a small picture, which can be dragged away at once. As a choice, either doesn't. A download counts once the browser has finished it.
- **Clipboard:** off at first; the page says what it does and has a button to turn it on. Then it keeps the last 50 things, the latest first, six at once with buttons or the wheel for the others. A tile shows what it is: the first lines of a text, the site of a link, a color as itself, the names of files, or a small picture, and how long ago it was copied. Buttons show only one kind. A click copies it again and closes the notch, which says "Copied". Pasting is up to the user. The same thing is never there twice.
- **Copying something** while the clipboard page is on: the closed notch says "Copied" for 1.5 seconds. A click then opens the clipboard page. It says nothing about what an app marks as private, and never takes the place of other news: many screenshots are copied and saved at the same time.
- **Finding something copied:** a click into the field, or just typing after `Ctrl+Alt+N`. All words have to be in it, in any order; files are found by name. Enter copies the first one. Esc first empties the field, then closes the notch.
- **Pinned things** come first and stay when others go. Clear leaves them, too. The menu key or a right-click has Copy, Pin and Remove from notch, for a link also Open link, and for files Show in folder and Keep in Files.
- **What isn't kept:** texts over 200,000 letters, more than 12 pictures or 40 MB of them, and everything an app marks as private, as most password managers do. Of files only the paths are kept. All of it, pinned or not, is gone after exiting or turning it off.
- **Timer:** at the left the focus timer, 25 minutes at first, or a break, 5 at first. A ruler sets the length, from 1 to 180 minutes: drag it, click a minute, scroll, or use the arrow keys. At the right the stopwatch. Both have start or pause, and reset. They keep going while the notch is closed, and count the time that the PC sleeps.
- **When the focus timer ends,** the closed notch says so for ten seconds, with the sound that Windows uses for reminders. The user can turn off the sound. Over an app in full screen only the sound comes, and if the PC slept past the end, it comes on waking.
- **The closed notch** shows the time of the focus timer, or else of the stopwatch, in minutes, and in the last minute the seconds. While something plays it takes the place of the artist.
- **Tasks:** a field for a new one, and five at once, those that are due first. A day and a length at the end are understood, such as "Call Ada tomorrow 30m"; a menu changes both later. The circle at the left says that it is done. The triangle starts the focus timer for the task, as long as it was planned or as is left of that, and adds the minutes to it when the time is up or the timer is reset. The notch reminds of nothing by itself.
- **Notes:** at the left the notes, four at once and pinned ones first, with a field to find one. At the right the open one. `# ` at the start of a line makes a heading, `- ` a list and `[] ` a box to tick. Two buttons do the same. Everything is saved while writing. Deleting asks once more. A note that nothing was written into isn't kept.
- **Tasks and notes stay** in two files beside the settings, `tasks.toml` and `notes.toml`. Uninstalling deletes them.
- **Coding agents:** Claude Code and Codex, both off at first. The page says what connecting does and has a button for each that was used on this PC. That adds our hooks to its settings. While only one is connected, the other's button stays at the top right.
- **Codex runs hooks only after the user has trusted them** with `/hooks` in Codex. We never do that ourselves. The page says so from the moment it is connected until Codex says something.
- **Sessions:** at the top how many wait, work and are done. Below, the eight that did something last, one below the other, or in two columns if there are more than three. A tile has the agent's sign in the colour of its state, the name of the folder, the state in words, and what it did last, such as "Changed watering.rs", or when it finished. So two in the same folder can be told apart. A robot stands for Claude Code and braces for Codex, as their logos aren't ours to use. A click goes to a session's window, if we know it.
- **Usage:** how much of the session and of the week is used, for each agent, and when it starts again. From 80% on it is orange. Claude Code tells this only to its status line, so the user has to turn that on. It adds one that shows the same in Claude Code. Someone with a status line of their own keeps it, and the page says so. Codex notes it in its session file, in a form that isn't documented and may change; then the page has nothing to show.
- **Alerts:** who waited or was done, and when, to look up later. In memory only.
- **When an agent asks for permission,** the closed notch says so for ten seconds, and then shows "Claude waits" or "Codex waits" until it is answered. The page shows who asks and what it wants, in words and with the whole command, and has Allow, Deny and "Go to its window". Allow counts only this once. The request that has waited longest comes first. After the last one, the notch closes.
- **Allow is only there if everything shows.** It is left out if a command is too long, or has letters that can't be seen, change the order of others or push the rest away. For a change to a file the page shows where, and for Claude Code how many lines, and says that the text isn't shown. Questions and plans can only be answered in the agent's own window.
- **No answer by accident:** a request has to be in sight for 0.7 seconds before Allow and Deny work, and the keyboard never starts on them. Without an answer the notch says nothing, and the agent asks in its own window as always. One that is answered there goes away here when the agent goes on.
- **When an agent is done** after 20 seconds or more, the closed notch says so for five seconds. Nothing is said about a session whose window is in front.
- **News** for three seconds, on the closed notch: charging, a low battery at 20, 10 and 5%, headphones that take over the sound, and an archive that is packed. Screenshots, downloads and copying count, too, with their own times. Never while it is open or an app is in full screen. The user can turn it off.
- **An app that wants attention:** when a window flashes, the closed notch shows a bell and the app's name for eight seconds. A click goes to that window. It is said once, until the window has been in front, and never for the window in front. The pointer resting on it doesn't open the notch, so a click can't miss. What an agent asks for, and the end of the timer, come first.
- **Screen sharing:** as a choice, it stays out of screenshots, recordings and shared screens.

### Launcher

- **Default shortcut:** `Alt+Space`. If another app already uses it, first-run setup asks for a different one.
- **Keys:** Up and Down to move, Enter to open, Ctrl+Enter to open the file's folder, Esc to clear and then close.
- **Order:** calculator answer, web address, apps, open windows, commands, settings pages, files, copied texts, web search. A command that was called by its name comes before apps whose name only contains the word. Windows come before apps if they fit much better.
- **Enter on a window** switches to it, on a copied text copies it again. Sign out, Restart and Shut down open a question below the row, with Cancel first.
- **Kinds:** once something is typed, a row below the search line offers All, Apps, Folders, Documents, Pictures, Videos, Music, Code and Inside files. Tab goes to the next one and Shift+Tab back, or click one. It always opens with All, and Esc goes back to it. With nothing typed, a kind of file lists the latest.
- **One kind** shows up to eight results. Without any, it offers a web search, and for Inside files also the page where Windows' index is set up. Neither is chosen by itself.
- **No results:** offer web search. Never show a blank panel.
- **Preview:** a card of 320 px beside the launcher, with the start of a text, a picture, or the first names in a folder, and below it the name, kind, size, age and folder. Ctrl+Space or the menu shows it, and it follows the chosen file. It is off each time the launcher opens. Esc closes it first. On a narrow screen the launcher moves aside, and below 200 px for the card it says that there is no room.
- **The menu of a file:** Open, Run as administrator for programs, Show in its folder, Preview, Copy file, Copy path, Rename, Move to the Recycle Bin.
- **Rename:** F2 or the menu. The name takes the place of the search, with all but the ending selected. What Windows wouldn't take is said below it while the text stays.
- **What became of it** is said where the kinds are, until the next key.
- **Dragging a row** takes the file along. The launcher stays until the pointer has left it, so letting go too early does nothing.
- **Slow file results** appear below the apps and never move the item already selected. If only a web search is left while files may still turn up, nothing is selected yet, so Enter can't send a search by accident.
- **Room:** at most four apps, three windows, two commands, two settings pages, four files and two copied texts. On a low screen the longest group gets shorter first, and two files always have room. The list never scrolls.

- **Before anything is typed** it lists up to seven apps, settings pages and files that were opened from our launcher or Start, the latest first, with how long ago that was. Nothing is chosen until an arrow key or the pointer chooses it, so Enter alone opens nothing. Delete takes one off the list. Files that are gone, and apps that were removed, aren't listed. Searches are never remembered.

### Start

- **Opens** from the button in the dock, growing out of it. While the user lets us hide the taskbar, the Windows key opens it, too, without Windows' own Start or taskbar showing first, and Windows Search is replaced by the launcher. The same key or click closes it. Without a dock it opens at the bottom of the screen.
- **Size:** 760 px wide and up to 600 px high. On a low screen it shows fewer files first, then fewer pins.
- **At the top** a search field. Typing anywhere, or clicking it, goes on in the launcher.
- **At the left** the pinned apps, five in a row and three rows at once, and below them the last three files that Windows remembers. **At the right** every app by name, below its first letter.
- **At the bottom** the user's name, which leads to the account, Lock and Sign out, then Phone Link if it is installed, Windows settings and Power. Signing out, restarting and shutting down ask first, with Cancel at the top.
- **Pins:** common apps of this PC until the user changes something. Right-click an app to pin, unpin or move it, pin it to the dock, or go to where Windows uninstalls it.
- **Keys:** arrows reach everything, Tab goes from group to group, Home and End to the ends of a list, the menu key opens what a right-click does, Esc closes. What has the keyboard is scrolled into view.

### Control Center

- **One panel at a time**, below whatever opened it: the Control Center from the network, volume or battery item or `Ctrl+Alt+C`, the music card from what's playing, Today from the clock, and the notifications from their icon. The same click or a click elsewhere closes it. **Esc** closes what was opened last: a row, then the page, then the panel.
- **Width:** 360 px for the Control Center and its pages, 372 px for the music card, 388 px for Today and the notifications.
- **Tiles:** up to ten, two beside each other. Four are in sight, and the wheel or the arrow below them shows the next. At first: Wi-Fi, Bluetooth, our own dark look, showing the desktop, keeping the PC awake, the microphone, a screenshot, locking, "Do not disturb" and night light. There are also mobile hotspot, airplane mode, casting, energy saver and a second screen. What a PC doesn't have is left out. Each has its sign in a circle, in the accent colour while it is on, its name, and below that what counts now: the name of the network, or the first connected device, headphones before others. The arrow at its right opens the page. Without the internet, Wi-Fi has the globe of the bar, the name of the network, and "No internet". Without Wi-Fi hardware, a Network link takes its place.
- **Sliders:** brightness, on laptop screens only, and volume. The speaker icon mutes. Arrow keys and the wheel move a slider by 2%. The arrow opens the display page in Windows, or our Sound page.
- **Media:** cover, title, artist, previous, play or pause, and next, when something is playing. The title opens the music card.
- **Devices in use** that report a battery, at most two.
- **Tiles that only open Windows:** "Do not disturb", which does say whether it is on, night light, mobile hotspot, airplane mode, casting, energy saver and the second screen. Windows has no supported way for us to switch them.
- **Choosing tiles:** the pencil opens a page with all of them. A click adds a tile at the end or takes it away, so the order is the one they were chosen in. "Reset" brings the usual ten back.
- **Sound page:** volume, a slider for each app that plays, and the speakers and headphones. Only Windows can switch those, so choosing another one opens its page.
- **Wi-Fi and Bluetooth pages:** the switch, a list, and a link to the Windows page. The height never changes while things are found, and nothing found earlier moves, so a click can't hit something else. The list scrolls.
- **A network:** a saved one connects at once. A new one opens its row for the password, or for Connect if it has none. A connected one opens its row for Disconnect. A wrong password can be corrected, and isn't kept.
- **A device:** a new one pairs at once, and its row opens if it has a question, such as a number to compare. Paired headphones connect. Other paired devices can only be read, because they connect by themselves. A connected one shows its battery if we know it.
- **Passwords** are shown as dots, can be made visible, and then copied. Assistive tools are given the dots.
- **Back**, Backspace or Esc returns from a page to what opened it.
- **Music card:** higher than wide, unlike the one in the notch. It has a large play button, skip, shuffle, repeat, and the position in the track. Dragging it moves the track when the pointer lets go. A player's missing abilities are greyed out or left out.
- **Today:** the date, the month with today marked, and below it notifications. Until the user turns them on, one card explains what they do. A sign-in code from the last ten minutes gets a card with a Copy button; the copy stays out of the clipboard history. As many notifications are shown as fit the screen, at most eight.
- **Notifications:** the same list without the calendar, so more of them fit.
- **A notification** has its app's own buttons below it, up to three beside each other, and Reply first if the app takes an answer. Reply puts a text field and Send in their place. Enter sends, and Esc goes back and keeps what was written. Once the app has taken it, the notification goes. If the app can't be reached, the text stays and the notification says so. Only buttons that can be handed to the app are shown. Choosing the notification itself goes to what it is about if the app allows that, or else opens the app.
- **A new notification** comes as a card below the bar at the right, 388 px wide, for 7 seconds. It doesn't take the keyboard until Reply is chosen, stays while the pointer is on it or something is being written, and never covers a panel that is open. The next one takes its place. It doesn't come while "Do not disturb" is on, while something fills the screen, or for an app whose banners are off in Windows. Settings can also make it always come, or never. The icon on the bar shows them all.
- **Turning it off** is in Settings, under General. The items of the bar then open the Windows controls.
- A switch shows what Windows reports, never what the click hoped for. While a radio is changing, it says "Turning on" or "Turning off".

### Window overview

- **To switch,** hold Alt and press the key above Tab. Each press goes to the window used before, and with Shift back again. Letting go of Alt switches. A press shorter than 90 ms switches without showing anything.
- **To browse,** press `Ctrl+Alt+W`, or use the menu in the top bar or the dock. It then stays open, and typing narrows the windows down by title or app. Esc first brings all of them back.
- **It covers** every monitor with the blurred, tinted desktop.
- **Each window is a card:** the app's icon and name, the title without the app's name, and the live picture. The chosen one has an accent edge that glides to the next. Cards in a row are equally high.
- **Each window is on its own monitor.** Those you can see come first, the most recent at the front, and minimised ones follow as a card with the app's icon, because Windows has no picture of them.
- **One scale for all,** so a large window still looks larger. Small ones shrink less, or they would be unreadable.
- **Titles and the close button are above a picture,** never on it: Windows draws live pictures above everything else. For the same reason pictures appear at once, while the background fades in.
- **Keys:** arrows to move, across monitors too, Enter to switch, Delete to close, Tab for the close buttons, Esc to go back.
- **While it is open** windows keep their places. New ones go to the end, and closing one moves on to its neighbour.
- **If a closing window asks something** in a dialog, the overview steps aside for it.
- **Only the current virtual desktop's windows** are shown, as in the dock.

### Ambient mode

- **It comes** once nobody has touched the PC for 1, 3, 5, 10 or 30 minutes, and fades in over 0.9 seconds. The first key is swallowed, as with a screen saver. The mouse has to move more than 8 pixels, so a bumped table doesn't count.
- **Behind it** is the dark wallpaper of the theme, whichever side is in use, and white text over a soft shade. Signs, rings and the marked day have the accent. High contrast has no wallpaper.
- **Scene:** a large light clock at the bottom left, the date, and one line with the battery, the music, the next task, the timer and who waits.
- **Board:** the clock at the top left, and cards for the month, the battery with headphones and mice, the music and the next three tasks. A card without anything to say isn't there.
- **Night:** nearly black, with the clock in a ring of light in the theme's own accent colour, also if the user chose another. With "Night look late in the evening", which is off at first, it takes the place of the others from 22:00 to 7:00. "Show it now" always shows the layout that is chosen.
- **Everything wanders** by up to 8 pixels, a little each minute, so nothing burns into the screen.
- **Other monitors** show only the wallpaper, or stay black at night.
- **Notifications** don't pop up over it. They are in the list afterwards.
- **It isn't a lock screen,** and Settings says so.

### Companion

- **Four to choose from:** Drop, Cat, Ghost and Robot. Each is filled up to the level of the battery, like water in a glass, in the accent colour of the theme. Colours that are too dark or too light for a face are brought nearer to the middle.
- **About 90 pixels high** at 100%, at the bottom of the main monitor, near the end of the dock. It stands on the dock where that is and on the edge of the screen elsewhere, and can be dragged. At either end of the dock it takes a step onto it or beside it, so it never covers an icon.
- **One mood at a time.** What matters most wins: an agent that waits, something just done, asleep, nearly empty, typing, focusing, music, and else it watches the pointer.
- **It speaks** in a bubble above its head. About an agent that waits, with "Go there" and "Later", until that is answered. About anything else for six seconds. A click makes it say what is next, how full the battery is or what plays.
- **It moves like something soft:** it crouches before a jump, stretches on the way up and gives way as it lands, while its shadow stays on the ground. Each mood has a movement of its own: it jumps twice when something is done, waves when an agent waits, sways for a few bars, types with one hand and then the other, takes three breaths and falls asleep, and stretches when it wakes. What it wears moves with it.
- **It leans a little** to where it looks. Once the pointer has rested for 2 seconds it looks at the user, and blinks four times within 16 seconds. When carried it swings behind the pointer.
- **It moves only in answer to something, and every movement ends.** With animations off it changes without moving.
- **It is away** while another app has the whole screen and during ambient mode. It stays out of shared screens if the notch does.
- **From the keyboard** everything it offers is in Settings, and a waiting agent is in the notch.

### Settings

One window with these pages: General, Dock, Top bar, Notch, Launcher, Ambient mode, Companion, Appearance, Privacy and About. Changes apply immediately, with no Save button.

It is an ordinary window with a title bar, and is in the dock like any other app. It opens from the bar's menu, the dock's menu, or by starting the program again. The last piece that is on can't be turned off.

Appearance starts with a picture of every theme. A click, or the arrow keys, switches at once.

The Launcher page also has the switches for what was opened lately and for the files in Start.

While the taskbar hides, General also says that Windows still brings it up for an app that wants attention, and has a button for the Windows page where the user can turn that off. The text goes away once they have.

While a shortcut is being recorded, our own shortcuts are let go so they can be recognised as taken. Windows gives a shortcut held by another app to that app, so pressing one of those does nothing here.

**Privacy** says that nothing is sent by itself, has the switch for crash reports, and shows the last report with **Send by email**, **Copy** and **Delete**. **About** has the version, the licence, Help, **Report a problem** and **Suggest an idea**, which say that everyone can read what is written there, **Source code**, **Licences of its parts** and Exit.

### First run

1. Welcome, with a live dock already visible, and how to bring the top bar.
2. Choose a theme, from small pictures of all of them.
3. Choose light or dark, an accent, and whether to use the theme's wallpaper. It is off unless chosen.
4. Choose which pieces to turn on.
5. Set up the dock and the top bar: where the dock is, how big its icons are, whether they grow and when it hides; whether the bar hides and whether it is on all monitors. It shows at once. What was turned off in the step before isn't asked about, and with both off the step is left out.
6. "Hide the Windows taskbar?" with **Yes** and **Keep it visible**, and a note that the Windows key then opens our Start, how to see the taskbar, and that exiting restores it. Below that, how to turn off "Show flashing on taskbar apps" in Windows, with a button to its page. Once it is off, the step says so instead.
7. Choose the launcher shortcut.
8. Ask whether to start with Windows.

The user can skip the setup at any step. Skipping leaves the taskbar unchanged.

### Wallpaper

Each theme has its own, for light and dark. Tide's is a picture, and the others are drawn from the theme's colours by `core::scene`. Ours is only shown if the user turns it on. Theirs is noted first and comes back when they turn ours off or exit, also after a crash. If they choose another one meanwhile, that one stays. With a slideshow or Windows Spotlight the switch is off, because we couldn't bring those back.

### Safe mode

After three crashes within five minutes, only Settings opens, with a **Start normally** button and all switches, so the user can turn off what causes it.

### After a crash

If the user turned on crash reports, the next start shows one silent Windows notification, so Windows can hold it back while the user is busy. Choosing it opens the Privacy page with the report. It is shown once for each crash, and never during setup.

The app never asks for money, ratings or donations, and has no countdowns or repeated pop-ups.

## States every piece must handle

| State | Behaviour |
|---|---|
| Fullscreen app or game | Hide everything and stop drawing |
| Battery saver | Solid background, no magnification spring |
| Transparency effects off | Solid fallback colour |
| High contrast | Windows system colours, solid borders, no glass |
| Monitor added, removed or rescaled | Re-lay out without a restart |
| Explorer restarts | Register again and return to the correct position |

## Accessibility

- Every control has a name, role and state that Narrator can read.
- A shortcut moves keyboard focus into the dock, the top bar and the notch, and focus is always visible.
- Anything done by dragging also has a menu item, such as **Move left** for a pinned app.
- Nothing is conveyed by colour alone: the active app has a wider pill as well as an accent colour, and one that wants attention the widest. Narrator says "wants attention".
