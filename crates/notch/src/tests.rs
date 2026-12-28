use super::*;
use content::tests::laptop;
use platform::theme::System;
use shell_core::settings::Settings;

/// A notch in a window that is never shown.
fn stage(g: &Gfx, set: &Set, bar: bool) -> (Stage, Looks) {
    let sys = System { dark: true, accent: [0, 120, 212], transparency: true, animations: true, energy_saver: false, contrast: None, wall: None };
    let l = Looks { theme: Theme::new(&sys, &Settings::default()), set: set.clone(), bar, links: Links::default(), monitor: platform::shell::monitors()[0] };
    (Stage::new(g, &l).unwrap(), l)
}
fn page(g: &Gfx, s: &Status, shown: Shown) -> Page {
    match shown { Shown::Away => content::away(2), Shown::Named => content::named_after(g, 13., s.media.as_ref().map_or("Ada", |m| &m.title), 600.), Shown::Closed => content::closed(g, 13., s.media.as_ref(), None, &None, 600.), Shown::News => content::news(g, 13., &News::Shot, None), Shown::Music => content::music(s.media.as_ref(), None, 0),
        Shown::Files => {
            let (mut shelf, mut thumbs) = (Shelf::default(), Thumbs::new());
            shelf.add(&[r"C:\a\one.png".into(), format!(r"C:\a\{}.txt", s.media.as_ref().map_or("", |m| &m.title))]);
            thumbs.insert(r"C:\a\one.png".into(), Arc::new(Thumb { size: (60, 40), pixels: vec![200; 60 * 40 * 4] }));
            Waiting { shelf: &shelf, thumbs: &thumbs, first: 0, over: false, shots: true }.page()
        }
        Shown::Clips => {
            let (mut clips, line) = (Clips::default(), Line::new("t"));
            for t in ["Text one", "Text two", s.media.as_ref().map_or("None t", |m| &m.title)] { clips.add(t.into(), 0) }
            Copied { clips: &clips, found: &clips.find("t"), first: 0, line: &line, typing: true, on: true, now: 0 }.page()
        }
        Shown::Agents => {
            let mut a = Agents::default();
            a.hear(1, content::tests::hook("PermissionRequest", "a", "garden", "Bash", &format!(r#"{{"command":"echo {}"}}"#, s.media.as_ref().map_or("", |m| &m.title))), 0);
            Helpers { agents: &a, links: Links { claude: Link::On, codex: Link::Off }, fresh: false, ready: true, now: 0 }.page(g)
        }
        Shown::Timer => { let mut t = Times::default(); t.focus.toggle(0); Clocks { times: &t, now: s.media.as_ref().map_or(0, |m| m.title.len() as i64 * 1000) }.page() }
    }
}

/// Windows refuses formulas it doesn't know, and nobody would notice at once.
#[test]
fn windows_accepts_the_shape_and_words_fit() {
    let Some(_session) = platform::window::start().unwrap() else { println!("skipped: another copy is running"); return };
    let g = Gfx::new().unwrap();
    // Only one test in a program can have the UI thread.
    content::tests::the_closed_notch_keeps_to_its_room(&g);
    it_hides_until_something_happens(&g, _session.id());
    content::tests::only_what_shows_whole_can_be_allowed(&g);
    for floating in [false, true] {
        let (mut st, l) = stage(&g, &Set { floating, ..Default::default() }, true);
        for shown in [Shown::Away, Shown::Named, Shown::Away, Shown::Closed, Shown::Named, Shown::Music, Shown::Files, Shown::Clips, Shown::Closed, Shown::News, Shown::Files, Shown::Timer, Shown::Agents, Shown::Music] { st.show(&g, &l.theme, &l.set, shown, page(&g, &laptop(), shown)).unwrap() }
        // Drawing it again leaves the overview and our panels in front.
        let above = Surface::new(Kind::Panel, "Above").unwrap();
        above.raise();
        assert!(above.in_front_of(&st.input));
        for shown in [Shown::Closed, Shown::Timer, Shown::Music] { st.show(&g, &l.theme, &l.set, shown, page(&g, &laptop(), shown)).unwrap() }
        assert!(above.in_front_of(&st.input) && !st.input.in_front_of(&above));
        // The page sits in the middle of the input window, which begins at the edge of the screen.
        assert_eq!((st.at.0, st.at.1 > 0.), (0., floating));
        // With no button down nothing is dropped anywhere, and events go on.
        files::drag(st.input.id(), vec![std::env::current_exe().unwrap().to_string_lossy().into()]);
        let mut ended = None;
        platform::run(|e| { if let Event::Dragged { dropped, .. } = e { ended = Some(dropped) } ended.is_none() });
        assert_eq!(ended, Some(false));
        assert!(st.picture.private(true) && st.picture.private(false), "Windows can't leave it out of captures");
    }
}

/// The status is made up, and what Windows says about the real one is never delivered.
fn it_hides_until_something_happens(g: &Gfx, control: WinId) {
    let (_, l) = stage(g, &Set { shots: false, ..Default::default() }, true);
    let dir = std::env::temp_dir().join(format!("notch-test-{}", std::process::id()));
    let mut n = Notch::new(Rc::new(Gfx::new().unwrap()), Worker::start(&dir), Finder::start(), Watch::start(), control, l).unwrap();
    let high = |n: &Notch| { let r = n.stage.input.area(); r.bottom - r.top };
    let says = |n: &mut Notch, playing: Option<bool>| {
        let media = laptop().media.map(|m| Media { playing: playing == Some(true), ..m }).filter(|_| playing.is_some());
        n.handle(&Event::Status(Status { media, ..laptop() })).unwrap();
        n.stage.shown.unwrap()
    };
    // Hidden, only the edge of the screen feels the pointer, and there is nothing worth opening for it.
    assert_eq!((n.stage.shown, high(&n)), (Some(Shown::Away), FEELER));
    assert!(!PAGES.iter().any(|p| n.useful(p.0)));
    assert_eq!(says(&mut n, Some(false)), Shown::Away, "a track that was paused all along");
    assert_eq!(says(&mut n, Some(true)), Shown::Closed);
    assert!(high(&n) > 30);
    assert_eq!(n.choose_page(), Shown::Music);
    assert_eq!(says(&mut n, Some(false)), Shown::Closed, "just paused");
    n.handle(&Event::Timer(TIMER_LINGER)).unwrap();
    assert_eq!(n.stage.shown, Some(Shown::Away));
    assert_eq!(says(&mut n, Some(true)), Shown::Closed);
    assert_eq!(says(&mut n, None), Shown::Away, "the player was closed");
    // The cross sends it away until something else plays, and for the next song of the same app, too.
    let other = |n: &mut Notch, app: &str, title: &str| {
        let media = laptop().media.map(|m| Media { app: app.into(), title: title.into(), ..m });
        n.handle(&Event::Status(Status { media, ..laptop() })).unwrap();
        n.stage.shown.unwrap()
    };
    let hide = |n: &mut Notch| { n.press(Part::Open).unwrap(); assert_eq!(n.stage.shown, Some(Shown::Music)); n.press(Part::Hide).unwrap(); n.stage.shown.unwrap() };
    assert_eq!(says(&mut n, Some(true)), Shown::Closed);
    assert_eq!((hide(&mut n), high(&n)), (Shown::Away, FEELER));
    assert_eq!((other(&mut n, "Chrome", "Another"), says(&mut n, Some(false)), says(&mut n, Some(true))), (Shown::Away, Shown::Away, Shown::Away));
    n.say(News::Charging(50)).unwrap();
    assert_eq!(n.stage.shown, Some(Shown::Away), "nothing that can wait");
    n.forget();
    n.show().unwrap();
    assert_eq!(n.stage.shown, Some(Shown::Away), "after an app in full screen");
    assert_eq!(other(&mut n, "Spotify", "Another"), Shown::Closed, "another app");
    // Between two videos there is nothing for a moment.
    says(&mut n, Some(true));
    hide(&mut n);
    assert_eq!((says(&mut n, None), says(&mut n, Some(true))), (Shown::Away, Shown::Away));
    n.handle(&Event::Timer(TIMER_BACK)).unwrap();
    assert_eq!(says(&mut n, Some(true)), Shown::Away);
    says(&mut n, None);
    n.handle(&Event::Timer(TIMER_BACK)).unwrap();
    assert_eq!(says(&mut n, Some(true)), Shown::Closed);
    // The pointer at the edge brings it back, and then it stays.
    hide(&mut n);
    n.handle(&Event::Move { win: n.stage.input.id(), x: 60, y: 0 }).unwrap();
    n.handle(&Event::Timer(TIMER_MIND)).unwrap();
    assert_eq!(n.stage.shown, Some(Shown::Music));
    n.think(Mind::close).unwrap();
    assert_eq!((n.stage.shown, says(&mut n, None)), (Some(Shown::Closed), Shown::Away));
    // Copied texts and waiting files don't bring it out, but a time that runs does.
    Rc::make_mut(&mut n.clips).add("Text".into(), 0);
    n.show().unwrap();
    assert_eq!((n.stage.shown, n.choose_page()), (Some(Shown::Away), Shown::Clips));
    n.times.focus.toggle(system::ticks());
    n.show().unwrap();
    assert_eq!((n.stage.shown, n.choose_page()), (Some(Shown::Closed), Shown::Timer));
    // So does Claude Code when it waits, and that comes first, even while music plays.
    n.times = Times::default();
    n.show().unwrap();
    assert_eq!(n.stage.shown, Some(Shown::Away));
    n.agents.hear(1, content::tests::hook("PermissionRequest", "a", "garden", "Bash", r#"{"command":"npm test"}"#), 0);
    assert_eq!((says(&mut n, Some(true)), n.choose_page()), (Shown::Closed, Shown::Agents));
    assert_eq!((says(&mut n, None), n.choose_page()), (Shown::Closed, Shown::Agents));
    n.agents.answered(1);
    n.show().unwrap();
    assert_eq!(n.stage.shown, Some(Shown::Away));
    it_shows_the_name(&mut n);
    it_says_that_something_was_copied(&mut n);
    it_says_which_app_flashes(&mut n);
}

fn it_says_which_app_flashes(n: &mut Notch) {
    let win = |handle, name: &str| shell_core::apps::Window { handle, title: "Secret".into(), app: shell_core::apps::App::new(name, None, None), minimized: false };
    // No windows have such numbers, so none of them is in front.
    let (chat, mail) = (win(3, "Chat"), win(5, "Mail"));
    n.news = None;
    n.handle(&Event::WindowList(vec![chat.clone(), mail.clone()])).unwrap();
    n.handle(&Event::Attention(3)).unwrap();
    assert_eq!((n.news.clone(), n.stage.shown), (Some(News::Attention("Chat".into())), Some(Shown::News)));
    n.handle(&Event::Timer(TIMER_NEWS)).unwrap();
    n.handle(&Event::Attention(3)).unwrap();
    assert_eq!(n.news, None, "said again at every blink");
    n.handle(&Event::Attention(5)).unwrap();
    assert!(n.news.is_some());
    n.handle(&Event::WindowList(vec![chat])).unwrap();
    assert_eq!(n.news, None, "its window was closed");
    n.handle(&Event::Attention(9)).unwrap();
    assert_eq!(n.news, None, "a window that nobody knows");
    n.handle(&Event::WindowList(vec![mail])).unwrap();
    n.news = Some(News::Waits(Agent::Codex, "garden".into()));
    n.handle(&Event::Attention(5)).unwrap();
    assert!(matches!(n.news, Some(News::Waits(..))), "an agent says more");
    n.news = None;
    n.show().unwrap();
}

/// The pointer at the edge, or the bar, brings the user's name out while nothing else is going on.
fn it_shows_the_name(n: &mut Notch) {
    let win = n.stage.input.id();
    let does = |n: &mut Notch, all: &[Event]| { for e in all { n.handle(e).unwrap() } n.stage.shown.unwrap() };
    let (comes, leaves, waits) = (|| Event::Move { win, x: 60, y: 0 }, || Event::Leave { win }, || Event::Timer(TIMER_CALL));
    (n.clips, n.agents) = (Rc::default(), Agents::default());
    // It is still there from before.
    does(n, &[leaves(), waits()]);
    assert_eq!(does(n, &[comes(), waits()]), Shown::Away, "nobody knows the name yet");
    assert_eq!(does(n, &[Event::Person("ada lovelace".into())]), Shown::Named);
    assert!(n.items().iter().any(|i| i.label == "Notch, Ada") && n.touched(), "the bar stays, too");
    assert_eq!(does(n, &[Event::Timer(TIMER_MIND)]), Shown::Named, "there is nothing to open it for");
    assert_eq!(does(n, &[leaves()]), Shown::Named, "not at once");
    assert_eq!(does(n, &[waits()]), Shown::Away);
    assert_eq!(does(n, &[comes(), leaves(), waits()]), Shown::Away, "the pointer only passed by");
    n.along(true).unwrap();
    assert_eq!((n.stage.shown, n.touched()), (Some(Shown::Named), false));
    // A click opens it, and afterwards it is as before.
    n.press(Part::Open).unwrap();
    assert_eq!(n.stage.shown, Some(Shown::Music));
    n.think(Mind::close).unwrap();
    assert_eq!(n.stage.shown, Some(Shown::Named));
    n.along(false).unwrap();
    assert_eq!(n.stage.shown, Some(Shown::Away));
    // With something to open it for, resting there does that, too.
    Rc::make_mut(&mut n.clips).add("Text".into(), 0);
    assert_eq!(does(n, &[comes(), waits()]), Shown::Named);
    assert_eq!(does(n, &[Event::Timer(TIMER_MIND)]), Shown::Clips);
    assert_eq!(does(n, &[leaves(), Event::Timer(TIMER_MIND)]), Shown::Away);
    // What goes on comes first, and one that was sent away stays away.
    n.along(true).unwrap();
    let plays = |on: bool| Event::Status(Status { media: laptop().media.filter(|_| on), ..laptop() });
    assert_eq!(does(n, &[plays(true)]), Shown::Closed);
    n.press(Part::Open).unwrap();
    n.press(Part::Hide).unwrap();
    assert_eq!(n.stage.shown, Some(Shown::Away));
    assert_eq!(does(n, &[plays(false), Event::Timer(TIMER_BACK)]), Shown::Named);
    n.along(false).unwrap();
}

fn it_says_that_something_was_copied(n: &mut Notch) {
    let copied = |n: &mut Notch, s: Option<&str>| { n.handle(&Event::Copied(s.map(str::to_string))).unwrap(); n.news.clone() };
    n.stage.hidden = false;
    n.clips = Rc::default();
    assert_eq!(copied(n, Some("Text")), None, "the user doesn't want copied texts kept, so nothing is said about them");
    n.set.clips = true;
    assert_eq!((copied(n, Some("Text")), n.stage.shown, n.choose_page()), (Some(News::Copied), Some(Shown::News), Shown::Clips));
    n.handle(&Event::Timer(TIMER_NEWS)).unwrap();
    assert_eq!((n.stage.shown, copied(n, None), n.found.len()), (Some(Shown::Away), Some(News::Copied), 1), "a picture isn't kept");
    // A screenshot is copied and saved, in any order.
    n.say(News::Shot).unwrap();
    assert_eq!((copied(n, None), n.news.take()), (Some(News::Shot), Some(News::Shot)));
    n.set.news = false;
    assert_eq!(copied(n, Some("Text")), None, "turned off");
    n.set.news = true;
    n.mind.hide();
    assert_eq!(copied(n, Some("Text")), None, "sent away");
    n.mind.back();
}

/// Opens and closes a hidden notch again and again. cargo test --profile fast -p notch leaks -- --ignored --nocapture
#[test]
#[ignore = "takes about half a minute, and no copy of the app may run"]
fn leaks_nothing() {
    let session = platform::window::start().unwrap().expect("another copy is running");
    let (g, control) = (Gfx::new().unwrap(), session.id());
    let settle = |ms: u32| { timer(control, 99, ms); platform::run(|e| !matches!(e, Event::Timer(99))) };
    let memory = || -> i64 {
        let ask = format!("(Get-Process -Id {}).PrivateMemorySize64 / 1KB", std::process::id());
        let out = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &ask]).output().unwrap();
        String::from_utf8_lossy(&out.stdout).trim().parse::<f64>().unwrap() as i64
    };
    let (mut st, l) = stage(&g, &Set::default(), true);
    let mut at = vec![];
    for round in 0..14 {
        for n in 0..60 {
            let mut s = laptop();
            // Another track each time, and now and then none.
            if let Some(m) = &mut s.media { m.title = format!("Track {round} {n}") }
            if n % 5 == 0 { s.media = None }
            for shown in [Shown::Away, Shown::Named, Shown::Closed, Shown::News, Shown::Music, Shown::Files, Shown::Clips, Shown::Timer, Shown::Agents] { st.show(&g, &l.theme, &l.set, shown, page(&g, &s, shown)).unwrap(); settle(6) }
            if n % 10 == 0 { st = stage(&g, &Set::default(), true).0 }
        }
        settle(500);
        at.push(memory());
    }
    let late = &at[3..];
    let (n, mean) = (late.len() as f32, late.iter().sum::<i64>() as f32 / late.len() as f32);
    let (mut up, mut wide) = (0., 0.);
    for (i, kb) in late.iter().enumerate() { let x = i as f32 - (n - 1.) / 2.; up += x * (*kb as f32 - mean); wide += x * x }
    let each = up / wide / 60.;
    println!("{each:.1} KB for each time it opened, at the end ({at:?} KB)");
    assert!(each < 20., "something leaves {each} KB behind each time");
}
