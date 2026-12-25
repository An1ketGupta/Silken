//! Reading pictures such as JPEG and PNG with the decoders of Windows.
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IStream};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::*;

/// The middle of a picture, as large as fits the shape, resized to `w` x `h`. Premultiplied BGRA.
pub(crate) fn decode(from: &IStream, (w, h): (u32, u32)) -> Result<Vec<u8>> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let frame = f.CreateDecoderFromStream(from, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut fw, mut fh) = (0, 0);
        frame.GetSize(&mut fw, &mut fh)?;
        let k = (fw as f32 / w as f32).min(fh as f32 / h as f32);
        let (cw, ch) = (((w as f32 * k) as u32).clamp(1, fw.max(1)), ((h as f32 * k) as u32).clamp(1, fh.max(1)));
        let clip = f.CreateBitmapClipper()?;
        clip.Initialize(&frame, &WICRect { X: ((fw - cw) / 2) as i32, Y: ((fh - ch) / 2) as i32, Width: cw as i32, Height: ch as i32 })?;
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

#[cfg(test)]
mod tests {
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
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
