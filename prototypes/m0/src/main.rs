//! Throwaway M0 prototypes. Each mode answers one roadmap question.
//!   m0 blur            does glass survive while our window is inactive?
//!   m0 clicks          do clicks beside the dock reach another process?
//!   m0 taskbar         does the hidden taskbar slide over the dock?
//!   m0 memory [warp]   idle cost of an empty window with GPU drawing (stays open)
//!   m0 a11y            custom-drawn controls for a UI Automation client (stays open)
//!   m0 pattern         helper: striped click-counting window
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::UI::{Color, Composition::{Compositor, ContainerVisual, Desktop::DesktopWindowTarget}};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Direct2D::{Common::*, *}, Direct3D::*, Direct3D11::*, Dwm::*, Dxgi::IDXGIDevice, Gdi::*};
use windows::Win32::System::{LibraryLoader::GetModuleHandleW, WinRT::{Composition::*, *}};
use windows::Win32::UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
use windows::core::*;
use windows_numerics::{Vector2, Vector3};

fn main() -> Result<()> {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)? };
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("pattern") => pattern(),
        Some("blur") => blur(),
        Some("clicks") => clicks(),
        Some("taskbar") => taskbar(),
        Some("memory") => memory(a.get(1).is_some_and(|s| s == "warp")),
        Some("a11y") => a11y(),
        _ => { eprintln!("modes: blur clicks taskbar memory a11y"); Ok(()) }
    }
}

// ---------- shared ----------
extern "system" fn proc_(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_LBUTTONDOWN => { println!("click"); let _ = std::io::stdout().flush(); LRESULT(0) }
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as _),
            WM_PAINT if GetWindowLongPtrW(h, GWLP_USERDATA) == 7 => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut ps);
                let mut r = RECT::default();
                let _ = GetClientRect(h, &mut r);
                for i in 0..r.right / 8 {
                    let c = if i % 2 == 0 { 0xFFFFFF } else if i * 8 < r.right / 2 { 0x0000C0 } else { 0xC00000 };
                    let b = CreateSolidBrush(COLORREF(c));
                    FillRect(dc, &RECT { left: i * 8, top: 0, right: i * 8 + 8, bottom: r.bottom }, b);
                    let _ = DeleteObject(b.into());
                }
                let _ = EndPaint(h, &ps);
                LRESULT(0)
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

fn window(ex: WINDOW_EX_STYLE, style: WINDOW_STYLE, r: RECT, title: &str) -> Result<HWND> {
    unsafe {
        let hi = GetModuleHandleW(None)?.into();
        let wc = WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: hi, lpszClassName: w!("m0"), hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() };
        RegisterClassW(&wc);
        CreateWindowExW(ex, w!("m0"), &HSTRING::from(title), style, r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, Some(hi), None)
    }
}

fn pump(ms: u64) {
    let t = Instant::now();
    let mut m = MSG::default();
    while t.elapsed() < Duration::from_millis(ms) {
        unsafe { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } }
        std::thread::sleep(Duration::from_millis(4));
    }
}

const OVERLAY: WINDOW_EX_STYLE = WINDOW_EX_STYLE(WS_EX_NOREDIRECTIONBITMAP.0 | WS_EX_TOPMOST.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0);

struct Scene { comp: Compositor, root: ContainerVisual, _target: DesktopWindowTarget }
fn scene(h: HWND) -> Result<Scene> {
    let comp = Compositor::new()?;
    let target = unsafe { comp.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, true)? };
    let root = comp.CreateContainerVisual()?;
    root.SetRelativeSizeAdjustment(Vector2 { X: 1., Y: 1. })?;
    target.SetRoot(&root)?;
    Ok(Scene { comp, root, _target: target })
}
fn queue() -> Result<windows::System::DispatcherQueueController> {
    unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: 12, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA }) }
}

/// A rounded glass panel at the given place inside the scene.
fn glass(s: &Scene, x: f32, y: f32, w: f32, h: f32) -> Result<()> {
    let c = s.comp.CreateContainerVisual()?;
    c.SetOffset(Vector3 { X: x, Y: y, Z: 0. })?;
    c.SetSize(Vector2 { X: w, Y: h })?;
    let clip = s.comp.CreateRectangleClip()?;
    clip.SetRight(w)?; clip.SetBottom(h)?;
    let r = Vector2 { X: 27., Y: 27. };
    clip.SetTopLeftRadius(r)?; clip.SetTopRightRadius(r)?; clip.SetBottomLeftRadius(r)?; clip.SetBottomRightRadius(r)?;
    c.SetClip(&clip)?;
    let full = Vector2 { X: 1., Y: 1. };
    let back = s.comp.CreateSpriteVisual()?;
    back.SetRelativeSizeAdjustment(full)?;
    back.SetBrush(&s.comp.CreateHostBackdropBrush()?)?;
    let tint = s.comp.CreateSpriteVisual()?;
    tint.SetRelativeSizeAdjustment(full)?;
    tint.SetBrush(&s.comp.CreateColorBrushWithColor(Color { A: 90, R: 246, G: 247, B: 249 })?)?;
    c.Children()?.InsertAtTop(&back)?;
    c.Children()?.InsertAtTop(&tint)?;
    s.root.Children()?.InsertAtTop(&c)
}
fn allow_backdrop(h: HWND) -> Result<()> {
    let on = TRUE;
    unsafe { DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4) }
}

