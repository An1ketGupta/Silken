use super::*;
use super::notes::SHEET;
use platform::status::{Battery, Repeat, Status};
use shell_core::agents::{Agents, Limit, Limits, Link, Links, Said, What};
use shell_core::calendar::Day;
use shell_core::clips::{Clips, Copy};
use shell_core::note::{Notes, Pad};
use shell_core::shelf::Shelf;
use shell_core::task::Tasks;
use shell_core::timer::Times;
use shell_core::track::Time;
use std::collections::BTreeSet;

pub fn laptop() -> Status {
    let media = Media { title: "Low Water".into(), artist: "The Tidelines".into(), playing: true, previous: true, next: true, seek: true, time: Some(Time { at: 76_000, length: 214_000, seen: 0, rate: 1000 }), shuffle: Some(true), repeat: Some(Repeat::Off), app: "Chrome".into(), ..Default::default() };
    Status { battery: Some(Battery { percent: 79, plugged_in: false }), media: Some(media), ..Default::default() }
}
fn overlap(a: [f32; 4], b: [f32; 4]) -> bool { a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3] }
fn fits(what: &str, (v, w, h): Page) {
    assert_eq!([w, h], OPEN, "{what}: all pages are as large");
    for (n, i) in v.iter().enumerate() {
        let [x, y, iw, ih] = i.area;
        assert!(x >= 0. && y >= 0. && x + iw <= w + 0.01 && y + ih <= h + 0.01 && iw > 0. && ih > 0., "{what}: {:?} {:?}", i.part, i.area);
        assert!(i.part == Part::None || !i.label.is_empty(), "{what}: {:?} has no name", i.part);
        // A pin lies on its card, and goes first under the pointer.
        for o in v[n + 1..].iter().filter(|o| !matches!(o.part, Part::Pin(_))) { assert!(!(i.active() && o.active() && overlap(i.area, o.area)), "{what}: {:?} and {:?}", i.part, o.part) }
        // No button lies on words.
        for o in v.iter().filter(|o| o.active()) { assert!(!(matches!(i.look, Look::Text { .. }) && !i.active() && overlap(i.area, o.area)), "{what}: {:?} on {:?}", o.part, i.look) }
    }
    let mut ids: Vec<u64> = v.iter().filter(|i| i.part != Part::None).map(|i| i.part.id()).collect();
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert!(ids.len() == n && ids[0] > 0 && ids[n - 1] < 10_000, "{what}: {n} parts, {} numbers", ids.len());
}
pub const NOW: Day = Day { year: 2026, month: 12, day: 28 };

