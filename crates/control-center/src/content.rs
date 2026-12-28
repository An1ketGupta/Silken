//! What the panels show and where, separate from how it is drawn. Sizes are pixels at 100% scaling.
use platform::access::{Role, State};
use crate::nearby::List;
use platform::notes::{Note, Notes};
use platform::radio::Radio;
use platform::sound;
use platform::status::{Cover, Network, Status, Want};
use shell_core::calendar::{Day, ago};
use shell_core::edit::Line;
use shell_core::nearby::Sort;
use std::collections::HashMap;
use std::sync::Arc;
pub use ui::player::HANDLE;
use ui::player::{self, Does};

pub const PAD: f32 = 12.;
pub const GAP: f32 = 10.;
pub const FULL: f32 = 336.;
const TITLE: f32 = 34.;
const TILE: f32 = 54.;
const WIFI: &str = "\u{E701}";
/// Connected, but the internet can't be reached. The bar shows the same.
const GLOBE: &str = "\u{F384}";
const BLUETOOTH: &str = "\u{E702}";
const SLIDER: f32 = 44.;
pub const ROW: f32 = 50.;
const HEADING: f32 = 28.;
const MEDIA: f32 = 76.;
/// Beside a slider: its number.
pub const NUMBER: f32 = 34.;
const MORE: f32 = 28.;
const WEEK: f32 = 34.;
/// A notification with two lines of text, and with one.
const NOTE: f32 = 70.;
const SHORT: f32 = 54.;
/// A sign-in code is offered for this many seconds.
const FRESH: i64 = 600;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View { #[default] Panel, Sound, Networks, Devices, Music, Today }
impl View {
    pub fn name(self) -> &'static str { match self { Self::Panel => "Control Center", Self::Sound => "Sound", Self::Networks => "Wi-Fi", Self::Devices => "Bluetooth", Self::Music => "Music", Self::Today => "Today" } }
    pub fn want(self) -> Want { match self { Self::Panel => Want::Panel, Self::Sound => Want::Sound, Self::Devices => Want::Devices, Self::Music => Want::Music, Self::Networks | Self::Today => Want::Nothing } }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Decoration, which can't be reached.
    None,
    /// Text that is read out but can't be pressed. The number tells them apart.
    Said(u8),
    Wifi, Networks, Network, Bluetooth, Devices, Dark, Desktop, Focus, NightLight,
    Brightness, Display, Mute, Volume, Sound, Battery, Settings,
    Track, Previous, Play, Next, Seek, Shuffle, Repeat,
    Back, Page, App(u8), Output(u8), Device(u8),
    Earlier, Later, Allow, Clear, Note(u8), Dismiss(u8), Copy, Center,
    /// On the lists of networks and devices. A row is counted from the first visible one.
    Row(u8),
    Field, Reveal, Act, No, Location,
}
const SINGLE: [Part; 36] = [
    Part::Wifi, Part::Networks, Part::Network, Part::Bluetooth, Part::Devices, Part::Dark, Part::Desktop, Part::Focus, Part::NightLight, Part::Brightness, Part::Display, Part::Mute, Part::Volume, Part::Sound, Part::Battery, Part::Settings,
    Part::Track, Part::Previous, Part::Play, Part::Next, Part::Seek, Part::Shuffle, Part::Repeat, Part::Back, Part::Page, Part::Earlier, Part::Later, Part::Allow, Part::Clear, Part::Copy, Part::Center,
    Part::Field, Part::Reveal, Part::Act, Part::No, Part::Location,
];
impl Part {
    /// For assistive tools.
    pub fn id(self) -> u64 {
        match self {
            Self::Said(i) => 100 + i as u64, Self::App(i) => 400 + i as u64, Self::Output(i) => 700 + i as u64, Self::Device(i) => 1000 + i as u64, Self::Note(i) => 1300 + i as u64, Self::Dismiss(i) => 1600 + i as u64, Self::Row(i) => 1900 + i as u64,
            _ => SINGLE.iter().position(|p| *p == self).map_or(0, |i| i as u64 + 1),
        }
    }
    pub fn slides(self) -> bool { matches!(self, Self::Volume | Self::Brightness | Self::Seek | Self::App(_)) }
}

/// What stands at the start of a row.
#[derive(Clone, Debug, PartialEq)]
pub enum Pic { Glyph(&'static str), Strong(&'static str), App(Option<Arc<Cover>>) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End { Nothing, Arrow, Check, /** Needs a password. */ Lock }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { /** With its number beside it. */ Number, Plain, Small }

#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    Card,
    Title(String, f32),
    Heading(String),
    Strong(String),
    Text(String),
    /// A switch with its sign in a circle, its name, and what it is connected to.
    Tile { icon: &'static str, name: String, detail: String, on: bool },
    Icon(&'static str),
    /// The picture of what is playing.
    Cover(Option<Arc<Cover>>),
    /// A filled round button.
    Round(&'static str),
    /// Something on the card with what is playing.
    Player(player::Look),
    Slider(u8, Kind),
    Track { title: String, artist: String },
    Link { icon: &'static str, text: String },
    Big(String),
    Row { pic: Pic, name: String, detail: String, aside: String, end: End, /** There is another row above. */ line: bool },
    Switch { name: String, on: bool },
    Month { names: [String; 7], weeks: Vec<Option<u32>>, today: Option<u32> },
    Note { icon: Option<Arc<Cover>>, title: String, text: String, when: String },
    Digits(String),
    /// The one that is likely to be chosen, or a quiet one.
    Button(&'static str, bool),
    /// The text is already dots if it is a password.
    Field { line: Line, hint: &'static str, typing: bool, secret: bool },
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
    pub help: &'static str,
    pub state: State,
    pub disabled: bool,
    /// Paper and ink, on a card in the colour of a cover.
    pub tone: Option<player::Tone>,
}

impl Item {
    pub fn new(part: Part, area: [f32; 4], look: Look, label: impl Into<String>) -> Self { Self { part, area, look, label: label.into(), help: "", state: State::None, disabled: false, tone: None } }
    pub fn plain(area: [f32; 4], look: Look) -> Self { Self::new(Part::None, area, look, "") }
    pub fn state(mut self, s: State) -> Self { self.state = s; self }
    fn help(mut self, s: &'static str) -> Self { self.help = s; self }
    pub fn disabled(mut self, yes: bool) -> Self { self.disabled = yes; self }
    pub fn role(&self) -> Role {
        if matches!(self.part, Part::Said(_)) { return Role::Label }
        match (&self.look, &self.state) { (_, State::On(_)) => Role::Switch, (Look::Slider(..) | Look::Player(player::Look::Progress { .. }), _) => Role::Slider, (Look::Field { secret, .. }, _) => if *secret { Role::PasswordInput } else { Role::TextInput }, _ => Role::Button }
    }
    /// Can be pressed, dragged or reached with the keyboard.
    pub fn active(&self) -> bool { !matches!(self.part, Part::None | Part::Said(_)) && !self.disabled }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        let [l, t, w, h] = self.area;
        // Beside the track may be a number. Clicking it must not jump to full volume.
        let (l, w) = if self.part.slides() { let (a, b) = self.track(); (a - HANDLE, b + 2. * HANDLE) } else { (l, w) };
        x >= l && x < l + w && y >= t && y < t + h
    }
    /// Left end and length of the part that fills up.
    pub fn track(&self) -> (f32, f32) {
        let [l, _, w, _] = self.area;
        (l + HANDLE, w - 2. * HANDLE - if matches!(self.look, Look::Slider(_, Kind::Number)) { NUMBER } else { 0. })
    }
    /// Where the parts are the same, only the changed pictures need drawing again.
    pub fn same_place(&self, o: &Self) -> bool { self.part == o.part && self.area == o.area }
    pub fn same_look(&self, o: &Self) -> bool { self.look == o.look && self.disabled == o.disabled && self.tone == o.tone }
}

/// A value the user has just chosen, shown until Windows confirms it.
pub type Held = Option<(Part, u8)>;

pub fn level(s: &Status, held: Held, part: Part, now: i64) -> Option<u8> {
    let real = match part {
        Part::Volume => s.volume?.percent,
        Part::Brightness => s.brightness?,
        Part::App(i) => s.playing.get(i as usize)?.percent,
        Part::Seek => { let m = s.media.as_ref().filter(|m| m.seek)?; (m.time?.part(m.playing, now) * 100.).round() as u8 }
        _ => return None,
    };
    Some(held.filter(|h| h.0 == part).map_or(real, |h| h.1))
}

pub fn radio(r: Radio, on: &str) -> String {
    // `on` still says what is true now, so a slow change is described by where it is going.
    if r.changing { return if r.on { "Turning off" } else { "Turning on" }.into() }
    if r.locked { "Unavailable" } else if r.on { on } else { "Off" }.into()
}
fn loud(percent: u8, muted: bool) -> &'static str { if muted { "\u{E74F}" } else { match percent { 0 => "\u{E992}", 1..=33 => "\u{E993}", 34..=66 => "\u{E994}", _ => "\u{E995}" } } }

/// Everything the panels depend on.
pub struct Facts<'a> {
    pub view: View,
    pub status: &'a Status,
    pub held: Held,
    pub notes: &'a Notes,
    /// The networks or devices, on their pages.
    pub list: Option<&'a List>,
    /// The keyboard is in the text field.
    pub typing: bool,
    pub today: Day,
    /// The month on show.
    pub month: Day,
    /// The first day of the week, and the names of the days from Monday on.
    pub week: &'a (u32, [String; 7]),
    /// Today and the month in the user's language.
    pub names: &'a [String; 2],
    /// Milliseconds since 1970.
    pub now: i64,
    pub dark: bool,
    /// The code has just been copied.
    pub copied: bool,
    pub icons: &'a HashMap<String, Arc<Cover>>,
    /// The most height there is.
    pub room: f32,
}

/// Puts items below each other.
pub struct Page { pub v: Vec<Item>, pub y: f32, said: u8 }
impl Page {
    pub fn new() -> Self { Self { v: vec![], y: PAD, said: 0 } }
    pub fn say(&mut self, area: [f32; 4], look: Look, label: impl Into<String>) { self.v.push(Item::new(Part::Said(self.said), area, look, label)); self.said += 1 }
    pub fn heading(&mut self, text: &str, aside: Option<(Part, &str, &str)>) {
        self.y -= 4.;
        self.say([PAD + 8., self.y, 190., HEADING], Look::Heading(text.into()), text);
        if let Some((part, text, label)) = aside { self.v.push(Item::new(part, [PAD + FULL - 118., self.y, 118., HEADING], Look::Link { icon: "", text: text.into() }, label)) }
        self.y += HEADING + 2.;
    }
    /// A card with one row for each of `rows`.
    pub fn rows(&mut self, wide: f32, rows: Vec<Item>) {
        self.v.push(Item::plain([PAD, self.y, wide, ROW * rows.len() as f32], Look::Card));
        for (i, mut r) in rows.into_iter().enumerate() {
            r.area = [PAD, self.y, wide, ROW];
            if let Look::Row { line, .. } = &mut r.look { *line = i > 0 }
            if matches!(r.part, Part::Said(_)) { r.part = Part::Said(self.said); self.said += 1 }
            self.v.push(r);
            self.y += ROW;
        }
        self.y += GAP;
    }
    pub fn text(&mut self, wide: f32, high: f32, text: &str) {
        self.v.push(Item::plain([PAD, self.y, wide, high], Look::Card));
        self.say([PAD + 14., self.y, wide - 28., high], Look::Text(text.into()), text);
        self.y += high + GAP;
    }
    pub fn header(&mut self, title: &str) {
        self.v.push(Item::new(Part::Back, [PAD, self.y, TITLE, TITLE], Look::Icon("\u{E72B}"), "Back"));
        self.say([PAD + TITLE + 6., self.y, 160., TITLE], Look::Title(title.into(), 21.), title);
        self.v.push(Item::new(Part::Page, [PAD + FULL - 118., self.y + 3., 118., HEADING], Look::Link { icon: "", text: "Windows settings".into() }, format!("{title} in Windows settings")));
        self.y += TITLE + GAP;
    }
    pub fn end(self) -> (Vec<Item>, f32) { (self.v, self.y - GAP + PAD) }
}

pub fn row(part: Part, pic: Pic, name: &str, detail: &str, aside: &str, end: End, label: String) -> Item {
    Item::new(part, [0.; 4], Look::Row { pic, name: name.into(), detail: detail.into(), aside: aside.into(), end, line: false }, label)
}
pub fn device_icon(k: Sort) -> &'static str {
    match k { Sort::Audio => "\u{E7F6}", Sort::Mouse => "\u{E962}", Sort::Keyboard => "\u{E765}", Sort::Phone => "\u{E8EA}", Sort::Computer => "\u{E7F8}", Sort::Game => "\u{E7FC}", Sort::Other => "\u{E702}" }
}

impl Facts<'_> {
    fn level(&self, p: Part) -> Option<u8> { level(self.status, self.held, p, self.now) }

    /// The contents, their width and their height.
    pub fn layout(&self) -> (Vec<Item>, f32, f32) {
        let ((v, h), w) = match self.view {
            View::Panel => (self.panel(), FULL + 2. * PAD),
            View::Sound => (self.sound(), FULL + 2. * PAD),
            View::Networks | View::Devices => (self.list.map_or_else(|| Page::new().end(), |l| l.layout(self.status, self.typing)), FULL + 2. * PAD),
            View::Music => (self.music(), 372.),
            View::Today => (self.today(), 388.),
        };
        (v, w, h)
    }

    fn slider(&self, area: [f32; 4], part: Part, kind: Kind, name: &str, v: u8, shown: String) -> Item {
        Item::new(part, area, Look::Slider(v, kind), name).state(State::Range { now: v as f64, min: 0., max: 100., step: 2., shown })
    }

    fn panel(&self) -> (Vec<Item>, f32) {
        let s = self.status;
        let mut p = Page::new();
        p.say([PAD + 8., p.y, 170., TITLE], Look::Title(View::Panel.name().into(), 21.), View::Panel.name());
        p.v.push(Item::new(Part::Settings, [PAD + FULL - TITLE, p.y, TITLE, TITLE], Look::Icon("\u{E713}"), "All Windows settings"));
        if let Some(b) = s.battery {
            let text = format!("Battery {}%{}. Opens Windows settings", b.percent, if b.plugged_in { ", plugged in" } else { "" });
            p.v.push(Item::new(Part::Battery, [PAD + FULL - TITLE - 80., p.y + 3., 74., HEADING], Look::Link { icon: if b.plugged_in { "\u{E83E}" } else { "\u{E83F}" }, text: format!("{}%", b.percent) }, text));
        }
        p.y += TITLE + GAP;

        // Two beside each other. What is connected is in sight, and an arrow opens the list.
        let mut tiles: Vec<Tile> = vec![];
        let tile = |part, icon, on, name: &str, detail: &str, label: String| Item::new(part, [0.; 4], Look::Tile { icon, name: name.into(), detail: detail.into(), on }, label);
        // While it is off or changes, only that counts.
        let switch = |part, kind: &str, plain, r: Radio, (icon, name, detail): (&'static str, &str, &str), all: &str| {
            let other = radio(r, "");
            let t = if other.is_empty() { tile(part, icon, true, name, detail, format!("{kind}, {all}")) } else { tile(part, plain, r.on, kind, &other, format!("{kind}, {other}")) };
            t.state(State::On(r.on)).disabled(r.locked)
        };
        let to = s.wifi_name.as_deref();
        match s.wifi {
            Some(r) => {
                let joined = to.map_or("Connected".to_string(), |n| format!("Connected to {n}"));
                let (now, all) = match s.network {
                    Network::Wifi { internet: true, .. } => ((WIFI, "Wi-Fi", to.unwrap_or("Connected")), joined),
                    Network::Wifi { .. } => ((GLOBE, to.unwrap_or("Wi-Fi"), "No internet"), format!("{joined}, no internet")),
                    Network::Wired { .. } => ((WIFI, "Wi-Fi", "On"), "On".into()),
                    Network::Offline => ((WIFI, "Wi-Fi", "Not connected"), "Not connected".into()),
                };
                tiles.push((switch(Part::Wifi, "Wi-Fi", WIFI, r, now, &all), Some((Part::Networks, "Wi-Fi networks"))));
            }
            None => {
                let (icon, detail) = match s.network { Network::Offline => ("\u{E839}", "Not connected"), n if n.internet() => ("\u{E839}", "Connected"), _ => (GLOBE, "No internet") };
                tiles.push((tile(Part::Network, icon, s.network != Network::Offline, "Network", detail, format!("Network, {detail}. Opens Windows settings")), None));
            }
        }
        if let Some(r) = s.bluetooth {
            // Headphones first, as they are what one looks for.
            let mut with: Vec<&platform::paired::Device> = s.devices.iter().filter(|d| d.connected).collect();
            with.sort_by_key(|d| d.kind != Sort::Audio);
            // There is only room for one. Their batteries are below, and the list is a click away.
            let detail = with.first().map_or("On", |d| &d.name);
            let all = if with.is_empty() { "On".into() } else { format!("On, connected to {}", with.iter().map(|d| &d.name[..]).collect::<Vec<_>>().join(", ")) };
            tiles.push((switch(Part::Bluetooth, "Bluetooth", BLUETOOTH, r, (BLUETOOTH, "Bluetooth", detail), &all), Some((Part::Devices, "Bluetooth devices"))));
        }
        tiles.push((tile(Part::Dark, "\u{E708}", self.dark, "Dark look", if self.dark { "On" } else { "Off" }, "Dark look".into()).state(State::On(self.dark)).help("For these panels, the dock and the bar. Windows keeps its own"), None));
        tiles.push((tile(Part::Desktop, "\u{E8FC}", false, "Desktop", "Show or hide", "Show desktop".into()).help("Minimises everything. Choose it again to bring it back"), None));
        let half = (FULL - GAP) / 2.;
        // An odd one at the start gets the whole width.
        let odd = tiles.len() % 2;
        for (i, (mut t, more)) in tiles.into_iter().enumerate() {
            let (x, wide) = if odd == 1 && i == 0 { (PAD, FULL) } else { (PAD + ((i + odd) % 2) as f32 * (half + GAP), half) };
            p.v.push(Item::plain([x, p.y, wide, TILE], Look::Card));
            t.area = [x, p.y, wide - if more.is_some() { MORE + 1. } else { 0. }, TILE];
            p.v.push(t);
            if let Some((part, label)) = more { p.v.push(Item::new(part, [x + wide - MORE - 1., p.y + 4., MORE, TILE - 8.], Look::Icon("\u{E76C}"), label)) }
            if x + wide > PAD + FULL - 1. { p.y += TILE + GAP }
        }

        // Brightness and volume share a card.
        let (from, mut lines) = (p.v.len(), 0.);
        let arrow = |part, y: f32, label: &str| Item::new(part, [PAD + FULL - MORE - 4., y, MORE, SLIDER], Look::Icon("\u{E76C}"), label);
        let area = |y: f32| [PAD + 46., y, FULL - 46. - MORE - 6., SLIDER];
        if let Some(b) = self.level(Part::Brightness) {
            p.v.push(Item::plain([PAD + 4., p.y + 6., 40., SLIDER], Look::Icon("\u{E706}")));
            p.v.push(self.slider(area(p.y + 6.), Part::Brightness, Kind::Number, "Brightness", b, format!("{b}%")));
            p.v.push(arrow(Part::Display, p.y + 6., "Display settings"));
            lines += 1.;
        }
        if let (Some(v), Some(real)) = (self.level(Part::Volume), s.volume) {
            let y = p.y + 6. + lines * SLIDER;
            p.v.push(self.mute(v, real.muted, [PAD + 4., y, 40., SLIDER]));
            p.v.push(self.slider(area(y), Part::Volume, Kind::Number, "Volume", v, shown(v, real.muted)));
            p.v.push(arrow(Part::Sound, y, "Sound, apps and speakers"));
            lines += 1.;
        }
        if lines > 0. {
            let high = 12. + lines * SLIDER;
            p.v.insert(from, Item::plain([PAD, p.y, FULL, high], Look::Card));
            p.y += high + GAP;
        }

        if let Some(m) = &s.media {
            let y = p.y;
            p.v.push(Item::plain([PAD, y, FULL, MEDIA], Look::Card));
            p.v.push(Item::plain([PAD + 10., y + 10., 56., 56.], Look::Cover(m.cover.clone())));
            let buttons = 34. + 40. + 34. + 8.;
            let label = if m.artist.is_empty() { m.title.clone() } else { format!("{}, {}", m.title, m.artist) };
            p.v.push(Item::new(Part::Track, [PAD + 74., y + 4., FULL - 74. - buttons - 4., MEDIA - 8.], Look::Track { title: m.title.clone(), artist: m.artist.clone() }, label).help("Opens the music card"));
            for (i, (part, (icon, name), can)) in controls(m).into_iter().enumerate() {
                // The middle one is larger.
                let (x, size) = [(0., 32.), (35., 38.), (76., 32.)][i];
                p.v.push(Item::new(part, [PAD + FULL - buttons + x, y + (MEDIA - size) / 2., size, size], if i == 1 { Look::Round(icon) } else { Look::Icon(icon) }, name).disabled(!can));
            }
            p.y += MEDIA + GAP;
        }

        // Only what is in use and says how full it is. The rest is a click away.
        let near: Vec<Item> = s.devices.iter().enumerate().filter_map(|(i, d)| {
            let b = d.battery.filter(|_| d.connected)?;
            Some(row(Part::Device(i as u8), Pic::Glyph(device_icon(d.kind)), &d.name, "", &format!("{b}%"), End::Nothing, format!("{}, battery {b}%", d.name)))
        }).take(2).collect();
        if !near.is_empty() { p.rows(FULL, near) }

        // Windows has no supported way to switch these, so they open its own pages.
        p.v.push(Item::plain([PAD, p.y, FULL, SLIDER], Look::Card));
        for (i, (part, icon, name)) in [(Part::Focus, "\u{E916}", "Focus"), (Part::NightLight, "\u{E793}", "Night light")].into_iter().enumerate() {
            p.v.push(Item::new(part, [PAD + i as f32 * FULL / 2., p.y, FULL / 2., SLIDER], Look::Row { pic: Pic::Glyph(icon), name: name.into(), detail: String::new(), aside: String::new(), end: End::Arrow, line: false }, format!("{name}, opens Windows settings")));
        }
        p.y += SLIDER + GAP;
        p.end()
    }

    fn mute(&self, v: u8, muted: bool, area: [f32; 4]) -> Item { Item::new(Part::Mute, area, Look::Icon(loud(v, muted)), "Mute").state(State::On(muted)) }

    fn sound(&self) -> (Vec<Item>, f32) {
        let s = self.status;
        let mut p = Page::new();
        p.header(View::Sound.name());
        match (self.level(Part::Volume), s.volume) {
            (Some(v), Some(real)) => {
                p.v.push(Item::plain([PAD, p.y, FULL, 98.], Look::Card));
                p.v.push(Item::plain([PAD + 18., p.y + 10., FULL - 36., 40.], Look::Big(v.to_string())));
                p.v.push(self.mute(v, real.muted, [PAD + 8., p.y + 50., 38., 38.]));
                p.v.push(self.slider([PAD + 48., p.y + 50., FULL - 58., 38.], Part::Volume, Kind::Plain, "Volume", v, shown(v, real.muted)));
                p.y += 98. + GAP;
            }
            _ => p.text(FULL, ROW, "No speakers or headphones are connected"),
        }
        p.heading("Playing now", None);
        // Leave room for the outputs, however many apps there are.
        let most = 5.min(((self.room - 420.) / ROW).max(2.) as usize);
        if s.playing.is_empty() { p.text(FULL, ROW, "No app is playing sound") } else {
            let from = p.y;
            let rows = s.playing.iter().take(most).map(|a| row(Part::Said(0), Pic::App(self.icons.get(&a.app.key).cloned()), &a.app.name, "", "", End::Nothing, a.app.name.clone())).collect();
            p.rows(FULL, rows);
            for (i, a) in s.playing.iter().take(most).enumerate() {
                let v = self.level(Part::App(i as u8)).unwrap_or(a.percent);
                p.v.push(self.slider([PAD + 184., from + i as f32 * ROW + 6., FULL - 184. - 8., ROW - 12.], Part::App(i as u8), Kind::Small, &format!("{} volume", a.app.name), v, shown(v, a.muted)));
            }
            // The names end where the sliders begin.
            for i in &mut p.v { if let (Part::Said(_), Look::Row { .. }) = (i.part, &i.look) { i.area[2] = 184. } }
        }
        if !s.outputs.is_empty() {
            p.heading("Listen on", None);
            let rows = s.outputs.iter().take(5).enumerate().map(|(i, o)| {
                let icon = match o.kind { sound::Kind::Speakers => "\u{E7F5}", sound::Kind::Headphones => "\u{E7F6}", sound::Kind::Screen => "\u{E7F4}", sound::Kind::Other => "\u{E767}" };
                if o.current { row(Part::Said(0), Pic::Strong(icon), &o.name, "", "", End::Check, format!("{}, in use", o.name)) }
                // Only Windows can switch.
                else { row(Part::Output(i as u8), Pic::Glyph(icon), &o.name, "", "", End::Arrow, format!("{}. Switch to it in Windows settings", o.name)) }
            }).collect();
            p.rows(FULL, rows);
        }
        p.end()
    }

    fn music(&self) -> (Vec<Item>, f32) {
        let Some(m) = &self.status.media else {
            let mut p = Page::new();
            p.say([PAD + 8., p.y, 200., TITLE], Look::Title("Music".into(), 21.), "Music");
            p.y += TITLE + GAP;
            p.text(348., ROW, "Nothing is playing");
            return p.end();
        };
        let mut p = Page::new();
        let tone = player::tone(m.cover.as_deref());
        for i in player::pieces(m, self.held.filter(|h| h.0 == Part::Seek).map(|h| h.1), self.now) {
            let part = match i.does {
                Some(Does::Previous) => Part::Previous, Some(Does::Play) => Part::Play, Some(Does::Next) => Part::Next, Some(Does::Seek) => Part::Seek,
                Some(Does::Shuffle) => Part::Shuffle, Some(Does::Sound) => Part::Sound, Some(Does::Repeat) => Part::Repeat, None => Part::None,
            };
            let from = p.v.len();
            if part == Part::None && !i.label.is_empty() { p.say(i.area, Look::Player(i.look), i.label) } else { p.v.push(Item::new(part, i.area, Look::Player(i.look), i.label).state(i.state).disabled(i.disabled)) }
            p.v[from].tone = tone;
        }
        (p.v, player::SIZE[1])
    }

    fn today(&self) -> (Vec<Item>, f32) {
        const WIDE: f32 = 388. - 2. * PAD;
        let mut p = Page::new();
        p.say([PAD + 8., p.y + 2., WIDE - 16., 40.], Look::Title(self.names[0].clone(), 27.), format!("Today is {}", self.names[0]));
        p.y += 42. + GAP;

        let weeks = self.month.weeks(self.week.0);
        let grid = 24. + (weeks.len() / 7) as f32 * WEEK;
        p.v.push(Item::plain([PAD, p.y, WIDE, 44. + grid + 8.], Look::Card));
        p.say([PAD + 18., p.y + 6., WIDE - 100., 34.], Look::Strong(self.names[1].clone()), self.names[1].clone());
        p.v.push(Item::new(Part::Earlier, [PAD + WIDE - 76., p.y + 6., 34., 34.], Look::Icon("\u{E76B}"), "Previous month"));
        p.v.push(Item::new(Part::Later, [PAD + WIDE - 40., p.y + 6., 34., 34.], Look::Icon("\u{E76C}"), "Next month"));
        let names = std::array::from_fn(|i| self.week.1[(self.week.0 as usize + i) % 7].clone());
        let today = (self.month.year == self.today.year && self.month.month == self.today.month).then_some(self.today.day);
        p.v.push(Item::plain([PAD + 8., p.y + 42., WIDE - 16., grid], Look::Month { names, weeks, today }));
        p.y += 44. + grid + 8. + GAP;

        let aside = |p: &mut Page, part, text: &str, label: &str| p.v.push(Item::new(part, [PAD + WIDE - 90., p.y - 4., 90., HEADING], Look::Link { icon: "", text: text.into() }, label));
        let foot = HEADING + 4. + PAD;
        match self.notes {
            Notes::Off | Notes::Denied => {
                let (text, button) = if *self.notes == Notes::Off { ("See your notifications here, and copy sign-in codes with one click. Nothing leaves this PC.", "Turn on") } else { ("Windows doesn't let this app read notifications. You can allow it in Windows settings.", "Open settings") };
                p.heading("Notifications", None);
                p.v.push(Item::plain([PAD, p.y, WIDE, 74.], Look::Card));
                p.say([PAD + 14., p.y + 12., WIDE - 150., 52.], Look::Text(text.into()), text);
                p.v.push(Item::new(Part::Allow, [PAD + WIDE - 122., p.y + 18., 108., 38.], Look::Button(button, true), if button == "Turn on" { "Turn on notifications here" } else { "Notification access in Windows settings" }));
                p.y += 74. + GAP;
            }
            Notes::On(all) => {
                if let Some(code) = self.code() {
                    p.heading("Sign-in code", None);
                    p.v.push(Item::plain([PAD, p.y, WIDE, 72.], Look::Card));
                    p.say([PAD + 12., p.y + 12., WIDE - 124., 48.], Look::Digits(code.into()), format!("Sign-in code {}", code.chars().map(|c| c.to_string()).collect::<Vec<_>>().join(" ")));
                    p.v.push(Item::new(Part::Copy, [PAD + WIDE - 98., p.y + 16., 86., 40.], Look::Button(if self.copied { "Copied" } else { "Copy" }, true), if self.copied { "Copied" } else { "Copy the code" }));
                    p.y += 72. + GAP;
                }
                p.heading("Notifications", None);
                if all.is_empty() { p.text(WIDE, ROW, "Nothing new") } else {
                    p.y -= HEADING + 2. - 4.;
                    aside(&mut p, Part::Clear, "Clear all", "Clear all notifications");
                    p.y += HEADING + 2. - 4.;
                    let most = (((self.room - p.y - foot) / (NOTE + 8.)) as usize).clamp(1, 6);
                    for (i, n) in all.iter().take(most).enumerate() {
                        let high = if n.text.chars().count() > 38 { NOTE } else { SHORT };
                        let when = ago(self.now / 1000 - n.at);
                        let title = if n.title.is_empty() { &n.app.name } else { &n.title };
                        p.v.push(Item::new(Part::Note(i as u8), [PAD, p.y, WIDE - 38., high], Look::Note { icon: n.icon.clone(), title: title.clone(), text: n.text.clone(), when: when.clone() }, format!("{}: {title}. {} {when}", n.app.name, n.text)).help("Opens the app"));
                        p.v.insert(p.v.len() - 1, Item::plain([PAD, p.y, WIDE, high], Look::Card));
                        p.v.push(Item::new(Part::Dismiss(i as u8), [PAD + WIDE - 36., p.y + 8., 30., 30.], Look::Icon("\u{E711}"), format!("Dismiss {title}")));
                        p.y += high + 8.;
                    }
                    p.y += GAP - 8.;
                }
            }
        }
        p.v.push(Item::new(Part::Center, [PAD, p.y - 4., WIDE, HEADING + 2.], Look::Link { icon: "\u{E7E7}", text: "Notification center in Windows".into() }, "Notification center in Windows"));
        p.y += HEADING + GAP - 4.;
        p.end()
    }

    /// The newest code, while it is likely to be still good.
    fn code(&self) -> Option<&str> { fresh_code(self.notes, self.now) }
}
pub fn fresh_code(n: &Notes, now: i64) -> Option<&str> {
    let of = |n: &Note| now / 1000 - n.at < FRESH;
    match n { Notes::On(v) => v.iter().filter(|n| of(n)).find_map(|n| n.code.as_deref()), _ => None }
}

fn shown(v: u8, muted: bool) -> String { if muted { format!("{v}%, muted") } else { format!("{v}%") } }
/// A switch, its name, and what the name opens.
type Tile = (Item, Option<(Part, &'static str)>);
type Control = (Part, (&'static str, &'static str), bool);
fn controls(m: &platform::status::Media) -> [Control; 3] {
    let play = if m.playing { ("\u{F8AE}", "Pause") } else { ("\u{F5B0}", "Play") };
    [(Part::Previous, ("\u{E892}", "Previous track"), m.previous), (Part::Play, play, true), (Part::Next, ("\u{E893}", "Next track"), m.next)]
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use platform::sound::{Output, Playing};
    use platform::paired::Device;
    use platform::radio::Air;
    use shell_core::nearby::{Around, Found, Kind as Near, Lock, Near as One, Tie};
    use platform::status::{Battery, Media, Repeat, Volume};
    use shell_core::{apps::App, track::Time};

    const ON: Radio = Radio { on: true, changing: false, locked: false };
    pub const VIEWS: [View; 6] = [View::Panel, View::Sound, View::Networks, View::Devices, View::Music, View::Today];
    const NOW: i64 = 1_798_270_000_000;
    pub fn laptop() -> Status {
        let app = |n: &str, percent| Playing { app: App::new(n, None, None), percent, muted: false };
        let device = |name: &str, kind, connected, battery| Device { name: name.into(), kind, connected, battery };
        Status {
            network: Network::Wifi { bars: 3, internet: true }, wifi_name: Some("Harbour 5".into()), wifi: Some(ON), bluetooth: Some(ON), brightness: Some(67), volume: Some(Volume { percent: 38, muted: false }),
            battery: Some(Battery { percent: 79, plugged_in: false }),
            media: Some(Media { title: "Low Water".into(), artist: "The Tidelines".into(), playing: true, next: true, time: Some(Time { at: 76_000, length: 213_000, seen: NOW, rate: 1000 }), seek: true, shuffle: Some(false), repeat: Some(Repeat::All), ..Default::default() }),
            playing: vec![app("Tidelines", 80), app("Chat", 42)],
            outputs: vec![Output { name: "Speakers".into(), kind: sound::Kind::Speakers, current: true }, Output { name: "Headphones".into(), kind: sound::Kind::Headphones, current: false }],
            devices: vec![device("Headphones", Sort::Audio, true, Some(72)), device("Mouse", Sort::Mouse, true, Some(91)), device("Old phone", Sort::Phone, false, None)], headphones: None,
        }
    }
    pub fn notes(n: u32) -> Notes {
        Notes::On((0..n).map(|i| Note { id: i, app: App::new("Mail", None, None), icon: None, title: format!("Sender {i}"), text: if i == 2 { "The ferry leaves at nine, so meet us at the harbour a little before that".into() } else { "Two new messages".into() }, at: NOW / 1000 - 120 * i as i64, code: (i == 1).then(|| "482913".into()) }).collect())
    }
    /// What is around that laptop.
    pub fn around(view: View) -> Option<List> {
        let one = |name: &str, tie, kind| One { key: name.into(), name: name.into(), tie, kind };
        let net = |name, tie, bars, lock| one(name, tie, Near::Network { bars, lock });
        let device = |name, tie, sort, calls| one(name, tie, Near::Device { sort, calls });
        let (air, all) = match view {
            View::Networks => (Air::Wifi, vec![net("Harbour 5", Tie::Connected, 4, Lock::Password), net("Office", Tie::Known, 3, Lock::Password), net("Tide Cafe", Tie::New, 3, Lock::Open), net("Boathouse", Tie::New, 2, Lock::Password), net("Campus", Tie::New, 2, Lock::Other), net("Lighthouse", Tie::New, 1, Lock::Password), net("Far away", Tie::New, 1, Lock::Password)]),
            View::Devices => (Air::Bluetooth, vec![device("Headphones", Tie::Connected, Sort::Audio, true), device("Mouse", Tie::Connected, Sort::Mouse, false), device("Old phone", Tie::Known, Sort::Phone, false), device("Speaker", Tie::Known, Sort::Audio, true), device("Keyboard", Tie::New, Sort::Keyboard, false)]),
            _ => return None,
        };
        let mut l = List::new(air, 800.);
        l.update(Around { found: Found::List(all), ..Default::default() });
        Some(l)
    }
    /// Shows a view of some state.
    pub fn show<T>(view: View, s: &Status, n: &Notes, held: Held, with: impl FnOnce(&Facts) -> T) -> T {
        let today = Day { year: 2026, month: 12, day: 26 };
        let week = (0, ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].map(String::from));
        with(&Facts { view, status: s, held, notes: n, list: around(view).as_ref(), typing: false, today, month: today, week: &week, names: &["Saturday 26".into(), "December 2026".into()], now: NOW, dark: true, copied: false, icons: &HashMap::new(), room: 800. })
    }
    fn items(view: View, s: &Status, n: &Notes) -> Vec<Item> { show(view, s, n, None, |f| f.layout().0) }
    fn find(v: &[Item], p: Part) -> Option<&Item> { v.iter().find(|i| i.part == p) }

    #[test]
    fn everything_fits_and_nothing_overlaps() {
        let long = "A Name Longer Than Anyone Would Give to Anything";
        let states = [Status::default(), Status { bluetooth: None, ..laptop() }, Status { wifi: None, network: Network::Wired { internet: false }, ..laptop() }, Status { wifi_name: Some(long.into()), network: Network::Wifi { bars: 1, internet: false }, ..laptop() }, laptop(), Status { devices: vec![laptop().devices[2].clone(); 20], playing: vec![laptop().playing[0].clone(); 20], outputs: vec![laptop().outputs[1].clone(); 9], ..laptop() }];
        for (s, n) in states.iter().flat_map(|s| [Notes::Off, Notes::Denied, notes(0), notes(40)].map(|n| (s, n))) {
            for view in VIEWS {
                let (items, wide, height) = show(view, s, &n, None, |f| f.layout());
                assert!(height <= 800., "{view:?} is {height} high");
                let real: Vec<_> = items.iter().filter(|i| i.part != Part::None).collect();
                for (k, a) in real.iter().enumerate() {
                    let [l, t, w, h] = a.area;
                    assert!(l >= PAD && t >= PAD && l + w <= wide - PAD + 0.1 && t + h <= height, "{view:?}: {a:?}");
                    assert!(!a.active() || w >= 28. && h >= 28., "too small to click: {a:?}");
                    assert!(!a.label.is_empty(), "no name: {a:?}");
                    for b in &real[k + 1..] {
                        let [l2, t2, w2, h2] = b.area;
                        assert!(a.part.id() != b.part.id(), "{:?} and {:?} have the same id", a.part, b.part);
                        assert!(l + w <= l2 + 0.1 || l2 + w2 <= l + 0.1 || t + h <= t2 + 0.1 || t2 + h2 <= t + 0.1, "{view:?}: {a:?} covers {b:?}");
                    }
                }
            }
        }
    }
    #[test]
    fn every_part_has_an_id_of_its_own() {
        let ids: Vec<u64> = SINGLE.iter().map(|p| p.id()).collect();
        for (i, a) in ids.iter().enumerate() { assert!(*a > 0 && *a < 100 && !ids[..i].contains(a)) }
        assert!(Part::Dismiss(255).id() < 10_000);
    }
    #[test]
    fn shows_only_what_this_pc_has() {
        let v = items(View::Panel, &Status::default(), &Notes::Off);
        for p in [Part::Network, Part::Dark, Part::Desktop, Part::Focus, Part::NightLight, Part::Settings] { assert!(find(&v, p).is_some(), "{p:?}") }
        for p in [Part::Wifi, Part::Bluetooth, Part::Brightness, Part::Volume, Part::Play, Part::Battery] { assert!(find(&v, p).is_none(), "{p:?}") }
        assert!(find(&items(View::Panel, &laptop(), &Notes::Off), Part::Network).is_none());
    }
    #[test]
    fn switches_tell_the_truth_while_changing() {
        let of = |s: &Status, p| { let v = items(View::Panel, s, &Notes::Off); let i = find(&v, p).unwrap(); (i.label.clone(), i.state.clone(), i.active()) };
        let mut s = laptop();
        assert_eq!(of(&s, Part::Wifi), ("Wi-Fi, Connected to Harbour 5".into(), State::On(true), true));
        s.wifi = Some(Radio { changing: true, ..ON });
        assert_eq!(of(&s, Part::Wifi).0, "Wi-Fi, Turning off");
        assert_eq!(of(&s, Part::Wifi).1, State::On(true));
        (s.wifi, s.network) = (Some(ON), Network::Offline);
        assert_eq!(of(&s, Part::Wifi).0, "Wi-Fi, Not connected");
        s.bluetooth = Some(Radio { locked: true, ..Radio::default() });
        assert!(!of(&s, Part::Bluetooth).2);
    }
    #[test]
    fn names_what_is_connected() {
        let of = |s: &Status, p| { let v = items(View::Panel, s, &Notes::Off); let i = find(&v, p).unwrap(); let Look::Tile { icon, name, detail, on } = i.look.clone() else { panic!() }; (icon, name, detail, on, i.label.clone()) };
        let is = |icon, name: &str, detail: &str, on, label: &str| (icon, name.to_string(), detail.to_string(), on, label.to_string());
        let mut s = laptop();
        assert_eq!(of(&s, Part::Wifi), is(WIFI, "Wi-Fi", "Harbour 5", true, "Wi-Fi, Connected to Harbour 5"));
        assert_eq!(of(&s, Part::Bluetooth), is(BLUETOOTH, "Bluetooth", "Headphones", true, "Bluetooth, On, connected to Headphones, Mouse"));
        s.network = Network::Wifi { bars: 3, internet: false };
        assert_eq!(of(&s, Part::Wifi), is(GLOBE, "Harbour 5", "No internet", true, "Wi-Fi, Connected to Harbour 5, no internet"));
        s.devices.clear();
        assert_eq!(of(&s, Part::Bluetooth).2, "On");
        (s.wifi, s.bluetooth) = (Some(Radio::default()), Some(Radio { changing: true, ..ON }));
        assert_eq!(of(&s, Part::Wifi), is(WIFI, "Wi-Fi", "Off", false, "Wi-Fi, Off"));
        assert_eq!(of(&s, Part::Bluetooth).2, "Turning off");
        (s.wifi, s.network) = (None, Network::Wired { internet: false });
        assert_eq!(of(&s, Part::Network), is(GLOBE, "Network", "No internet", true, "Network, No internet. Opens Windows settings"));
    }
    #[test]
    fn a_dragged_slider_shows_the_chosen_value() {
        let s = laptop();
        let at = |view, held, p| show(view, &s, &Notes::Off, held, |f| find(&f.layout().0, p).unwrap().look.clone());
        assert_eq!(at(View::Panel, Some((Part::Volume, 90)), Part::Volume), Look::Slider(90, Kind::Number));
        assert_eq!(at(View::Panel, Some((Part::Volume, 90)), Part::Brightness), Look::Slider(67, Kind::Number));
        assert_eq!(at(View::Sound, Some((Part::App(1), 7)), Part::App(1)), Look::Slider(7, Kind::Small));
        assert!(matches!(at(View::Music, Some((Part::Seek, 50)), Part::Seek), Look::Player(player::Look::Progress { past, left, .. }) if past == "1:46" && left == "-1:47"));
        assert!(matches!(at(View::Music, None, Part::Seek), Look::Player(player::Look::Progress { past, .. }) if past == "1:16"));
    }
    #[test]
    fn the_number_beside_a_slider_is_not_part_of_it() {
        let v = items(View::Panel, &laptop(), &Notes::Off);
        let i = find(&v, Part::Volume).unwrap();
        let ((l, w), y) = (i.track(), i.area[1] + 20.);
        assert!(i.contains(l, y) && i.contains(l + w, y) && !i.contains(l + w + 14., y));
    }
    #[test]
    fn players_offer_only_what_they_can() {
        let mut s = laptop();
        let v = items(View::Music, &s, &Notes::Off);
        assert!(!find(&v, Part::Previous).unwrap().active() && find(&v, Part::Next).unwrap().active() && find(&v, Part::Seek).is_some());
        assert_eq!(find(&v, Part::Play).unwrap().label, "Pause");
        if let Some(m) = &mut s.media { (m.seek, m.shuffle, m.repeat) = (false, None, None) }
        let v = items(View::Music, &s, &Notes::Off);
        for p in [Part::Seek, Part::Shuffle, Part::Repeat] { assert!(find(&v, p).is_none(), "{p:?}") }
        s.media = None;
        assert!(items(View::Music, &s, &Notes::Off).iter().any(|i| i.label == "Nothing is playing"));
    }
    #[test]
    fn muted_is_said_in_words() {
        let s = Status { volume: Some(Volume { percent: 38, muted: true }), ..laptop() };
        let v = items(View::Panel, &s, &Notes::Off);
        assert_eq!(find(&v, Part::Mute).unwrap().state, State::On(true));
        assert!(matches!(&find(&v, Part::Volume).unwrap().state, State::Range { shown, .. } if shown == "38%, muted"));
    }
    #[test]
    fn a_code_is_offered_only_while_it_is_fresh() {
        let code = |n: &Notes| find(&items(View::Today, &laptop(), n), Part::Copy).is_some();
        assert!(code(&notes(3)) && !code(&notes(1)) && !code(&Notes::Off));
        assert_eq!((fresh_code(&notes(3), NOW), fresh_code(&notes(3), NOW + 600_000)), (Some("482913"), None));
    }
    #[test]
    fn notifications_need_a_yes_first() {
        let button = |n| items(View::Today, &laptop(), &n).iter().find(|i| i.part == Part::Allow).map(|i| i.label.clone());
        assert_eq!(button(Notes::Off).as_deref(), Some("Turn on notifications here"));
        assert_eq!(button(Notes::Denied).as_deref(), Some("Notification access in Windows settings"));
        assert_eq!(button(notes(2)), None);
    }
}
