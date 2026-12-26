use super::*;
use platform::window::{Kind, Surface, start};
use platform::{Rect, With};

fn settle(control: WinId, ms: u32) { timer(control, 99, ms); platform::run(|e| !matches!(e, Event::Timer(99))) }
fn monitor(left: i32, scale: f32, primary: bool) -> Monitor { let r = Rect::new(left, 0, left + 1920, 1080); Monitor { rect: r, free: r, work: r, scale, primary } }
/// Real windows that are never shown, half of them on a second, imaginary monitor.
fn some(n: usize) -> (Vec<Surface>, Vec<Window>) {
    (0..n).map(|i| {
        let s = Surface::new(Kind::Window, &format!("Window {i}")).unwrap();
        let x = 100 + (i % 2) as i32 * 1920;
        s.place_inside(Rect::new(x, 100, x + 800, 600), 1.);
        let w = Window { handle: s.id(), title: format!("Window {i}"), app: App::new(&format!("App {}", i % 5), None, None), minimized: i % 7 == 6 };
        (s, w)
    }).unzip()
}

/// One test, because only one can be the running copy. Nothing is shown on screen.
#[test]
fn choosing_and_closing() {
    let Some(_session) = start().unwrap() else { println!("skipped: another copy is running"); return };
    let g = Gfx::new().unwrap();
    let t = Theme::new(&platform::theme::read(), &Default::default());
    let (_kept, mut list) = some(20);
    let (front, icons) = (list[4].handle, Icons::new());
    let mut o = Open::build(&g, &t, &[monitor(0, 1.25, true), monitor(1920, 1.5, false)], (2000, 50), front, false).unwrap();
    let began = std::time::Instant::now();
    assert!(o.fill(&g, &t, &list, &icons).unwrap());
    println!("20 windows on two monitors take {:.1} ms", began.elapsed().as_secs_f32() * 1000.);
    assert_eq!(o.screens[0].monitor.rect.left, 1920, "the monitor in use takes the keyboard");
    assert_eq!(o.tiles.len(), 20);
    for x in &o.tiles {
        let n = list.iter().position(|w| w.handle == x.window).unwrap();
        assert_eq!(o.screens[x.screen].monitor.rect.left, (n % 2) as i32 * 1920, "each window is on its own monitor");
    }
    for s in 0..2 { let m: Vec<bool> = o.tiles.iter().filter(|x| x.screen == s).map(|x| x.minimized).collect(); assert!(m.is_sorted(), "minimised windows come last") }

    let win = o.screens[0].id();
    let key = |o: &mut Open, key| o.handle(&Event::Key { win, key, with: With::default() }).unwrap();
    let now = |o: &Open| o.lit.map(|l| (o.tiles[l.tile].window, l.close));
    let first = o.start();
    o.light(first, true).unwrap();
    assert_eq!(now(&o), Some((front, false)), "starts on the app in front");
    assert_eq!(key(&mut o, Key::Enter), Answer::Choose(front));
    assert_eq!(key(&mut o, Key::Delete), Answer::Close(front));
    assert_eq!(key(&mut o, Key::Escape), Answer::Back);
    key(&mut o, Key::Tab);
    assert_eq!(now(&o), Some((front, true)), "Tab reaches the close button");
    assert_eq!(key(&mut o, Key::Enter), Answer::Close(front));

    // Arrows and Tab reach every window on both monitors.
    let mut seen = std::collections::HashSet::new();
    for _ in 0..40 { key(&mut o, Key::Tab); seen.insert(now(&o).unwrap()); }
    assert_eq!(seen.len(), 40);
    let (mut reached, mut next) = (vec![0], 0);
    while next < reached.len() {
        for k in [Key::Left, Key::Right, Key::Up, Key::Down] {
            o.light(Some(Spot { tile: reached[next], close: false }), true).unwrap();
            key(&mut o, k);
            let to = o.lit.unwrap().tile;
            if !reached.contains(&to) { reached.push(to) }
        }
        next += 1;
    }
    assert_eq!(reached.len(), 20, "arrows alone reach every window");

    // The pointer: at rest it changes nothing, and moving it takes over.
    key(&mut o, Key::Home);
    let (home, other) = (now(&o), o.tiles.iter().position(|x| x.screen == 0 && x.at == 1).unwrap());
    let [x, y, w, h] = o.screens[0].place(1);
    let (x, y) = ((x - 1920. + w / 2.) as i32, (y + h / 2.) as i32);
    type Make = fn(WinId, i32, i32) -> Event;
    let at = |o: &mut Open, e: Make, x, y| o.handle(&e(win, x, y)).unwrap();
    let moved: Make = |win, x, y| Event::Move { win, x, y };
    let down: Make = |win, x, y| Event::Down { win, x, y };
    let up: Make = |win, x, y| Event::Up { win, x, y };
    at(&mut o, moved, x, y);
    at(&mut o, moved, x, y);
    assert_eq!(now(&o), home, "a pointer at rest took over");
    at(&mut o, moved, x + 1, y);
    assert_eq!(now(&o), Some((o.tiles[other].window, false)));
    at(&mut o, down, x, y);
    assert_eq!(at(&mut o, up, x, y), Answer::Choose(o.tiles[other].window));
    at(&mut o, down, x, y);
    assert_eq!(at(&mut o, up, 2, 2), Answer::Stay, "let go somewhere else");
    let b = o.screens[0].button_place(1);
    let (bx, by) = ((b[0] - 1920. + 5.) as i32, (b[1] + 5.) as i32);
    at(&mut o, down, bx, by);
    assert_eq!(at(&mut o, up, bx, by), Answer::Close(o.tiles[other].window));
    at(&mut o, down, 2, 2);
    assert_eq!(at(&mut o, up, 2, 2), Answer::Back, "a click beside the windows goes back");
    // Touch: the button isn't there yet, so the first tap on its place must not close anything.
    o.light(None, false).unwrap();
    at(&mut o, down, bx, by);
    assert_ne!(at(&mut o, up, bx, by), Answer::Close(o.tiles[other].window));

    // Closing one moves on to its neighbour, and the others keep their order.
    key(&mut o, Key::Home);
    let order: Vec<_> = o.tiles.iter().map(|x| x.window).collect();
    list.retain(|w| w.handle != order[0]);
    list.reverse();
    assert!(o.fill(&g, &t, &list, &icons).unwrap());
    assert_eq!(o.tiles.iter().map(|x| x.window).collect::<Vec<_>>(), order[1..]);
    assert_eq!(now(&o), Some((order[1], false)));
    assert!(!o.fill(&g, &t, &list, &icons).unwrap(), "nothing changed, so nothing is drawn");
    o.fill(&g, &t, &[], &icons).unwrap();
    assert!(o.tiles.is_empty() && o.lit.is_none());
    for k in [Key::Enter, Key::Delete, Key::Tab, Key::Right, Key::Home] { assert_eq!(key(&mut o, k), Answer::Stay) }
    switching_and_finding(&g, &t);
}

