//! Drawing. Icons and text are drawn in software into small surfaces; the Windows
//! compositor moves, scales and blurs them on the GPU. Loading the graphics driver
//! ourselves would cost about 28 MB.
use crate::window::Surface;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::UI::{Color, Composition::{Desktop::DesktopWindowTarget, *}};
use windows::Win32::Foundation::{HMODULE, POINT};
use windows::Win32::Graphics::{Direct2D::{Common::*, *}, Direct3D::*, Direct3D11::*, DirectWrite::*, Dxgi::{Common::*, IDXGIDevice}};
use windows::Win32::System::WinRT::Composition::*;
use windows::core::*;
use windows_numerics::{Matrix3x2, Vector2};

pub type Rgba = [f32; 4];
fn color(c: Rgba) -> D2D1_COLOR_F { D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: c[3] } }

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Font { Text, Bold, Icon }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align { Left, Center }

pub struct Scene { pub root: ContainerVisual, _target: DesktopWindowTarget }

pub struct Gfx {
    pub comp: Compositor,
    device: CompositionGraphicsDevice,
    write: IDWriteFactory,
    formats: RefCell<HashMap<(Font, u32), IDWriteTextFormat>>,
}

impl Gfx {
    pub fn new() -> Result<Self> {
        unsafe {
            let comp = Compositor::new()?;
            let mut d3d = None;
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d3d), None, None)?;
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d = factory.CreateDevice(&d3d.ok_or(Error::from_hresult(HRESULT(-1)))?.cast::<IDXGIDevice>()?)?;
            let device = comp.cast::<ICompositorInterop>()?.CreateGraphicsDevice(&d2d)?;
            Ok(Self { comp, device, write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?, formats: Default::default() })
        }
    }

    pub fn scene(&self, s: &Surface) -> Result<Scene> {
        let target = unsafe { self.comp.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(s.hwnd(), true)? };
        let root = self.comp.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(Vector2 { X: 1., Y: 1. })?;
        target.SetRoot(&root)?;
        Ok(Scene { root, _target: target })
    }

    pub fn solid(&self, c: Rgba) -> Result<CompositionColorBrush> {
        let b = |v: f32| (v * 255.).round() as u8;
        self.comp.CreateColorBrushWithColor(Color { A: b(c[3]), R: b(c[0]), G: b(c[1]), B: b(c[2]) })
    }

    /// Draws into a new surface and returns a brush for it. Sizes are physical pixels.
    pub fn draw(&self, w: f32, h: f32, f: impl FnOnce(&Canvas) -> Result<()>) -> Result<CompositionSurfaceBrush> {
        let size = windows::Foundation::Size { Width: w.ceil().max(1.), Height: h.ceil().max(1.) };
        let surface = self.device.CreateDrawingSurface(size, DirectXPixelFormat::B8G8R8A8UIntNormalized, DirectXAlphaMode::Premultiplied)?;
        unsafe {
            let it: ICompositionDrawingSurfaceInterop = surface.cast()?;
            let mut at = POINT::default();
            let dc: ID2D1DeviceContext = it.BeginDraw(None, &mut at)?;
            dc.SetDpi(96., 96.);
            dc.SetTransform(&Matrix3x2::translation(at.x as f32, at.y as f32));
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            dc.Clear(Some(&color([0.; 4])));
            let done = f(&Canvas { dc, gfx: self });
            it.EndDraw()?;
            done?;
        }
        let b = self.comp.CreateSurfaceBrushWithSurface(&surface)?;
        b.SetBitmapInterpolationMode(CompositionBitmapInterpolationMode::MagLinearMinLinearMipLinear)?;
        Ok(b)
    }

    /// Premultiplied BGRA pixels, `size` x `size`.
    pub fn image(&self, size: u32, pixels: &[u8]) -> Result<CompositionSurfaceBrush> {
        assert_eq!(pixels.len(), (size * size * 4) as usize);
        self.draw(size as f32, size as f32, |c| unsafe {
            let p = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96., dpiY: 96. };
            let b = c.dc.cast::<ID2D1RenderTarget>()?.CreateBitmap(D2D_SIZE_U { width: size, height: size }, Some(pixels.as_ptr() as _), size * 4, &p)?;
            c.dc.cast::<ID2D1RenderTarget>()?.DrawBitmap(&b, None, 1., D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            Ok(())
        })
    }

    fn format(&self, font: Font, px: f32) -> Result<IDWriteTextFormat> {
        let key = (font, (px * 4.) as u32);
        if let Some(f) = self.formats.borrow().get(&key) { return Ok(f.clone()) }
        let family = if font == Font::Icon { w!("Segoe Fluent Icons") } else { w!("Segoe UI Variable Text") };
        let weight = if font == Font::Bold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
        unsafe {
            let f = self.write.CreateTextFormat(family, None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, px, w!("en-us"))?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &self.write.CreateEllipsisTrimmingSign(&f)?)?;
            self.formats.borrow_mut().insert(key, f.clone());
            Ok(f)
        }
    }
    fn layout(&self, s: &str, font: Font, px: f32, w: f32, h: f32) -> Result<IDWriteTextLayout> {
        let t: Vec<u16> = s.encode_utf16().collect();
        unsafe { self.write.CreateTextLayout(&t, &self.format(font, px)?, w, h) }
    }
    pub fn text_width(&self, s: &str, font: Font, px: f32) -> f32 {
        let mut m = DWRITE_TEXT_METRICS::default();
        match self.layout(s, font, px, 10_000., 100.) { Ok(l) if unsafe { l.GetMetrics(&mut m) }.is_ok() => m.widthIncludingTrailingWhitespace.ceil(), _ => 0. }
    }
}

