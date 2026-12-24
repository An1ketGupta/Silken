//! Keyboard shortcuts as text, such as "Alt+Space".
use std::fmt;

/// `key` is a Windows virtual key code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut { pub ctrl: bool, pub alt: bool, pub shift: bool, pub win: bool, pub key: u16 }

pub const DEFAULT: &str = "Alt+Space";

fn name(key: u16) -> Option<String> {
    match key {
        0x20 => Some("Space".into()),
        0x30..=0x39 | 0x41..=0x5A => Some((key as u8 as char).to_string()),
        0x70..=0x87 => Some(format!("F{}", key - 0x6F)),
        _ => None,
    }
}

impl Shortcut {
    /// Only combinations that can't get in the way of ordinary typing.
    pub fn new(ctrl: bool, alt: bool, shift: bool, win: bool, key: u16) -> Option<Self> {
        (name(key).is_some() && (ctrl || alt || win)).then_some(Self { ctrl, alt, shift, win, key })
    }
    pub fn parse(s: &str) -> Option<Self> {
        let (mut ctrl, mut alt, mut shift, mut win, mut key) = (false, false, false, false, None);
        for p in s.split('+').map(str::trim) {
            match p.to_lowercase().as_str() {
                "ctrl" => ctrl = true, "alt" => alt = true, "shift" => shift = true, "win" => win = true,
                p => { if key.is_some() { return None } key = Some((0x20..0x88).find(|k| name(*k).is_some_and(|n| n.eq_ignore_ascii_case(p)))?) }
            }
        }
        Self::new(ctrl, alt, shift, win, key?)
    }
}
impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (on, n) in [(self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift"), (self.win, "Win")] { if on { write!(f, "{n}+")? } }
        f.write_str(&name(self.key).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trips() {
        for s in [DEFAULT, "Ctrl+Alt+D", "Ctrl+Shift+F12", "Win+7"] { assert_eq!(Shortcut::parse(s).unwrap().to_string(), s) }
        assert_eq!(Shortcut::parse("shift + CTRL + f1").unwrap().to_string(), "Ctrl+Shift+F1");
    }
    #[test]
    fn refuses_plain_typing_and_nonsense() {
        for s in ["", "A", "Shift+A", "Ctrl", "Ctrl+", "Ctrl+A+B", "Ctrl+Banana", "F5"] { assert_eq!(Shortcut::parse(s), None, "{s}") }
    }
}
