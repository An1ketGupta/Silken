use platform::gfx::{Font, Gfx};
use platform::{Key, With, clipboard};
use shell_core::edit::{Go, Line};

/// What a key does in a line of text. Returns whether the text changed, or None if the key isn't for editing.
pub fn edit(l: &mut Line, k: Key, with: With) -> Option<bool> {
    let go = |g: Go, word: Go| if with.ctrl { word } else { g };
    match k {
        Key::Left => l.go(go(Go::Left, Go::WordLeft), with.shift),
        Key::Right => l.go(go(Go::Right, Go::WordRight), with.shift),
        Key::Home => l.go(Go::Start, with.shift),
        Key::End => l.go(Go::End, with.shift),
        Key::Back => return Some(l.delete(go(Go::Left, Go::WordLeft))),
        Key::Delete => return Some(l.delete(go(Go::Right, Go::WordRight))),
        Key::SelectAll => l.select_all(),
        Key::Copy => { if !l.selected().is_empty() { clipboard::copy(l.selected()); } }
        Key::Cut => if !l.selected().is_empty() && clipboard::copy(l.selected()) { l.insert(""); return Some(true) },
        Key::Paste => if let Some(s) = clipboard::paste() { l.insert(&s); return Some(true) },
        _ => return None,
    }
    Some(false)
}

/// Breaks text into lines no wider than `wide` pixels. A single long word keeps a line to itself.
pub fn wrap(g: &Gfx, s: &str, font: Font, px: f32, wide: f32) -> Vec<String> { wrap_by(s, wide, |t| g.text_width(t, font, px)) }

fn wrap_by(s: &str, wide: f32, width: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in s.split_whitespace() {
        let line = lines.last_mut().unwrap();
        let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if line.is_empty() || width(&longer) <= wide { *line = longer } else { lines.push(word.into()) }
    }
    lines
}

#[cfg(test)]
mod tests {
    #[test]
    fn breaks_between_words() {
        let f = |s| super::wrap_by(s, 10., |t| t.chars().count() as f32);
        assert_eq!(f("one two three four"), ["one two", "three four"]);
        assert_eq!(f("extraordinarily so"), ["extraordinarily", "so"]);
        assert_eq!(f(""), [""]);
    }
}
