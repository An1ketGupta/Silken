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
    c.dock(Some([500., 1400., 990.]));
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
