use shell_core::{apps::{App, Background, Handle, Window}, pixels::Dress, peek::{Peek, Refused}, search::{Found, Look}, shortcut::Shortcut};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::{Mutex, atomic::{AtomicIsize, AtomicU32, Ordering}};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::*;

pub type WinId = isize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key { Left, Right, Up, Down, Home, End, Enter, Escape, Menu, Tab, Back, Delete, SelectAll, Copy, Cut, Paste, /** F2. */ Rename, /** Ctrl+Space. */ Peek }

/// What an assistive tool asked a control to become.
#[derive(Clone, Debug, PartialEq)]
pub enum Value { Text(String), Number(f64), Step(i32) }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct With { pub shift: bool, pub ctrl: bool }

#[derive(Debug)]
pub enum Event {
    /// Pointer events, in client pixels.
    Move { win: WinId, x: i32, y: i32 },
    Leave { win: WinId },
    Down { win: WinId, x: i32, y: i32 },
    Up { win: WinId, x: i32, y: i32 },
    RightUp { win: WinId, x: i32, y: i32 },
    /// `with` tells which of Shift and Ctrl were down.
    Key { win: WinId, key: Key, with: With },
    /// Alt was let go while one of our panels had the keyboard.
    AltUp { win: WinId },
    /// Any key at all was pressed in a window that is `Keys::Waking`.
    Woken { win: WinId },
    /// Where the pointer is on the screen. Only sent while someone holds [`crate::idle::Follow`].
    Pointer(i32, i32),
    /// Something is typed in the app in front. Only sent while someone holds [`crate::idle::Typing`].
    Typing,
    /// Text from the keyboard or an input method, in a window that is `Keys::Typing`.
    Typed { win: WinId, text: String },
    /// A combination pressed in a window that is `Keys::Recording`. None if it can't be a shortcut.
    Combo { win: WinId, shortcut: Option<Shortcut> },
    /// Wheel turns, upwards positive.
    Wheel { win: WinId, by: f32 },
    /// The close button or Alt+F4. The window is still there.
    Close { win: WinId },
    /// A titled window moved to a screen with different scaling.
    Rescaled { win: WinId, scale: f32 },
    Deactivated { win: WinId },
    /// The last open window went away, and Windows gave the keyboard to [`crate::shell::Guard`] instead of its taskbar.
    NobodyLeft,
    /// Files are being dragged over a window that accepts them.
    DragOver { win: WinId, x: i32, y: i32 },
    DragLeave { win: WinId },
    Files { win: WinId, x: i32, y: i32, paths: Vec<String> },
    /// What was dragged out of a window with [`crate::files::drag`] was dropped somewhere, or not.
    Dragged { win: WinId, dropped: bool },
    /// Windows saved a new screenshot. Only sent while someone holds [`crate::shots::Shots`].
    Screenshot(String),
    /// A new file is complete in the folder for downloads. Only sent while someone holds [`crate::shots::Shots`] for that.
    Download(String),
    /// Something was copied in some app. Only sent while someone holds [`crate::clipboard::Copies`], and never for what is private.
    Copied(shell_core::clips::Copy),
    /// Files were packed into this archive, or couldn't be.
    Packed(Option<String>),
    /// Claude Code said something, on this connection. Only sent while someone holds [`crate::agents::Agents`].
    Agent(u64, shell_core::agents::Said),
    /// Whoever asked on this connection no longer waits for an answer.
    AgentGone(u64),
    /// A small picture of a file, `w` x `h`, or its icon.
    Thumb { path: String, size: (u32, u32), pixels: Vec<u8> },
    /// The PC woke up, or its clock or time zone was changed.
    ClockChanged,
    /// The screens were turned off, as they are some time after locking, or on again.
    Screens(bool),
    /// An assistive tool acted on a control.
    Access { win: WinId, id: u64, focus: bool },
    Set { win: WinId, id: u64, value: Value },
    /// Top-level windows changed; ask the worker for a new list.
    WindowsChanged,
    WindowList(Vec<Window>),
    /// The apps with an icon beside the clock.
    Background(Vec<Background>),
    /// Whether an app that was told to quit is gone.
    Quitted { app: App, gone: bool },
    Wallpaper(crate::wallpaper::Wall),
    /// Small pictures of themes' wallpapers, which the worker was asked for.
    Scenes(Vec<(crate::worker::Scene, Vec<u8>)>),
    /// The main colour of the wallpaper, if it has one.
    WallColour(Option<crate::theme::Rgb>),
    /// A window flashes to be noticed. Windows sends this at every blink.
    Attention(Handle),
    /// A window in the app in front was moved or resized. Only sent while someone holds [`crate::shell::Moves`].
    WindowsMoved,
    /// The Windows taskbar slides in or out. Only sent while someone holds [`crate::shell::Slides`].
    TaskbarMoved,
    /// Whether a window covers the area that was asked about.
    Covered(bool),
    Foreground,
    Displays,
    Theme,
    ExplorerRestarted,
    /// Windows is removing our package. Only sent while someone holds [`crate::package::Removal`].
    Removing,
    Fullscreen { win: WinId, on: bool },
    WorkAreaChanged { win: WinId },
    Timer(usize),
    Hotkey(i32),
    /// `dressed` is what was put around it, if anything. An answer can come after the look has changed, so whoever asked must compare it.
    Icon { app: App, size: u32, pixels: Vec<u8>, dressed: Option<Dress> },
    Status(crate::status::Status),
    /// The notifications in Windows' list changed.
    Notes(crate::notes::Notes),
    /// One has just come, its app may show pop-ups, and nothing fills the screen. The second is false while "Do not disturb" is on.
    Arrived(crate::notes::Note, bool),
    /// The app of this notification took what was pressed or written, or couldn't be reached.
    Told(u32, bool),
    Startup(crate::startup::Startup),
    /// Answers for the launcher.
    Apps(Vec<App>),
    /// The Windows key was pressed and let go by itself. Only sent while someone holds a [`crate::window::WinKey`].
    WindowsKey,
    /// Windows' own Start came up or went away.
    WindowsStart(bool),
    /// Files that Windows notes as opened lately, the latest first.
    Recent(Vec<shell_core::start::File>),
    /// These files are gone.
    Missing(Vec<String>),
    /// The user's name.
    Person(String),
    /// An app to pin to the dock, with everything the dock needs to recognise its windows.
    PinToDock(App),
    Found { look: Look, files: Vec<Found> },
    /// The names of the files on a drive are known now, so searching again finds more.
    Listed,
    /// What is in a file or folder.
    Peek(Peek),
    /// A file or folder got another path, or kept its own.
    Renamed { path: String, to: Result<String, Refused> },
    /// A file or folder went to the Recycle Bin, or didn't.
    Recycled { path: String, done: Result<(), Refused> },
    /// What an app offers besides being opened.
    Options(shell_core::options::Options),
    /// Whether an app was started as administrator. If not, the user probably said no.
    Elevated(bool),
    Picture { key: String, size: u32, pixels: Vec<u8> },
    /// The networks or devices around us. Only sent while someone holds a [`crate::nearby::Nearby`].
    Nearby(crate::radio::Air, shell_core::nearby::Around),
    /// Our notification was chosen.
    Notice,
    /// The program was started again while running.
    ShowSettings,
    Quit,
}