/// Part of a test that has graphics.
pub fn everything_fits_on_the_open_notch(g: &Gfx) {
    let full = laptop().media.unwrap();
    for m in [None, Some(full.clone()), Some(Media { time: None, seek: false, shuffle: None, repeat: None, ..full.clone() }), Some(Media { seek: false, artist: String::new(), playing: false, ..full.clone() })] {
        fits("music", music(g, m.as_ref(), None, 0));
        for (add, typing) in [(0, false), (2, true), (9, false)] {
            let mut tasks = Tasks::default();
            for i in 0..add { tasks.add(&format!("A task with a rather long name that has no room {i} today 1h"), NOW); }
            let mut times = Times::default();
            if add == 2 { times.focus.toggle(0) }
            for month in 1..=12 { fits("home", Home { media: m.as_ref(), now: 0, ticks: 1, times: &times, task: None, tasks: &tasks, today: NOW, month: Day { month, day: 1, ..NOW }, names: ["Wednesday, September 28", "September 2026"], week: &(6, std::array::from_fn(|_| "Mo".into())), line: &Line::new("x"), typing, awake: Some(typing) }.page(g)) }
            for first in [0, 4, 99] { for free in [false, true] { fits("tasks", List { tasks: &tasks, today: NOW, first, line: &Line::default(), typing, on: Some(1), free }.page(g)) } }
        }
    }
    // The cover keeps its shape, and all controls keep their room beside it, also with hours in the times.
    for size in [(352, 352), (400, 300), (150, 83), (185, 100)] {
        let m = Media { cover: Some(Arc::new(Cover { size, pixels: vec![200; (size.0 * size.1 * 4) as usize] })), time: Some(Time { at: 0, length: 7_930_000, seen: 0, rate: 1000 }), ..laptop().media.unwrap() };
        let page = music(g, Some(&m), None, 0);
        let [_, _, w, h] = page.0.iter().find(|i| i.part == Part::Source).unwrap().area;
        assert!((w / h - size.0 as f32 / size.1 as f32).abs() < 0.01, "{size:?}: {w} x {h}");
        fits("music", page);
    }
    for (n, first) in [(0, 0), (1, 0), (10, 0), (11, 0), (11, 9), (30, 12)] {
        let mut shelf = Shelf::default();
        shelf.add(&(0..n).map(|i| format!(r"C:\a\{i}.txt")).collect::<Vec<_>>());
        let mut clips = Clips::default();
        for i in 0..n { clips.take(match i % 3 { 0 => Copy::Files(vec![format!(r"C:\a\{i}.txt")]), 1 => Copy::Text(format!("text {i}")), _ => Copy::Text(format!("https://example.com/{i}")) }, i); }
        for (line, only) in [("", None), ("1", None), ("none", None), ("", Some(Kind::Link))] { fits("clips", Copied { clips: &clips, found: &clips.find(line, only), first, line: &Line::new(line), typing: true, only, on: true, now: 0 }.page(g)) }
        let some: BTreeSet<String> = shelf.paths().into_iter().take(2).collect();
        for (over, picked, pack) in [(false, None, Pack::No), (true, None, Pack::No), (false, None, Pack::Failed), (false, Some(&some), Pack::Runs), (false, Some(&BTreeSet::new()), Pack::No)] { fits("files", Waiting { shelf: &shelf, thumbs: &Thumbs::new(), first, over, comes: over, picked, pack }.page(g)) }
    }
    let mut kept = Clips::default();
    kept.add("kept".into(), 0);
    kept.pin(0);
    assert!(Copied { clips: &kept, found: &[0], first: 0, line: &Line::default(), typing: false, only: None, on: true, now: 0 }.page(g).0.iter().any(|i| i.part == Part::Clear && i.disabled));
    fits("clips", Copied { clips: &Clips::default(), found: &[], first: 0, line: &Line::default(), typing: false, only: None, on: false, now: 0 }.page(g));
    let mut t = Times::default();
    let timer = |t: &Times, now| fits("timer", Clocks { times: t, now, task: Some("A task with a rather long name that has no room at all in there") }.page(g));
    timer(&t, 0);
    t.focus.set(180);
    timer(&t, 0);
    t.focus.toggle(0);
    t.watch.toggle(0);
    // Nothing that can be pressed may lie on a time of many digits.
    for now in [1000, 36_000_000] { timer(&t, now) }
    t.focus.ring(i64::MAX / 2);
    timer(&t, 0);
    for on in TABS.map(|t| t.0) {
        let v = rail(g, on, [30, 200, 12]);
        assert!(v.windows(2).skip(1).all(|p| !overlap(p[0].area, p[1].area)) && v.iter().all(|i| i.area[0] >= 0. && i.area[1] >= OPEN[1] + APART && i.area[0] + i.area[2] <= MOST[0] && i.area[1] + i.area[3] <= MOST[1]));
        assert_eq!((v[0].area, v.iter().filter(|i| matches!(i.look, Look::Tab { name: Some(_), .. })).count()), (rail(g, Part::Home, [0; 3])[0].area, 1));
        // The button that was pressed is still there when its page is open.
        for from in TABS.map(|t| t.0) { let was = rail(g, from, [0; 3]).into_iter().find(|i| i.part == on).unwrap().area; let is = v.iter().find(|i| i.part == on).unwrap().area; assert!(was[0] >= is[0] && was[0] + was[2] <= is[0] + is[2]) }
    }
    notes_keep_their_cursor_in_sight(g);
}
fn notes_keep_their_cursor_in_sight(g: &Gfx) {
    let mut notes = Notes::default();
    let h = Heights::default();
    let page = |n: &Notes, open: Option<(u32, &Pad, f32)>, typing, s| Written { notes: n, line: &Line::default(), typing, first: 0, open, heights: &h, now: 0, scale: s, sure: typing.is_none() }.page(g);
    fits("notes", page(&notes, None, None, 1.));
    let id = notes.add(0).unwrap();
    let long = format!("# Trip\n- [ ] tent\n- map\n\n{}\n{}", "word ".repeat(700), "- [x] more\n".repeat(60));
    notes.write(id, long.clone(), 1);
    for _ in 0..8 { let id = notes.add(2).unwrap(); notes.write(id, "Another".into(), 2); }
    fits("notes", page(&notes, None, Some(Part::Find), 1.));
    for s in [1., 1.5] {
        let mut p = Pad::new(&long);
        let mut skip = 0.;
        fits("notes", page(&notes, Some((id, &p, skip)), Some(Part::Row(0)), s));
        // Down through all lines and up again. The cursor can always be seen, and no line is left out.
        for down in [true, false] {
            let mut steps = 0;
            while let Some((row, at)) = h.line_away(g, &p, s, down) {
                let before = (p.at(), p.row().line.cursor());
                p.go(row, at, false);
                assert!(if down { (p.at(), p.row().line.cursor()) >= before } else { (p.at(), p.row().line.cursor()) <= before });
                skip = h.follow(g, &p, s, skip);
                let [x, y] = h.place(g, &p, s, skip);
                assert!((SHEET[0]..=SHEET[0] + SHEET[2]).contains(&x) && y >= SHEET[1] && y + 14. <= SHEET[1] + SHEET[3], "{x} {y}");
                steps += 1;
                assert!(steps < 400);
                if steps % 20 == 0 { fits("notes", page(&notes, Some((id, &p, skip)), Some(Part::Row(p.at() as u16)), s)) }
            }
            assert!(steps > 100, "{steps}");
        }
        assert_eq!((p.at(), skip), (0, 0.));
        // A click on a letter finds it.
        p.go(4, 1000, false);
        skip = h.follow(g, &p, s, skip);
        let [x, y] = h.place(g, &p, s, skip);
        assert_eq!(h.hit(g, &p, s, skip, x + 0.3, y + 6.), (4, 1000));
    }
}
/// Part of a test that has graphics.
pub fn it_follows_the_keyboard_from_left_to_right(g: &Gfx) {
    let s = laptop();
    let (v, ..) = music(g, s.media.as_ref(), None, 0);
    assert_eq!(v.iter().filter(|i| i.active()).map(|i| i.part).collect::<Vec<_>>(), [Part::Hide, Part::Source, Part::Seek, Part::Previous, Part::Play, Part::Next, Part::Shuffle, Part::Repeat, Part::Sound]);
    // Nothing moves while a track plays.
    for length in [214_000, 5_400_000] {
        let at = |held| { let m = Media { time: Some(Time { at: 0, length, seen: 0, rate: 1000 }), ..laptop().media.unwrap() }; music(g, Some(&m), Some(held), 0) };
        let first = at(0);
        for held in [40, 70, 100] { assert!(at(held).0.iter().zip(&first.0).all(|(a, b)| a.same_place(b))) }
    }
    let mut shelf = Shelf::default();
    shelf.add(&(0..12).map(|i| format!(r"C:\a\{i}.txt")).collect::<Vec<_>>());
    let (v, ..) = Waiting { shelf: &shelf, thumbs: &Thumbs::new(), first: 0, over: false, comes: true, picked: None, pack: Pack::No }.page(g);
    let head: Vec<_> = v.iter().filter(|i| i.active() && i.area[1] < HEAD - 1.).collect();
    assert!(head.len() == 4 && head.windows(2).all(|p| p[0].area[0] < p[1].area[0]));
}
#[test]
fn rows_stay_whole() {
    assert_eq!([rows(0, 12, 10, 5), rows(5, 12, 10, 5), rows(99, 12, 10, 5), rows(3, 30, 10, 5), rows(7, 3, 10, 5), rows(9, 7, 5, 1)], [0..10, 5..12, 5..12, 0..10, 0..3, 2..7]);
}
pub fn hook(event: &str, session: &str, folder: &str, tool: &str, input: &str) -> Said {
    let s = shell_core::agents::read(Agent::Claude, &format!(r#"{{"session_id":"{session}","cwd":"C:/work/{folder}","hook_event_name":"{event}","tool_name":"{tool}","tool_input":{input}}}"#)).unwrap();
    Said { window: 1, ..s }
}
pub fn used(agent: Agent, session: u8, week: u8) -> Said { let of = |used, until| Some(Limit { used, until }); Said { agent, session: String::new(), project: String::new(), window: 0, sure: false, what: What::Used(Limits { session: of(session, 9_000), week: of(week, 400_000) }) } }
/// Part of a test that has graphics.
pub fn only_what_shows_whole_can_be_allowed(g: &Gfx) {
    let ask = |tool: &str, input: &str| { let mut a = Agents::default(); a.hear(1, hook("PermissionRequest", "a", "garden", tool, input), 0); a };
    let page = |a: &Agents, ready| Helpers { agents: a, links: Links { claude: Link::On, ..Default::default() }, fresh: false, ready, view: View::Sessions, first: 0, now: 0 }.page(g);
    let can = |a: &Agents, p: Part| page(a, true).0.iter().any(|i| i.part == p && i.active());
    let short = ask("Bash", r#"{"command":"npm test"}"#);
    assert!(can(&short, Part::Allow) && can(&short, Part::Deny) && can(&short, Part::Show));
    assert!(page(&short, false).0.iter().all(|i| !i.active() || !matches!(i.part, Part::Allow | Part::Deny)));
    for long in [format!(r#"{{"command":"{}"}}"#, "echo one two three; ".repeat(90)), format!(r#"{{"command":"{}"}}"#, "x".repeat(1900)), format!(r#"{{"command":"ls{}rm x"}}"#, r"\n;".repeat(16))] {
        let a = ask("Bash", &long);
        assert!(!can(&a, Part::Allow) && can(&a, Part::Deny), "{long}");
    }
    let plan = ask("ExitPlanMode", "{}");
    assert!(!can(&plan, Part::Allow) && !can(&plan, Part::Deny) && can(&plan, Part::Show));
    for a in [&short, &plan, &ask("Bash", &format!(r#"{{"command":"{}"}}"#, "x".repeat(1900)))] { for ready in [false, true] { fits("asked", page(a, ready)) } }
    let mut many = Agents::default();
    fits("agents", page(&many, true));
    let states = [Link::Off, Link::On, Link::Missing, Link::Failed];
    let every = |a: &Agents| for (claude, codex) in states.into_iter().flat_map(|a| states.map(|b| (a, b))) {
        for (fresh, view, line, first) in [(false, View::Sessions, Link::Off, 0), (true, View::Sessions, Link::Off, 9), (false, View::Usage, Link::Off, 0), (false, View::Usage, Link::On, 0), (false, View::Usage, Link::Taken, 0), (false, View::Alerts, Link::Off, 0), (false, View::Alerts, Link::Off, 20)] { fits("agents", Helpers { agents: a, links: Links { claude, codex, line }, fresh, ready: true, view, first, now: 0 }.page(g)) }
    };
    every(&many);
    for i in 0..2 { many.hear(i, hook("UserPromptSubmit", &i.to_string(), "garden", "", "0"), 0); every(&many) }
    for i in 0..11 { many.hear(i, hook(["UserPromptSubmit", "Stop", "Notification"][i as usize % 3], &i.to_string(), "garden", "", "0"), 0); }
    assert_eq!(page(&many, true).0.iter().filter(|i| matches!(i.part, Part::Session(_))).count(), super::agents::SESSIONS - 2, "with a line for connecting Codex");
    for i in 0..30 { many.hear(i, hook("PermissionRequest", "a", "garden", "Bash", r#"{"command":"ls"}"#), 0); many.answered(i) }
    many.hear(40, used(Agent::Claude, 24, 100), 0);
    every(&many);
    for n in [News::Waits(Agent::Codex, "garden".into()), News::Finished(Agent::Claude, "garden".into()), News::Attention("An App With a Rather Long Name of Its Own".into()), News::Packed(false), News::Packed(true), News::Time(5, true), News::Download] {
        let (v, w, h) = news(g, 13., &n, None);
        assert!(w <= OPEN[0] && h == HIGH && v.iter().all(|i| i.area[0] >= 0. && i.area[0] + i.area[2] <= w + 0.01), "{n:?}");
    }
}
/// Part of a test that has graphics.
pub fn the_closed_notch_keeps_to_its_room(g: &Gfx) {
    let mut s = laptop();
    s.media.as_mut().unwrap().title = "A Very Long Title That Goes On And On Until The End".into();
    let mut t = Times::default();
    t.focus.toggle(0);
    let time = || t.short(60_000);
    for room in [1000., 300., 200., 120.] {
        for (n, c) in [Closed::default(), Closed { time: time(), ..Default::default() }, Closed { asks: Some(Agent::Codex), ..Default::default() }, Closed { time: time(), asks: Some(Agent::Claude), works: 3, ..Default::default() }, Closed { time: time(), works: 12, task: Some("A task with a rather long name that has no room"), ..Default::default() }].into_iter().enumerate() {
            for media in [s.media.as_ref(), None] {
                if media.is_none() && n == 0 { continue }
                let (v, w, h) = Closed { media, room, time: c.time.clone(), ..c }.page(g, 13.);
                // The cover and the sign beside it are the least there can be.
                assert!(w <= room.max(86.) + 1. && h == HIGH, "{room} {n}: {w}");
                assert!(v.iter().all(|i| i.area[0] >= 0. && i.area[0] + i.area[2] <= w + 0.01));
                let seen: Vec<_> = v.iter().filter(|i| i.part == Part::None && !matches!(i.look, Look::Bar { .. })).collect();
                assert!(seen.iter().enumerate().all(|(n, a)| seen[n + 1..].iter().all(|b| !overlap(a.area, b.area))), "{room} {n}");
                assert_eq!(v.iter().filter(|i| i.active()).count(), 1);
            }
        }
    }
    for (name, room) in ["Ada", "A First Name That Goes On And On Until The End"].into_iter().flat_map(|n| [1000., 200., 90.].map(|r| (n, r))) {
        let (v, w, h) = named_after(g, 13., name, room);
        assert!(w <= room + 1. && h == HIGH && v.iter().all(|i| i.area[0] >= 0. && i.area[0] + i.area[2] <= w), "{name} {room}: {w}");
    }
    let label = |c: Closed| c.page(g, 13.).0.pop().unwrap().label;
    assert_eq!(label(Closed { time: time(), room: 1000., ..Default::default() }), "Notch, 24 minutes left");
    assert_eq!(label(Closed { time: time(), asks: Some(Agent::Claude), room: 1000., ..Default::default() }), "Notch, Claude Code waits for you. 24 minutes left");
}