/// With Alt held, each press goes to the window used before, across monitors.
fn switching_and_finding(g: &Gfx, t: &Theme) {
    let (_kept, list) = some(8);
    let two = [monitor(0, 1.25, true), monitor(1920, 1.5, false)];
    let icons = Icons::new();
    // Window 6 is minimised, so it comes last.
    let order: Vec<_> = [0, 1, 2, 3, 4, 5, 7, 6].map(|i: usize| list[i].handle).into();
    let now = |o: &Open| o.lit.map(|l| o.tiles[l.tile].window);
    for back in [order[0], 0] {
        let mut o = Open::build(g, t, &two, (50, 50), back, true).unwrap();
        o.fill(g, t, &list, &icons).unwrap();
        let first = o.start().filter(|s| o.tiles[s.tile].window == back);
        o.light(first, true).unwrap();
        o.hop(1).unwrap();
        // From the desktop, the window used last. Otherwise the one before it.
        let from = (back != 0) as usize;
        assert_eq!(now(&o), Some(order[from]));
        for i in 1..=8 { o.hop(1).unwrap(); assert_eq!(now(&o), Some(order[(from + i) % 8])) }
        o.hop(-1).unwrap();
        assert_eq!(now(&o), Some(order[(from + 7) % 8]));
        // The pointer between two windows doesn't take the choice away.
        let (win, was) = (o.screens[0].id(), now(&o));
        for x in [2, 3] { o.handle(&Event::Move { win, x, y: 2 }).unwrap(); }
        o.handle(&Event::Leave { win }).unwrap();
        assert_eq!(now(&o), was);
        assert_eq!(o.typing(&Event::Typed { win, text: "a".into() }), None, "letters pressed with Alt aren't typing");
    }

    let mut o = Open::build(g, t, &two, (50, 50), order[4], false).unwrap();
    o.fill(g, t, &list, &icons).unwrap();
    let win = o.screens[0].id();
    let send = |e: Event, o: &mut Open| { let to = o.typing(&e).expect("typing"); o.find(g, t, to, &list, &icons).unwrap(); o.tiles.len() };
    let key = |key| Event::Key { win, key, with: With::default() };
    assert_eq!(send(Event::Typed { win, text: " win".into() }, &mut o), 8);
    assert_eq!(send(Event::Typed { win, text: "dow 3".into() }, &mut o), 1);
    assert_eq!((now(&o), o.press(o.lit)), (Some(order[3]), Answer::Choose(order[3])));
    assert_eq!(send(Event::Typed { win, text: "x".into() }, &mut o), 0);
    assert_eq!(o.handle(&key(Key::Enter)).unwrap(), Answer::Stay, "nothing to choose");
    assert_eq!(send(key(Key::Back), &mut o), 1);
    assert_eq!(send(Event::Set { win, id: screen::FIELD, value: Value::Text("app 2".into()) }, &mut o), 2, "names of apps count");
    assert_eq!(send(key(Key::Escape), &mut o), 8, "the first Esc brings all back");
    assert_eq!(now(&o), Some(order[4]), "and starts again on the window in front");
    for x in &o.tiles { let n = list.iter().position(|w| w.handle == x.window).unwrap(); assert_eq!(x.screen, n % 2, "windows stay on their monitor") }
    assert_eq!(o.typing(&key(Key::Escape)), None, "the second one closes");
}

