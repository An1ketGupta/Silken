use super::*;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

const GOOD: &str = r#"{"id":"lki_1","business_id":"bus_1","name":"x","license_key_id":"lic_1","created_at":"2026-01-01T00:00:00Z","product":{"product_id":"pdt_1","name":"Shell"},"customer":{"customer_id":"c","name":"Ann","email":"ann@example.com"}}"#;
/// The real answer for a key that doesn't exist, from the provider's test server on 25 December 2026.
const MISSING: &str = r#"{"code":"NOT_FOUND","message":"The requested resource could not be found."}"#;

type Seen = Arc<Mutex<Vec<String>>>;
/// A shop on this PC that gives these answers in turn, and notes what it was asked.
fn shop(answers: Vec<(u32, &'static str)>) -> (Shop, Seen) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let (at, seen) = (l.local_addr().unwrap(), Seen::default());
    let notes = seen.clone();
    std::thread::spawn(move || for (status, body) in answers {
        let (mut s, _) = l.accept().unwrap();
        let (mut all, mut part) = (vec![], [0; 2048]);
        let text = loop {
            let n = s.read(&mut part).unwrap();
            all.extend_from_slice(&part[..n]);
            let t = String::from_utf8_lossy(&all).into_owned();
            let long = t.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ").and_then(|n| n.trim().parse::<usize>().ok())).unwrap_or(0);
            if n == 0 || t.split_once("\r\n\r\n").is_some_and(|(_, b)| b.len() >= long) { break t }
        };
        notes.lock().unwrap().push(text);
        let more = if status == 302 { "Location: http://127.0.0.1:9/\r\n" } else { "" };
        write!(s, "HTTP/1.1 {status} X\r\n{more}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    });
    (Shop { server: format!("http://{at}"), business: "bus_1".into(), product: "pdt_1".into() }, seen)
}
fn activate(status: u32, body: &'static str) -> Reply { super::shop::activate(&shop(vec![(status, body)]).0, "KEY-12345", "device") }

#[test]
fn activating_sends_only_the_key_and_a_random_name() {
    let (s, seen) = shop(vec![(201, GOOD)]);
    assert_eq!(super::shop::activate(&s, "KEY-12345", "device"), Reply::Activated { key: "KEY-12345".into(), instance: "lki_1".into() });
    let asked = seen.lock().unwrap()[0].clone();
    assert!(asked.starts_with("POST /licenses/activate HTTP/1.1") && asked.contains("Content-Type: application/json"), "{asked}");
    assert_eq!(serde_json::from_str::<serde_json::Value>(asked.split_once("\r\n\r\n").unwrap().1).unwrap(), serde_json::json!({ "license_key": "KEY-12345", "name": "device" }));
    for private in ["COMPUTERNAME", "USERNAME"] { if let Ok(v) = std::env::var(private) { assert!(!asked.to_lowercase().contains(&v.to_lowercase()), "sends {private}") } }
}
#[test]
fn every_refusal_is_told_apart() {
    assert_eq!(activate(404, MISSING), Reply::Unknown);
    assert_eq!(activate(403, r#"{"code":"LICENSE_KEY_INACTIVE","message":""}"#), Reply::Refused);
    assert_eq!(activate(422, r#"{"code":"LICENSE_KEY_LIMIT_REACHED","message":""}"#), Reply::InUse);
    // Hotel sign-in pages, broken proxies, redirects and the shop's own trouble are not answers.
    for (status, body) in [(200, "<html>Sign in</html>"), (403, "<html>"), (404, ""), (302, ""), (500, r#"{"code":"INTERNAL"}"#), (429, r#"{"code":"SLOW_DOWN"}"#)] { assert_eq!(activate(status, body), Reply::Unreachable, "{status} {body}") }
}
#[test]
fn a_key_of_another_product_is_refused_and_given_back() {
    for other in [r#"{"id":"lki_9","business_id":"bus_1","product":{"product_id":"pdt_2"}}"#, r#"{"id":"lki_9","business_id":"bus_2","product":{"product_id":"pdt_1"}}"#, r#"{"id":"lki_9","business_id":"bus_1","product":null}"#] {
        let (s, seen) = shop(vec![(201, other), (200, "")]);
        assert_eq!(super::shop::activate(&s, "KEY-12345", "device"), Reply::Foreign);
        let seen = seen.lock().unwrap();
        assert!(seen[1].starts_with("POST /licenses/deactivate") && seen[1].contains("lki_9"));
    }
}
#[test]
fn checking_and_deactivating() {
    let check = |status, body| super::shop::check(&shop(vec![(status, body)]).0, "KEY-12345", "lki_1");
    assert_eq!((check(200, r#"{"valid":true}"#), check(200, r#"{"valid":false}"#)), (Reply::Valid, Reply::Refused));
    for (status, body) in [(200, "<html>"), (404, MISSING), (500, r#"{"valid":false}"#)] { assert_eq!(check(status, body), Reply::Unreachable) }
    let off = |status, body| super::shop::deactivate(&shop(vec![(status, body)]).0, "KEY-12345", "lki_1");
    assert_eq!((off(200, ""), off(404, MISSING), off(500, "")), (Reply::Deactivated, Reply::Unknown, Reply::Unreachable));
}
#[test]
fn without_a_connection_nothing_is_lost() {
    let s = Shop { server: "http://127.0.0.1:9".into(), business: "bus_1".into(), product: "pdt_1".into() };
    assert_eq!(super::shop::check(&s, "KEY-12345", "lki_1"), Reply::Unreachable);
}

struct Folder(PathBuf);
impl Folder { fn new(name: &str) -> Self { let d = std::env::temp_dir().join(format!("shell-licence-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); Self(d) } }
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn nowhere() -> Option<Shop> { Some(Shop { server: "http://127.0.0.1:9".into(), business: "b".into(), product: "p".into() }) }
fn activated() -> Reply { Reply::Activated { key: "KEY-1234567".into(), instance: "lki_1".into() } }

#[test]
fn a_licence_survives_a_restart_and_is_not_readable() {
    let d = Folder::new("restart");
    let mut l = Licence::open(&d.0, nowhere(), None);
    assert_eq!(l.stand(), Stand::Trial(7));
    let device = l.record.device.clone();
    assert!(device.len() >= 32, "{device}");
    l.asked = Some(Ask::Activate);
    l.answer(Ask::Activate, &activated());
    assert!(!l.view().busy && l.view().message.is_empty());
    let raw = std::fs::read(d.0.join("licence.bin")).unwrap();
    assert!(!raw.windows(7).any(|w| w == b"1234567" || w == b"started"));
    let again = Licence::open(&d.0, nowhere(), None);
    assert_eq!((again.stand(), again.key(), again.view().key.as_str()), (Stand::Paid, Some("KEY-1234567"), "…234567"));
    assert_eq!(again.record.device, device);
}
#[test]
fn a_trial_keeps_its_first_day_and_can_be_moved_ahead_but_not_back() {
    let d = Folder::new("trial");
    let first = Licence::open(&d.0, nowhere(), None).record.started;
    let mut late = Licence::open(&d.0, nowhere(), Some(5));
    assert_eq!((late.record.started, late.stand()), (first, Stand::Trial(2)));
    assert!(late.remind() && !late.remind() && !Licence::open(&d.0, nowhere(), Some(6)).remind());
    assert_eq!(Licence::open(&d.0, None, Some(7)).stand(), Stand::TrialOver);
    // Nothing is for sale, so there is no limit.
    assert_eq!(Licence::open(&d.0, None, None).stand(), Stand::Test);
}
#[test]
fn a_damaged_file_is_set_aside() {
    let d = Folder::new("damaged");
    std::fs::create_dir_all(&d.0).unwrap();
    std::fs::write(d.0.join("licence.bin"), b"nonsense").unwrap();
    assert_eq!(Licence::open(&d.0, nowhere(), None).stand(), Stand::Trial(7));
    assert_eq!(std::fs::read(d.0.join("licence.bad")).unwrap(), b"nonsense");
}
#[test]
fn a_late_check_cannot_undo_a_new_key() {
    let d = Folder::new("late");
    let mut l = Licence::open(&d.0, nowhere(), None);
    l.asked = Some(Ask::Activate);
    l.answer(Ask::Check, &Reply::Refused);
    assert!(l.view().busy);
    l.answer(Ask::Activate, &activated());
    assert_eq!(l.record.key.as_ref().unwrap().refused, 0);
}
#[test]
fn words_that_are_no_key_are_not_sent() {
    let d = Folder::new("words");
    let mut l = Licence::open(&d.0, nowhere(), None);
    for w in ["", "hello", "someone@example.com"] { l.activate(w); assert!(!l.view().busy && !l.view().message.is_empty(), "{w}") }
}