fn spawn_pattern(r: RECT) -> (Child, std::sync::mpsc::Receiver<()>) {
    let mut c = Command::new(std::env::current_exe().unwrap()).args(["pattern", &r.left.to_string(), &r.top.to_string(), &r.right.to_string(), &r.bottom.to_string()])
        .stdout(Stdio::piped()).spawn().unwrap();
    let out = c.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || for _ in BufReader::new(out).lines() { if tx.send(()).is_err() { break } });
    (c, rx)
}
fn pattern() -> Result<()> {
    let n: Vec<i32> = std::env::args().skip(2).map(|s| s.parse().unwrap()).collect();
    let h = window(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, WS_POPUP, RECT { left: n[0], top: n[1], right: n[2], bottom: n[3] }, "m0 pattern")?;
    unsafe { SetWindowLongPtrW(h, GWLP_USERDATA, 7); let _ = ShowWindow(h, SW_SHOWNOACTIVATE); let _ = InvalidateRect(Some(h), None, true); }
    pump(60_000);
    Ok(())
}

/// Screen pixels as BGRA rows, top first. Also writes a BMP for a visual check.
fn grab(r: RECT, file: &str) -> Vec<u8> {
    unsafe {
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let dc = GetDC(None);
        let mem = CreateCompatibleDC(Some(dc));
        let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(mem), &bi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
        let old = SelectObject(mem, bmp.into());
        BitBlt(mem, 0, 0, w, h, Some(dc), r.left, r.top, SRCCOPY | CAPTUREBLT).unwrap();
        let _ = GdiFlush();
        let px = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec();
        SelectObject(mem, old); let _ = DeleteObject(bmp.into()); let _ = DeleteDC(mem); ReleaseDC(None, dc);
        let mut f = Vec::new();
        f.extend(b"BM"); f.extend((54 + px.len() as u32).to_le_bytes()); f.extend([0; 4]); f.extend(54u32.to_le_bytes());
        f.extend(40u32.to_le_bytes()); f.extend(w.to_le_bytes()); f.extend((-h).to_le_bytes()); f.extend(1u16.to_le_bytes()); f.extend(32u16.to_le_bytes()); f.extend([0; 24]);
        f.extend(&px);
        std::fs::write(file, f).unwrap();
        px
    }
}
/// Mean colour and strongest difference between horizontal neighbours 8 px apart.
fn stats(px: &[u8], width: i32, r: RECT) -> ([f64; 3], f64) {
    let at = |x: i32, y: i32, c: usize| px[((y * width + x) * 4) as usize + c] as f64;
    let (mut mean, mut n, mut edge) = ([0.; 3], 0., 0f64);
    for y in (r.top..r.bottom).step_by(5) { for x in r.left..r.right - 8 {
        for c in 0..3 { mean[c] += at(x, y, c); }
        n += 1.;
        edge = edge.max((at(x, y, 1) - at(x + 8, y, 1)).abs());
    } }
    (mean.map(|m| (m / n).round()), edge)
}
fn click(x: i32, y: i32) {
    unsafe {
        let _ = SetCursorPos(x, y);
        pump(120);
        let mk = |f| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } };
        SendInput(&[mk(MOUSEEVENTF_LEFTDOWN), mk(MOUSEEVENTF_LEFTUP)], size_of::<INPUT>() as i32);
        pump(200);
    }
}

