//! Reading and writing pictures such as JPEG and PNG with the codecs of Windows.
use shell_core::{clips::Picture as Copied, scene::{self, Picture}};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IStream, STATFLAG_NONAME, STREAM_SEEK_SET};
use windows::Win32::System::Com::StructuredStorage::PROPBAG2;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::*;

/// The middle of a picture, as large as fits the shape, resized to `w` x `h`. Premultiplied BGRA.
pub(crate) fn decode(from: &IStream, (w, h): (u32, u32)) -> Result<Vec<u8>> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let (frame, (fw, fh)) = open(&f, from)?;
        let k = (fw as f32 / w as f32).min(fh as f32 / h as f32);
        cut(&f, &frame, (fw, fh), (((w as f32 * k) as u32).clamp(1, fw), ((h as f32 * k) as u32).clamp(1, fh)), (w, h))
    }
}

/// A picture in its own shape, and its size. Its shorter side has at most `most` pixels, and a small picture stays
/// small. One that is higher than wide, or wider than a film, loses its ends.
pub(crate) fn whole(from: &IStream, most: u32) -> Result<((u32, u32), Vec<u8>)> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let (frame, (fw, fh)) = open(&f, from)?;
        let (cw, ch) = shape((fw, fh));
        let k = (most as f32 / ch as f32).min(1.);
        let size = ((cw as f32 * k).round() as u32, (ch as f32 * k).round() as u32);
        Ok((size, cut(&f, &frame, (fw, fh), (cw, ch), size)?))
    }
}
/// The part of a picture that [`whole`] keeps.
fn shape((w, h): (u32, u32)) -> (u32, u32) { let h = h.min(w); (w.min((h as f32 * WIDEST).round() as u32), h) }
/// Slightly more than 16:9, as small pictures of videos are rounded: 150 x 83.
const WIDEST: f32 = 1.85;

unsafe fn open(f: &IWICImagingFactory, from: &IStream) -> Result<(IWICBitmapFrameDecode, (u32, u32))> {
    unsafe {
        let frame = f.CreateDecoderFromStream(from, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        if w == 0 || h == 0 { return Err(E_FAIL.into()) }
        Ok((frame, (w, h)))
    }
}
/// `cw` x `ch` pixels from the middle of a frame, resized to `w` x `h`.
unsafe fn cut(f: &IWICImagingFactory, frame: &IWICBitmapFrameDecode, (fw, fh): (u32, u32), (cw, ch): (u32, u32), (w, h): (u32, u32)) -> Result<Vec<u8>> {
    unsafe {
        let clip = f.CreateBitmapClipper()?;
        clip.Initialize(frame, &WICRect { X: ((fw - cw) / 2) as i32, Y: ((fh - ch) / 2) as i32, Width: cw as i32, Height: ch as i32 })?;
        let scale = f.CreateBitmapScaler()?;
        scale.Initialize(&clip, w, h, WICBitmapInterpolationModeFant)?;
        let out = f.CreateFormatConverter()?;
        out.Initialize(&scale, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom)?;
        let mut px = vec![0; (w * h * 4) as usize];
        out.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
        Ok(px)
    }
}

/// The same from the contents of a file.
pub fn read(file: &[u8], size: (u32, u32)) -> Option<Vec<u8>> { decode(&unsafe { SHCreateMemStream(Some(file)) }?, size).ok() }

/// A theme's wallpaper in light or dark, `w` x `h`. Takes some tenths of a second at full size, and hardly any time as a small picture.
pub fn of_theme(p: &Picture, dark: bool, size: (u32, u32)) -> Option<Vec<u8>> {
    match p {
        Picture::Files { small, whole } => read(if size.0 > 640 { whole } else { small }[dark as usize], size),
        Picture::Drawn { kind, colours } => Some(scene::draw(*kind, colours[dark as usize], dark, size)),
        Picture::Night(light) => Some(scene::night(*light, size)),
    }
}

/// A JPEG file with these pixels, which are blue, green, red and one unused byte.
pub fn jpeg(pixels: &[u8], (w, h): (u32, u32)) -> Result<Vec<u8>> {
    if pixels.len() != (w * h * 4) as usize { return Err(E_FAIL.into()) }
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        encode(&f, &f.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppBGR, w * 4, pixels)?.cast()?, (w, h), Some(0.93))
    }
}
/// A file with this picture: a JPEG of some quality, or a PNG.
unsafe fn encode(f: &IWICImagingFactory, from: &IWICBitmapSource, (w, h): (u32, u32), quality: Option<f32>) -> Result<Vec<u8>> {
    unsafe {
        let out = SHCreateMemStream(None).ok_or(E_FAIL)?;
        let to = f.CreateEncoder(if quality.is_some() { &GUID_ContainerFormatJpeg } else { &GUID_ContainerFormatPng }, std::ptr::null())?;
        to.Initialize(&out, WICBitmapEncoderNoCache)?;
        let (mut frame, mut how) = (None, None);
        to.CreateNewFrame(&mut frame, &mut how)?;
        let frame = frame.ok_or(E_FAIL)?;
        if let (Some(how), Some(quality)) = (&how, quality) {
            let mut name: Vec<u16> = "ImageQuality\0".encode_utf16().collect();
            how.Write(1, &PROPBAG2 { pstrName: PWSTR(name.as_mut_ptr()), ..Default::default() }, &VARIANT::from(quality))?;
        }
        frame.Initialize(how.as_ref())?;
        frame.SetSize(w, h)?;
        let mut format = GUID_WICPixelFormat24bppBGR;
        frame.SetPixelFormat(&mut format)?;
        frame.WriteSource(&WICConvertBitmapSource(&format, from)?, std::ptr::null())?;
        frame.Commit()?;
        to.Commit()?;
        let mut about = Default::default();
        out.Stat(&mut about, STATFLAG_NONAME)?;
        out.Seek(0, STREAM_SEEK_SET, None)?;
        let mut file = vec![0; about.cbSize as usize];
        out.Read(file.as_mut_ptr() as _, file.len() as u32, None).ok()?;
        Ok(file)
    }
}

