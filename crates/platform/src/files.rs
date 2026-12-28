//! Files dragged onto our windows and out of them, and on the clipboard, and live pictures of other windows.
use crate::events::{Event, WinId, post};
use crate::window::{Surface, watch_pointer};
use shell_core::{apps::Handle, fullscreen::Rect};
use std::cell::Cell;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::ScreenToClient};
use windows::Win32::System::{Com::*, Ole::*, SystemServices::MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, ReleaseCapture, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::Shell::{BHID_DataObject, DragQueryFileW, HDROP, ILCreateFromPathW, ILFree, SHCreateShellItemArrayFromIDLists, SHDoDragDrop};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};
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
        // Windows says nothing about the pointer during a drag, so find out whether it is still here.
        watch_pointer(self.h);
        post(if paths.is_empty() { Event::DragLeave { win: self.win() } } else { Event::Files { win: self.win(), x, y, paths } });
        Ok(())
    }
}

fn paths(d: &IDataObject) -> Vec<String> {
    unsafe {
        let Ok(mut m) = d.GetData(&FILES) else { return vec![] };
        let out = listed(HDROP(m.u.hGlobal.0));
        ReleaseStgMedium(&mut m);
        out
    }
}
pub(crate) fn listed(drop: HDROP) -> Vec<String> {
    unsafe {
        (0..DragQueryFileW(drop, u32::MAX, None)).map(|i| {
            let mut b = vec![0u16; DragQueryFileW(drop, i, None) as usize + 1];
            DragQueryFileW(drop, i, Some(&mut b));
            crate::text(&b)
        }).collect()
    }
}

/// The files as the shell hands them to other programs, with pictures to drag. Files that are gone are left out.
fn bundle(paths: &[String]) -> Option<IDataObject> {
    unsafe {
        let ids: Vec<_> = paths.iter().map(|p| ILCreateFromPathW(PCWSTR(crate::wide(p).as_ptr()))).filter(|i| !i.is_null()).collect();
        let list: Vec<_> = ids.iter().map(|i| *i as *const _).collect();
        let d = if list.is_empty() { None } else { SHCreateShellItemArrayFromIDLists(&list).and_then(|a| a.BindToHandler::<_, IDataObject>(None, &BHID_DataObject)).ok() };
        ids.into_iter().for_each(|i| ILFree(Some(i)));
        d
    }
}
/// Drags files out of a window while the button is down. Begins once the handler has returned, and ends with
/// [`Event::Dragged`]. Meanwhile events are delivered as always.
pub fn drag(win: WinId, paths: Vec<String>) { crate::events::carry(win, paths) }
pub(crate) fn carry(win: WinId, paths: &[String]) -> bool {
    unsafe {
        let h = HWND(win as _);
        let button = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
        // Let go already, the files would drop at once wherever the pointer is.
        let down = || GetAsyncKeyState(button.0 as i32) < 0;
        let done = down() && bundle(paths).is_some_and(|d| {
            let _ = ReleaseCapture();
            // Never "move": the file stays where it is, and the notch goes on pointing to it.
            down() && SHDoDragDrop(Some(h), &d, None, DROPEFFECT_COPY | DROPEFFECT_LINK).is_ok_and(|e| e != DROPEFFECT_NONE)
        });
        let _ = ReleaseCapture();
        watch_pointer(h);
        done
    }
}
/// Puts files on the clipboard, as Explorer does.
pub fn copy(paths: &[String]) -> bool { bundle(paths).is_some_and(|d| unsafe { OleSetClipboard(&d).is_ok() && OleFlushClipboard().is_ok() }) }
/// Files that were copied elsewhere.
pub fn paste() -> Vec<String> { unsafe { OleGetClipboard() }.map(|d| paths(&d)).unwrap_or_default() }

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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_bundle_holds_the_files_and_leaves_out_missing_ones() {
        unsafe { let _ = OleInitialize(None); }
        let f = std::env::temp_dir().join(format!("shell bundle {}.txt", std::process::id()));
        std::fs::write(&f, b"x").unwrap();
        let there = f.to_string_lossy().into_owned();
        let d = bundle(&[there.clone(), r"C:\not there\at all.txt".into()]).expect("one file is there");
        let got = paths(&d);
        assert!(got.len() == 1 && std::fs::canonicalize(&got[0]).unwrap() == std::fs::canonicalize(&there).unwrap());
        assert!(bundle(&[]).is_none());
        // Whatever Windows has for a text file, it is a real picture of the right size.
        let ((w, h), px) = crate::apps::thumb(&there, 64).expect("an icon at least");
        assert!(w <= 64 && h <= 64 && px.len() == (w * h * 4) as usize && px.chunks(4).any(|p| p[3] > 0));
        std::fs::remove_file(f).unwrap();
    }
}
