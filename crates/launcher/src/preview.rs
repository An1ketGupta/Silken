//! The card beside the launcher that shows what is in the chosen file.
use platform::Result;
use platform::comp::*;
use platform::gfx::{Align, Canvas, Font, Gfx};
use shell_core::calendar::long_ago;
use shell_core::peek::{Inside, Peek, parent};
use ui::motion::{v2, v3};
use ui::{Glass, Theme};

pub const WIDTH: f32 = 320.;
/// Narrower than this, there would be nothing to see.
pub const LEAST: f32 = 200.;
pub const HIGH: f32 = 400.;
/// Between the launcher and the card.
pub const GAP: f32 = 10.;
const PAD: f32 = 16.;
/// The part below the picture: the name, what it is, when it changed and where it is.
const ABOUT: f32 = 112.;
/// Lines of a text and of the list of a folder.
const LINE: f32 = 14.;
const NAME: f32 = 20.;

/// How large pictures may be, in physical pixels.
pub fn room(w: f32, h: f32, s: f32) -> (u32, u32) { (((w - 2. * PAD) * s) as u32, ((h - 2. * PAD - ABOUT) * s) as u32) }

pub struct Preview { glass: Glass, art: SpriteVisual, /** What it shows, and whether that was all there is to know. */ of: Option<(String, bool)> }

impl Preview {
    pub fn new(g: &Gfx, t: &Theme, on: &ContainerVisual, s: f32) -> Result<Self> {
        let glass = Glass::new(g, t, t.radius.large * s, s)?;
        let art = g.comp.CreateSpriteVisual()?;
        art.SetRelativeSizeAdjustment(v2(1., 1.))?;
        glass.root.Children()?.InsertAtTop(&art)?;
        on.Children()?.InsertAtBottom(&glass.root)?;
        Ok(Self { glass, art, of: None })
    }
    pub fn hide(&mut self) -> Result<()> { self.of = None; self.glass.root.SetIsVisible(false) }
    /// `area` is in physical pixels.
    pub fn show(&mut self, g: &Gfx, t: &Theme, p: &Peek, [x, y, w, h]: [f32; 4], now: u64, s: f32) -> Result<()> {
        self.glass.root.SetIsVisible(true)?;
        self.glass.root.SetOffset(v3(x, y))?;
        self.glass.root.SetSize(v2(w, h))?;
        let of = Some((p.path.clone(), p.inside != Inside::Waiting));
        if self.of == of { return Ok(()) }
        self.of = of;
        self.art.SetBrush(&g.draw(w, h, |c| paint(c, t, p, [w, h], now, s))?)
    }
}

/// When it changed, and the folder it is in.
pub fn place(p: &Peek, now: u64) -> (String, String) {
    let at = if p.at == 0 { String::new() } else { format!("Changed {}", long_ago(now as i64 - p.at as i64).to_lowercase()) };
    (at, parent(&p.path).unwrap_or(&p.path).into())
}