// ---------- 1 ----------
fn blur() -> Result<()> {
    let _q = queue()?;
    let area = RECT { left: 300, top: 300, right: 1100, bottom: 560 };
    let (mut child, _rx) = spawn_pattern(area);
    pump(700);
    for name in ["host-backdrop", "system-acrylic"] {
        let r = RECT { left: 400, top: 380, right: 1000, bottom: 480 };
        let h = window(OVERLAY, WS_POPUP, r, "m0 glass")?;
        let _s;
        if name == "host-backdrop" {
            allow_backdrop(h)?;
            let s = scene(h)?;
            glass(&s, 0., 0., 600., 100.)?;
            _s = Some(s);
        } else {
            _s = None;
            unsafe {
                let t = DWMSBT_TRANSIENTWINDOW;
                DwmSetWindowAttribute(h, DWMWA_SYSTEMBACKDROP_TYPE, &t as *const _ as _, 4)?;
                let m = windows::Win32::UI::Controls::MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
                DwmExtendFrameIntoClientArea(h, &m)?;
            }
        }
        unsafe { let _ = ShowWindow(h, SW_SHOWNOACTIVATE); }
        pump(1500);
        let active = unsafe { GetForegroundWindow() } == h;
        let px = grab(area, &format!("target/{name}.bmp"));
        let left = stats(&px, 800, RECT { left: 140, top: 100, right: 340, bottom: 160 });
        let right = stats(&px, 800, RECT { left: 460, top: 100, right: 660, bottom: 160 });
        let raw = stats(&px, 800, RECT { left: 140, top: 10, right: 340, bottom: 60 });
        println!("{name}: active={active} left BGR {:?} edge {}, right BGR {:?} edge {}, uncovered edge {}", left.0, left.1, right.0, right.1, raw.1);
        unsafe { DestroyWindow(h)?; }
    }
    child.kill().unwrap();
    Ok(())
}

// ---------- 2 ----------
/// Picture window: large, never takes input. Input window: tight, invisible.
fn two_windows(vis: RECT, input: RECT) -> Result<(HWND, HWND, Scene)> {
    let v = window(OVERLAY | WS_EX_LAYERED | WS_EX_TRANSPARENT, WS_POPUP, vis, "m0 picture")?;
    allow_backdrop(v)?;
    unsafe { SetLayeredWindowAttributes(v, COLORREF(0), 255, LWA_ALPHA)?; }
    let s = scene(v)?;
    glass(&s, (input.left - vis.left) as f32, (input.top - vis.top) as f32, (input.right - input.left) as f32, 82.)?;
    let i = window(OVERLAY, WS_POPUP, input, "m0 input")?;
    unsafe { let _ = ShowWindow(v, SW_SHOWNOACTIVATE); let _ = ShowWindow(i, SW_SHOWNOACTIVATE); }
    pump(600);
    Ok((v, i, s))
}
fn clicks() -> Result<()> {
    let _q = queue()?;
    let mut old = POINT::default();
    unsafe { GetCursorPos(&mut old)?; }
    let area = RECT { left: 300, top: 250, right: 1100, bottom: 600 };
    let (mut child, rx) = spawn_pattern(area);
    pump(700);
    let (_v, i, _s) = two_windows(RECT { left: 350, top: 300, right: 1050, bottom: 560 }, RECT { left: 450, top: 450, right: 950, bottom: 532 })?;
    let px = grab(area, "target/two-windows.bmp");
    println!("glass in click-through window: {:?}", stats(&px, 800, RECT { left: 200, top: 215, right: 400, bottom: 265 }));
    let mut test = |name: &str, x, y, expect: bool| {
        while rx.try_recv().is_ok() {}
        click(x, y);
        let got = rx.try_recv().is_ok();
        println!("{} {name}: reached the app behind = {got}", if got == expect { "PASS" } else { "FAIL" });
    };
    test("outside everything", 320, 280, true);
    test("headroom above the dock", 700, 380, true);
    test("beside the dock", 400, 490, true);
    test("on the dock", 700, 490, false);
    unsafe { SetWindowPos(i, None, 450, 410, 500, 122, SWP_NOACTIVATE | SWP_NOZORDER)?; }
    pump(100);
    test("on a magnified icon (input window grown)", 700, 430, false);
    unsafe { SetCursorPos(old.x, old.y)?; }
    child.kill().unwrap();
    Ok(())
}

// ---------- 3 ----------
fn taskbar() -> Result<()> {
    let _q = queue()?;
    unsafe {
        let mut old = POINT::default();
        GetCursorPos(&mut old)?;
        let (w, hgt) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let tray = FindWindowW(w!("Shell_TrayWnd"), None)?;
        let shown = || { let mut r = RECT::default(); GetWindowRect(tray, &mut r).unwrap(); hgt - r.top };
        let mid = w / 2;
        let mut run = |label: &str, bottom: i32| -> Result<()> {
            let (v, i, _s) = two_windows(RECT { left: mid - 400, top: hgt - 200, right: mid + 400, bottom: hgt }, RECT { left: mid - 300, top: hgt - 92, right: mid + 300, bottom })?;
            for (what, x, y) in [("over dock", mid, hgt - 40), ("in the gap", mid, hgt - 5), ("on the edge under the dock", mid, hgt - 1), ("on the edge away from the dock", 200, hgt - 1)] {
                SetCursorPos(mid, hgt / 2)?; pump(1500);
                // Real pointer movement, not only a jump.
                for k in 1..=10 { SetCursorPos(mid + (x - mid) * k / 10, hgt / 2 + (y - hgt / 2) * k / 10)?; pump(16); }
                pump(1200);
                println!("{label}: pointer {what}: taskbar shows {} px", shown());
            }
            SetCursorPos(mid, hgt / 2)?; pump(1500);
            DestroyWindow(v)?; DestroyWindow(i)
        };
        run("dock input stops 10 px above the edge", hgt - 10)?;
        run("dock input reaches the edge", hgt)?;
        SetCursorPos(old.x, old.y)?;
    }
    Ok(())
}

