//! How the ambient screen looks. Sizes are those of a screen of 1920 by 1080, and everything grows with it.
use platform::Result;
use platform::gfx::{Align, Canvas, Font, Gfx, Rgba};
use platform::status::{Battery, Media};
use platform::system::written;
use shell_core::calendar::Day;
use shell_core::companion::Glance;
use shell_core::settings::{Ambient, Layout};
use shell_core::task::{DAYS, When, span};
use ui::{Theme, paint::{cover, faint, outline}};

/// Everything there is to say at this moment. What the user doesn't want to see is left out already.
#[derive(Clone, Debug, Default)]
pub struct View {
    pub clock: String, pub today: Day, pub week: (u32, [String; 7]),
    pub battery: Option<Battery>, /** Minutes. */ pub lasts: Option<u32>, /** Headphones and the like, with how full they are. */ pub devices: Vec<(String, u8)>,
    pub media: Option<Media>, /** Milliseconds since 1970. */ pub now: i64, pub glance: Glance, pub calendar: bool,
}
impl View {
    /// Leaves out what the user doesn't want to see.
    pub fn only(mut self, set: &Ambient) -> Self {
        if !set.battery { (self.battery, self.lasts, self.devices) = (None, None, vec![]) }
        if !set.music { self.media = None }
        if !set.tasks { self.glance.tasks.clear(); self.glance.days.clear() }
        if !set.timer { self.glance.timer = None }
        if !set.agents { (self.glance.waits, self.glance.works) = (None, None) }
        self.calendar = set.calendar;
        self
    }
}

fn left(minutes: u32) -> String { match (minutes / 60, minutes % 60) { (0, m) => format!("{m} min left"), (h, 0) => format!("{h} h left"), (h, m) => format!("{h} h {m} min left") } }
fn due(w: When) -> String {
    match w { When::Late(1) => "yesterday".into(), When::Late(n) => format!("{n} days late"), When::Today => "today".into(), When::Tomorrow => "tomorrow".into(), When::Soon(n) => DAYS[n as usize].into(), When::Later(d) => written(d, "d MMM") }
}

