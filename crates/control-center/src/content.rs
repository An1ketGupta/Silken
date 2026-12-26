//! What the panel shows and where, separate from how it is drawn. Sizes are pixels at 100% scaling.
use platform::access::{Role, State};
use platform::radio::Radio;
use platform::status::{Cover, Network, Status};
use shell_core::edit::Line;
use std::sync::Arc;

pub const WIDTH: f32 = 360.;
pub const PAD: f32 = 12.;
pub const GAP: f32 = 8.;
const TILE: f32 = 58.;
const ROW: f32 = 44.;
const MEDIA: f32 = 76.;
/// The part of a slider that is always filled and holds its icon.
pub const CAP: f32 = 42.;
/// Beside a slider: its number.
pub const NUMBER: f32 = 40.;
const FOOT: f32 = 30.;
/// Width of the small arrow that opens the list or the matching Windows page.
const MORE: f32 = 28.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Decoration, which can't be reached.
    None,
    Wifi, Networks, Network, Bluetooth, Devices, Focus, NightLight,
    Brightness, Display, Mute, Volume, Sound,
    Track, Previous, Play, Next, Battery, Settings,
    // On the lists of networks and devices. A row is counted from the first visible one.
    Back, Title, Power, Note, Field, Reveal, Act, No, Allow, Windows, Row(u8),
}

