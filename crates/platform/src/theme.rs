use windows::UI::ViewManagement::{UIColorType, UISettings};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::{Accessibility::*, WindowsAndMessaging::*};

pub type Rgb = [u8; 3];

/// What the user chose in Windows.
#[derive(Clone, Debug, PartialEq)]
pub struct System {
    pub dark: bool,
    pub accent: Rgb,
    pub transparency: bool,
    pub animations: bool,
    pub energy_saver: bool,
    /// Window, text, highlight and highlighted-text colours, when high contrast is on.
    pub contrast: Option<[Rgb; 4]>,
    /// The main colour of the wallpaper. Takes time to find, so [`read`] leaves it out.
    pub wall: Option<Rgb>,
}

pub fn read() -> System {
    let mut power = SYSTEM_POWER_STATUS::default();
    let mut hc = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    unsafe {
        let _ = GetSystemPowerStatus(&mut power);
        let _ = SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cbSize, Some(&mut hc as *mut _ as _), Default::default());
    }
    let sys = |i| { let c = unsafe { GetSysColor(i) }; [c as u8, (c >> 8) as u8, (c >> 16) as u8] };
    let s = UISettings::new();
    let color = |k| s.as_ref().ok().and_then(|s| s.GetColorValue(k).ok()).map(|c| [c.R, c.G, c.B]);
    System {
        dark: color(UIColorType::Background).is_some_and(|c| c[0] < 128),
        accent: color(UIColorType::Accent).unwrap_or([0, 120, 212]),
        transparency: s.as_ref().is_ok_and(|s| s.AdvancedEffectsEnabled().unwrap_or(true)),
        animations: s.as_ref().is_ok_and(|s| s.AnimationsEnabled().unwrap_or(true)),
        energy_saver: power.SystemStatusFlag == 1,
        contrast: hc.dwFlags.contains(HCF_HIGHCONTRASTON).then(|| [sys(COLOR_WINDOW), sys(COLOR_WINDOWTEXT), sys(COLOR_HIGHLIGHT), sys(COLOR_HIGHLIGHTTEXT)]),
        wall: None,
    }
}
