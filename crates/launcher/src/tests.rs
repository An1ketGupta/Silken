use super::*;
use platform::Rect;
use shell_core::clips::Clips;
use shell_core::peek::Inside;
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
    let rows = 64. + panel::KINDS + 28.;
    let (first, second, name) = (at(620., rows + 23.), at(620., rows + 69.), at(200., rows + 23.));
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

    // Tab goes through the kinds. An answer for another kind, or for an earlier text, is ignored.
    let found = |name: &str| vec![Found { path: format!("C:\\Work\\{name}"), name: name.into(), ..Default::default() }];
    let look = l.look();
    assert!(look.kind == Kind::All && l.kinds() == Some(Kind::All));
    key(&mut l, Key::Tab, with);
    assert!(l.kind == Kind::Apps && !l.waiting && l.hits.len() == 2 && l.chosen == Some(0));
    key(&mut l, Key::Tab, with);
    key(&mut l, Key::Tab, with);
    assert!(l.kind == Kind::Documents && l.waiting && l.hits.is_empty());
    l.handle(&Event::Found { look, files: found("other.txt") }).unwrap();
    assert!(l.waiting && l.hits.is_empty());
    let look = l.look();
    l.handle(&Event::Found { look: look.clone(), files: found("Test plan.docx") }).unwrap();
    assert_eq!((l.hits.len(), l.hits[0].detail.as_str(), l.chosen), (1, "Work", Some(0)));
    // What is offered instead of a result isn't chosen, so Enter can't start a web search.
    l.handle(&Event::Found { look, files: vec![] }).unwrap();
    assert!(l.hits.len() == 1 && matches!(l.hits[0].open, Open::Web(_)) && l.chosen.is_none());
    // A click on a kind, and back to all of them with Escape.
    let p = l.panel.as_ref().unwrap();
    let (x, y) = (((40. + ui::glass::ROOM) * 1.25) as i32, ((64. + 14. + ui::glass::ROOM) * 1.25) as i32);
    assert_eq!((p.kind_at(x, y), p.kind_at(x, y + 60)), (Some(Kind::All), None));
    key(&mut l, Key::Escape, with);
    assert!(l.line.is_empty() && l.kind == Kind::Documents);
    key(&mut l, Key::Escape, with);
    assert!(l.open && l.kind == Kind::All && l.kinds().is_none());

    // What can be done with a file. Only a made-up one, which isn't there.
    let (dir, plan) = ("C:\\not there 7391", "C:\\not there 7391\\Test plan.docx");
    let file = |name: &str| Found { path: format!("{dir}\\{name}"), name: name.into(), ..Default::default() };
    l.handle(&Event::Typed { win, text: "test".into() }).unwrap();
    for _ in 0..3 { key(&mut l, Key::Tab, with) }
    let look = l.look();
    l.handle(&Event::Found { look, files: vec![file("Test plan.docx"), file("Test.txt")] }).unwrap();
    let at_plan = l.hits.iter().position(|h| h.name == "Test plan.docx").unwrap();
    while l.chosen != Some(at_plan) { key(&mut l, Key::Down, with) }
    key(&mut l, Key::Menu, with);
    assert!(l.menu.take().is_some());

    // The preview follows the chosen file. A late answer about another one is ignored.
    key(&mut l, Key::Peek, with);
    assert_eq!(l.peek, Some(Peek::new(plan)));
    let about = |path: &str| Event::Peek(Peek { inside: Inside::Text(vec!["Hello".into()]), ..Peek::new(path) });
    l.handle(&about("C:\\other.txt")).unwrap();
    assert_eq!(l.peek, Some(Peek::new(plan)));
    l.handle(&about(plan)).unwrap();
    assert_ne!(l.peek, Some(Peek::new(plan)));
    let p = l.panel.as_ref().unwrap();
    let on = |x: f32, y: f32| (((x + ui::glass::ROOM) * 1.25) as i32, ((y + ui::glass::ROOM) * 1.25) as i32);
    let ((x, y), (fx, fy)) = (on(800., 300.), on(1010., 300.));
    assert!(!p.outside(x, y) && p.row(x, y).is_none() && p.outside(fx, fy), "a click on the preview closes nothing");
    key(&mut l, Key::Down, with);
    assert_eq!(l.peek.as_ref().map(|p| p.path.clone()), l.file().map(|f| f.0));
    key(&mut l, Key::Up, with);
    key(&mut l, Key::Escape, with);
    assert!(l.open && !l.peeking && l.peek.is_none() && !l.line.is_empty(), "Escape closes only the preview");

    // A new name is typed in place of the search, with all but the ending selected.
    key(&mut l, Key::Rename, with);
    assert_eq!(l.naming.as_ref().map(|n| n.line.selected()), Some("Test plan"));
    l.handle(&Event::Typed { win, text: "a/b".into() }).unwrap();
    key(&mut l, Key::Enter, with);
    assert!(l.note.as_deref().is_some_and(|n| n.contains("can't have")) && !l.naming.as_ref().unwrap().busy && l.line.text() == "test");
    key(&mut l, Key::Escape, with);
    assert!(l.naming.is_none() && l.open && l.line.text() == "test");
    key(&mut l, Key::Rename, with);
    l.handle(&Event::Typed { win, text: "Done".into() }).unwrap();
    key(&mut l, Key::Enter, with);
    assert!(l.naming.as_ref().unwrap().busy);
    l.handle(&Event::Renamed { path: plan.into(), to: Err(Refused::Exists) }).unwrap();
    assert!(l.naming.as_ref().is_some_and(|n| !n.busy && n.line.text() == "Done.docx") && l.note.as_deref() == Some(Refused::Exists.why()));
    let done = format!("{dir}\\Done.docx");
    l.handle(&Event::Renamed { path: plan.into(), to: Ok(done.clone()) }).unwrap();
    assert!(l.naming.is_none() && l.hits[at_plan].name == "Done.docx" && l.file() == Some((done.clone(), false)), "it stays in the list under its new name");

    // The button held down and moved takes the file along. Without moving, it stays a click.
    let (hx, hy) = on(200., 64. + panel::KINDS + 28. + 46. * at_plan as f32 + 20.);
    l.handle(&Event::Down { win, x: hx, y: hy }).unwrap();
    l.handle(&Event::Move { win, x: hx + 4, y: hy }).unwrap();
    assert!(l.press.as_ref().is_some_and(|p| p.0 == done) && !l.carrying);
    l.handle(&Event::Move { win, x: hx + 12, y: hy }).unwrap();
    assert!(l.carrying && l.press.is_none() && l.open);
    l.handle(&Event::Dragged { win, dropped: false }).unwrap();
    assert!(!l.carrying && l.open && l.history == History::default());

    // Gone from the list once it is in the Recycle Bin, and what comes next is never a web search.
    // Only the list: whether the launcher stays depends on the window in front, which is anyone's here.
    l.binned("C:\\else", &Err(Refused::InUse)).unwrap();
    assert!(l.hits.len() == 2 && l.note.as_deref() == Some(Refused::InUse.why()));
    l.binned(dir, &Ok(())).unwrap();
    assert!(l.hits.is_empty() && l.chosen.is_none() && l.files.is_empty());

    // Something of ours that is dragged closes it at the edge that is seen, not at that of the window.
    let ((ix, iy), (ox, oy)) = (on(300., 20.), on(300., -8.));
    (l.open, l.carrying) = (true, false);
    l.handle(&Event::DragOver { win, x: ox, y: oy }).unwrap();
    assert!(l.open, "from another app");
    l.carrying = true;
    l.handle(&Event::DragOver { win, x: ix, y: iy }).unwrap();
    assert!(l.open);
    l.handle(&Event::DragOver { win, x: ox, y: oy }).unwrap();
    assert!(!l.open && !l.carrying);
    l.open = true;
    l.requests();

    // Windows, commands and copied texts. They are never opened here, and what could lose work asks first.
    let handle = 77;
    let window = Window { handle, title: "Zebra plan".into(), app: App::new("Test Painter", Some("test.painter"), None), minimized: false };
    let mut clips = Clips::default();
    clips.add("a zebra crossing".into(), system::now_ms());
    l.lend(Some(Rc::new(clips)));
    (l.kind, l.line) = (Kind::All, Line::default());
    l.handle(&Event::Typed { win, text: "zebra".into() }).unwrap();
    assert_eq!((l.hits.len(), l.chosen), (2, None), "a copied text isn't chosen while files may still turn up");
    l.handle(&Event::WindowList(vec![window.clone()])).unwrap();
    assert!(matches!(l.hits[0].open, Open::Window { handle: 77, .. }) && l.chosen == Some(0));
    assert_eq!(l.hits.iter().map(|h| h.open.is_last()).collect::<Vec<_>>(), [false, true, true]);
    key(&mut l, Key::Down, with);
    l.handle(&Event::WindowList(vec![])).unwrap();
    assert_eq!((l.hits.len(), l.chosen), (3, Some(1)), "the list stays as it is once something is chosen");
    l.line = Line::default();
    l.handle(&Event::Typed { win, text: "restart".into() }).unwrap();
    assert_eq!(l.hits[0].open, Open::Do(Command::Restart));
    key(&mut l, Key::Enter, with);
    let ask = l.menu.as_ref().map(|m| m.id()).unwrap();
    l.handle(&Event::Key { win: ask, key: Key::Enter, with }).unwrap();
    assert!(l.open && l.menu.is_none(), "Enter twice cancels");
    l.line = Line::default();
    l.handle(&Event::Typed { win, text: "dark look".into() }).unwrap();
    let look = Command::Look(!l.theme.dark);
    l.requests();
    assert_eq!(l.hits[0].open, Open::Do(look));
    key(&mut l, Key::Enter, with);
    assert!(!l.open && matches!(l.requests()[..], [Request::Do(c)] if c == look));
    assert_eq!(l.history, History::default());
    l.lend(None);
    l.open = true;
    l.requests();

    // The rows for what Windows says.
    let app = all.iter().find(|a| a.key == chosen).unwrap();
    let o = Options { key: chosen, verbs: vec![Verb::Admin, Verb::Place], recent: vec![Recent { name: "Plan.docx".into(), path: "C:\\Plan.docx".into() }] };
    let said: Vec<_> = offers(app, &o, |x| x).into_iter().map(|r| match r { Row::Title(t) => t, Row::Line => "-".into(), Row::Item { label, .. } => label }).collect();
    assert_eq!(said, ["Run as administrator", "Open file location", "Recent", "Plan.docx"]);
    // Pinning is passed on.
    l.act(Act::Pin(app.clone())).unwrap();
    assert!(matches!(&l.requests()[..], [Request::Pin(a)] if a == app));
}
