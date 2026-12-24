use platform::gfx::{Font, Gfx};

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
