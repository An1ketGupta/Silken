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

/// Fades in while growing from 97% away from the point `(x, y)`, as every panel does.
pub fn appear(c: &Compositor, v: &Visual, (x, y): (f32, f32), animate: bool) -> Result<()> {
    if !animate { v.SetScale(Vector3 { X: 1., Y: 1., Z: 1. })?; return v.SetOpacity(1.) }
    v.SetCenterPoint(v3(x, y))?;
    v.SetOpacity(0.)?;
    fade(c, v, 1., 160)?;
    let a = c.CreateVector3KeyFrameAnimation()?;
    a.InsertKeyFrame(0., Vector3 { X: 0.97, Y: 0.97, Z: 1. })?;
    a.InsertKeyFrameWithEasingFunction(1., Vector3 { X: 1., Y: 1., Z: 1. }, &c.CreateCubicBezierEasingFunction(v2(0.2, 0.8), v2(0.3, 1.))?)?;
    a.SetDuration(ms(160))?;
    v.StartAnimation(&HSTRING::from("Scale"), &a)
}

/// A text cursor's blink. Calling it again starts from the visible half.
pub fn blink(c: &Compositor, v: &Visual, on: bool) -> Result<()> {
    let name = HSTRING::from("Opacity");
    v.StopAnimation(&name)?;
    v.SetOpacity(1.)?;
    if !on { return Ok(()) }
    let a = c.CreateScalarKeyFrameAnimation()?;
    let step = c.CreateStepEasingFunction()?;
    for (at, to) in [(0., 1.), (0.5, 0.), (1., 1.)] { a.InsertKeyFrameWithEasingFunction(at, to, &step)? }
    a.SetDuration(ms(1060))?;
    a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
    v.StartAnimation(&name, &a)
}

pub fn slide(c: &Compositor, v: &Visual, to: Vector3, time: u32, animate: bool) -> Result<()> {
    if !animate { v.StopAnimation(&HSTRING::from("Offset"))?; return v.SetOffset(to) }
    let a = c.CreateVector3KeyFrameAnimation()?;
    a.InsertKeyFrameWithEasingFunction(1., to, &c.CreateCubicBezierEasingFunction(v2(0.2, 0.8), v2(0.3, 1.))?)?;
    a.SetDuration(ms(time))?;
    v.StartAnimation(&HSTRING::from("Offset"), &a)
}
