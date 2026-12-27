//! Dock geometry along its main axis, in physical pixels.
//!
//! The pointer position maps to itself under magnification, so whichever icon is
//! under the pointer in the *rest* layout is also under it while magnified.
//! Hit testing therefore only ever needs the rest layout.
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub icon: f32,
    pub gap: f32,
    pub pad: f32,
    pub separator: f32,
    /// Extra size at full magnification: 0.5 means 1.5x.
    pub amp: f32,
    /// Distance at which magnification fades to nothing.
    pub radius: f32,
}

impl Metrics {
    pub fn new(icon: f32, amp: f32, scale: f32) -> Self {
        Self { icon: icon * scale, gap: 6. * scale, pad: 8. * scale, separator: 7. * scale, amp, radius: 2.5 * (icon + 6.) * scale }
    }
    pub fn thickness(&self) -> f32 { self.icon + 2. * self.pad + 2. }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot { Icon, Separator }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rest { pub centers: Vec<f32>, pub length: f32 }

pub fn rest(slots: &[Slot], m: &Metrics) -> Rest {
    let mut at = m.pad;
    let mut centers = Vec::with_capacity(slots.len());
    for (i, s) in slots.iter().enumerate() {
        if i > 0 { at += m.gap }
        let w = match s { Slot::Icon => m.icon, Slot::Separator => m.separator };
        centers.push(at + w / 2.);
        at += w;
    }
    Rest { centers, length: at + m.pad }
}

/// Icon size that lets every slot fit in `available`, never below `min`.
pub fn fit_icon(slots: &[Slot], wanted: f32, min: f32, amp: f32, scale: f32, available: f32) -> f32 {
    let mut icon = wanted;
    while icon > min && rest(slots, &Metrics::new(icon, amp, scale)).length > available { icon -= 1. }
    icon.max(min)
}

/// Scale and displacement for a point `d` pixels from the pointer.
pub fn magnify(d: f32, m: &Metrics) -> (f32, f32) {
    let c = d.clamp(-m.radius, m.radius);
    let t = PI * c / m.radius;
    (1. + m.amp / 2. * (1. + t.cos()), m.amp / 2. * (c + m.radius / PI * t.sin()))
}

/// Which slot contains `at`. Gaps belong to the nearest icon, separators to nobody.
pub fn hit(slots: &[Slot], r: &Rest, m: &Metrics, at: f32) -> Option<usize> {
    (0..slots.len()).find(|&i| {
        let half = match slots[i] { Slot::Icon => (m.icon + m.gap) / 2., Slot::Separator => return false };
        (at - r.centers[i]).abs() <= half
    })
}

/// Where a dragged icon at `at` should land among icons with these centers.
pub fn insertion(centers: &[f32], at: f32) -> usize { centers.iter().filter(|c| **c < at).count() }

/// The largest box of the same shape as `size` that fits in `[x, y, w, h]`, centred. Never enlarges.
pub fn contain(size: (f32, f32), [x, y, w, h]: [f32; 4]) -> [f32; 4] {
    let k = (w / size.0).min(h / size.1).min(1.);
    let (a, b) = (size.0 * k, size.1 * k);
    [x + (w - a) / 2., y + (h - b) / 2., a, b]
}

/// How much of a hidden taskbar can stay on the screen: a line of a few pixels.
const LINE: i32 = 4;

/// Whether to ask Windows once more for its hidden taskbar, a moment after the user wanted to see it. Rarely, it gets the
/// keyboard but doesn't slide in. `shown` is how much of it is on the screen at the bottom, if it is there, and `asked` how often we have asked.
pub fn ask_again(in_front: bool, shown: Option<i32>, asked: u32) -> bool { in_front && asked < 2 && shown.is_some_and(|n| n <= LINE) }

/// How far a dock at the bottom goes up for a hidden taskbar that slides in: all the way as soon as it starts to come,
/// and back as soon as it starts to go. `seen` and `now` say how much of the taskbar was and is on the screen, `up` is
/// where the dock is.
pub fn lift(seen: i32, now: i32, height: i32, up: i32) -> i32 {
    if now <= LINE { 0 } else if now >= height || now > seen { height } else if now < seen { 0 } else { up }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Slot::*;
    fn m() -> Metrics { Metrics::new(48., 0.5, 1.25) }

    #[test]
    fn a_taskbar_that_did_not_come_is_asked_for_once_more() {
        assert!(ask_again(true, Some(2), 1));
        assert!(!ask_again(true, Some(2), 2), "it would go on for ever");
        assert!(!ask_again(true, Some(60), 1), "it is there");
        assert!(!ask_again(true, Some(20), 1), "it is on its way");
        assert!(!ask_again(false, Some(2), 1), "the user went elsewhere");
        assert!(!ask_again(true, None, 1), "it is at another edge, where it can't hide");
    }

    #[test]
    fn dock_goes_up_once_and_back_once() {
        // As Windows moves it, 60 pixels high.
        let go = |steps: &[i32], mut seen: i32, mut up: i32| steps.iter().map(|now| { up = lift(seen, *now, 60, up); seen = *now; up }).collect::<Vec<_>>();
        assert_eq!(go(&[2, 10, 20, 29, 42, 51, 60, 60], 2, 0), [0, 60, 60, 60, 60, 60, 60, 60]);
        assert_eq!(go(&[60, 51, 30, 30, 9, 2], 60, 60), [60, 0, 0, 0, 0, 0]);
        // It turns round halfway, or was already there when we started.
        assert_eq!(go(&[20, 40, 30, 35, 60], 2, 0), [60, 60, 0, 60, 60]);
        assert_eq!(go(&[60], 0, 0), [60]);
    }
    #[test]
    fn rest_layout_is_even_and_symmetric() {
        let r = rest(&[Icon, Icon, Separator, Icon], &m());
        assert_eq!(r.centers[1] - r.centers[0], (48. + 6.) * 1.25);
        assert!((r.centers[0] - (r.length - r.centers[3])).abs() < 0.01);
    }
    #[test]
    fn pointer_is_a_fixed_point_and_order_is_kept() {
        let m = m();
        assert_eq!(magnify(0., &m), (1.5, 0.));
        let mut last = f32::MIN;
        for i in -400..400 {
            let x = i as f32 + magnify(i as f32, &m).1;
            assert!(x > last, "points must never cross");
            last = x;
        }
    }
    #[test]
    fn far_icons_keep_their_size() {
        let m = m();
        assert!((magnify(m.radius * 2., &m).0 - 1.).abs() < 1e-5);
        assert!((magnify(m.radius, &m).1 - m.amp * m.radius / 2.).abs() < 1e-3);
    }
    #[test]
    fn magnified_neighbours_do_not_overlap() {
        let m = m();
        let r = rest(&[Icon; 9], &m);
        for p in 0..r.length as i32 {
            let e: Vec<_> = r.centers.iter().map(|c| { let (s, d) = magnify(c - p as f32, &m); (c + d, s * m.icon / 2.) }).collect();
            for w in e.windows(2) { assert!(w[0].0 + w[0].1 <= w[1].0 - w[1].1 + 1., "overlap at {p}"); }
        }
    }
    #[test]
    fn hits_icons_not_separators() {
        let (m, s) = (m(), [Icon, Separator, Icon]);
        let r = rest(&s, &m);
        assert_eq!(hit(&s, &r, &m, r.centers[0]), Some(0));
        assert_eq!(hit(&s, &r, &m, r.centers[1]), None);
        assert_eq!(hit(&s, &r, &m, r.centers[2]), Some(2));
        assert_eq!(hit(&s, &r, &m, -20.), None);
    }
    #[test]
    fn shrinks_to_fit_but_not_below_minimum() {
        assert_eq!(fit_icon(&[Icon; 5], 48., 32., 0.5, 1., 1000.), 48.);
        let s = fit_icon(&[Icon; 20], 48., 32., 0.5, 1., 1000.);
        assert!((32. ..48.).contains(&s));
        assert_eq!(fit_icon(&[Icon; 90], 48., 32., 0.5, 1., 1000.), 32.);
    }
    #[test]
    fn insertion_points() {
        let c = [10., 20., 30.];
        assert_eq!((insertion(&c, 0.), insertion(&c, 15.), insertion(&c, 99.)), (0, 1, 3));
    }
    #[test]
    fn previews_keep_their_shape() {
        assert_eq!(contain((1600., 800.), [10., 0., 200., 200.]), [10., 50., 200., 100.]);
        assert_eq!(contain((100., 50.), [0., 0., 200., 200.]), [50., 75., 100., 50.]);
    }
}
