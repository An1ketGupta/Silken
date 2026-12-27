use super::*;
use platform::Rect;
use platform::window::start;
use shell_core::options::Recent;

/// One test, because only one can be the running copy. The launcher itself is never shown. Nothing is started.
#[test]
fn what_else_a_result_offers() {
    let Some(session) = start().unwrap() else { println!("skipped: another copy is running"); return };
    let g = Rc::new(Gfx::new().unwrap());
    let t = Theme::new(&platform::theme::read(), &Default::default());
    let r = Rect::new(0, 0, 1920, 1080);
    let screens = [Monitor { rect: r, free: r, work: r, scale: 1.25, primary: true }];
    let all = vec![App::new("Test Painter", Some("test.painter"), None), App::new("Test Player", Some("test.player"), None)];
    let mut l = Launcher::new(g, Worker::start(&std::env::temp_dir().join("shell-layer-test-launcher")), Finder::start(), session.id(), t, Settings::default(), &screens, all.clone(), History::default()).unwrap();
    l.open = true;
    let win = l.panel.as_ref().unwrap().id();
    let key = |l: &mut Launcher, key, with| l.handle(&Event::Key { win, key, with }).unwrap();
    let with = With::default();
    l.handle(&Event::Typed { win, text: "test".into() }).unwrap();
    assert_eq!(l.chosen, Some(0));

    // The right arrow moves in the text first, and asks at its end.
    key(&mut l, Key::Left, with);
    key(&mut l, Key::Right, with);
    assert!(l.asked.is_none());
    key(&mut l, Key::Right, with);
    let asked = l.asked.as_ref().map(|a| a.key.clone()).unwrap();
    assert!(l.moved && l.menu.is_none());

    // An answer about another app, or after typing on, opens nothing.
    l.handle(&Event::Options(Options { key: "other".into(), ..Default::default() })).unwrap();
    assert!(l.menu.is_none() && l.asked.is_some());
    l.handle(&Event::Typed { win, text: " p".into() }).unwrap();
    l.handle(&Event::Options(Options { key: asked, ..Default::default() })).unwrap();
    assert!(l.menu.is_none());

    // The button is at the right of the chosen row, and only there.
    let (row, scale) = (l.panel.as_ref().unwrap(), 1.25);
    let at = |x: f32, y: f32| (((x + ui::glass::ROOM) * scale) as i32, ((y + ui::glass::ROOM) * scale) as i32);
    let (first, second, name) = (at(620., 64. + 28. + 23.), at(620., 64. + 28. + 69.), at(200., 64. + 28. + 23.));
    assert_eq!([first, second, name].map(|(x, y)| row.on_more(x, y)), [true, false, false]);
    l.handle(&Event::Up { win, x: first.0, y: first.1 }).unwrap();
    let chosen = l.asked.as_ref().map(|a| a.key.clone()).unwrap();
    assert!(l.open && l.history == History::default(), "the button must not open the app");

    // A web search has nothing more to offer.
    l.asked = None;
    l.chosen = Some(l.hits.len() - 1);
    key(&mut l, Key::Menu, with);
    assert!(l.asked.is_none());
    // Nor can it run as administrator.
    key(&mut l, Key::Enter, With { shift: true, ctrl: true });
    assert!(l.open && l.requests().iter().all(|r| !matches!(r, Request::History(_))));

    // The rows for what Windows says.
    let app = all.iter().find(|a| a.key == chosen).unwrap();
    let o = Options { key: chosen, verbs: vec![Verb::Admin, Verb::Place], recent: vec![Recent { name: "Plan.docx".into(), path: "C:\\Plan.docx".into() }] };
    let said: Vec<_> = offers(app, &o, |x| x).into_iter().map(|r| match r { Row::Title(t) => t, Row::Line => "-".into(), Row::Item { label, .. } => label }).collect();
    assert_eq!(said, ["Run as administrator", "Open file location", "Recent", "Plan.docx"]);
    // Pinning is passed on.
    l.act(Act::Pin(app.clone())).unwrap();
    assert!(matches!(&l.requests()[..], [Request::Pin(a)] if a == app));
}
