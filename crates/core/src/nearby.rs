//! Wi-Fi networks and Bluetooth devices, as the Control Center lists them.
use std::fmt::Write;

/// How a network is protected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lock { Open, Password, /** Work or school accounts and other kinds that only Windows can set up. */ Other }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort { Audio, Mouse, Keyboard, Phone, Computer, Game, #[default] Other }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Network { /** 1 to 4. */ bars: u8, lock: Lock },
    /// `calls`: we can connect it. The others connect by themselves when they are used.
    Device { sort: Sort, calls: bool },
}

/// In the order in which they are listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tie { Connected, /** Connecting, pairing or letting go. */ Busy, /** Saved or paired. */ Known, New }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Near { /** Tells it from the others. */ pub key: String, pub name: String, pub tie: Tie, pub kind: Kind }

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Found { /** No answer yet. Windows may be asking the user for permission. */ #[default] Waiting, /** Windows doesn't let us look, because the user said no to it. */ Denied, List(Vec<Near>) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem { /** Perhaps because of the password. */ Password, Connect, Pair }

/// What a device wants to know before it pairs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Question { /** Does it show this number? */ Same(String), /** This has to be typed on it. */ Show(String), /** It has a number of its own. */ Enter }

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Around { pub found: Found, pub searching: bool, /** With the key of what it is about. */ pub problem: Option<(String, Problem)>, pub question: Option<(String, Question)> }

impl Around {
    pub fn all(&self) -> &[Near] { if let Found::List(l) = &self.found { l } else { &[] } }
    pub fn get(&self, key: &str) -> Option<&Near> { self.all().iter().find(|n| n.key == key) }
}

pub fn bars(quality: u32) -> u8 { match quality { 0..=24 => 1, 25..=49 => 2, 50..=74 => 3, _ => 4 } }

/// Keeps everything where the user last saw it, and adds what is new at the end. Otherwise a click could hit
/// something that has just moved there.
pub fn settle(old: &[Near], mut new: Vec<Near>) -> Vec<Near> {
    let strength = |n: &Near| match n.kind { Kind::Network { bars, .. } => bars, Kind::Device { .. } => 0 };
    let place = |n: &Near| old.iter().position(|o| o.key == n.key).unwrap_or(old.len());
    new.sort_by(|a, b| (place(a), a.tie, strength(b)).cmp(&(place(b), b.tie, strength(a))).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    new
}

/// Whether Windows would accept it as a Wi-Fi password: 8 to 63 characters, or a key of 64 digits.
pub fn is_password(s: &str) -> bool {
    s.chars().all(|c| (' '..='~').contains(&c)) && (8..=63).contains(&s.len()) || is_key(s)
}
fn is_key(s: &str) -> bool { s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()) }

/// The two words Windows uses for a kind of protection, such as WPA2PSK and AES.
pub type Method = (&'static str, &'static str);

fn escape(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }

/// What Windows calls a WLAN profile. Without a password for networks that need none.
pub fn profile(name: &str, ssid: &[u8], (authentication, encryption): Method, password: Option<&str>) -> String {
    let hex = ssid.iter().fold(String::new(), |mut s, b| { let _ = write!(s, "{b:02X}"); s });
    let key = password.map_or(String::new(), |p| format!("<sharedKey><keyType>{}</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>", if is_key(p) { "networkKey" } else { "passPhrase" }, escape(p)));
    format!("<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{}</name><SSIDConfig><SSID><hex>{hex}</hex></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>auto</connectionMode><MSM><security><authEncryption><authentication>{authentication}</authentication><encryption>{encryption}</encryption><useOneX>false</useOneX></authEncryption>{key}</security></MSM></WLANProfile>", escape(name))
}

/// What Windows says a device is, such as "Audio.Headphone".
pub fn sort(categories: &[String]) -> Sort {
    let has = |part: &str| categories.iter().any(|c| c.to_lowercase().contains(part));
    if has("audio") || has("headphone") || has("headset") || has("speaker") { Sort::Audio }
    else if has("mouse") { Sort::Mouse }
    else if has("keyboard") { Sort::Keyboard }
    else if has("gam") { Sort::Game }
    else if has("phone") { Sort::Phone }
    else if has("computer") { Sort::Computer }
    else { Sort::Other }
}

/// A device as one of its two radios shows it. Many have both, and must be listed once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen { pub near: Near, /** Its Bluetooth address. */ pub address: String, /** The same for everything that belongs to one paired device, or empty. */ pub body: String }

/// One entry for each device, preferring the side that is connected or paired.
pub fn once(mut all: Vec<Seen>) -> Vec<Near> {
    all.sort_by_key(|s| (s.near.tie, !matches!(s.near.kind, Kind::Device { calls: true, .. })));
    let mut kept: Vec<Seen> = vec![];
    for s in all {
        let twin = |k: &&mut Seen| k.address == s.address || !s.body.is_empty() && k.body == s.body || s.near.tie == Tie::New && k.near.name == s.near.name;
        match kept.iter_mut().find(twin) {
            // The other side may know better what it is.
            Some(k) => if let (Kind::Device { sort, .. }, Kind::Device { sort: other, .. }) = (&mut k.near.kind, s.near.kind) && *sort == Sort::Other { *sort = other },
            None => kept.push(s),
        }
    }
    kept.into_iter().map(|s| s.near).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn net(name: &str, tie: Tie, bars: u8) -> Near { Near { key: name.into(), name: name.into(), tie, kind: Kind::Network { bars, lock: Lock::Password } } }
    fn seen(name: &str, tie: Tie, address: &str, body: &str, sort: Sort) -> Seen { Seen { near: Near { key: format!("{name}{address}{body}"), name: name.into(), tie, kind: Kind::Device { sort, calls: false } }, address: address.into(), body: body.into() } }
    fn names(v: &[Near]) -> Vec<&str> { v.iter().map(|n| n.name.as_str()).collect() }

    #[test]
    fn the_first_list_is_sorted_and_later_ones_stay_put() {
        let first = settle(&[], vec![net("far", Tie::New, 1), net("near", Tie::New, 4), net("home", Tie::Connected, 2), net("work", Tie::Known, 1)]);
        assert_eq!(names(&first), ["home", "work", "near", "far"]);
        let next = settle(&first, vec![net("cafe", Tie::New, 4), net("far", Tie::Connected, 4), net("near", Tie::New, 1), net("home", Tie::Known, 1)]);
        assert_eq!(names(&next), ["home", "near", "far", "cafe"]);
    }
    #[test]
    fn passwords() {
        for good in ["12345678", "a <b> & \"c\"", &"x".repeat(63), &"0aF9".repeat(16)] { assert!(is_password(good), "{good}") }
        for bad in ["", "1234567", "pässword", &"x".repeat(64), &"0".repeat(65)] { assert!(!is_password(bad), "{bad}") }
    }
    #[test]
    fn names_and_passwords_cannot_change_the_profile() {
        let p = profile("A&B</name>", b"A&B", ("WPA2PSK", "AES"), Some("<x>&\"12345"));
        assert!(p.contains("<name>A&amp;B&lt;/name&gt;</name>") && p.contains("<hex>412642</hex>"), "{p}");
        assert!(p.contains("<keyType>passPhrase</keyType>") && p.contains("<keyMaterial>&lt;x&gt;&amp;&quot;12345</keyMaterial>"), "{p}");
        assert!(profile("a", b"a", ("WPA2PSK", "AES"), Some(&"0".repeat(64))).contains("networkKey"));
        assert!(!profile("a", b"a", ("open", "none"), None).contains("sharedKey"));
    }
    #[test]
    fn a_device_with_two_radios_is_listed_once() {
        let l = once(vec![
            seen("Buds", Tie::New, "1", "", Sort::Audio), seen("Buds", Tie::Connected, "2", "b", Sort::Other),
            seen("Pad", Tie::Known, "3", "c", Sort::Other), seen("Pad", Tie::Known, "4", "c", Sort::Mouse),
            // Two of the same model, both paired.
            seen("Key", Tie::Known, "5", "d", Sort::Keyboard), seen("Key", Tie::Known, "6", "e", Sort::Keyboard),
        ]);
        assert_eq!(names(&l), ["Buds", "Pad", "Key", "Key"]);
        assert_eq!([l[0].tie, l[1].tie], [Tie::Connected, Tie::Known]);
        assert_eq!([l[0].kind, l[1].kind], [Kind::Device { sort: Sort::Audio, calls: false }, Kind::Device { sort: Sort::Mouse, calls: false }]);
    }
    #[test]
    fn kinds_of_devices() {
        let s = |c: &str| sort(&[c.to_string()]);
        assert_eq!([s("Audio.Headphone"), s("Input.Mouse"), s("Input.Keyboard"), s("Communication.Phone.Smartphone"), s("Input.Gaming"), s("Computer.Laptop"), s("Other")],
            [Sort::Audio, Sort::Mouse, Sort::Keyboard, Sort::Phone, Sort::Game, Sort::Computer, Sort::Other]);
        assert_eq!(sort(&[]), Sort::Other);
    }
}