impl Part {
    /// For assistive tools.
    pub fn id(self) -> u64 {
        use Part::*;
        const ALL: [Part; 28] = [None, Wifi, Networks, Network, Bluetooth, Devices, Focus, NightLight, Brightness, Display, Mute, Volume, Sound, Track, Previous, Play, Next, Battery, Settings, Back, Title, Power, Note, Field, Reveal, Act, No, Allow];
        match self { Row(i) => 100 + i as u64, Windows => 99, p => ALL.iter().position(|a| *a == p).unwrap_or(0) as u64 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    Card,
    Tile { icon: &'static str, name: &'static str, detail: String, on: bool },
    Icon(&'static str),
    /// The left end of a slider. Quiet when muted.
    Cap(&'static str, bool),
    /// The picture of what is playing.
    Cover(Option<Arc<Cover>>),
    /// A filled round button.
    Round(&'static str),
    Slider(u8),
    Track { title: String, artist: String },
    Link { icon: &'static str, text: String },
    Title(&'static str),
    Switch(bool),
    /// A network or device. `still` ones can be read, but not pressed.
    Row { icon: &'static str, name: String, detail: &'static str, locked: bool, on: bool, still: bool },
    Button { text: &'static str, main: bool },
    /// The text is already dots if it is a password.
    Field { line: Line, hint: &'static str, typing: bool, secret: bool },
    /// Several lines in the middle.
    Note(String),
    /// One line.
    Says(String),
    /// How far a list is scrolled.
    Bar,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub part: Part,
    /// Left, top, width and height.
    pub area: [f32; 4],
    pub look: Look,
    /// What a screen reader says.
    pub label: String,
    pub state: State,
    pub disabled: bool,
}

impl Item {
    pub fn new(part: Part, area: [f32; 4], look: Look, label: impl Into<String>) -> Self { Self { part, area, look, label: label.into(), state: State::None, disabled: false } }
    pub fn state(mut self, s: State) -> Self { self.state = s; self }
    pub fn disabled(mut self, yes: bool) -> Self { self.disabled = yes; self }
    pub fn role(&self) -> Role {
        match (&self.look, &self.state) { (_, State::On(_)) => Role::Switch, (Look::Slider(_), _) => Role::Slider, (Look::Field { secret, .. }, _) => if *secret { Role::PasswordInput } else { Role::TextInput }, (Look::Track { .. } | Look::Title(_) | Look::Note(_) | Look::Says(_) | Look::Row { still: true, .. }, _) => Role::Label, _ => Role::Button }
    }
    /// Can be pressed, dragged or reached with the keyboard.
    pub fn active(&self) -> bool { !matches!(self.part, Part::None | Part::Track | Part::Title | Part::Note) && !matches!(self.look, Look::Row { still: true, .. }) && !self.disabled }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        let [l, t, w, h] = self.area;
        // Beside the track is a number. Clicking it must not jump to full volume.
        let (l, w) = if let Look::Slider(_) = self.look { let (a, b) = track(self.area); (a, b + 6.) } else { (l, w) };
        x >= l && x < l + w && y >= t && y < t + h
    }
    /// Where the parts are the same, only the changed pictures need drawing again.
    pub fn same_place(&self, o: &Self) -> bool { self.part == o.part && self.area == o.area }
}

/// Left end and length of the part that fills up.
pub fn track([l, _, w, _]: [f32; 4]) -> (f32, f32) { (l, w - NUMBER) }

/// A value the user has just chosen, shown until Windows confirms it.
pub type Held = Option<(Part, u8)>;

pub fn level(s: &Status, held: Held, part: Part) -> Option<u8> {
    let real = match part { Part::Volume => s.volume?.percent, Part::Brightness => s.brightness?, _ => return None };
    Some(held.filter(|h| h.0 == part).map_or(real, |h| h.1))
}

fn radio(r: Radio, on: &str) -> String {
    // `on` still says what is true now, so a slow change is described by where it is going.
    if r.changing { return if r.on { "Turning off" } else { "Turning on" }.into() }
    if r.locked { "Unavailable" } else if r.on { on } else { "Off" }.into()
}

/// The panel's contents and its height.
pub fn layout(s: &Status, held: Held) -> (Vec<Item>, f32) {
    let mut v = vec![];
    let full = WIDTH - 2. * PAD;
    let half = (full - GAP) / 2.;
    let mut y = PAD;

    // Tiles, two to a row. The last one fills its row if it is alone.
    let arrow = "\u{E76C}";
    let mut tiles: Vec<(Item, Option<Item>)> = vec![];
    let place = [0.; 4];
    let tile = |part, icon, name: &'static str, detail: String, on, label: String| Item::new(part, place, Look::Tile { icon, name, detail, on }, label);
    let switch = |part, icon, name: &'static str, r: Radio, detail: String, more: (Part, &str)| {
        let label = format!("{name}, {detail}");
        (tile(part, icon, name, detail, r.on, label).state(State::On(r.on)).disabled(r.locked), Some(Item::new(more.0, place, Look::Icon(arrow), more.1)))
    };
    match s.wifi {
        Some(r) => {
            let on = match s.network { Network::Wifi { .. } => "Connected", Network::Wired => "On", Network::Offline => "Not connected" };
            tiles.push(switch(Part::Wifi, "\u{E701}", "Wi-Fi", r, radio(r, on), (Part::Networks, "Wi-Fi networks")));
        }
        None => {
            let detail = if s.network == Network::Offline { "Not connected" } else { "Connected" };
            tiles.push((tile(Part::Network, "\u{E839}", "Network", detail.into(), false, format!("Network, {detail}. Opens Windows settings")), None));
        }
    }
    if let Some(r) = s.bluetooth {
        tiles.push(switch(Part::Bluetooth, "\u{E702}", "Bluetooth", r, radio(r, "On"), (Part::Devices, "Bluetooth devices")));
    }
    for (part, icon, name) in [(Part::Focus, "\u{E708}", "Focus"), (Part::NightLight, "\u{E793}", "Night light")] {
        tiles.push((tile(part, icon, name, "Open settings".into(), false, format!("{name}, opens Windows settings")), None));
    }
    let n = tiles.len();
    for (i, (mut t, more)) in tiles.into_iter().enumerate() {
        let alone = i + 1 == n && n % 2 == 1;
        let (x, w) = (PAD + (i % 2) as f32 * (half + GAP), if alone { full } else { half });
        v.push(Item::new(Part::None, [x, y, w, TILE], Look::Card, ""));
        t.area = [x, y, w - if more.is_some() { MORE } else { 0. }, TILE];
        v.push(t);
        if let Some(mut m) = more { m.area = [x + w - MORE, y, MORE, TILE]; v.push(m) }
        if i % 2 == 1 || i + 1 == n { y += TILE + GAP }
    }

    let mut slider = |y: &mut f32, part: Part, name: &str, value: u8, shown: String, icon: Item, page: (Part, &str)| {
        v.push(Item::new(Part::None, [PAD, *y, full, ROW], Look::Card, ""));
        v.push(Item { area: [PAD, *y, CAP, ROW], ..icon });
        v.push(Item::new(part, [PAD + CAP, *y, full - CAP - MORE, ROW], Look::Slider(value), name).state(State::Range { now: value as f64, min: 0., max: 100., step: 2., shown }));
        v.push(Item::new(page.0, [PAD + full - MORE, *y, MORE, ROW], Look::Icon(arrow), page.1));
        *y += ROW + GAP;
    };
    if let Some(b) = level(s, held, Part::Brightness) {
        slider(&mut y, Part::Brightness, "Brightness", b, format!("{b}%"), Item::new(Part::None, place, Look::Cap("\u{E706}", false), ""), (Part::Display, "Display settings"));
    }
    if let (Some(p), Some(real)) = (level(s, held, Part::Volume), s.volume) {
        let (icon, shown) = if real.muted { ("\u{E74F}", format!("{p}%, muted")) } else { (match p { 0 => "\u{E992}", 1..=33 => "\u{E993}", 34..=66 => "\u{E994}", _ => "\u{E995}" }, format!("{p}%")) };
        let mute = Item::new(Part::Mute, place, Look::Cap(icon, real.muted), "Mute").state(State::On(real.muted));
        slider(&mut y, Part::Volume, "Volume", p, shown, mute, (Part::Sound, "Sound settings"));
    }

    if let Some(m) = &s.media {
        v.push(Item::new(Part::None, [PAD, y, full, MEDIA], Look::Card, ""));
        v.push(Item::new(Part::None, [PAD + 10., y + 10., 56., 56.], Look::Cover(m.cover.clone()), ""));
        let buttons = 34. + 40. + 34. + 8.;
        let label = if m.artist.is_empty() { m.title.clone() } else { format!("{}, {}", m.title, m.artist) };
        v.push(Item::new(Part::Track, [PAD + 78., y, full - 78. - buttons - 4., MEDIA], Look::Track { title: m.title.clone(), artist: m.artist.clone() }, label));
        let play = if m.playing { ("\u{E769}", "Pause") } else { ("\u{E768}", "Play") };
        for (i, (part, (icon, name), can)) in [(Part::Previous, ("\u{E892}", "Previous track"), m.previous), (Part::Play, play, true), (Part::Next, ("\u{E893}", "Next track"), m.next)].into_iter().enumerate() {
            // The middle one is larger.
            let (x, size) = [(0., 32.), (35., 38.), (76., 32.)][i];
            v.push(Item::new(part, [PAD + full - buttons + x, y + (MEDIA - size) / 2., size, size], if i == 1 { Look::Round(icon) } else { Look::Icon(icon) }, name).disabled(!can));
        }
        y += MEDIA + GAP;
    }

    let (mut left, right) = (PAD, 112.);
    if let Some(b) = s.battery {
        let text = format!("{}%{}", b.percent, if b.plugged_in { ", plugged in" } else { "" });
        v.push(Item::new(Part::Battery, [left, y, full - right - GAP, FOOT], Look::Link { icon: if b.plugged_in { "\u{E83E}" } else { "\u{E83F}" }, text: text.clone() }, format!("Battery {text}. Opens Windows settings")));
        left = PAD + full - right;
    }
    v.push(Item::new(Part::Settings, [left, y, right, FOOT], Look::Link { icon: "\u{E713}", text: "All settings".into() }, "All Windows settings"));
    (v, y + FOOT + PAD - 4.)
}

#[cfg(test)]
mod tests {
    use super::*;
    use platform::status::{Battery, Media, Volume};

    const ON: Radio = Radio { on: true, changing: false, locked: false };
    fn laptop() -> Status {
        Status {
            network: Network::Wifi { bars: 3 }, wifi: Some(ON), bluetooth: Some(ON), brightness: Some(67), volume: Some(Volume { percent: 38, muted: false }),
            battery: Some(Battery { percent: 79, plugged_in: false }), media: Some(Media { title: "Low Water".into(), artist: "Harbour Lights".into(), playing: true, previous: false, next: true, cover: None }),
        }
    }
    fn find(s: &Status, held: Held, p: Part) -> Option<Item> { layout(s, held).0.into_iter().find(|i| i.part == p) }
    fn detail(s: &Status, p: Part) -> String { match find(s, None, p).unwrap().look { Look::Tile { detail, .. } => detail, _ => panic!() } }

    #[test]
    fn everything_fits_and_nothing_overlaps() {
        let bare = Status::default();
        let no_bluetooth = Status { bluetooth: None, ..laptop() };
        for s in [bare, no_bluetooth, laptop()] {
            let (items, height) = layout(&s, None);
            let real: Vec<_> = items.iter().filter(|i| i.part != Part::None).collect();
            for (n, a) in real.iter().enumerate() {
                let [l, t, w, h] = a.area;
                assert!(l >= PAD && t >= PAD && l + w <= WIDTH - PAD + 0.1 && t + h <= height, "{a:?}");
                assert!(!a.active() || w >= 28. && h >= 28., "too small to click: {a:?}");
                assert!(!a.label.is_empty(), "no name: {a:?}");
                for b in &real[n + 1..] {
                    let [l2, t2, w2, h2] = b.area;
                    assert!(l + w <= l2 + 0.1 || l2 + w2 <= l + 0.1 || t + h <= t2 + 0.1 || t2 + h2 <= t + 0.1, "{a:?} covers {b:?}");
                }
            }
        }
    }
    #[test]
    fn shows_only_what_this_pc_has() {
        let has = |p| find(&Status::default(), None, p).is_some();
        assert!(has(Part::Network) && has(Part::Focus) && has(Part::NightLight) && has(Part::Settings));
        for p in [Part::Wifi, Part::Bluetooth, Part::Brightness, Part::Volume, Part::Play, Part::Battery] { assert!(!has(p), "{p:?}") }
        assert!(find(&laptop(), None, Part::Network).is_none());
    }
    #[test]
    fn switches_tell_the_truth_while_changing() {
        let mut s = laptop();
        assert_eq!(detail(&s, Part::Wifi), "Connected");
        s.wifi = Some(Radio { changing: true, ..ON });
        assert_eq!(detail(&s, Part::Wifi), "Turning off");
        assert_eq!(find(&s, None, Part::Wifi).unwrap().state, State::On(true));
        s.wifi = Some(Radio::default());
        assert_eq!((detail(&s, Part::Wifi).as_str(), find(&s, None, Part::Wifi).unwrap().state), ("Off", State::On(false)));
        s.bluetooth = Some(Radio { locked: true, ..Radio::default() });
        assert!(!find(&s, None, Part::Bluetooth).unwrap().active());
        (s.wifi, s.network) = (Some(ON), Network::Offline);
        assert_eq!(detail(&s, Part::Wifi), "Not connected");
    }
    #[test]
    fn a_dragged_slider_shows_the_chosen_value() {
        let s = laptop();
        assert_eq!(find(&s, None, Part::Volume).unwrap().look, Look::Slider(38));
        assert_eq!(find(&s, Some((Part::Volume, 90)), Part::Volume).unwrap().look, Look::Slider(90));
        assert_eq!(find(&s, Some((Part::Volume, 90)), Part::Brightness).unwrap().look, Look::Slider(67));
    }
    #[test]
    fn the_number_beside_a_slider_is_not_part_of_it() {
        let i = find(&laptop(), None, Part::Volume).unwrap();
        let (l, w) = track(i.area);
        let y = i.area[1] + 20.;
        assert!(i.contains(l, y) && i.contains(l + w, y) && !i.contains(l + w + 14., y));
    }
    #[test]
    fn players_that_cannot_skip_have_it_disabled() {
        let s = laptop();
        assert!(!find(&s, None, Part::Previous).unwrap().active() && find(&s, None, Part::Next).unwrap().active());
        assert_eq!(find(&s, None, Part::Play).unwrap().label, "Pause");
    }
    #[test]
    fn muted_is_said_in_words() {
        let mut s = laptop();
        s.volume = Some(Volume { percent: 38, muted: true });
        assert_eq!(find(&s, None, Part::Mute).unwrap().state, State::On(true));
        assert!(matches!(find(&s, None, Part::Volume).unwrap().state, State::Range { shown, .. } if shown == "38%, muted"));
    }
}
