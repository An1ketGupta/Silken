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
pub enum Align { Left, Center, Right }

pub struct Scene { pub root: ContainerVisual, _target: DesktopWindowTarget }

pub struct Gfx {
    pub comp: Compositor,
    device: CompositionGraphicsDevice,
    d3d: ID3D11DeviceContext,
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
            let d3d = d3d.ok_or(Error::from_hresult(HRESULT(-1)))?;
            let d2d = factory.CreateDevice(&d3d.cast::<IDXGIDevice>()?)?;
            let device = comp.cast::<ICompositorInterop>()?.CreateGraphicsDevice(&d2d)?;
            Ok(Self { comp, device, d3d: d3d.GetImmediateContext()?, write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?, formats: Default::default() })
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

    /// What is behind the window, blurred by Windows, with its colours put through a matrix: five rows
    /// (red, green, blue, alpha and what is added) of four columns. Windows does all of it on the GPU.
    pub fn backdrop(&self, colours: &[f32; 20]) -> Result<CompositionBrush> {
        let b = self.comp.CreateEffectFactory(&crate::effect::matrix(colours)?)?.CreateBrush()?;
        b.SetSourceParameter(h!("back"), &self.comp.CreateHostBackdropBrush()?)?;
        b.cast()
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
            // Direct3D frees what was thrown away only when it flushes. Without this, the drawings of a window
            // that closes before Windows has shown them pile up without limit.
            self.d3d.Flush();
            done?;
        }
        let b = self.comp.CreateSurfaceBrushWithSurface(&surface)?;
        b.SetBitmapInterpolationMode(CompositionBitmapInterpolationMode::MagLinearMinLinearMipLinear)?;
        // The picture is up to a pixel larger than asked. Without this it would be shrunk to fit, which blurs text.
        if (size.Width, size.Height) != (w, h) {
            b.SetStretch(CompositionStretch::None)?;
            b.SetHorizontalAlignmentRatio(0.)?;
            b.SetVerticalAlignmentRatio(0.)?;
        }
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
    /// How far along the text a position, in bytes, is.
    pub fn text_at(&self, s: &str, font: Font, px: f32, byte: usize) -> f32 {
        let n = s[..byte].encode_utf16().count() as u32;
        let (mut x, mut y, mut m) = (0., 0., DWRITE_HIT_TEST_METRICS::default());
        match self.layout(s, font, px, 100_000., 100.) { Ok(l) if unsafe { l.HitTestTextPosition(n, false, &mut x, &mut y, &mut m) }.is_ok() => x, _ => 0. }
    }
    /// The position, in bytes, nearest to a point along the text.
    pub fn text_hit(&self, s: &str, font: Font, px: f32, x: f32) -> usize {
        let (mut after, mut inside, mut m) = (Default::default(), Default::default(), DWRITE_HIT_TEST_METRICS::default());
        let Ok(l) = self.layout(s, font, px, 100_000., 100.) else { return 0 };
        if unsafe { l.HitTestPoint(x, 50., &mut after, &mut inside, &mut m) }.is_err() { return 0 }
        let units = m.textPosition + if after.as_bool() { m.length } else { 0 };
        let mut n = 0;
        s.char_indices().find(|(_, c)| { let here = n >= units; n += c.len_utf16() as u32; here }).map_or(s.len(), |x| x.0)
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
    /// A square picture, resized to fill `[left, top, size]`, with round corners. The pixels are premultiplied BGRA.
    pub fn picture(&self, pixels: &[u8], from: u32, [x, y, size]: [f32; 3], radius: f32) -> Result<()> {
        let n = size.round().max(1.) as u32;
        let own;
        let pixels = if n == from { pixels } else { own = shell_core::pixels::resize(pixels, from as usize, n as usize); &own };
        self.photo(pixels, (n, n), [x, y], radius)
    }
    /// A picture in its own size, `w` x `h` pixels, with round corners.
    pub fn photo(&self, pixels: &[u8], (w, h): (u32, u32), [x, y]: [f32; 2], radius: f32) -> Result<()> {
        unsafe {
            let target: ID2D1RenderTarget = self.dc.cast()?;
            let p = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96., dpiY: 96. };
            let b = target.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(pixels.as_ptr() as _), w * 4, &p)?;
            let brush = target.CreateBitmapBrush(&b, None, None)?;
            brush.SetTransform(&Matrix3x2::translation(x, y));
            self.dc.FillRoundedRectangle(&Self::shape([x, y, w as f32, h as f32], radius), &brush);
        }
        Ok(())
    }
    /// Draws only inside an area.
    pub fn within(&self, [x, y, w, h]: [f32; 4], f: impl FnOnce(&Self) -> Result<()>) -> Result<()> {
        unsafe {
            self.dc.PushAxisAlignedClip(&D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }, D2D1_ANTIALIAS_MODE_ALIASED);
            let done = f(self);
            self.dc.PopAxisAlignedClip();
            done
        }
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
            l.SetTextAlignment(match align { Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING, Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER, Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING })?;
            self.dc.DrawTextLayout(Vector2 { X: x, Y: y }, &l, &self.brush(c)?, D2D1_DRAW_TEXT_OPTIONS_CLIP);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Glass falls back to a plain tint when this fails, so nobody would notice at once.
    #[test]
    fn windows_accepts_our_glass() {
        let Some(_session) = crate::window::start().unwrap() else { println!("skipped: another copy is running"); return };
        let g = Gfx::new().unwrap();
        let mut same = [0.; 20];
        for i in 0..4 { same[i * 5] = 1. }
        g.backdrop(&same).expect("a matrix over the blurred backdrop");
        g.backdrop(&same).expect("a second one");
    }
}
