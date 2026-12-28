//! How the companion moves. Each movement is a short list of keys that the compositor plays by itself, and each one ends:
//! something that moves for ever makes Windows draw all the time.
use platform::comp::*;
use platform::{Interface, Result, h};
use ui::look::Spring;
use ui::motion::{follow, jump, keys, spring, v3};

/// What a movement changes. `Tall` is how much taller than usual, as a part of its height; it gets thinner by as much, as
/// something soft does. `High` is how far above the ground, in units of the drawing, and `Turn` how far to the right, in degrees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part { Tall, High, Turn }
impl Part { fn name(self) -> &'static str { match self { Self::Tall => "tall", Self::High => "high", Self::Turn => "turn" } } }

/// Each key is when, as a part of the time, what, and how it gets there.
pub type Keys = &'static [(f32, f32, Ease)];
pub use ui::motion::Ease;
use Ease::{Fall, Rise, Soft};
#[derive(Debug)]
pub struct Move { pub time: u32, pub times: i32, pub parts: &'static [(Part, Keys)] }

/// Crouches, jumps, and gives way as it lands.
pub const HOP: Move = Move { time: 640, times: 1, parts: &[
    (Part::Tall, &[(0.16, -0.13, Soft), (0.30, 0.10, Rise), (0.52, 0.0, Soft), (0.72, 0.06, Fall), (0.82, -0.12, Rise), (0.92, 0.035, Soft), (1.0, 0.0, Soft)]),
    (Part::High, &[(0.18, 0.0, Soft), (0.47, 22.0, Rise), (0.75, 0.0, Fall), (1.0, 0.0, Soft)]),
] };
/// Two higher ones, for something that is done.
pub const CHEER: Move = Move { time: 720, times: 2, parts: &[
    (Part::Tall, &[(0.0, 0.0, Soft), (0.14, -0.16, Soft), (0.28, 0.13, Rise), (0.50, 0.0, Soft), (0.72, 0.08, Fall), (0.82, -0.15, Rise), (0.92, 0.04, Soft), (1.0, 0.0, Soft)]),
    (Part::High, &[(0.0, 0.0, Soft), (0.16, 0.0, Soft), (0.47, 34.0, Rise), (0.76, 0.0, Fall), (1.0, 0.0, Soft)]),
    (Part::Turn, &[(0.0, 0.0, Soft), (0.16, 0.0, Soft), (0.38, -6.0, Soft), (0.62, 6.0, Soft), (0.8, 0.0, Soft), (1.0, 0.0, Soft)]),
] };
/// Something happened under its feet: it was put down, or the dock came or went.
pub const LAND: Move = Move { time: 460, times: 1, parts: &[
    (Part::Tall, &[(0.22, -0.13, Rise), (0.52, 0.06, Soft), (0.76, -0.02, Soft), (1.0, 0.0, Soft)]),
    (Part::High, &[(0.18, 0.0, Fall), (1.0, 0.0, Soft)]),
] };
/// A key, on one side and then on the other.
pub const TAPS: [Move; 2] = [
    Move { time: 210, times: 1, parts: &[(Part::Tall, &[(0.35, -0.04, Rise), (1.0, 0.0, Soft)]), (Part::Turn, &[(0.35, -2.4, Rise), (1.0, 0.0, Soft)])] },
    Move { time: 210, times: 1, parts: &[(Part::Tall, &[(0.35, -0.04, Rise), (1.0, 0.0, Soft)]), (Part::Turn, &[(0.35, 2.4, Rise), (1.0, 0.0, Soft)])] },
];
/// A few bars of a song.
pub const SWAY: Move = Move { time: 1240, times: 4, parts: &[
    (Part::Turn, &[(0.0, 0.0, Soft), (0.25, -4.5, Soft), (0.75, 4.5, Soft), (1.0, 0.0, Soft)]),
    (Part::Tall, &[(0.0, 0.0, Soft), (0.125, -0.03, Soft), (0.25, 0.02, Soft), (0.5, -0.03, Soft), (0.75, 0.02, Soft), (0.875, -0.02, Soft), (1.0, 0.0, Soft)]),
] };
/// It sinks down and takes three breaths.
pub const DOZE: Move = Move { time: 10_400, times: 1, parts: &[(Part::Tall, &[(0.1, -0.055, Soft), (0.25, 0.015, Soft), (0.4, -0.045, Soft), (0.55, 0.01, Soft), (0.7, -0.045, Soft), (0.84, 0.0, Soft), (1.0, -0.045, Soft)])] };
/// It stretches.
pub const WAKE: Move = Move { time: 900, times: 1, parts: &[(Part::Tall, &[(0.2, -0.09, Soft), (0.5, 0.13, Soft), (0.72, 0.09, Soft), (0.88, -0.03, Soft), (1.0, 0.0, Soft)]), (Part::High, &[(1.0, 0.0, Soft)])] };
/// Its strength leaves it.
pub const SAG: Move = Move { time: 900, times: 1, parts: &[(Part::Tall, &[(0.6, -0.08, Soft), (1.0, -0.055, Soft)]), (Part::High, &[(0.3, 0.0, Fall), (1.0, 0.0, Soft)])] };
/// It comes up from below.
pub const COME: Move = Move { time: 620, times: 1, parts: &[(Part::Tall, &[(0.0, -0.6, Soft), (0.45, 0.12, Rise), (0.7, -0.05, Soft), (1.0, 0.0, Soft)])] };
/// The arm, around the shoulder, in degrees.
pub const WAVE: (u32, i32, Keys) = (520, 4, &[(0.3, -13.0, Soft), (0.8, 13.0, Soft), (1.0, 0.0, Soft)]);
pub const WAVE_LEFT: (u32, i32, Keys) = (520, 4, &[(0.3, 13.0, Soft), (0.8, -13.0, Soft), (1.0, 0.0, Soft)]);
/// The eyes shut and open. How far open they are.
pub const BLINK: (u32, i32, Keys) = (190, 1, &[(0.4, 0.06, Fall), (0.55, 0.06, Soft), (1.0, 1.0, Rise)]);
/// They open again after they were drawn differently.
pub const OPEN: (u32, i32, Keys) = (170, 1, &[(0.0, 0.1, Soft), (1.0, 1.0, Rise)]);

/// One thing on the screen with numbers that move it.
pub struct Moved { g: Compositor, p: CompositionPropertySet }
impl Moved {
    /// For the figure itself, around its feet.
    pub fn figure(g: &Compositor, v: &Visual, shadow: &Visual) -> Result<Self> {
        let p = v.Properties()?;
        for n in ["tall", "high", "turn", "lean", "k"] { p.InsertScalar(&n.into(), 0.)? }
        let with: &[(&str, &CompositionObject)] = &[("p", &p.cast()?)];
        follow(g, v, "Scale", "Vector3(1 - p.tall * 0.7, 1 + p.tall, 1)", with, &[])?;
        follow(g, v, "Offset", "Vector3(0, -p.high * p.k, 0)", with, &[])?;
        follow(g, v, "RotationAngleInDegrees", "p.turn + p.lean", with, &[])?;
        // The shadow stays on the ground, and gets smaller and fainter the higher it is.
        follow(g, shadow, "Scale", "Vector3((1 - p.tall * 0.7) * (1 - p.high * 0.011), 1, 1)", with, &[])?;
        follow(g, shadow, "Opacity", "1 - p.high * 0.016", with, &[])?;
        Ok(Self { g: g.clone(), p })
    }
    /// For the eyes, which get as narrow as `open` says.
    pub fn eyes(g: &Compositor, v: &Visual) -> Result<Self> {
        let p = v.Properties()?;
        p.InsertScalar(h!("open"), 1.)?;
        follow(g, v, "Scale", "Vector3(1, p.open, 1)", &[("p", &p.cast()?)], &[])?;
        Ok(Self { g: g.clone(), p })
    }
    /// For the arm.
    pub fn arm(g: &Compositor, v: &Visual) -> Result<Self> {
        let p = v.Properties()?;
        p.InsertScalar(h!("wave"), 0.)?;
        follow(g, v, "RotationAngleInDegrees", "p.wave", &[("p", &p.cast()?)], &[])?;
        Ok(Self { g: g.clone(), p })
    }
    /// How many pixels a unit of the drawing has.
    pub fn unit(&self, k: f32) -> Result<()> { self.p.InsertScalar(h!("k"), k) }
    /// Starts from wherever it is now, so that one movement flows into the next.
    pub fn play(&self, m: &Move) -> Result<()> {
        for part in [Part::Tall, Part::High, Part::Turn] {
            match m.parts.iter().find(|p| p.0 == part) {
                Some((_, k)) => keys(&self.g, &self.p, part.name(), k, m.time, m.times)?,
                // What this one doesn't use comes to rest.
                None => keys(&self.g, &self.p, part.name(), &[(1.0, 0.0, Soft)], 160, 1)?,
            }
        }
        Ok(())
    }
    pub fn run(&self, name: &str, (time, times, k): (u32, i32, Keys)) -> Result<()> { keys(&self.g, &self.p, name, k, time, times) }
    /// Towards what it looks at. Quick to begin, as this comes again before it has ended.
    pub fn lean(&self, to: f32) -> Result<()> { keys(&self.g, &self.p, "lean", &[(1., to, Rise)], 300, 1) }
    /// Held down by the pointer, or let go.
    pub fn squeeze(&self, on: bool, s: Spring) -> Result<()> { spring(&self.g, &self.p, "tall", if on { -0.1 } else { 0. }, s, true) }
    /// Off the ground while it is carried.
    pub fn lift(&self, on: bool) -> Result<()> { spring(&self.g, &self.p, "high", if on { 9. } else { 0. }, Spring { period: 50, damping: 0.7 }, true) }
    /// Swings back a little against the way it is carried, and hangs straight again when that stops.
    pub fn swing(&self, by: f32) -> Result<()> {
        keys(&self.g, &self.p, "turn", &[(0.25, by, Rise), (0.6, -by * 0.3, Soft), (1., 0., Soft)], 560, 1)
    }
    /// All at rest at once.
    pub fn still(&self, names: &[(&str, f32)]) -> Result<()> { for (n, to) in names { jump(&self.g, &self.p, n, *to)? } Ok(()) }
}

/// Flies out from the middle and is gone after `time`.
pub fn burst(g: &Compositor, v: &Visual, (x, y): (f32, f32), time: u32) -> Result<()> {
    v.SetCenterPoint(v3(x, y))?;
    let a = g.CreateScalarKeyFrameAnimation()?;
    for (at, to) in [(0., 0.), (0.04, 1.), (0.7, 1.), (1., 0.)] { a.InsertKeyFrame(at, to)? }
    a.SetDuration(ui::motion::ms(time))?;
    v.StartAnimation(h!("Opacity"), &a)?;
    ui::motion::settle(g, v, 0.25, Spring { period: 85, damping: 0.6 })
}
/// What it holds or what is around it comes up, from a little smaller, around the point `(x, y)`.
pub fn pop(g: &Compositor, v: &Visual, (x, y): (f32, f32), from: f32, s: Spring) -> Result<()> {
    v.SetCenterPoint(v3(x, y))?;
    v.SetOpacity(0.)?;
    ui::motion::fade(g, v, 1., 170)?;
    ui::motion::settle(g, v, from, s)
}

#[cfg(test)]
pub const ALL: [(&str, &Move); 10] = [("hop", &HOP), ("cheer", &CHEER), ("land", &LAND), ("tap left", &TAPS[0]), ("tap right", &TAPS[1]), ("sway", &SWAY), ("doze", &DOZE), ("wake", &WAKE), ("sag", &SAG), ("come", &COME)];
