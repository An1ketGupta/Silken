use super::*;
use platform::status::{Battery, Media, Status};
use shell_core::agents::Agent;
use shell_core::companion::Wait;
use shell_core::settings::{Mode, Settings};

fn theme(dark: bool) -> Theme { Theme::new(&platform::theme::System { contrast: None, wall: None, ..platform::theme::read() }, &Settings { mode: if dark { Mode::Dark } else { Mode::Light }, ..Default::default() }) }
fn wait(window: isize) -> Wait { Wait { agent: Agent::Codex, project: "garden".into(), what: "Run a command?".into(), simple: true, window } }

/// One test, because only one can be the running copy. Its windows are never shown.
#[test]
fn reacts_and_can_be_moved() {
    let Some(session) = platform::window::start().unwrap() else { println!("skipped: another copy is running"); return };
    let g = Rc::new(Gfx::new().unwrap());
    let r = Rect::new(0, 0, 1920, 1080);
    let m = Monitor { rect: r, free: r, work: r, scale: 1.25, primary: true };
    let mut c = Companion::build(g.clone(), Watch::start(), session.id(), theme(true), Set { enabled: true, ..Default::default() }, false, m).unwrap();
    // As if another app had the whole screen, so nothing comes up here.
    c.covered = true;
    let mood = |c: &Companion| c.figure.drawn.as_ref().unwrap().1;
    assert_eq!(mood(&c), Mood::Watches);
    let status = |playing, percent| Event::Status(Status { battery: Some(Battery { percent, plugged_in: false }), media: Some(Media { title: "Low Water".into(), playing, ..Default::default() }), ..Default::default() });
    c.handle(&status(true, 80)).unwrap();
    assert_eq!(mood(&c), Mood::Listens);
    c.handle(&status(false, 9)).unwrap();
    assert_eq!((mood(&c), c.figure.drawn.as_ref().unwrap().3.as_str()), (Mood::Dry, "9%"));
    c.handle(&status(false, 80)).unwrap();
    c.handle(&Event::Typing).unwrap();
    c.handle(&Event::Typing).unwrap();
    assert_eq!(mood(&c), Mood::Types);
    c.handle(&Event::Timer(TIMER_TYPES)).unwrap();
    c.around.away = true;
    c.draw().unwrap();
    assert_eq!(mood(&c), Mood::Sleeps);
    c.handle(&Event::Pointer(5, 5)).unwrap();
    assert_eq!(mood(&c), Mood::Watches, "it wakes when the pointer moves");

    // What was done before it came is no news.
    c.tell(Some(&Glance { done: 3, last: Some(8), ..Default::default() })).unwrap();
    assert_eq!(mood(&c), Mood::Watches);
    c.tell(Some(&Glance { done: 4, last: Some(9), ..Default::default() })).unwrap();
    assert_eq!(mood(&c), Mood::Cheers);
    c.handle(&Event::Timer(TIMER_CHEERS)).unwrap();
    c.tell(Some(&Glance { done: 4, last: Some(9), waits: Some(wait(0)), ..Default::default() })).unwrap();
    assert_eq!(mood(&c), Mood::Calls);
    assert!(c.bubble.is_none(), "it says nothing while it can't be seen");

    c.tell(None).unwrap();
    assert_eq!(mood(&c), Mood::Watches);

    // It stands on the dock, and beside it.
    c.dock(Some([500., 1400., 990.])).unwrap();
    assert_eq!(c.feet()[1], 990.);
    c.set.at = Some(0.95);
    assert_eq!(c.feet()[1], 1080.);
    c.act(Act::Who(Friend::Cat));
    c.act(Act::Home);
    c.act(Act::Hide);
    let all: Vec<Set> = c.requests().into_iter().filter_map(|r| match r { Request::Set(s) => Some(s), Request::OpenSettings => None }).collect();
    assert!(all.len() == 3 && all[0].who == Friend::Cat && all[1].at.is_none() && !all[2].enabled);

    for w in [None, Some(0), Some(77)] {
        for t in [theme(true), theme(false)] {
            let mut b = Bubble::new(&g, &t, 1.5, &Say { title: "Codex waits for you".into(), more: "It wants to run a command in garden. ".repeat(6), window: w }).unwrap();
            b.place([1910., 40.], r);
            let win = Event::Access { win: b.id(), id: 2, focus: false };
            assert_eq!(b.handle(&g, &t, &win).unwrap(), match w { None => None, Some(0) => Some(Picked::Later), Some(_) => Some(Picked::Go) });
        }
    }
}

/// A movement that didn't end would make Windows draw all the time, and one that ended elsewhere would leave it crooked.
#[test]
fn every_movement_ends_where_it_belongs() {
    use moves::{ALL, Ease, Part};
    for (name, m) in ALL {
        assert!(m.time * m.times as u32 <= 12_000 && m.times > 0, "{name}");
        for (part, keys) in m.parts {
            assert!(keys.windows(2).all(|k| k[0].0 < k[1].0) && keys.iter().all(|k| (0. ..=1.).contains(&k.0)), "{name}: in order");
            let (at, to, how) = keys[keys.len() - 1];
            assert!(at == 1. && how == Ease::Soft, "{name}");
            // Asleep or without strength it stays a little lower.
            assert!(to == 0. || *part == Part::Tall && ["doze", "sag"].contains(&name) && to > -0.07, "{name}: {to}");
            assert!(m.times == 1 || keys[0].0 == 0. && keys[0].1 == to, "{name}: each round begins where the last ended");
            let most = match part { Part::Tall => 0.6, Part::High => 36., Part::Turn => 10. };
            assert!(keys.iter().all(|k| k.1.abs() <= most), "{name}: stays within its window");
        }
    }
    assert!(BLINKS.iter().sum::<u32>() < 20_000);
}