/// A sign, what is beside it, and whether it is about something that waits for the user.
type Bit = (&'static str, String, bool);
/// What the line says, from left to right.
fn bits(v: &View, short: bool) -> Vec<Bit> {
    let mut all: Vec<Bit> = vec![];
    if let Some(b) = v.battery {
        let more = match (b.plugged_in, v.lasts) { (true, _) if b.percent < 100 => ", charging".into(), (false, Some(m)) if !short => format!(", {}", left(m)), _ => String::new() };
        all.push((if b.plugged_in { "\u{E83E}" } else { "\u{E83F}" }, format!("{}%{more}", b.percent), false));
    }
    if let Some(m) = &v.media { all.push(("\u{E8D6}", if m.artist.is_empty() || short { m.title.clone() } else { format!("{} \u{B7} {}", m.title, m.artist) }, false)) }
    if let Some((t, when)) = v.glance.tasks.first() { all.push(("\u{E73E}", when.map_or(t.title.clone(), |w| format!("{}, {}", t.title, due(w))), false)) }
    if let Some(t) = &v.glance.timer { all.push(("\u{E916}", format!("{}, {}{}", t.name, t.text, if t.runs { "" } else { ", paused" }), false)) }
    if let Some(w) = &v.glance.waits { all.push(("\u{E756}", format!("{} waits for you", w.agent.name()), true)) } else if let Some(a) = v.glance.works { all.push(("\u{E756}", format!("{} is working", a.name()), false)) }
    all
}

/// Draws the line with its middle at the height `y`, from `x` or around the middle of the screen. What has no room is left out.
#[allow(clippy::too_many_arguments)]
fn line(c: &Canvas, g: &Gfx, t: &Theme, all: &[Bit], [x, y, wide]: [f32; 3], middle: bool, px: f32, ink: Rgba, sign: Rgba, back: Option<Rgba>) -> Result<()> {
    let (gap, icon) = (px * 1.75, px * 1.5);
    let mut widths: Vec<f32> = all.iter().map(|b| (g.text_width(&b.1, Font::Text, px) + 2.).min(px * 17.)).collect();
    while widths.iter().map(|w| w + icon + gap).sum::<f32>() - gap > wide && widths.len() > 1 {
        // Something that waits for the user stays.
        widths.pop();
    }
    let keep = widths.len();
    let mut shown: Vec<(&Bit, f32)> = all.iter().zip(widths).collect();
    if let Some(b) = all[keep..].iter().find(|b| b.2) && let Some(last) = shown.last_mut() { *last = (b, (g.text_width(&b.1, Font::Text, px) + 2.).min(px * 17.)) }
    let whole = shown.iter().map(|b| b.1 + icon + gap).sum::<f32>() - gap;
    // Anything can be behind it there.
    if let Some(c2) = back { let by = px * 0.8; c.fill([x, y - px * 1.05, whole + 2. * by, px * 2.1], px * 1.05, c2)? }
    let x = if back.is_some() { x + px * 0.8 } else { x };
    let mut at = if middle { x + (wide - whole) / 2. } else { x };
    for ((s, text, waits), w) in shown {
        let high = px * 2.;
        c.text(s, Font::Icon, px, [at, y - high / 2., icon, high], Align::Left, if *waits { t.alert } else { sign })?;
        c.text(text, Font::Text, px, [at + icon, y - high / 2., w, high], Align::Left, if *waits { t.alert } else { ink })?;
        at += w + icon + gap;
    }
    Ok(())
}

/// How large a unit is on a screen of this size.
pub fn unit((w, h): (f32, f32)) -> f32 { (w / 1920.).min(h / 1080.) }

/// The wallpaper gets darker where text lies on it: from the top to the bottom.
pub fn shade(how: Layout) -> [f32; 4] { match how { Layout::Scene => [0.0, 0.08, 0.34, 0.68], Layout::Board => [0.30; 4], Layout::Night => [0.; 4] } }

pub fn draw(c: &Canvas, g: &Gfx, t: &Theme, how: Layout, size: (f32, f32), v: &View) -> Result<()> {
    match how { Layout::Scene => scene(c, g, t, size, v), Layout::Board => board(c, g, t, size, v), Layout::Night => night(c, g, t, size, v) }
}

fn ink(t: &Theme) -> Rgba { if t.contrast { t.text } else { [1.; 4] } }

fn scene(c: &Canvas, g: &Gfx, t: &Theme, (w, h): (f32, f32), v: &View) -> Result<()> {
    let (k, white) = (unit((w, h)), ink(t));
    // Digits have some room at their side, which shows at this size.
    c.text(&v.clock, Font::Thin, 268. * k, [106. * k, h - 512. * k, w - 120. * k, 340. * k], Align::Left, white)?;
    c.text(&written(v.today, "dddd, d MMMM"), Font::Text, 42. * k, [122. * k, h - 204. * k, w - 240. * k, 60. * k], Align::Left, white)?;
    line(c, g, t, &bits(v, false), [122. * k, h - 100. * k, w - 244. * k], false, 25. * k, faint(white, 0.88), if t.contrast { white } else { t.accent }, None)
}

fn night(c: &Canvas, g: &Gfx, t: &Theme, (w, h): (f32, f32), v: &View) -> Result<()> {
    let k = unit((w, h));
    let [x, y, r] = shell_core::scene::ring((w, h));
    // A little of the light falls on the text.
    let warm = if t.contrast { t.text } else { ui::theme::blend(t.accent, 0.35, [1.; 4]) };
    let mut px = r * 0.5;
    px *= (r * 1.6 / g.text_width(&v.clock, Font::Thin, px).max(1.)).min(1.);
    c.text(&v.clock, Font::Thin, px, [x - r, y - px * 0.86, 2. * r, px * 1.4], Align::Center, warm)?;
    c.text(&written(v.today, "ddd d MMMM"), Font::Text, 27. * k, [x - r, y + px * 0.46, 2. * r, 44. * k], Align::Center, faint(warm, 0.75))?;
    line(c, g, t, &bits(v, true), [120. * k, h - 104. * k, w - 240. * k], true, 23. * k, faint(warm, 0.62), faint(warm, 0.62), None)
}

/// The month in whole weeks, with today marked and a dot where something is due.
fn month(c: &Canvas, t: &Theme, v: &View, [x, y, w, h]: [f32; 4], k: f32) -> Result<()> {
    let white = ink(t);
    c.text(&written(v.today, "MMMM"), Font::Bold, 22. * k, [x, y, w, 34. * k], Align::Left, white)?;
    let (first, names) = (v.week.0, &v.week.1);
    let one = w / 7.;
    for i in 0..7 { c.text(&names[(i + first as usize) % 7], Font::Text, 16. * k, [x + i as f32 * one, y + 44. * k, one, 28. * k], Align::Center, faint(white, 0.6))? }
    let weeks = v.today.weeks(first);
    let high = (h - 78. * k) / 6.;
    for (n, d) in weeks.iter().enumerate() {
        let Some(d) = *d else { continue };
        let (cx, cy) = (x + ((n % 7) as f32 + 0.5) * one, y + 78. * k + ((n / 7) as f32 + 0.5) * high);
        let (on, r) = (d == v.today.day, 21. * k);
        if on { c.fill([cx - r, cy - r, 2. * r, 2. * r], r, t.accent)? }
        c.text(&d.to_string(), if on { Font::Bold } else { Font::Text }, 20. * k, [cx - r, cy - r, 2. * r, 2. * r - k], Align::Center, if on { t.on_accent } else { faint(white, if d < v.today.day { 0.6 } else { 1. }) })?;
        if v.glance.days.contains(&d) { let r = 3. * k; c.fill([cx - r, cy + 14. * k, 2. * r, 2. * r], r, if on { t.on_accent } else { t.alert })? }
    }
    Ok(())
}

fn board(c: &Canvas, g: &Gfx, t: &Theme, (w, h): (f32, f32), v: &View) -> Result<()> {
    let (k, white) = (unit((w, h)), ink(t));
    let quiet = faint(white, 0.72);
    let paper = if t.contrast { t.solid } else { [t.solid[0] * 0.7, t.solid[1] * 0.7, t.solid[2] * 0.7, 0.66] };
    c.text(&v.clock, Font::Thin, 216. * k, [98. * k, 48. * k, w - 640. * k, 270. * k], Align::Left, white)?;
    c.text(&written(v.today, "dddd, d MMMM"), Font::Text, 34. * k, [110. * k, 304. * k, w - 640. * k, 52. * k], Align::Left, white)?;
    // The timer and the agents have no card, as they are mostly not there.
    let rest = View { battery: None, media: None, glance: Glance { tasks: vec![], ..v.glance.clone() }, ..Default::default() };
    let mut under = bits(&rest, false);
    if v.glance.waits.is_some() { under.reverse() }
    if !under.is_empty() { line(c, g, t, &under, [104. * k, 396. * k, w - 680. * k], false, 23. * k, faint(white, 0.88), t.accent, Some(paper))? }

    let card = |[x, y, w, h]: [f32; 4]| -> Result<()> {
        let r = 30. * k;
        if t.contrast { return outline(c, [x, y, w, h], r, 2. * k, t.edge) }
        c.fill([x, y, w, h], r, paper)?;
        outline(c, [x, y, w, h], r, 1.5 * k, [1., 1., 1., 0.13])
    };
    let (side, pad) = (430. * k, 30. * k);
    let right = w - 80. * k - side;
    if v.calendar {
        card([right, 80. * k, side, 440. * k])?;
        month(c, t, v, [right + pad, 80. * k + 24. * k, side - 2. * pad, 392. * k], k)?;
    }
    if v.battery.is_some() || !v.devices.is_empty() {
        let lines = v.devices.len().min(if v.battery.is_some() { 2 } else { 8 });
        let ring = if v.battery.is_some() { 254. } else { 0. } * k;
        let high = 24. * k + 34. * k + ring + 18. * k + if lines > 0 { lines as f32 * 36. * k + 14. * k } else { 6. * k };
        let y = h - 80. * k - high;
        card([right, y, side, high])?;
        c.text(if v.battery.is_some() { "Battery" } else { "Devices" }, Font::Bold, 22. * k, [right + pad, y + 24. * k, side, 34. * k], Align::Left, white)?;
        if let Some(b) = v.battery {
            let d = 206. * k;
            let a = [right + (side - d) / 2., y + 76. * k, d, d];
            c.ring(a, 16. * k, 1., faint(white, 0.15))?;
            c.ring(a, 16. * k, b.percent as f32 / 100., if b.percent <= 15 && !b.plugged_in { t.alert } else { t.accent })?;
            c.text(&format!("{}%", b.percent), Font::Bold, 46. * k, [a[0], a[1] + if b.plugged_in || v.lasts.is_some() { -10. * k } else { 0. }, d, d], Align::Center, white)?;
            let more = if b.plugged_in { if b.percent < 100 { "Charging".into() } else { "Plugged in".into() } } else { v.lasts.map_or(String::new(), left) };
            c.text(&more, Font::Text, 16. * k, [a[0], a[1] + d / 2. + 18. * k, d, 28. * k], Align::Center, quiet)?;
        }
        for (i, (name, p)) in v.devices.iter().take(lines).enumerate() {
            let y = y + 76. * k + ring - 18. * k + i as f32 * 36. * k;
            c.text(name, Font::Text, 20. * k, [right + pad, y, side - 2. * pad - 80. * k, 32. * k], Align::Left, quiet)?;
            c.text(&format!("{p}%"), Font::Text, 20. * k, [right + side - pad - 76. * k, y, 76. * k, 32. * k], Align::Right, white)?;
        }
    }
    let (y, high) = (h - 292. * k, 212. * k);
    let mut x = 96. * k;
    let room = right - 28. * k - x;
    let one = ((room - 28. * k) / 2.).min(638. * k);
    if let Some(m) = &v.media {
        card([x, y, one, high])?;
        let d = 152. * k;
        let at = [x + pad, y + pad, d, d];
        cover(c, t, &m.cover, at, 20. * k, k)?;
        let (tx, tw) = (x + pad + d + 28. * k, one - d - 2. * pad - 28. * k);
        c.text(&m.title, Font::Bold, 30. * k, [tx, y + 38. * k, tw, 44. * k], Align::Left, white)?;
        c.text(&m.artist, Font::Text, 22. * k, [tx, y + 84. * k, tw, 34. * k], Align::Left, quiet)?;
        if let Some(p) = m.time {
            let (part, by) = (p.part(m.playing, v.now), y + 144. * k);
            c.fill([tx, by, tw, 6. * k], 3. * k, faint(white, 0.2))?;
            if part > 0.02 { c.fill([tx, by, tw * part, 6. * k], 3. * k, t.accent)? }
        }
        x += one + 28. * k;
    }
    if !v.glance.tasks.is_empty() {
        card([x, y, one, high])?;
        c.text("Next", Font::Bold, 22. * k, [x + pad, y + 24. * k, one, 34. * k], Align::Left, white)?;
        for (i, (task, when)) in v.glance.tasks.iter().take(3).enumerate() {
            let y = y + (68. + i as f32 * 43.) * k;
            c.stroke([x + pad + k, y + 7. * k, 23. * k, 23. * k], 12. * k, 2. * k, faint(white, 0.5))?;
            let mut said = when.map_or(String::new(), due);
            if let Some(f) = said.get(..1).map(str::to_uppercase) { said.replace_range(..1, &f) }
            if task.estimate > 0 { said = if said.is_empty() { span(task.estimate) } else { format!("{said}, {}", span(task.estimate)) } }
            let sw = if said.is_empty() { 0. } else { g.text_width(&said, Font::Text, 19. * k) + 18. * k };
            c.text(&task.title, Font::Text, 23. * k, [x + pad + 42. * k, y, one - 2. * pad - 42. * k - sw, 37. * k], Align::Left, white)?;
            c.text(&said, Font::Text, 19. * k, [x + one - pad - sw, y, sw, 37. * k], Align::Right, if matches!(when, Some(When::Late(_) | When::Today)) { t.alert } else { quiet })?;
        }
    }
    Ok(())
}