/// How large the shorter side of the small picture of a copied one is.
const SMALL: u32 = 176;
/// A picture from the clipboard, which is a bitmap file without its first 14 bytes.
pub(crate) fn copied(dib: &[u8]) -> Option<Copied> {
    let n = |at: usize, len: usize| dib.get(at..at + len).map(|b| b.iter().rev().fold(0u32, |n, b| n << 8 | *b as u32));
    let (head, bits, how, colours) = (n(0, 4)?, n(14, 2)?, n(16, 4)?, n(32, 4)?);
    if head < 40 { return None }
    // Masks follow the shortest header, and a palette follows both.
    let masks = match (head, how) { (40, 3) => 12, (40, 6) => 16, _ => 0 };
    let palette = if colours > 0 { colours.min(256) } else if bits <= 8 { 1 << bits } else { 0 };
    let start = 14 + head.checked_add(masks + palette * 4)?;
    let mut file = b"BM".to_vec();
    for v in [14 + dib.len() as u32, 0, start] { file.extend(v.to_le_bytes()) }
    file.extend(dib);
    let from = unsafe { SHCreateMemStream(Some(&file)) }?;
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let (frame, size) = open(&f, &from).ok()?;
        let file = encode(&f, &frame.cast().ok()?, size, None).ok()?;
        let (small, pixels) = whole(&SHCreateMemStream(Some(&file))?, SMALL).ok()?;
        Some(Copied { size, file, small, pixels })
    }
}
/// The other way round: a bitmap as the clipboard has it, from a file.
pub(crate) fn bitmap(file: &[u8]) -> Option<Vec<u8>> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let (frame, (w, h)) = open(&f, &SHCreateMemStream(Some(file))?).ok()?;
        let line = (w as usize * 3).next_multiple_of(4);
        let mut px = vec![0; line * h as usize];
        WICConvertBitmapSource(&GUID_WICPixelFormat24bppBGR, &frame.cast::<IWICBitmapSource>().ok()?).ok()?.CopyPixels(std::ptr::null(), line as u32, &mut px).ok()?;
        let mut out = vec![];
        for v in [40, w, h, 1 | 24 << 16, 0, px.len() as u32, 0, 0, 0, 0] { out.extend(v.to_le_bytes()) }
        // The lowest row comes first.
        for row in px.chunks(line).rev() { out.extend(row) }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    #[test]
    fn a_written_picture_can_be_read_again() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let px: Vec<u8> = (0..64 * 32).flat_map(|i| [i as u8 / 32 * 4, 90, 200, 0]).collect();
        let file = super::jpeg(&px, (64, 32)).unwrap();
        let back = super::read(&file, (64, 32)).expect("a picture");
        assert!(file.starts_with(&[0xFF, 0xD8]) && px.iter().zip(&back).enumerate().all(|(i, (a, b))| i % 4 == 3 || a.abs_diff(*b) < 12));
        assert!(super::jpeg(&px[4..], (64, 32)).is_err());
    }
    #[test]
    fn a_copied_picture_survives_the_way_back() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        // 3 x 2 pixels with 24 bits each, whose rows end on a multiple of four bytes.
        let mut dib = vec![];
        for v in [40u32, 3, 2, 1 | 24 << 16, 0, 24, 0, 0, 0, 0] { dib.extend(v.to_le_bytes()) }
        dib.extend((0..2).flat_map(|r| (0..12u8).map(move |i| if i < 9 { r * 100 + i } else { 0 })));
        let p = super::copied(&dib).expect("a picture");
        assert!(p.size == (3, 2) && p.file.starts_with(b"\x89PNG") && p.pixels.len() == (p.small.0 * p.small.1 * 4) as usize);
        assert_eq!(super::bitmap(&p.file).unwrap(), dib);
        // With masks, as Windows makes them from other formats.
        let mut dib = vec![];
        for v in [40u32, 1, 1, 1 | 32 << 16, 3, 4, 0, 0, 0, 0, 0xFF0000, 0xFF00, 0xFF, 0x00102030] { dib.extend(v.to_le_bytes()) }
        assert_eq!(super::bitmap(&super::copied(&dib).unwrap().file).unwrap()[40..43], [0x30, 0x20, 0x10]);
        for bad in [&[][..], &[0; 40], &dib[..30], &[255; 64]] { assert!(super::copied(bad).is_none()) }
    }
    #[test]
    fn a_cover_keeps_its_shape_and_is_never_enlarged() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let of = |size: (u32, u32)| {
            let file = super::jpeg(&vec![200; (size.0 * size.1 * 4) as usize], size).unwrap();
            let (got, px) = super::whole(&unsafe { super::SHCreateMemStream(Some(&file)) }.unwrap(), 352).unwrap();
            assert_eq!(px.len(), (got.0 * got.1 * 4) as usize);
            got
        };
        assert_eq!([(150, 83), (300, 300), (1280, 720), (1000, 1000)].map(of), [(150, 83), (300, 300), (626, 352), (352, 352)]);
        assert_eq!([(90, 160), (900, 100), (1, 1)].map(of), [(90, 90), (185, 100), (1, 1)]);
    }
    #[test]
    fn takes_the_middle_and_survives_nonsense() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        // A bitmap of 4 x 2 pixels: red, green, green and blue columns.
        let mut f = vec![b'B', b'M'];
        f.extend(86u32.to_le_bytes()); f.extend([0; 4]); f.extend(54u32.to_le_bytes());
        f.extend(40u32.to_le_bytes()); f.extend(4i32.to_le_bytes()); f.extend(2i32.to_le_bytes());
        f.extend(1u16.to_le_bytes()); f.extend(32u16.to_le_bytes()); f.extend([0; 24]);
        for _ in 0..2 { f.extend([0, 0, 255, 0, 0, 255, 0, 0, 0, 255, 0, 0, 255, 0, 0, 0]) }
        let px = super::read(&f, (2, 2)).expect("a plain bitmap");
        assert!(px.as_chunks::<4>().0.iter().all(|p| p[1] == 255 && p[0] == 0 && p[2] == 0), "{px:?}");
        assert!(super::read(b"not a picture", (8, 8)).is_none() && super::read(&f[..60], (8, 8)).is_none_or(|p| p.len() == 256));
    }
}