pub fn paint(c: &Canvas, t: &Theme, p: &Peek, [w, h]: [f32; 2], now: u64, s: f32) -> Result<()> {
    let (x, y, wide) = (PAD * s, PAD * s, w - 2. * PAD * s);
    let high = h - (2. * PAD + ABOUT) * s;
    let said = |icon: &str, text: &str| {
        c.text(icon, Font::Icon, 40. * s, [x, y + high / 2. - 50. * s, wide, 60. * s], Align::Center, t.text2)?;
        c.text(text, Font::Text, t.size.small * s, [x, y + high / 2. + 14. * s, wide, 20. * s], Align::Center, t.text2)
    };
    match &p.inside {
        Inside::Waiting => {}
        Inside::Gone => said("\u{E7BA}", "This file is no longer there")?,
        Inside::Cloud => said("\u{E753}", "Only in the cloud. Open it to download it")?,
        Inside::Far => said("\u{E839}", "On another computer")?,
        Inside::Names(_, 0) => said("\u{E838}", "Nothing in it")?,
        Inside::Text(l) if l.is_empty() => said("\u{E8A5}", "Nothing in it")?,
        Inside::Text(lines) => c.within([x, y, wide, high], |c| {
            for (i, l) in lines.iter().enumerate().take((high / (LINE * s)) as usize) { c.text(l, Font::Code, 11. * s, [x, y + i as f32 * LINE * s, wide, LINE * s], Align::Left, t.text)? }
            Ok(())
        })?,
        Inside::Names(names, all) => {
            // The last line may say how many more there are.
            let fit = (high / (NAME * s)) as usize;
            let shown = if *all > names.len().min(fit) { names.len().min(fit.saturating_sub(1)) } else { names.len() };
            for (i, (name, folder)) in names.iter().take(shown).enumerate() {
                let at = y + i as f32 * NAME * s;
                c.text(if *folder { "\u{E8B7}" } else { "\u{E7C3}" }, Font::Icon, 13. * s, [x, at, 16. * s, NAME * s], Align::Left, t.text2)?;
                c.text(name, Font::Text, t.size.small * s, [x + 24. * s, at, wide - 24. * s, NAME * s], Align::Left, t.text)?;
            }
            if *all > shown { c.text(&format!("and {} more", all - shown), Font::Text, t.size.small * s, [x + 24. * s, y + shown as f32 * NAME * s, wide - 24. * s, NAME * s], Align::Left, t.text2)? }
        }
        Inside::Icon((0, _) | (_, 0), _) => said("\u{E7C3}", "No preview")?,
        Inside::Picture((pw, ph), px) | Inside::Icon((pw, ph), px) => {
            let at = [(x + (wide - *pw as f32) / 2.).round(), (y + (high - *ph as f32) / 2.).round()];
            c.within([x, y, wide, high], |c| c.photo(px, (*pw, *ph), at, if matches!(p.inside, Inside::Picture(..)) { t.radius.small * s } else { 0. }))?;
        }
    }
    let (at, folder) = place(p, now);
    let small = t.size.small * s;
    let below = y + high + 12. * s;
    c.fill([x, below - 6. * s, wide, s.floor().max(1.)], 0., t.line)?;
    c.text(p.name(), Font::Bold, t.size.list * s, [x, below, wide, 24. * s], Align::Left, t.text)?;
    c.text(&p.about(), Font::Text, small, [x, below + 24. * s, wide, 18. * s], Align::Left, t.text2)?;
    c.text(&at, Font::Text, small, [x, below + 42. * s, wide, 18. * s], Align::Left, t.text2)?;
    c.paragraph(&folder, Font::Text, small, [x, below + 61. * s, wide, 38. * s], t.text2)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    /// Draws previews into `target/pictures`, for the test in `panel.rs`.
    pub fn draw(g: &Gfx) {
        let s = 1.5;
        let (w, h) = ((WIDTH * s) as u32, (HIGH * s) as u32);
        let (now, code) = (1_000_000_000, include_str!("preview.rs"));
        let (pw, ph) = room(WIDTH, HIGH, s);
        let photo: Vec<u8> = (0..pw * (ph / 2)).flat_map(|i| [(i % pw * 200 / pw) as u8 + 30, 120, (i / pw) as u8, 255]).collect();
        let of = |path: &str, inside| Peek { path: path.into(), size: 2_400_000, at: now - 200_000, inside, ..Default::default() };
        let names = ["Drawings", "Letters", "Plan.docx", "A file with a long name that goes on and on until nobody reads it.pdf"].iter().enumerate().map(|(i, n)| (n.to_string(), i < 2)).chain((0..8).map(|i| (format!("Photo {i}.jpg"), false))).collect();
        let all = [
            of(r"C:\Users\me\Projects\launcher\preview.rs", Inside::Text(shell_core::peek::text(code.as_bytes()).unwrap())), of(r"C:\Users\me\Pictures\Summer in the mountains with everyone\Lake.jpg", Inside::Picture((pw, ph / 2), photo)),
            of(r"D:\Work\Plans", Inside::Names(names, 48)), of(r"C:\Users\me\OneDrive\Report.pdf", Inside::Cloud), of(r"C:\a.bin", Inside::Icon((0, 0), vec![])),
        ];
        for (dark, name) in [(true, "dark"), (false, "light")] {
            let t = Theme::new(&platform::theme::System { dark, accent: [0, 120, 212], transparency: false, animations: true, energy_saver: false, contrast: None, wall: None }, &Default::default());
            let wide = w * all.len() as u32;
            let px = g.pixels(wide, h, |c| {
                c.fill([0., 0., wide as f32, h as f32], 0., t.solid)?;
                for (i, p) in all.iter().enumerate() { c.at([(i as u32 * w) as f32, 0.], |c| paint(c, &t, p, [w as f32, h as f32], now, s))? }
                Ok(())
            }).unwrap();
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pictures");
            std::fs::create_dir_all(&dir).unwrap();
            let mut f = b"BM".to_vec();
            for v in [54 + px.len() as u32, 0, 54, 40, wide, (h as i32).wrapping_neg() as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { f.extend(v.to_le_bytes()) }
            f.extend(px);
            std::fs::write(dir.join(format!("launcher-preview-{name}.bmp")), f).unwrap();
        }
    }
}
