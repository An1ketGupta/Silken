//! Files dragged onto one of our windows, and live pictures of other windows.
use crate::events::{Event, WinId, post};
use crate::window::Surface;
use shell_core::{apps::Handle, fullscreen::Rect};
use std::cell::Cell;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::ScreenToClient};
use windows::Win32::System::{Com::*, Ole::*, SystemServices::MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::core::*;

const FILES: FORMATETC = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };

/// Lets files be dropped on a window. Must go before the window does.
pub struct Drops { h: HWND, accept: Arc<AtomicBool> }

#[implement(IDropTarget)]
struct Target { h: HWND, files: Cell<bool>, last: Cell<(i32, i32)>, accept: Arc<AtomicBool> }

impl Target {
    fn win(&self) -> WinId { self.h.0 as _ }
    fn at(&self, p: &POINTL) -> (i32, i32) {
        let mut p = POINT { x: p.x, y: p.y };
        unsafe { let _ = ScreenToClient(self.h, &mut p); }
        (p.x, p.y)
    }
    /// Says what a drop here would do. The feature's answer arrives through `accept`.
    fn over(&self, p: &POINTL, effect: *mut DROPEFFECT) {
        let (x, y) = self.at(p);
        if self.files.get() && self.last.replace((x, y)) != (x, y) { post(Event::DragOver { win: self.win(), x, y }) }
        self.answer(effect);
    }
    fn answer(&self, effect: *mut DROPEFFECT) -> bool {
        let ok = self.files.get() && self.accept.load(Ordering::Relaxed);
        unsafe {
            let allowed = *effect;
            // Never "move": the source would then delete the file.
            *effect = if !ok { DROPEFFECT_NONE } else if allowed.contains(DROPEFFECT_LINK) { DROPEFFECT_LINK } else { allowed & DROPEFFECT_COPY };
            *effect != DROPEFFECT_NONE
        }
    }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, p: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        self.files.set(data.as_ref().is_some_and(|d| unsafe { d.QueryGetData(&FILES) } == S_OK));
        self.last.set((i32::MIN, 0));
        self.accept.store(false, Ordering::Relaxed);
        self.over(p, effect);
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, p: &POINTL, effect: *mut DROPEFFECT) -> Result<()> { self.over(p, effect); Ok(()) }
    fn DragLeave(&self) -> Result<()> { post(Event::DragLeave { win: self.win() }); Ok(()) }
    fn Drop(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, p: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let paths = if self.answer(effect) { data.as_ref().map(paths).unwrap_or_default() } else { vec![] };
        let (x, y) = self.at(p);
        post(if paths.is_empty() { Event::DragLeave { win: self.win() } } else { Event::Files { win: self.win(), x, y, paths } });
        Ok(())
    }
}

fn paths(d: &IDataObject) -> Vec<String> {
    unsafe {
        let Ok(mut m) = d.GetData(&FILES) else { return vec![] };
        let drop = HDROP(m.u.hGlobal.0);
        let out = (0..DragQueryFileW(drop, u32::MAX, None)).map(|i| {
            let mut b = vec![0u16; DragQueryFileW(drop, i, None) as usize + 1];
            DragQueryFileW(drop, i, Some(&mut b));
            crate::text(&b)
        }).collect();
        ReleaseStgMedium(&mut m);
        out
    }
}

impl Drops {
    pub fn new(s: &Surface) -> Result<Self> {
        let (h, accept) = (s.hwnd(), Arc::new(AtomicBool::new(false)));
        let t: IDropTarget = Target { h, files: Cell::new(false), last: Cell::new((0, 0)), accept: accept.clone() }.into();
        unsafe { RegisterDragDrop(h, &t)?; }
        Ok(Self { h, accept })
    }
    /// Whether a drop at the last reported position would do something.
    pub fn accept(&self, yes: bool) { self.accept.store(yes, Ordering::Relaxed) }
}
impl Drop for Drops { fn drop(&mut self) { unsafe { let _ = RevokeDragDrop(self.h); } } }

/// A live picture of another app's window, drawn by Windows inside one of ours.
pub struct Thumb(isize);
impl Thumb {
    pub fn new(on: &Surface, of: Handle) -> Option<Self> { unsafe { DwmRegisterThumbnail(on.hwnd(), HWND(of as _)).ok().map(Self) } }
    pub fn size(&self) -> (i32, i32) { unsafe { DwmQueryThumbnailSourceSize(self.0).map_or((0, 0), |s| (s.cx, s.cy)) } }
    pub fn place(&self, r: Rect) {
        let p = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
            rcDestination: RECT { left: r.left, top: r.top, right: r.right, bottom: r.bottom }, opacity: 255, fVisible: true.into(), ..Default::default()
        };
        unsafe { let _ = DwmUpdateThumbnailProperties(self.0, &p); }
    }
}
impl Drop for Thumb { fn drop(&mut self) { unsafe { let _ = DwmUnregisterThumbnail(self.0); } } }
