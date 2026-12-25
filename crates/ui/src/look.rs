//! What a theme decides. Only values, never code, so another theme can't slow drawing down.
use platform::gfx::Rgba;
use platform::theme::Rgb;

/// How the desktop shows through a panel: `base + keep * backdrop`, with the backdrop's colours made stronger first.
/// A high `base` keeps light panels light over a dark window. A low `keep` keeps text readable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mix { pub base: [f32; 3], pub keep: f32, pub strength: f32 }

/// The colours for light or dark mode.
#[derive(Clone, Debug, PartialEq)]
pub struct Shade {
    pub accent: Rgb,
    pub mix: Mix,
    /// Panels when transparency is off, and our own windows.
    pub solid: Rgb,
    /// A group of controls on `solid`.
    pub card: Rgba,
    pub text: Rgb,
    pub text2: Rgb,
    /// Under the pointer, behind a button, and while pressed.
    pub fill: Rgba,
    pub press: Rgba,
    /// Lines between things.
    pub line: Rgba,
    /// A panel's border, and the brighter part of it along the top.
    pub edge: Rgba,
    pub shine: Rgba,
    pub shadow: Rgba,
    /// How much accent colour a selected row has.
    pub pick: f32,
    /// The tile behind app icons, from top to bottom.
    pub tile: [Rgb; 2],
}

/// Pixels at 100% scaling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radius { pub small: f32, pub medium: f32, pub large: f32 }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size { pub small: f32, pub body: f32, pub list: f32, pub input: f32, pub title: f32 }

/// Milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Time {
    /// A label or highlight appearing.
    pub quick: u32,
    pub close: u32,
    pub open: u32,
    /// Something changing its place or size.
    pub travel: u32,
    /// The period of the dock's springs.
    pub spring: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub name: &'static str,
    pub light: Shade,
    pub dark: Shade,
    pub radius: Radius,
    pub size: Size,
    pub time: Time,
    /// The wallpaper for light and dark, and small ones for previews. JPEG files.
    pub wall: [&'static [u8]; 2],
    pub small_wall: [&'static [u8]; 2],
    /// Width and height of the mark under the app in front, and the width under the other running ones.
    pub mark: [f32; 3],
}

const WHITE: f32 = 1.;
const INK: [f32; 3] = [0.078, 0.102, 0.141];
const fn ink(a: f32) -> Rgba { [INK[0], INK[1], INK[2], a] }
const fn white(a: f32) -> Rgba { [WHITE, WHITE, WHITE, a] }

/// Calm water. The theme of version 1.0.
pub const TIDE: Look = Look {
    name: "Tide",
    light: Shade {
        accent: [11, 122, 117],
        mix: Mix { base: [0.80, 0.805, 0.81], keep: 0.19, strength: 2.6 },
        solid: [244, 245, 247], card: white(1.),
        text: [21, 24, 29], text2: [71, 78, 91],
        fill: ink(0.065), press: ink(0.13), line: ink(0.11),
        edge: white(0.45), shine: white(0.95), shadow: [0.07, 0.13, 0.19, 0.30],
        pick: 0.16, tile: [[255, 255, 255], [238, 241, 244]],
    },
    dark: Shade {
        accent: [99, 212, 200],
        mix: Mix { base: [0.085, 0.098, 0.118], keep: 0.15, strength: 2.4 },
        solid: [28, 31, 36], card: white(0.045),
        text: [244, 245, 247], text2: [188, 193, 203],
        fill: white(0.085), press: white(0.17), line: white(0.10),
        edge: white(0.10), shine: white(0.24), shadow: [0., 0., 0., 0.50],
        pick: 0.24, tile: [[58, 63, 71], [40, 44, 51]],
    },
    radius: Radius { small: 8., medium: 13., large: 22. },
    size: Size { small: 12., body: 13., list: 14., input: 20., title: 22. },
    time: Time { quick: 80, close: 110, open: 180, travel: 200, spring: 50 },
    wall: [include_bytes!("wall/tide-light.jpg"), include_bytes!("wall/tide-dark.jpg")],
    small_wall: [include_bytes!("wall/tide-light-small.jpg"), include_bytes!("wall/tide-dark-small.jpg")],
    mark: [18., 3.5, 5.],
};
