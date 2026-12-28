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
    match shown { Shown::Away => content::away(2), Shown::Named => content::named_after(g, 13., s.media.as_ref().map_or("Ada", |m| &m.title), 600.), Shown::Closed => Closed { media: s.media.as_ref(), room: 600., ..Default::default() }.page(g, 13.), Shown::News => content::news(g, 13., &News::Shot, None), Shown::Music => content::music(g, s.media.as_ref(), None, 0),
        Shown::Files => {
            let (mut shelf, mut thumbs) = (Shelf::default(), Thumbs::new());
            shelf.add(&[r"C:\a\one.png".into(), format!(r"C:\a\{}.txt", s.media.as_ref().map_or("", |m| &m.title))]);
            thumbs.insert(r"C:\a\one.png".into(), Arc::new(Thumb { size: (60, 40), pixels: vec![200; 60 * 40 * 4] }));
            Waiting { shelf: &shelf, thumbs: &thumbs, first: 0, over: false, comes: true, picked: None, pack: Pack::No }.page(g)
        }
        Shown::Clips => {
            let (mut clips, line) = (Clips::default(), Line::new("t"));
            for t in ["Text one", "Text two", s.media.as_ref().map_or("None t", |m| &m.title)] { clips.add(t.into(), 0) }
            Copied { clips: &clips, found: &clips.find("t", None), first: 0, line: &line, typing: true, only: None, on: true, now: 0 }.page(g)
        }
        Shown::Agents => {
            let mut a = Agents::default();
            a.hear(1, content::tests::hook("PermissionRequest", "a", "garden", "Bash", &format!(r#"{{"command":"echo {}"}}"#, s.media.as_ref().map_or("", |m| &m.title))), 0);
            Helpers { agents: &a, links: Links { claude: Link::On, ..Default::default() }, fresh: false, ready: true, view: View::Sessions, first: 0, now: 0 }.page(g)
        }
        Shown::Timer => { let mut t = Times::default(); t.focus.toggle(0); Clocks { times: &t, now: s.media.as_ref().map_or(0, |m| m.title.len() as i64 * 1000), task: None }.page(g) }
        Shown::Home => Home { media: s.media.as_ref(), now: 0, ticks: 0, times: &Times::default(), task: None, tasks: &some_tasks(), today: content::tests::NOW, name: "Today", line: &Line::default(), typing: false, awake: Some(false) }.page(g),
        Shown::Tasks => List { tasks: &some_tasks(), today: content::tests::NOW, first: 0, line: &Line::default(), typing: false, on: None, free: true }.page(g),
        Shown::Notes => {
            let mut n = Notes::default();
            let id = n.add(0).unwrap();
            let text = format!("# Note\n{}", s.media.as_ref().map_or("", |m| &m.title));
            n.write(id, text.clone(), 1);
            Written { notes: &n, line: &Line::default(), typing: Some(Part::Row(0)), first: 0, open: Some((id, &Pad::new(&text), 0.)), heights: &Heights::default(), now: 0, scale: 1., sure: false }.page(g)
        }
    }
}

fn some_tasks() -> Tasks { let mut t = Tasks::default(); t.add("Call Ada tomorrow 30m", content::tests::NOW); t }
fn below(g: &Gfx, shown: Shown) -> Vec<Item> { PAGES.iter().find(|p| p.0 == shown).map_or(vec![], |p| content::rail(g, p.1, [1, 0, 2])) }
const ALL: [Shown; LAYERS] = [Shown::Away, Shown::Named, Shown::Closed, Shown::News, Shown::Home, Shown::Music, Shown::Files, Shown::Clips, Shown::Timer, Shown::Tasks, Shown::Notes, Shown::Agents];

/// Windows refuses formulas it doesn't know, and nobody would notice at once.
#[test]
fn windows_accepts_the_shape_and_words_fit() {
    let Some(_session) = platform::window::start().unwrap() else { println!("skipped: another copy is running"); return };
    let g = Gfx::new().unwrap();
    // Only one test in a program can have the UI thread.
    content::tests::the_closed_notch_keeps_to_its_room(&g);
    content::tests::everything_fits_on_the_open_notch(&g);
    content::tests::it_follows_the_keyboard_from_left_to_right(&g);
    it_hides_until_something_happens(&g, _session.id());
    it_keeps_tasks_notes_and_files(&g, _session.id());
    it_can_be_moved_along_the_edge(&g, _session.id());
    content::tests::only_what_shows_whole_can_be_allowed(&g);
    for floating in [false, true] {
        let (mut st, l) = stage(&g, &Set { floating, ..Default::default() }, true);
        for shown in ALL.into_iter().chain([Shown::Closed, Shown::News, Shown::Files, Shown::Music]) { st.show(&g, &l.theme, &l.set, shown, page(&g, &laptop(), shown), below(&g, shown)).unwrap() }
        // Beside the buttons for the pages, clicks go to what is behind the notch. Between them and the page they don't.
        let (s, at) = (st.monitor.scale, st.at);
        let takes = |x: f32, y: f32| st.input.takes((at.0 + x * s) as i32, (at.1 + y * s) as i32);
        let middle = MOST[0] / 2.;
        assert!(takes(5., 300.) && takes(middle, MOST[1] - 39.) && takes(middle, MOST[1] - 5.) && !takes(5., MOST[1] - 5.) && !takes(middle, MOST[1] + 5.));
        // The first page is lower, and so are its buttons. Only after a higher page the pointer may stay where they were.
        st.show(&g, &l.theme, &l.set, Shown::Home, page(&g, &laptop(), Shown::Home), below(&g, Shown::Home)).unwrap();
        let (low, at) = (content::LEAST + content::APART, st.at);
        let takes = |st: &Stage, y: f32| st.input.takes((at.0 + middle * s) as i32, (at.1 + y * s) as i32);
        let tab = st.all.iter().find(|i| i.part == Part::Home).unwrap().area;
        assert!(tab[1] > low && tab[1] + tab[3] < low + content::RAIL, "{tab:?}");
        assert!(takes(&st, low + 5.) && takes(&st, MOST[1] - 5.));
        for shown in [Shown::Closed, Shown::Home] { st.show(&g, &l.theme, &l.set, shown, page(&g, &laptop(), shown), below(&g, shown)).unwrap() }
        assert!(takes(&st, low + 5.) && !takes(&st, low + content::RAIL + 5.));
        // Drawing it again leaves the overview and our panels in front.
        let above = Surface::new(Kind::Panel, "Above").unwrap();
        above.raise();
        assert!(above.in_front_of(&st.input));
        for shown in [Shown::Closed, Shown::Timer, Shown::Music] { st.show(&g, &l.theme, &l.set, shown, page(&g, &laptop(), shown), below(&g, shown)).unwrap() }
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
    let (_, l) = stage(g, &Set { shots: false, downloads: false, ..Default::default() }, true);
    let dir = std::env::temp_dir().join(format!("notch-test-{}", std::process::id()));
    let mut n = Notch::new(Rc::new(Gfx::new().unwrap()), Worker::start(&dir), Finder::start(), Watch::start(), control, &dir, l).unwrap();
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
    assert_eq!(n.choose_page(), Shown::Home);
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
    let hide = |n: &mut Notch| { n.press(Part::Open).unwrap(); assert_eq!(n.stage.shown, Some(Shown::Home)); n.press(Part::Track).unwrap(); assert_eq!(n.stage.shown, Some(Shown::Music)); n.tab = Shown::Home; n.show().unwrap(); n.press(Part::Hide).unwrap(); n.stage.shown.unwrap() };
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
    assert_eq!(n.stage.shown, Some(Shown::Home));
    n.think(Mind::close).unwrap();
    assert_eq!((n.stage.shown, says(&mut n, None)), (Some(Shown::Closed), Shown::Away));
    // Copied texts and waiting files don't bring it out, but a time that runs does.
    Rc::make_mut(&mut n.clips).add("Text".into(), 0);
    n.show().unwrap();
    assert_eq!((n.stage.shown, n.choose_page()), (Some(Shown::Away), Shown::Home));
    n.times.focus.toggle(system::ticks());
    n.show().unwrap();
    assert_eq!((n.stage.shown, n.choose_page()), (Some(Shown::Closed), Shown::Home));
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
    assert_eq!(n.stage.shown, Some(Shown::Home));
    n.think(Mind::close).unwrap();
    assert_eq!(n.stage.shown, Some(Shown::Named));
    n.along(false).unwrap();
    assert_eq!(n.stage.shown, Some(Shown::Away));
    // With something to open it for, resting there does that, too.
    Rc::make_mut(&mut n.clips).add("Text".into(), 0);
    assert_eq!(does(n, &[comes(), waits()]), Shown::Named);
    assert_eq!(does(n, &[Event::Timer(TIMER_MIND)]), Shown::Home);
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
    let copied = |n: &mut Notch, s: Option<&str>| { n.handle(&Event::Copied(s.map_or(Taken::Other, |s| Taken::Text(s.into())))).unwrap(); n.news.clone() };
    n.stage.hidden = false;
    n.clips = Rc::default();
    assert_eq!(copied(n, Some("Text")), None, "the user doesn't want copied texts kept, so nothing is said about them");
    n.set.clips = true;
    assert_eq!((copied(n, Some("Text")), n.stage.shown, n.choose_page()), (Some(News::Copied), Some(Shown::News), Shown::Clips));
    n.handle(&Event::Timer(TIMER_NEWS)).unwrap();
    assert_eq!((n.stage.shown, copied(n, None), n.found.len()), (Some(Shown::Away), Some(News::Copied), 1), "something that is too large isn't kept");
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

/// Dragged closed and open, stopped by what is on the bar and by the screen, and moved from the keyboard.
fn it_can_be_moved_along_the_edge(g: &Gfx, control: WinId) {
    let dir = std::env::temp_dir().join(format!("notch-moves-{}", std::process::id()));
    let l = stage(g, &Set { shots: false, downloads: false, ..Default::default() }, true).1;
    let mut n = Notch::new(Rc::new(Gfx::new().unwrap()), Worker::start(&dir), Finder::start(), Watch::start(), control, &dir, l.clone()).unwrap();
    n.stage.hidden = false;
    let (win, s, long) = (n.stage.input.id(), n.stage.monitor.scale, n.stage.long());
    let left = n.stage.monitor.free.left;
    let free = [150. * s, long - 250. * s];
    n.beside(free).unwrap();
    // From and to where its input window reaches, and the middle of that.
    let area = |n: &Notch| { let a = n.stage.input.area(); [a.left - left, (a.left + a.right) / 2 - left, a.right - left].map(|x| x as f32) };
    let places = |n: &mut Notch| n.requests().into_iter().filter_map(|r| if let Request::Place(at) = r { Some(at) } else { None }).collect::<Vec<_>>();
    // Takes it at this place in the window, moves the pointer by so many pixels in a few steps, and lets go.
    let drag = |n: &mut Notch, [x, y]: [i32; 2], by: f32| {
        n.handle(&Event::Move { win, x, y }).unwrap();
        n.handle(&Event::Down { win, x, y }).unwrap();
        let before = n.stage.input.area();
        for i in 1..=4 { n.handle(&Event::Move { win, x: x + (by * i as f32 / 4.) as i32, y }).unwrap() }
        assert_eq!(n.stage.input.area(), before, "the window has to stay under the pointer");
        n.handle(&Event::Up { win, x: x + by as i32, y }).unwrap();
    };
    let middle = (long / 2.).floor();
    n.handle(&Event::Status(laptop())).unwrap();
    assert_eq!((n.stage.shown, area(&n)[1], n.set.at), (Some(Shown::Closed), middle, None));

    // It goes along with the pointer, stays closed, and is remembered once.
    drag(&mut n, [40, 10], -200. * s);
    assert!((area(&n)[1] - (middle - 200. * s)).abs() <= 2. && n.stage.shown == Some(Shown::Closed), "{:?}", area(&n));
    assert_eq!(places(&mut n), [n.set.at]);
    n.handle(&Event::Timer(TIMER_NEWS)).unwrap();
    // Settings come back with it, and other changes leave it there.
    let was = area(&n);
    n.update(Looks { set: Set { at: n.set.at, sound: false, ..l.set.clone() }, ..l.clone() }).unwrap();
    n.beside(free).unwrap();
    assert_eq!(area(&n), was);
    // It stops at what is on the bar, on both sides.
    drag(&mut n, [40, 10], -long);
    assert!(area(&n)[0] >= free[0] - 1. && area(&n)[0] <= free[0] + 3. && n.set.at == Some(0.), "{:?}", area(&n));
    drag(&mut n, [40, 10], 2. * long);
    assert!(area(&n)[2] <= free[1] + 1. && area(&n)[2] >= free[1] - 3. && n.set.at == Some(1.), "{:?}", area(&n));
    // The bar says more, so it makes way.
    n.beside([free[0], free[1] - 100. * s]).unwrap();
    assert!(area(&n)[2] <= free[1] - 100. * s + 1.);
    n.beside(free).unwrap();
    places(&mut n);

    // A click opens it, inside the screen, and moves nothing. A tremble isn't a drag.
    n.handle(&Event::Down { win, x: 40, y: 10 }).unwrap();
    n.handle(&Event::Move { win, x: 42, y: 10 }).unwrap();
    n.handle(&Event::Up { win, x: 42, y: 10 }).unwrap();
    assert!(n.stage.shown.is_some_and(Shown::open) && area(&n)[2] <= long && places(&mut n).is_empty(), "{:?}", area(&n));
    // Open, it can be taken where there is nothing to press, but not by a button.
    n.press(Part::Tasks).unwrap();
    let empty = |n: &Notch| (4..200).map(|i| [i * 3, (n.stage.at.1 + 16. * s) as i32]).find(|[x, y]| n.at(*x, *y).is_none()).expect("nowhere to take it");
    let spot = empty(&n);
    let was = area(&n)[1];
    drag(&mut n, spot, -150. * s);
    assert!((area(&n)[1] - (was - 150. * s)).abs() <= 2. && n.stage.shown == Some(Shown::Tasks), "{:?}", area(&n));
    assert_eq!(places(&mut n), [n.set.at]);
    let i = n.items().iter().find(|i| i.part == Part::Notes).unwrap().area;
    let button = [n.stage.at.0 + (i[0] + i[2] / 2.) * s, n.stage.at.1 + (i[1] + i[3] / 2.) * s].map(|v| v as i32);
    drag(&mut n, button, -60. * s);
    assert!(places(&mut n).is_empty() && n.stage.slide.is_none());
    // The pointer went on where the notch had to stop, so it has left, and the closed one goes on to there.
    let spot = empty(&n);
    drag(&mut n, spot, -2. * long);
    assert!(area(&n)[0] >= 0. && !n.mind.inside(), "{:?}", area(&n));
    n.handle(&Event::Timer(TIMER_MIND)).unwrap();
    assert!(n.stage.shown == Some(Shown::Closed) && area(&n)[0] <= free[0] + 3., "{:?}", area(&n));
    // Near the middle it goes exactly there.
    let by = middle - area(&n)[1] + 5. * s;
    drag(&mut n, [40, 10], by);
    assert_eq!((area(&n)[1], n.set.at), (middle, None));
    places(&mut n);

    // The menu does the same without dragging.
    for at in [Some(0.), Some(1.), None] {
        n.act(Act::Place(at), Of::Notch).unwrap();
        assert_eq!((n.set.at, places(&mut n)), (at, vec![at]));
    }
    // An app in full screen ends it, and nothing is lost.
    n.handle(&Event::Down { win, x: 40, y: 10 }).unwrap();
    n.handle(&Event::Move { win, x: 40 + (100. * s) as i32, y: 10 }).unwrap();
    n.forget();
    assert!(n.stage.slide.is_none() && n.set.at.is_some());
    assert_eq!(places(&mut n), [n.set.at]);
    drop(n);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Tasks, notes, files and the timer, from what is pressed and typed to what is saved.
fn it_keeps_tasks_notes_and_files(g: &Gfx, control: WinId) {
    let dir = std::env::temp_dir().join(format!("notch-keeps-{}", std::process::id()));
    let start = || Notch::new(Rc::new(Gfx::new().unwrap()), Worker::start(&dir), Finder::start(), Watch::start(), control, &dir, stage(g, &Set { shots: false, downloads: true, clips: true, ..Default::default() }, true).1).unwrap();
    let mut n = start();
    let win = n.stage.input.id();
    let key = |n: &mut Notch, key, with| n.handle(&Event::Key { win, key, with }).unwrap();
    let plain = platform::With::default();
    let types = |n: &mut Notch, s: &str| n.handle(&Event::Typed { win, text: s.into() }).unwrap();
    n.stage.hidden = false;
    n.think(Mind::press).unwrap();
    n.press(Part::Tasks).unwrap();
    assert_eq!(n.stage.shown, Some(Shown::Tasks));
    // Letters go to the field wherever the keyboard is.
    types(&mut n, "Call Ada today 30m");
    assert_eq!(n.typing, Some(Part::NewTask));
    key(&mut n, Key::Enter, plain);
    let id = n.tasks.all()[0].id;
    assert!(n.task_line.is_empty() && n.items().iter().any(|i| i.part == Part::Check(id) && i.label == "Call Ada, due Today, 30 min"));
    n.press(Part::Begin(id)).unwrap();
    assert_eq!((n.stage.shown, n.times.focus.length(), n.works_on()), (Some(Shown::Timer), 30, Some("Call Ada")));
    // The ruler can't be moved on the way, and what was worked is added.
    n.rule(5).unwrap();
    assert_eq!(n.times.focus.length(), 30);
    n.spent(12);
    n.press(Part::FocusReset).unwrap();
    assert_eq!((n.tasks.get(id).unwrap().spent, n.on), (12, None));
    n.wheel(true).unwrap();
    let at = n.items().iter().find(|i| i.part == Part::Ruler).unwrap().area;
    let (s, y) = (n.stage.monitor.scale, ((n.stage.at.1 / n.stage.monitor.scale + at[1] + 5.) * n.stage.monitor.scale) as i32);
    let x = |by: f32| (n.stage.at.0 + (at[0] + at[2] / 2. + by) * s) as i32;
    let (mid, left) = (x(0.), x(-10. * MINUTE));
    n.handle(&Event::Move { win, x: mid, y }).unwrap();
    n.handle(&Event::Wheel { win, by: 1. }).unwrap();
    assert_eq!(n.times.focus.length(), 31);
    n.handle(&Event::Down { win, x: mid, y }).unwrap();
    n.handle(&Event::Move { win, x: left, y }).unwrap();
    n.handle(&Event::Up { win, x: left, y }).unwrap();
    assert_eq!(n.times.focus.length(), 41, "dragged");
    n.handle(&Event::Down { win, x: left, y }).unwrap();
    n.handle(&Event::Up { win, x: left, y }).unwrap();
    assert_eq!(n.times.focus.length(), 31, "clicked");

    n.press(Part::Notes).unwrap();
    n.press(Part::NewNote).unwrap();
    types(&mut n, "# Trip");
    key(&mut n, Key::Enter, plain);
    for t in ["[]", " ", "tent"] { types(&mut n, t) }
    key(&mut n, Key::Enter, plain);
    types(&mut n, "map");
    key(&mut n, Key::Up, plain);
    assert_eq!((n.typing, n.pad.text().as_str()), (Some(Part::Row(1)), "# Trip\n- [ ] tent\n- [ ] map"));
    n.press(Part::Tick(2)).unwrap();
    assert_eq!(n.notes.find("")[0].ticked(), (1, 2));
    n.press(Part::DropNote).unwrap();
    assert_eq!(n.notes.len(), 1, "asks once more");
    n.light(Some(Part::Row(0)), true).unwrap();
    assert!(!n.sure);
    // A new one that stays empty goes away, and what was written is there the next time.
    n.press(Part::NewNote).unwrap();
    assert_eq!(n.notes.len(), 2);
    n.leave().unwrap();
    assert_eq!(n.notes.len(), 1);
    drop(n);
    let mut n = start();
    let win = n.stage.input.id();
    n.stage.hidden = false;
    assert_eq!((n.notes.find("")[0].text.as_str(), n.tasks.all()[0].spent), ("# Trip\n- [ ] tent\n- [x] map", 12));

    // Downloads come by themselves, but not a file that is here already, such as an archive that was just made.
    let files: Vec<String> = ["a.txt", "b.txt"].map(|f| { let p = dir.join(f); std::fs::write(&p, f).unwrap(); p.to_string_lossy().into_owned() }).into();
    n.handle(&Event::Download(files[0].clone())).unwrap();
    assert_eq!((n.news.take(), n.shelf.len()), (Some(News::Download), 1));
    n.handle(&Event::Download(files[0].clone())).unwrap();
    assert_eq!((n.news.take(), n.shelf.len()), (None, 1));
    n.take(&files[1..]).unwrap();
    n.think(Mind::press).unwrap();
    n.press(Part::Files).unwrap();
    n.press(Part::Select).unwrap();
    assert!(n.items().iter().any(|i| i.part == Part::Zip && i.disabled));
    n.press(Part::File(0)).unwrap();
    assert_eq!(n.chosen(), [files[1].clone()]);
    n.press(Part::File(1)).unwrap();
    n.press(Part::Zip).unwrap();
    assert_eq!((n.pack, n.picked.is_none()), (Pack::Runs, true));
    let mut made = None;
    platform::run(|e| { if let Event::Packed(p) = &e { made = p.clone(); n.handle(&e).unwrap(); return false } true });
    assert!(made.is_some_and(|p| p.ends_with(r"\Files.zip") && std::path::Path::new(&p).exists()) && n.shelf.len() == 3 && n.pack == Pack::No);
    n.press(Part::Select).unwrap();
    n.press(Part::File(0)).unwrap();
    n.press(Part::Remove).unwrap();
    assert_eq!((n.shelf.len(), n.picked.is_none()), (2, true));

    // The PC stays awake until that is turned off or the battery is low.
    n.press(Part::Home).unwrap();
    n.press(Part::Awake).unwrap();
    assert!(system::stays_awake() && n.items().iter().any(|i| i.part == Part::Awake && i.state == platform::access::State::On(true)));
    let charge = |percent| Event::Status(Status { battery: Some(platform::status::Battery { percent, plugged_in: false }), ..Default::default() });
    for p in [21, 20] { n.handle(&charge(p)).unwrap() }
    assert!(!system::stays_awake());

    // Everything on all pages can be reached with the keyboard, and leads back to where it began.
    for (_, part) in PAGES {
        n.press(part).unwrap();
        let all = n.items().iter().filter(|i| i.active()).count();
        n.lit = None;
        n.keyboard = true;
        for _ in 0..all { let to = n.next(1); n.light(to, true).unwrap() }
        let last = n.lit;
        assert!(last.is_some_and(Part::tab), "{part:?}: {last:?}");
    }
    assert!(n.handle(&Event::Leave { win }).is_ok());
    drop(n);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Opens and closes a hidden notch again and again. cargo test --profile fast -p notch leaks -- --ignored --nocapture
#[test]
#[ignore = "takes about three minutes, and no copy of the app may run"]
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
            for shown in ALL { st.show(&g, &l.theme, &l.set, shown, page(&g, &s, shown), below(&g, shown)).unwrap(); settle(6) }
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
