//! Animations run in the Windows compositor, so they cost our process nothing.
use platform::comp::*;
use platform::{HSTRING, Interface, Result, Vector2, Vector3};
use platform::foundation::{IReference, PropertyValue, TimeSpan};

pub fn ms(n: u32) -> TimeSpan { TimeSpan { Duration: n as i64 * 10_000 } }
pub fn v2(x: f32, y: f32) -> Vector2 { Vector2 { X: x, Y: y } }
pub fn v3(x: f32, y: f32) -> Vector3 { Vector3 { X: x, Y: y, Z: 0. } }

/// Keeps `target` equal to a formula of other animated values.
pub fn follow(c: &Compositor, on: &impl Interface, target: &str, formula: &str, objects: &[(&str, &CompositionObject)], numbers: &[(&str, f32)]) -> Result<()> {
    let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(formula))?;
    for (n, o) in objects { e.SetReferenceParameter(&HSTRING::from(*n), *o)? }
    for (n, v) in numbers { e.SetScalarParameter(&HSTRING::from(*n), *v)? }
    on.cast::<CompositionObject>()?.StartAnimation(&HSTRING::from(target), &e)
}

/// Moves a number to `to` with a soft spring, or at once when animations are off.
pub fn spring(c: &Compositor, p: &CompositionPropertySet, name: &str, to: f32, period: u32, animate: bool) -> Result<()> {
    let n = HSTRING::from(name);
    if !animate { p.StopAnimation(&n)?; return p.InsertScalar(&n, to) }
    let a = c.CreateSpringScalarAnimation()?;
    a.SetFinalValue(&PropertyValue::CreateSingle(to)?.cast::<IReference<f32>>()?)?;
    a.SetDampingRatio(0.9)?;
    a.SetPeriod(ms(period))?;
    p.StartAnimation(&n, &a)
}

pub fn fade(c: &Compositor, v: &Visual, to: f32, time: u32) -> Result<()> {
    let a = c.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(1., to)?;
    a.SetDuration(ms(time))?;
    v.StartAnimation(&HSTRING::from("Opacity"), &a)
}

pub fn slide(c: &Compositor, v: &Visual, to: Vector3, time: u32, animate: bool) -> Result<()> {
    if !animate { v.StopAnimation(&HSTRING::from("Offset"))?; return v.SetOffset(to) }
    let a = c.CreateVector3KeyFrameAnimation()?;
    a.InsertKeyFrameWithEasingFunction(1., to, &c.CreateCubicBezierEasingFunction(v2(0.2, 0.8), v2(0.3, 1.))?)?;
    a.SetDuration(ms(time))?;
    v.StartAnimation(&HSTRING::from("Offset"), &a)
}

/// Grows a panel from 97% to full size, away from `corner`.
pub fn grow(c: &Compositor, v: &Visual, corner: Vector3, time: u32) -> Result<()> {
    v.SetCenterPoint(corner)?;
    let a = c.CreateVector3KeyFrameAnimation()?;
    let size = |n| Vector3 { X: n, Y: n, Z: 1. };
    a.InsertKeyFrame(0., size(0.97))?;
    a.InsertKeyFrameWithEasingFunction(1., size(1.), &c.CreateCubicBezierEasingFunction(v2(0.2, 0.8), v2(0.3, 1.))?)?;
    a.SetDuration(ms(time))?;
    v.StartAnimation(&HSTRING::from("Scale"), &a)
}