static QUEUE: Mutex<VecDeque<Event>> = Mutex::new(VecDeque::new());
static UI_THREAD: AtomicU32 = AtomicU32::new(0);
pub(crate) const WAKE: u32 = WM_APP;
/// While something is dragged out of our windows, Windows runs a message loop of its own, which loses messages to the
/// thread. This window gets them instead.
static CARRIER: AtomicIsize = AtomicIsize::new(0);
thread_local!(static CARRY: RefCell<Option<(WinId, Vec<String>)>> = const { RefCell::new(None) });
thread_local!(static PUMP: Cell<Option<*const dyn Fn()>> = const { Cell::new(None) });

/// Starts a drag as soon as the handler is done.
pub(crate) fn carry(win: WinId, paths: Vec<String>) { CARRY.with(|c| *c.borrow_mut() = Some((win, paths))) }
/// Delivers what is waiting during a drag.
pub(crate) fn pump() { if let Some(f) = PUMP.get() { unsafe { (*f)() } } }

/// Queues an event from any thread.
pub fn post(e: Event) {
    let mut q = QUEUE.lock().unwrap();
    // Broadcasts reach every window we own; one copy is enough.
    let same = |a: &Event| std::mem::discriminant(a) == std::mem::discriminant(&e);
    if matches!(e, Event::WindowsChanged | Event::WindowsMoved | Event::Foreground | Event::Displays | Event::Theme | Event::ExplorerRestarted) && q.iter().any(same) { return }
    q.push_back(e);
    if q.len() == 1 {
        let to = CARRIER.load(Ordering::Relaxed);
        unsafe { let _ = if to != 0 { PostMessageW(Some(HWND(to as _)), WAKE, WPARAM(0), LPARAM(0)) } else { PostThreadMessageW(UI_THREAD.load(Ordering::Relaxed), WAKE, WPARAM(0), LPARAM(0)) }; }
    }
}

#[cfg(test)]
pub(crate) fn take() -> Option<Event> { QUEUE.lock().unwrap().pop_front() }

/// Call once on the UI thread before creating windows.
pub(crate) fn attach() { UI_THREAD.store(unsafe { GetCurrentThreadId() }, Ordering::Relaxed) }

/// Runs until the handler returns false.
pub fn run(handle: impl FnMut(Event) -> bool) {
    let (handle, on) = (RefCell::new(handle), Cell::new(true));
    let turn = || {
        // Something the handler called may let messages through. The events then wait for their turn.
        let Ok(mut handle) = handle.try_borrow_mut() else { return };
        while on.get() {
            let next = QUEUE.lock().unwrap().pop_front();
            match next { Some(e) => on.set(handle(e)), None => break }
        }
    };
    let mut m = MSG::default();
    loop {
        turn();
        if !on.get() { return }
        if let Some((win, paths)) = CARRY.with(|c| c.borrow_mut().take()) {
            let f: *const (dyn Fn() + '_) = &turn;
            // It is taken away again below, before `turn` goes.
            PUMP.set(Some(unsafe { std::mem::transmute::<*const (dyn Fn() + '_), *const dyn Fn()>(f) }));
            let to = crate::window::control_window();
            CARRIER.store(to.0 as _, Ordering::Relaxed);
            // Something may have arrived just before.
            unsafe { let _ = PostMessageW(Some(to), WAKE, WPARAM(0), LPARAM(0)); }
            let dropped = crate::files::carry(win, &paths);
            CARRIER.store(0, Ordering::Relaxed);
            PUMP.set(None);
            // A second drag can't begin during the first.
            CARRY.with(|c| c.borrow_mut().take());
            post(Event::Dragged { win, dropped });
            continue;
        }
        unsafe {
            if !GetMessageW(&mut m, None, 0, 0).as_bool() { return }
            if m.hwnd.is_invalid() && m.message == WM_HOTKEY {
                let id = m.wParam.0 as i32;
                if !crate::window::win_pressed(id) { post(Event::Hotkey(id)) }
                continue;
            }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