pub struct Canvas<'a> { dc: ID2D1DeviceContext, gfx: &'a Gfx }

impl Canvas<'_> {
    fn brush(&self, c: Rgba) -> Result<ID2D1SolidColorBrush> { unsafe { self.dc.cast::<ID2D1RenderTarget>()?.CreateSolidColorBrush(&color(c), None) } }
    fn shape([x, y, w, h]: [f32; 4], r: f32) -> D2D1_ROUNDED_RECT { D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }, radiusX: r, radiusY: r } }
    pub fn fill(&self, area: [f32; 4], radius: f32, c: Rgba) -> Result<()> {
        unsafe { self.dc.FillRoundedRectangle(&Self::shape(area, radius), &self.brush(c)?) }
        Ok(())
    }
    pub fn stroke(&self, area: [f32; 4], radius: f32, width: f32, c: Rgba) -> Result<()> {
        unsafe { self.dc.DrawRoundedRectangle(&Self::shape(area, radius), &self.brush(c)?, width, None) }
        Ok(())
    }
    /// A line through the points, with round ends.
    pub fn line(&self, points: &[[f32; 2]], width: f32, c: Rgba) -> Result<()> {
        let b = self.brush(c)?;
        for p in points.windows(2) {
            let v = |p: [f32; 2]| Vector2 { X: p[0], Y: p[1] };
            unsafe { self.dc.DrawLine(v(p[0]), v(p[1]), &b, width, None) }
        }
        for [x, y] in points { self.fill([x - width / 2., y - width / 2., width, width], width / 2., c)? }
        Ok(())
    }
    pub fn text(&self, s: &str, font: Font, px: f32, [x, y, w, h]: [f32; 4], align: Align, c: Rgba) -> Result<()> {
        let l = self.gfx.layout(s, font, px, w, h)?;
        unsafe {
            l.SetTextAlignment(if align == Align::Center { DWRITE_TEXT_ALIGNMENT_CENTER } else { DWRITE_TEXT_ALIGNMENT_LEADING })?;
            self.dc.DrawTextLayout(Vector2 { X: x, Y: y }, &l, &self.brush(c)?, D2D1_DRAW_TEXT_OPTIONS_CLIP);
        }
        Ok(())
    }
}
