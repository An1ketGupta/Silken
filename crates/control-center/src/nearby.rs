//! The lists of Wi-Fi networks and Bluetooth devices: what they show, where, and what pressing a row does.
use crate::content::{End, FULL, GAP, Item, Look, PAD, Page, Part, Pic, ROW, device_icon, radio};
use platform::access::State;
use platform::nearby::Do;
use platform::radio::Air;
use platform::status::Status;
use shell_core::edit::Line;
use shell_core::nearby::*;

/// Everything on the page but the list.
const REST: f32 = 160.;
/// Below an open row: a button, a field or a question.
const MORE: f32 = 46.;

/// What belongs to an open row.
enum Extra<'a> { Button(&'static str), Password, Ask(&'a Question) }

/// What pressing something leads to.
pub enum Step { Nothing, /** Draw again. */ Look, /** Put the keyboard into the field. */ Type, Do(Do), /** Only Windows can do it. */ Windows }

pub struct List {
    pub air: Air,
    pub around: Around,
    /// Its height, which stays the same.
    high: f32,
    /// The first row that is visible.
    top: usize,
    /// The key of the open row.
    open: Option<String>,
    pub line: Line,
    /// Shows the password instead of dots.
    plain: bool,
}

/// The same text as dots, with the cursor in the same place.
fn dots(l: &Line) -> Line {
    let n = |byte: usize| l.text()[..byte].chars().count() * '•'.len_utf8();
    let mut d = Line::new(&"•".repeat(l.text().chars().count()));
    d.go_to(n(l.anchor()), false);
    d.go_to(n(l.cursor()), true);
    d
}

impl List {
    /// `room`: the most height there is for the page.
    pub fn new(air: Air, room: f32) -> Self { Self { air, high: ((room - REST) / ROW).floor().clamp(3., 6.) * ROW, around: Around::default(), top: 0, open: None, line: Line::default(), plain: false } }
    /// Whether Windows may be asking the user if we may look. It does that only for networks.
    pub fn waits(&self) -> bool { self.air == Air::Wifi && self.around.found == Found::Waiting }

    fn extra(&self, n: &Near) -> Option<Extra<'_>> {
        if let Some((k, q)) = &self.around.question && *k == n.key { return Some(Extra::Ask(q)) }
        if self.open.as_ref() != Some(&n.key) { return None }
        match (n.kind, n.tie) {
            (_, Tie::Busy) => None,
            (Kind::Network { .. } | Kind::Device { calls: true, .. }, Tie::Connected) => Some(Extra::Button("Disconnect")),
            (Kind::Network { lock: Lock::Password, .. }, _) => Some(Extra::Password),
            (Kind::Network { lock: Lock::Open, .. }, Tie::New) => Some(Extra::Button("Connect")),
            _ => None,
        }
    }
    fn tall(&self, n: &Near) -> f32 { ROW + if self.extra(n).is_some() { MORE } else { 0. } }
    /// The visible rows: which one, and its top inside the list.
    fn rows(&self) -> Vec<(usize, f32)> {
        let (mut y, mut v) = (0., vec![]);
        for (i, n) in self.around.all().iter().enumerate().skip(self.top) {
            let high = self.tall(n);
            if y + high > self.high { break }
            v.push((i, y));
            y += high;
        }
        v
    }
    pub fn visible(&self) -> usize { self.rows().len() }
    pub fn at(&self, row: u8) -> Option<&Near> { self.rows().get(row as usize).and_then(|r| self.around.all().get(r.0)) }
    /// Returns whether it moved.
    pub fn scroll(&mut self, by: i32) -> bool {
        let old = self.top;
        for _ in 0..by.abs() {
            if by < 0 { self.top = self.top.saturating_sub(1) } else if self.rows().last().is_some_and(|r| r.0 + 1 < self.around.all().len()) { self.top += 1 }
        }
        old != self.top
    }
    /// Makes sure that the open row can be seen with all that belongs to it.
    fn reveal(&mut self) {
        let key = self.around.question.as_ref().map(|q| &q.0).or(self.open.as_ref());
        let Some(i) = key.and_then(|k| self.around.all().iter().position(|n| n.key == *k)) else { return };
        self.top = self.top.min(i);
        while self.top < i && !self.rows().iter().any(|r| r.0 == i) { self.top += 1 }
    }

    /// Leaves no empty space at the end of a list that became shorter.
    fn fill_up(&mut self) {
        let ends = |l: &Self| l.rows().last().is_some_and(|r| r.0 + 1 == l.around.all().len());
        while self.top > 0 && ends(self) {
            self.top -= 1;
            if !ends(self) { self.top += 1; return }
        }
    }

    /// Takes what Windows found. Says what to do about it.
    pub fn update(&mut self, new: Around) -> Step {
        let old = std::mem::replace(&mut self.around, new);
        self.top = self.top.min(self.around.all().len().saturating_sub(1));
        self.fill_up();
        let (problem, question) = (self.around.problem.clone(), self.around.question.clone());
        if question != old.question {
            self.line.clear();
            self.reveal();
            if matches!(question, Some((_, Question::Enter))) { return Step::Type }
        }
        if let Some((k, Problem::Password)) = &problem && old.problem != problem {
            // The password may only have a typing error, so it is still there.
            if self.open.as_ref() != Some(k) { self.line.clear() }
            self.open = Some(k.clone());
            self.line.select_all();
            self.reveal();
            return Step::Type;
        }
        // It worked, so its row has nothing more to ask.
        let done = |k: &String| self.around.get(k).is_none_or(|n| n.tie == Tie::Connected && old.get(k).is_some_and(|o| o.tie != Tie::Connected));
        if self.open.as_ref().is_some_and(done) { self.shut(); }
        Step::Look
    }

    /// Closes the open row. False if there was none.
    pub fn shut(&mut self) -> bool { self.line.clear(); self.plain = false; self.open.take().is_some() }

    pub fn press(&mut self, part: Part) -> Step {
        match part {
            Part::Row(i) => {
                let Some(n) = self.at(i).cloned() else { return Step::Nothing };
                if self.open.as_ref() == Some(&n.key) { self.shut(); return Step::Look }
                self.shut();
                let mut open = |then| { self.open = Some(n.key.clone()); self.reveal(); then };
                match (n.kind, n.tie) {
                    (_, Tie::Busy) => Step::Nothing,
                    (Kind::Network { .. } | Kind::Device { calls: true, .. }, Tie::Connected) => open(Step::Look),
                    (Kind::Network { .. } | Kind::Device { calls: true, .. }, Tie::Known) => Step::Do(Do::Connect(n.key)),
                    (Kind::Network { lock: Lock::Password, .. }, _) => open(Step::Type),
                    // Anyone can offer an open network, so joining one takes a second step.
                    (Kind::Network { lock: Lock::Open, .. }, _) => open(Step::Look),
                    (Kind::Network { lock: Lock::Other, .. }, _) => Step::Windows,
                    (Kind::Device { .. }, Tie::New) => Step::Do(Do::Pair(n.key)),
                    (Kind::Device { .. }, _) => Step::Nothing,
                }
            }
            Part::Reveal => { self.plain = !self.plain; Step::Type }
            Part::No => Step::Do(Do::Answer(None)),
            Part::Act => {
                match &self.around.question {
                    Some((_, Question::Same(_))) => return Step::Do(Do::Answer(Some(String::new()))),
                    Some((_, Question::Enter)) => return if self.line.is_empty() { Step::Nothing } else { Step::Do(Do::Answer(Some(self.line.text().into()))) },
                    _ => {}
                }
                let Some(n) = self.open.as_ref().and_then(|k| self.around.get(k)).cloned() else { return Step::Nothing };
                match self.extra(&n) {
                    Some(Extra::Button("Disconnect")) => { self.shut(); Step::Do(Do::Disconnect(n.key)) }
                    Some(Extra::Button(_)) => Step::Do(Do::Connect(n.key)),
                    Some(Extra::Password) if is_password(self.line.text()) => Step::Do(Do::Join(n.key, self.line.text().into())),
                    _ => Step::Nothing,
                }
            }
            _ => Step::Nothing,
        }
    }

    /// Whether the text in the field must not be copied.
    pub fn secret(&self) -> bool { !self.plain && !matches!(self.around.question, Some((_, Question::Enter))) }
    /// Puts the cursor where the shown text was clicked.
    pub fn click_text(&mut self, byte: usize) {
        let at = if self.secret() { self.line.text().char_indices().nth(byte / '•'.len_utf8()).map_or(self.line.text().len(), |c| c.0) } else { byte };
        self.line.go_to(at, false);
    }
    pub fn shown(&self) -> Line { if self.secret() { dots(&self.line) } else { self.line.clone() } }

    fn detail(&self, n: &Near, s: &Status) -> String {
        let problem = self.around.problem.as_ref().filter(|p| p.0 == n.key).map(|p| p.1);
        match (problem, n.kind, n.tie) {
            (_, Kind::Network { .. }, Tie::Busy) => "Connecting",
            (_, Kind::Device { .. }, Tie::Busy) => "One moment",
            (_, Kind::Device { .. }, Tie::Connected) => match self.battery(n, s) { Some(b) => return format!("Connected, {b}% battery"), None => "Connected" },
            (_, _, Tie::Connected) => "Connected",
            (Some(Problem::Password), ..) => "Couldn't connect. Check the password",
            (Some(Problem::Pair), ..) => "Couldn't pair. Is it in pairing mode?",
            (Some(Problem::Connect), Kind::Device { .. }, _) => "Couldn't connect. Is it on and nearby?",
            (Some(Problem::Connect), ..) => "Couldn't connect",
            (_, Kind::Network { .. }, Tie::Known) => "Saved",
            (_, Kind::Network { lock: Lock::Open, .. }, _) => "Open, no password",
            (_, Kind::Network { lock: Lock::Password, .. }, _) => "Needs a password",
            (_, Kind::Network { lock: Lock::Other, .. }, _) => "Set up in Windows",
            (_, Kind::Device { calls: true, .. }, Tie::Known) => "Not connected",
            (_, Kind::Device { .. }, Tie::Known) => "Connects when you use it",
            (_, Kind::Device { .. }, Tie::New) => "New. Choose it to pair",
        }.into()
    }
    /// Batteries come from another search, which knows devices only by name. Two with the same name would get each other's.
    fn battery(&self, n: &Near, s: &Status) -> Option<u8> {
        let only = self.around.all().iter().filter(|o| o.name == n.name).count() == 1;
        s.devices.iter().find(|d| only && d.connected && d.name == n.name)?.battery
    }

    fn row(&self, p: &mut Page, i: usize, n: &Near, area: [f32; 4], s: &Status) {
        let detail = self.detail(n, s);
        let (icon, locked, signal) = match n.kind {
            Kind::Network { bars, lock } => (["\u{E872}", "\u{E873}", "\u{E874}", "\u{E701}"][bars.clamp(1, 4) as usize - 1], lock != Lock::Open, format!(", signal {bars} of 4")),
            Kind::Device { sort, .. } => (device_icon(sort), false, String::new()),
        };
        let on = n.tie == Tie::Connected;
        let label = format!("{}, {detail}{signal}", n.name);
        let look = Look::Row { pic: if on { Pic::Strong(icon) } else { Pic::Glyph(icon) }, name: n.name.clone(), detail, aside: String::new(), end: if on { End::Check } else if locked { End::Lock } else { End::Nothing }, line: i > 0 };
        // Some can only be read: those in the middle of something, and those that connect by themselves.
        if n.tie == Tie::Busy || matches!(n.kind, Kind::Device { calls: false, .. }) && n.tie != Tie::New { p.say(area, look, label) } else { p.v.push(Item::new(Part::Row(i as u8), area, look, label)) }
    }

    /// Everything on the page, and its height. `typing`: the keyboard is in the field.
    pub fn layout(&self, s: &Status, typing: bool) -> (Vec<Item>, f32) {
        let (name, things, heading, part, switch) = match self.air { Air::Wifi => ("Wi-Fi", "networks", "Networks", Part::Wifi, s.wifi), Air::Bluetooth => ("Bluetooth", "devices", "Devices", Part::Bluetooth, s.bluetooth) };
        let mut p = Page::new();
        p.header(name);
        if let Some(r) = switch {
            p.rows(FULL, vec![Item::new(part, [0.; 4], Look::Switch { name: radio(r, "On"), on: r.on }, format!("{name}, {}", radio(r, "On"))).state(State::On(r.on)).disabled(r.locked)]);
        }
        if switch.is_some_and(|r| !r.on) { p.text(FULL, ROW, &format!("Turn on {name} to see {things}")); return p.end() }
        p.heading(heading, None);
        if self.around.found == Found::Denied {
            const WHY: &str = "Windows shows networks only to apps that may use your location. We use it for nothing else.";
            p.v.push(Item::plain([PAD, p.y, FULL, 92.], Look::Card));
            p.say([PAD + 14., p.y + 12., FULL - 160., 70.], Look::Text(WHY.into()), WHY);
            p.v.push(Item::new(Part::Location, [PAD + FULL - 134., p.y + 27., 120., 38.], Look::Button("Open settings", true), "Location settings in Windows"));
            p.y += 92. + GAP;
            return p.end();
        }
        let top = p.y;
        let note = match &self.around.found {
            Found::List(l) if !l.is_empty() => None,
            Found::List(_) if !self.around.searching => Some(format!("No {things} found")),
            Found::Waiting if self.air == Air::Wifi => Some("Looking for networks. If Windows asks about your location, it is for this list.".into()),
            _ => Some(format!("Looking for {things}")),
        };
        if let Some(n) = note { p.text(FULL, if n.len() > 45 { 56. } else { ROW }, &n) } else {
            let (rows, all) = (self.rows(), self.around.all());
            let high = rows.last().map_or(0., |(n, y)| y + self.tall(&all[*n]));
            p.v.push(Item::plain([PAD, top, FULL, high], Look::Card));
            for (i, (n, y)) in rows.iter().enumerate() {
                let near = &all[*n];
                self.row(&mut p, i, near, [PAD, top + y, FULL, ROW], s);
                if let Some(e) = self.extra(near) { self.below(&mut p, &e, top + y + ROW, typing) }
            }
            let (n, shown) = (all.len(), rows.len());
            if shown < n {
                let bar = high * shown as f32 / n as f32;
                p.v.push(Item::plain([PAD + FULL + 4., top + (high - bar) * self.top as f32 / (n - shown) as f32, 3., bar], Look::Bar));
            }
        }
        // Always the same, so the panel doesn't jump while things are found.
        p.y = top + self.high + GAP;
        p.end()
    }

    fn below(&self, p: &mut Page, e: &Extra, y: f32, typing: bool) {
        let (left, right, high) = (PAD + 12., PAD + FULL - 12., 34.);
        let button = |part, x: f32, w, text: &'static str, main| Item::new(part, [x, y, w, high], Look::Button(text, main), text);
        let field = |until: f32, secret, hint: &'static str| {
            let line = self.shown();
            Item::new(Part::Field, [left, y, until - left, high], Look::Field { line: line.clone(), hint: hint.into(), typing, secret }, hint).state(State::Text { line, hint: hint.into() })
        };
        let says = |p: &mut Page, s: String, until: f32| p.say([left, y, until - left, high], Look::Text(s.clone()), s);
        match e {
            Extra::Button(text) => p.v.push(button(Part::Act, right - 108., 108., text, *text == "Connect")),
            Extra::Password => {
                p.v.push(field(right - 142., self.secret(), "Password"));
                p.v.push(Item::new(Part::Reveal, [right - 138., y, high, high], Look::Icon(if self.plain { "\u{ED1A}" } else { "\u{E7B3}" }), "Show password").state(State::On(self.plain)));
                p.v.push(button(Part::Act, right - 98., 98., "Connect", true).disabled(!is_password(self.line.text())));
            }
            Extra::Ask(Question::Same(pin)) => {
                says(p, format!("Does it show {pin}?"), right - 140.);
                p.v.push(button(Part::No, right - 136., 64., "No", false));
                p.v.push(button(Part::Act, right - 64., 64., "Yes", true));
            }
            Extra::Ask(Question::Show(pin)) => says(p, format!("Type {pin} on it, then Enter"), right),
            Extra::Ask(Question::Enter) => {
                p.v.push(field(right - 156., false, "Its PIN"));
                p.v.push(button(Part::No, right - 148., 78., "Cancel", false));
                p.v.push(button(Part::Act, right - 64., 64., "Pair", true).disabled(self.line.is_empty()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn on(on: bool) -> Status { let r = Some(platform::radio::Radio { on, changing: false, locked: false }); Status { wifi: r, bluetooth: r, ..Default::default() } }
    fn net(name: &str, tie: Tie, lock: Lock) -> Near { Near { key: name.into(), name: name.into(), tie, kind: Kind::Network { bars: 3, lock } } }
    fn page(l: Vec<Near>) -> List { let mut p = List::new(Air::Wifi, 800.); p.update(Around { found: Found::List(l), ..Default::default() }); p }
    fn many() -> Vec<Near> { (0..15).map(|i| net(&format!("n{i}"), Tie::New, Lock::Password)).collect() }
    fn has(p: &List, part: Part) -> bool { p.layout(&on(true), false).0.iter().any(|i| i.part == part) }
    fn device(p: &mut List, q: Question) -> Step { p.update(Around { found: Found::List(vec![Near { key: "d".into(), name: "d".into(), tie: Tie::Busy, kind: Kind::Device { sort: Sort::Other, calls: false } }]), question: Some(("d".into(), q)), ..Default::default() }) }

    fn check(p: &List, radio: bool) {
        let (items, height) = p.layout(&on(radio), true);
        let real: Vec<_> = items.iter().filter(|i| i.part != Part::None).collect();
        for (n, a) in real.iter().enumerate() {
            let [l, t, w, h] = a.area;
            assert!(l >= PAD && t >= PAD && l + w <= PAD + FULL + 0.1 && t + h <= height, "{a:?}");
            assert!(!a.active() || w >= 28. && h >= 28., "too small to click: {a:?}");
            assert!(!a.label.is_empty() && real[n + 1..].iter().all(|b| a.part.id() != b.part.id()), "{a:?}");
            for b in &real[n + 1..] {
                let [l2, t2, w2, h2] = b.area;
                assert!(l + w <= l2 + 0.1 || l2 + w2 <= l + 0.1 || t + h <= t2 + 0.1 || t2 + h2 <= t + 0.1, "{a:?} covers {b:?}");
            }
        }
    }
    #[test]
    fn every_state_fits_and_the_height_stays_while_looking() {
        let mut p = page(many());
        let height = p.layout(&on(true), false).1;
        check(&p, true);
        p.press(Part::Row(5));
        check(&p, true);
        for around in [Around::default(), Around { found: Found::List(vec![]), ..Default::default() }, Around { found: Found::Denied, ..Default::default() }] {
            let denied = around.found == Found::Denied;
            p.update(around);
            check(&p, true);
            check(&p, false);
            // Without the right to look, nothing will come that needs the space.
            assert!(denied || p.layout(&on(true), false).1 == height);
        }
        for q in [Question::Same("123456".into()), Question::Show("123456".into()), Question::Enter] { device(&mut p, q); check(&p, true) }
    }
    #[test]
    fn the_last_row_moves_up_when_it_opens() {
        let mut p = page(many());
        let last = p.visible() as u8 - 1;
        let name = p.at(last).unwrap().name.clone();
        assert!(matches!(p.press(Part::Row(last)), Step::Type));
        assert!((0..p.visible() as u8).any(|i| p.at(i).unwrap().name == name) && has(&p, Part::Field));
        assert!(p.shut() && !p.shut() && !has(&p, Part::Field));
        while p.scroll(1) {}
        assert_eq!(p.at(p.visible() as u8 - 1).unwrap().name, "n14");
        assert!(p.scroll(-100) && p.at(0).unwrap().name == "n0");
    }
    #[test]
    fn a_list_that_gets_shorter_leaves_no_gap() {
        let mut p = page(many());
        let full = p.visible();
        while p.scroll(1) {}
        let now = |n| Around { found: Found::List(many().into_iter().take(n).collect()), ..Default::default() };
        p.update(now(9));
        assert_eq!((p.visible(), p.at(full as u8 - 1).unwrap().name.as_str()), (full, "n8"));
        p.update(now(2));
        assert_eq!((p.visible(), p.top), (2, 0));
    }
    #[test]
    fn only_the_question_about_networks_keeps_the_panel_open() {
        assert!(List::new(Air::Wifi, 800.).waits() && !List::new(Air::Bluetooth, 800.).waits() && !page(vec![]).waits());
    }
    #[test]
    fn what_pressing_a_network_does() {
        let mut p = page(vec![net("home", Tie::Connected, Lock::Password), net("work", Tie::Known, Lock::Password), net("cafe", Tie::New, Lock::Open), net("shop", Tie::New, Lock::Password), net("uni", Tie::New, Lock::Other)]);
        // Never leaves a network at the first press.
        assert!(matches!(p.press(Part::Row(0)), Step::Look));
        assert!(matches!(p.press(Part::Act), Step::Do(Do::Disconnect(k)) if k == "home"));
        assert!(matches!(p.press(Part::Row(1)), Step::Do(Do::Connect(k)) if k == "work"));
        assert!(matches!(p.press(Part::Row(2)), Step::Look));
        assert!(matches!(p.press(Part::Act), Step::Do(Do::Connect(k)) if k == "cafe"));
        assert!(matches!(p.press(Part::Row(3)), Step::Type));
        p.line.insert("short");
        assert!(matches!(p.press(Part::Act), Step::Nothing));
        p.line.insert(" but longer");
        assert!(matches!(p.press(Part::Act), Step::Do(Do::Join(k, w)) if k == "shop" && w == "short but longer"));
        assert!(matches!(p.press(Part::Row(4)), Step::Windows) && p.line.is_empty());
    }
    #[test]
    fn a_wrong_password_can_be_corrected_and_a_right_one_is_forgotten() {
        let mut p = page(vec![net("shop", Tie::New, Lock::Password)]);
        p.press(Part::Row(0));
        p.line.insert("12345678");
        let now = |tie, problem: Option<Problem>| Around { found: Found::List(vec![net("shop", tie, Lock::Password)]), problem: problem.map(|x| ("shop".into(), x)), ..Default::default() };
        p.update(now(Tie::Busy, None));
        assert!(!has(&p, Part::Field));
        assert!(matches!(p.update(now(Tie::New, Some(Problem::Password))), Step::Type));
        assert_eq!((has(&p, Part::Field), p.line.selected()), (true, "12345678"));
        p.update(now(Tie::Busy, None));
        p.update(now(Tie::Connected, None));
        assert!(p.line.is_empty() && p.open.is_none());
    }
    #[test]
    fn the_password_is_never_in_what_is_drawn_or_read_out() {
        let mut p = page(vec![net("shop", Tie::New, Lock::Password)]);
        p.press(Part::Row(0));
        p.line.insert("sécret-word");
        assert!(!format!("{:?}", p.layout(&on(true), true)).contains("-word"));
        p.click_text(2 * '•'.len_utf8());
        assert_eq!((p.line.cursor(), p.shown().cursor()), (3, 2 * '•'.len_utf8()));
        p.press(Part::Reveal);
        assert!(format!("{:?}", p.layout(&on(true), true)).contains("sécret-word"));
    }
    #[test]
    fn a_device_gets_its_answer() {
        let mut p = List::new(Air::Bluetooth, 800.);
        assert!(matches!(device(&mut p, Question::Same("123456".into())), Step::Look));
        assert!(matches!(p.press(Part::Act), Step::Do(Do::Answer(Some(s))) if s.is_empty()));
        assert!(matches!(p.press(Part::No), Step::Do(Do::Answer(None))));
        assert!(matches!(device(&mut p, Question::Enter), Step::Type) && matches!(p.press(Part::Act), Step::Nothing));
        p.line.insert("0000");
        assert!(matches!(p.press(Part::Act), Step::Do(Do::Answer(Some(s))) if s == "0000"));
    }
    #[test]
    fn a_small_screen_gets_a_shorter_list() {
        for room in [300., 420., 480., 800.] { let mut p = List::new(Air::Wifi, room); p.update(Around { found: Found::List(many()), ..Default::default() }); check(&p, true); assert!(p.layout(&on(true), false).1 <= room.max(REST + 3. * ROW)) }
    }
    #[test]
    fn a_battery_belongs_to_one_device_only() {
        let near = |key: &str, tie| Near { key: key.into(), name: "Buds".into(), tie, kind: Kind::Device { sort: Sort::Audio, calls: true } };
        let s = Status { devices: vec![platform::paired::Device { name: "Buds".into(), kind: Sort::Audio, connected: true, battery: Some(72) }], ..on(true) };
        let says = |l: Vec<Near>| { let mut p = List::new(Air::Bluetooth, 800.); p.update(Around { found: Found::List(l), ..Default::default() }); p.layout(&s, false).0.iter().any(|i| i.label.contains("72%")) };
        assert!(says(vec![near("a", Tie::Connected)]) && !says(vec![near("a", Tie::Known)]) && !says(vec![near("a", Tie::Connected), near("b", Tie::Connected)]));
    }
}