/// Draws the overview without a window. Coloured areas stand for the live pictures.
/// cargo test -p overview pictures -- --ignored
#[test]
#[ignore = "writes files to target/pictures"]
fn pictures() {
    let _session = start().unwrap().expect("another copy is running");
    let g = Gfx::new().unwrap();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pictures");
    std::fs::create_dir_all(&dir).unwrap();
    for (dark, typed) in [(true, ""), (false, "note")] {
        let sys = platform::theme::System { dark, accent: [0, 120, 212], transparency: false, animations: true, energy_saver: false, contrast: None, wall: None };
        let t = Theme::new(&sys, &Default::default());
        let (w, h) = (1920, 1080);
        let px = g.pixels(w, h, |c| screen::sketch(&g, c, &t, [w as f32, h as f32], 1.25, typed)).unwrap();
        let mut f = b"BM".to_vec();
        for v in [54 + px.len() as u32, 0, 54, 40, w, (h as i32).wrapping_neg() as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { f.extend(v.to_le_bytes()) }
        f.extend(px);
        std::fs::write(dir.join(format!("overview-{}.bmp", if dark { "dark" } else { "light" })), f).unwrap();
    }
}

/// Opens and fills the overview again and again without showing it.
/// cargo test --profile fast -p overview leaks -- --ignored --nocapture
#[test]
#[ignore = "takes about a minute, and no copy of the app may run"]
fn leaks_nothing() {
    let session = start().unwrap().expect("another copy is running");
    let (g, control) = (Gfx::new().unwrap(), session.id());
    let t = Theme::new(&platform::theme::read(), &Default::default());
    let (_kept, list) = some(20);
    let memory = || {
        let ask = format!("(Get-Process -Id {}).PrivateMemorySize64 / 1KB", std::process::id());
        let out = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &ask]).output().unwrap();
        String::from_utf8_lossy(&out.stdout).trim().parse::<f64>().unwrap() as i64
    };
    let at: Vec<i64> = (0..9).map(|_| {
        for _ in 0..25 {
            let mut o = Open::build(&g, &t, &[monitor(0, 1.25, true), monitor(1920, 1.5, false)], (0, 0), 0, false).unwrap();
            o.fill(&g, &t, &list, &Icons::new()).unwrap();
            // All that using it does, except being visible.
            let first = o.start();
            o.light(first, true).unwrap();
            for _ in 0..3 { o.hop(1).unwrap() }
            o.tell();
            for typed in ["window 1", ""] { o.find(&g, &t, typed.into(), &list, &Icons::new()).unwrap() }
            settle(control, 15);
            o.fill(&g, &t, &list[..9], &Icons::new()).unwrap();
            settle(control, 15);
        }
        settle(control, 800);
        memory()
    }).collect();
    // The lowest readings show what is really kept. The first is only warming up.
    let by = at[5..].iter().min().unwrap() - at[1..5].iter().min().unwrap();
    println!("{by} KB more after 100 further rounds ({at:?} KB)");
    assert!(by < 4_000, "memory keeps growing");
}

#[test]
fn titles_are_readable_over_any_wallpaper() {
    for dark in [false, true] {
        let sys = platform::theme::System { dark, accent: [0, 120, 212], transparency: true, animations: true, energy_saver: false, contrast: None, wall: None };
        let t = Theme::new(&sys, &Default::default());
        let over = |top: [f32; 4], under: [f32; 4]| { let m = |i: usize| top[i] * top[3] + under[i] * (1. - top[3]); [m(0), m(1), m(2), 1.] };
        for wall in 0..8 {
            let back = t.veil.over([0, 1, 2].map(|i| (wall >> i & 1) as f32));
            let card = over(t.card, back);
            for (ink, on) in [(t.text, back), (t.text, card), (t.text2, card)] {
                let c = ui::theme::contrast(ink, on);
                assert!(c >= 4.5, "dark={dark} wall={wall}: {c}");
            }
            let ring = ui::theme::contrast(t.accent, back).max(ui::theme::contrast(t.accent, card));
            assert!(ring >= 3., "the chosen window must stand out: dark={dark} wall={wall}: {ring}");
        }
    }
}
