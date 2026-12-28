use super::*;
use platform::gfx::Canvas;
use platform::status::{Battery, Media};
use platform::theme::System;
use shell_core::agents::Agent;
use shell_core::calendar::Day;
use shell_core::companion::Wait;
use shell_core::settings::{Mode, Settings};
use shell_core::task::{Task, When};
use shell_core::timer::Brief;
use shell_core::track::Time;
use ui::themes::LOOKS;

fn theme(look: &Look) -> Theme { Theme::of(look, &System { contrast: None, wall: None, ..platform::theme::read() }, &Settings { mode: Mode::Dark, ..Default::default() }) }
fn sample() -> View {
    let task = |title: &str, estimate| Task { id: 1, title: title.into(), estimate, ..Default::default() };
    let px = (0..200 * 200).flat_map(|i| { let (x, y) = (i % 200, i / 200); [(90 + y / 2) as u8, (60 + x / 2) as u8, (200 - y / 3) as u8, 255] }).collect();
    View {
        clock: "9:41".into(), today: Day { year: 2026, month: 12, day: 28 }, week: (0, ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].map(Into::into)),
        battery: Some(Battery { percent: 79, plugged_in: false }), lasts: Some(190), devices: vec![("Headphones".into(), 72), ("Mouse".into(), 91)],
        media: Some(Media { title: "Low Water".into(), artist: "The Tidelines".into(), playing: true, time: Some(Time { at: 76_000, length: 214_000, seen: 0, rate: 0 }), cover: Some(std::sync::Arc::new(platform::status::Cover { size: (200, 200), pixels: px })), ..Default::default() }),
        now: 0, calendar: true,
        glance: Glance { tasks: vec![(task("Call Ada", 30), Some(When::Today)), (task("Send the invoice", 0), Some(When::Soon(4))), (task("Book the train", 0), None)], days: vec![28, 31], ..Default::default() },
    }
}
fn busy() -> View {
    let mut v = sample();
    v.glance.timer = Some(Brief { text: "12 min".into(), said: String::new(), runs: true, name: "Focus", part: Some(0.5) });
    v.glance.waits = Some(Wait { agent: Agent::Codex, project: "garden".into(), what: String::new(), simple: false, window: 0 });
    v
}

/// One test, because only one can be the running copy. Nothing is shown on screen.
#[test]
fn draws_on_every_kind_of_screen() {
    let Some(session) = platform::window::start().unwrap() else { println!("skipped: another copy is running"); return };
    let g = Rc::new(Gfx::new().unwrap());
    let t = theme(&LOOKS[0]);
    let contrast = Theme::of(&LOOKS[0], &System { contrast: Some([[255; 3], [0; 3], [0, 0, 120], [255; 3]]), wall: None, ..platform::theme::read() }, &Settings::default());
    let long = { let mut v = busy(); v.glance.tasks[0].0.title = "Something very long that nobody could ever fit on a screen ".repeat(4); if let Some(m) = &mut v.media { m.title = "A title without any end ".repeat(9); m.cover = None } v };
    for (w, h) in [(1920, 1080), (1080, 1920), (800, 600)] {
        let r = Rect::new(-w, 0, 0, h);
        let m = Monitor { rect: r, free: r, work: r, scale: 1.25, primary: true };
        for how in [Layout::Scene, Layout::Board, Layout::Night] {
            for t in [&t, &contrast] {
                let px = vec![40; (w * h * 4) as usize];
                let mut s = Screen::new(&g, t, m, true, how, Some(&px)).unwrap();
                for v in [sample(), busy(), long.clone(), View { today: sample().today, ..Default::default() }.only(&Set::default())] { s.fill(&g, t, how, &v).unwrap() }
            }
        }
    }
    let mut me = Ambient::new(g, Worker::start(std::path::Path::new("")), Watch::start(), session.id(), t, &LOOKS[0], Set { enabled: true, after: 120, ..Default::default() }, &[]);
    assert!(!me.is_open() && matches!(me.next(), Next::Wait(_)), "somebody has just started this");
    me.handle(&Event::Timer(TIMER_IDLE)).unwrap();
    me.tell(&busy().glance).unwrap();
    assert!(!me.is_open());
    // Whoever asks for it sees the layout they chose, also late in the evening.
    me.set.night = true;
    me.show_now().unwrap();
    assert!(me.coming == Some(Layout::Scene) && me.asked);
}
#[test]
fn every_theme_has_a_night_of_its_own() {
    let all: std::collections::HashSet<u32> = LOOKS.iter().map(light).collect();
    assert_eq!(all.len(), LOOKS.len());
}
#[test]
fn shows_only_what_is_wanted() {
    let none = Set { battery: false, music: false, tasks: false, calendar: false, timer: false, agents: false, ..Default::default() };
    let v = busy().only(&none);
    assert!(v.battery.is_none() && v.devices.is_empty() && v.media.is_none() && v.glance.tasks.is_empty() && v.glance.days.is_empty() && v.glance.timer.is_none() && v.glance.waits.is_none() && !v.calendar);
    assert!(busy().only(&Set::default()).calendar);
}