// ---------- 4 ----------
fn memory(warp: bool) -> Result<()> {
    let _q = queue()?;
    let h = window(OVERLAY, WS_POPUP, RECT { left: 400, top: 380, right: 1000, bottom: 480 }, "m0 memory")?;
    allow_backdrop(h)?;
    let s = scene(h)?;
    glass(&s, 0., 0., 600., 100.)?;
    unsafe {
        let mut d3d = None;
        D3D11CreateDevice(None, if warp { D3D_DRIVER_TYPE_WARP } else { D3D_DRIVER_TYPE_HARDWARE }, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d3d), None, None)?;
        let d3d = d3d.unwrap();
        let dxgi: IDXGIDevice = d3d.cast()?;
        println!("adapter: {}", String::from_utf16_lossy(&dxgi.GetAdapter()?.GetDesc()?.Description).trim_end_matches('\0'));
        let f: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let d2d = f.CreateDevice(&dxgi)?;
        let gfx = s.comp.cast::<ICompositorInterop>()?.CreateGraphicsDevice(&d2d)?;
        for n in 0..10 {
            let surf = gfx.CreateDrawingSurface(windows::Foundation::Size { Width: 90., Height: 90. }, DirectXPixelFormat::B8G8R8A8UIntNormalized, DirectXAlphaMode::Premultiplied)?;
            let it: ICompositionDrawingSurfaceInterop = surf.cast()?;
            let mut off = POINT::default();
            let dc: ID2D1DeviceContext = it.BeginDraw(None, &mut off)?;
            dc.Clear(Some(&D2D1_COLOR_F { r: n as f32 / 10., g: 0.5, b: 0.6, a: 1. }));
            it.EndDraw()?;
            let v = s.comp.CreateSpriteVisual()?;
            v.SetSize(Vector2 { X: 48., Y: 48. })?;
            v.SetOffset(Vector3 { X: 10. + n as f32 * 58., Y: 26., Z: 0. })?;
            v.SetBrush(&s.comp.CreateSurfaceBrushWithSurface(&surf)?)?;
            s.root.Children()?.InsertAtTop(&v)?;
        }
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        println!("ready {}", std::process::id());
        let _ = std::io::stdout().flush();
        let mut m = MSG::default();
        SetTimer(None, 0, 40_000, None);
        while GetMessageW(&mut m, None, 0, 0).as_bool() { if m.message == WM_TIMER && m.hwnd.is_invalid() { break } DispatchMessageW(&m); }
    }
    Ok(())
}

// ---------- 5 ----------
mod acc {
    use accesskit::*;
    pub struct H;
    pub fn tree() -> TreeUpdate {
        let mut root = Node::new(Role::Toolbar);
        root.set_label("Dock");
        root.set_children(vec![NodeId(1), NodeId(2)]);
        let btn = |l: &str, x: f64| { let mut b = Node::new(Role::Button); b.set_label(l); b.set_bounds(Rect { x0: x, y0: 8., x1: x + 48., y1: 56. }); b.add_action(Action::Click); b.add_action(Action::Focus); b };
        TreeUpdate { nodes: vec![(NodeId(0), root), (NodeId(1), btn("Files, running", 8.)), (NodeId(2), btn("Browser", 62.))], tree: Some(Tree::new(NodeId(0))), tree_id: TreeId::ROOT, focus: NodeId(1) }
    }
    impl ActivationHandler for H { fn request_initial_tree(&mut self) -> Option<TreeUpdate> { Some(tree()) } }
    impl ActionHandler for H { fn do_action(&mut self, r: ActionRequest) { println!("action {:?}", r.action); use std::io::Write; let _ = std::io::stdout().flush(); } }
}
fn a11y() -> Result<()> {
    let h = window(OVERLAY, WS_POPUP, RECT { left: 400, top: 380, right: 1000, bottom: 480 }, "m0 a11y")?;
    let _a = accesskit_windows::SubclassingAdapter::new(h, acc::H, acc::H);
    unsafe { let _ = ShowWindow(h, SW_SHOWNOACTIVATE); }
    println!("ready");
    let _ = std::io::stdout().flush();
    pump(20_000);
    Ok(())
}