/// Where a number is at a part of the time, as the compositor works it out.
fn at(keys: moves::Keys, t: f32) -> f32 {
    let (mut a, mut from) = (0., 0.);
    for (b, to, how) in keys {
        if t <= *b {
            let x = if *b > a { (t - a) / (b - a) } else { 1. };
            let [p, q] = how.curve();
            let bez = |p: f32, q: f32, u: f32| 3. * u * (1. - u) * (1. - u) * p + 3. * u * u * (1. - u) * q + u * u * u;
            let u = (0..=200).map(|i| i as f32 / 200.).find(|u| bez(p.0, q.0, *u) >= x).unwrap_or(1.);
            return from + (to - from) * bez(p.1, q.1, u);
        }
        (a, from) = (*b, *to);
    }
    from
}
/// Each movement as a strip of film: cargo test -p companion pictures -- --ignored
#[test]
#[ignore = "makes pictures to look at"]
fn pictures_of_movements() {
    use moves::{ALL, Part};
    let _s = platform::window::start().unwrap().expect("another copy is running");
    let g = Gfx::new().unwrap();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pictures");
    std::fs::create_dir_all(&dir).unwrap();
    let (n, k) = (14, 0.5);
    let [w, h] = friend::size(k);
    let (wide, high) = (((w - 60.) * n as f32) as u32, (h * ALL.len() as f32) as u32);
    let p = Paints::of(&theme(true));
    let px = g.pixels(wide, high, |c| {
        c.fill([0., 0., wide as f32, high as f32], 0., [0.06, 0.11, 0.15, 1.])?;
        for (row, (name, m)) in ALL.iter().enumerate() {
            let y = row as f32 * h;
            c.text(name, platform::gfx::Font::Bold, 13., [8., y + 4., 120., 18.], platform::gfx::Align::Left, [1.; 4])?;
            let mood = match *name { "cheer" => Mood::Cheers, "sway" => Mood::Listens, "doze" => Mood::Sleeps, "sag" => Mood::Dry, n if n.starts_with("tap") => Mood::Types, _ => Mood::Watches };
            for i in 0..n {
                let t = i as f32 / (n - 1) as f32;
                let now = |part: Part| m.parts.iter().find(|p| p.0 == part).map_or(0., |p| at(p.1, t));
                let (tall, up, turn) = (now(Part::Tall), now(Part::High), now(Part::Turn));
                let apart = matches!(mood, Mood::Types | Mood::Cheers);
                c.at([i as f32 * (w - 60.) - 30., y], |c| friend::page(c, k, |c| {
                    c.stretched([(1. - tall * 0.7) * (1. - up * 0.011), 1.], [100., FEET + 3.], friend::shadow)?;
                    c.at([0., -up], |c| c.turned(turn, 1., [100., FEET], |c| c.stretched([1. - tall * 0.7, 1. + tall], [100., FEET], |c| {
                        friend::body(c, Friend::Robot, &p, mood, 0.8)?;
                        friend::eyes(c, Friend::Robot, &p, mood)?;
                        friend::pupils(c, Friend::Robot, &p, mood, [0.4, -0.2])?;
                        if apart { Ok(()) } else { friend::extra(c, Friend::Robot, &p, mood, "9%") }
                    })))?;
                    if apart { friend::extra(c, Friend::Robot, &p, mood, "") } else { Ok(()) }
                }))?;
            }
        }
        Ok(())
    }).unwrap();
    std::fs::write(dir.join("companion-moves.jpg"), platform::picture::jpeg(&px, (wide, high)).unwrap()).unwrap();
}

/// On a wallpaper with what it says: cargo test -p companion pictures -- --ignored
#[test]
#[ignore = "makes pictures to look at"]
fn pictures() {
    let _s = platform::window::start().unwrap().expect("another copy is running");
    let g = Gfx::new().unwrap();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pictures");
    std::fs::create_dir_all(&dir).unwrap();
    let (w, h, s) = (1240u32, 560u32, 2f32);
    for dark in [true, false] {
        let t = theme(dark);
        let wall = platform::picture::of_theme(&ui::themes::LOOKS[0].wall, dark, (w, h)).unwrap();
        let bubbles = [Say { title: "Done!".into(), more: "One thing less to do.".into(), window: None }, rules::calls(&wait(7))].map(|b| Bubble::new(&g, &t, s, &b).unwrap());
        let px = g.pixels(w, h, |c| {
            c.photo(&wall, (w, h), [0., 0.], 0.)?;
            for (i, (who, mood, b)) in [(Friend::Drop, Mood::Cheers, &bubbles[0]), (Friend::Cat, Mood::Calls, &bubbles[1])].into_iter().enumerate() {
                let (x, y, k) = (330. + i as f32 * 580., 540., UNIT * s);
                c.at([x + (PAGE[0] - 100.) * k, y + (PAGE[1] - FEET) * k], |c| friend::page(c, k, |c| friend::whole(c, who, &Paints::of(&t), mood, 0.79, [0.4, -0.7], "")))?;
                let (bw, bh) = b.whole();
                c.at([x - bw / 2., y - (FEET - 4.) * k - bh + (bubble::EDGE - 11.) * s], |c| b.paint(c, &t))?;
            }
            Ok(())
        }).unwrap();
        std::fs::write(dir.join(if dark { "companion-says-dark.jpg" } else { "companion-says-light.jpg" }), platform::picture::jpeg(&px, (w, h)).unwrap()).unwrap();
    }
}