/// Opens hidden screens again and again: cargo test --profile fast -p ambient leaks -- --ignored --nocapture
#[test]
#[ignore = "takes about half a minute, and no copy of the app may run"]
fn leaks_nothing() {
    let session = platform::window::start().unwrap().expect("another copy is running");
    let (g, t, control) = (Gfx::new().unwrap(), theme(&LOOKS[6]), session.id());
    let settle = |ms: u32| { timer(control, 99, ms); platform::run(|e| !matches!(e, Event::Timer(99))) };
    let memory = || -> i64 {
        let ask = format!("(Get-Process -Id {}).PrivateMemorySize64 / 1KB", std::process::id());
        let out = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &ask]).output().unwrap();
        String::from_utf8_lossy(&out.stdout).trim().parse::<f64>().unwrap() as i64
    };
    let r = Rect::new(0, 0, 1920, 1080);
    let m = Monitor { rect: r, free: r, work: r, scale: 1.25, primary: true };
    let px = vec![40; 1920 * 1080 * 4];
    let mut at = vec![];
    for _ in 0..10 {
        for how in [Layout::Scene, Layout::Board, Layout::Night].into_iter().cycle().take(12) {
            let mut s = Screen::new(&g, &t, m, true, how, Some(&px)).unwrap();
            for _ in 0..3 { s.fill(&g, &t, how, &busy()).unwrap(); settle(20) }
        }
        settle(400);
        at.push(memory());
    }
    let each = (at[9] - at[4]) as f32 / 60.;
    println!("{each:.0} KB for each time it opened, at the end ({at:?} KB)");
    // One screen's picture has 8 MB.
    assert!(each < 200., "something leaves {each} KB behind each time");
}

/// Every theme's own, and each layout in all of them: cargo test -p ambient pictures -- --ignored
#[test]
#[ignore = "makes pictures to look at"]
fn pictures() {
    let _s = platform::window::start().unwrap().expect("another copy is running");
    let g = Gfx::new().unwrap();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pictures");
    std::fs::create_dir_all(&dir).unwrap();
    let paint = |c: &Canvas, look: &Look, how: Layout, (w, h): (u32, u32), v: &View| {
        let t = theme(look);
        let wall = platform::picture::of_theme(&if how == Layout::Night { Picture::Night(light(look)) } else { look.wall }, true, (w, h)).unwrap();
        c.photo(&wall, (w, h), [0., 0.], 0.)?;
        c.fade_path(&c.path(&format!("M0 0 L{w} 0 L{w} {h} L0 {h}Z"))?, (0., h as f32), &paint::shade(how).map(|a| [0.02, 0.03, 0.05, a]))?;
        paint::draw(c, &g, &t, how, (w as f32, h as f32), v)
    };
    let save = |name: &str, (w, h): (u32, u32), px: Vec<u8>| std::fs::write(dir.join(name), platform::picture::jpeg(&px, (w, h)).unwrap()).unwrap();
    let full = (1920, 1080);
    for l in &LOOKS { save(&format!("ambient-{}.jpg", l.id), full, g.pixels(full.0, full.1, |c| paint(c, l, Layout::Scene, full, &sample())).unwrap()) }
    save("ambient-board.jpg", full, g.pixels(full.0, full.1, |c| paint(c, &LOOKS[6], Layout::Board, full, &busy())).unwrap());
    save("ambient-night.jpg", full, g.pixels(full.0, full.1, |c| paint(c, &LOOKS[10], Layout::Night, full, &busy())).unwrap());
    let one = (640, 360);
    for (name, how) in [("scene", Layout::Scene), ("board", Layout::Board), ("night", Layout::Night)] {
        let all = (one.0 * 4, one.1 * 4);
        save(&format!("ambient-all-{name}.jpg"), all, g.pixels(all.0, all.1, |c| {
            for (n, l) in LOOKS.iter().enumerate() { c.at([(n as u32 % 4 * one.0) as f32, (n as u32 / 4 * one.1) as f32], |c| paint(c, l, how, one, &sample()))? }
            Ok(())
        }).unwrap());
    }
}
