use super::*;
use platform::Rect;
use platform::shell::Monitor;
use platform::window::start;
use shell_core::start::Plan;

fn settle(control: WinId, ms: u32) { timer(control, 99, ms); platform::run(|e| !matches!(e, Event::Timer(99))) }
fn monitor(scale: f32) -> Monitor { let r = Rect::new(0, 0, 1920, 1080); Monitor { rect: r, free: r, work: r, scale, primary: true } }
fn place(keyboard: bool) -> Place { Place { monitor: monitor(1.25), top: 44., at: (960, 1000), from: From::Above, keyboard } }
fn apps(n: usize) -> Vec<App> { (0..n).map(|i| App::new(&format!("{} app {i}", (b'A' + (i % 26) as u8) as char), Some(&format!("test.{i}")), None)).collect() }
fn file(i: u64) -> File { File { path: format!("C:\\Test\\{i}.txt"), name: format!("{i}.txt"), at: 1000 + i } }

/// One test, because only one can be the running copy. Nothing is shown on screen.
#[test]
fn choosing_pinning_and_leaving() {
    let Some(session) = start().unwrap() else { println!("skipped: another copy is running"); return };
    let g = Rc::new(Gfx::new().unwrap());
    let t = Theme::new(&platform::theme::read(), &Default::default());
    let mut s = Start::new(g.clone(), Worker::start(&std::env::temp_dir().join("shell-layer-test-start")), Finder::start(), session.id(), t, Settings::default(), &apps(60), Some(apps(18)));
    // Opened, but not shown.
    let began = std::time::Instant::now();
    s.files = vec![file(1), file(2)];
    s.panel = Some(Panel::new(&g, &s.theme, place(true), Shape { search: true, files: true, phone: false }).unwrap());
    s.fill().unwrap();
    println!("opening takes {:.1} ms", began.elapsed().as_secs_f32() * 1000.);
    // An icon with the tile of an earlier theme came late, and stayed in the dock.
    let (pin, large) = (s.pins[0].clone(), s.panel.as_ref().unwrap().sizes()[0]);
    let now = s.theme.dress(true);
    for (how, taken) in [(shell_core::pixels::Dress { tile: Some([[1, 2, 3]; 2]), ..now }, false), (now, true)] {
        s.handle(&Event::Icon { app: pin.clone(), size: large, pixels: vec![0; (large * large * 4) as usize], dressed: Some(how) }).unwrap();
        assert_eq!(s.pictures[&(pin.key.clone(), large)].is_some(), taken);
    }
    s.go(Some(Spot::Pin(0))).unwrap();
    let win = s.panel.as_ref().unwrap().id();
    let key = |s: &mut Start, key| s.handle(&Event::Key { win, key, with: With::default() }).unwrap();
    let lit = |s: &Start| s.panel.as_ref().and_then(|p| p.lit);
    let scroll = |s: &Start| s.panel.as_ref().unwrap().scroll;

    // Pins beyond the third row scroll into view, and so do apps.
    for _ in 0..3 { key(&mut s, Key::Down) }
    assert_eq!((lit(&s), scroll(&s)[0] > 0.), (Some(Spot::Pin(15)), true));
    for _ in 0..3 { key(&mut s, Key::Right) }
    assert!(matches!(lit(&s), Some(Spot::App(_))));
    key(&mut s, Key::End);
    assert_eq!((lit(&s), scroll(&s)[1] > 1000.), (Some(Spot::App(59)), true));
    key(&mut s, Key::Home);
    assert_eq!((lit(&s), scroll(&s)[1]), (Some(Spot::App(0)), 0.));

    // The wheel scrolls what the pointer is on, and a resting pointer chooses nothing.
    let at = |s: &Start, spot| { let p = s.panel.as_ref().unwrap(); let f = Facts { list: &s.list, pins: &s.pins, files: &s.files, person: "", now: 0 }; let [x, y, w, h] = p.map(&f).place(spot).unwrap(); ((((x + w / 2.) + ui::glass::ROOM) * 1.25) as i32, (((y + h / 2.) + ui::glass::ROOM) * 1.25) as i32) };
    let (x, y) = at(&s, Spot::App(3));
    s.handle(&Event::Move { win, x, y }).unwrap();
    assert_eq!(lit(&s), Some(Spot::App(0)));
    s.handle(&Event::Move { win, x, y: y + 1 }).unwrap();
    assert_eq!(lit(&s), Some(Spot::App(3)));
    s.handle(&Event::Wheel { win, by: -2. }).unwrap();
    assert!(scroll(&s)[1] > 0. && matches!(lit(&s), Some(Spot::App(n)) if n > 3), "what is under the pointer now is lit");

    // Pinning, moving and unpinning are remembered.
    let keys = |s: &Start| s.pins.iter().map(|a| a.key.clone()).collect::<Vec<_>>();
    let app = s.list.apps[59].clone();
    s.act(Act::Pin(app.clone())).unwrap();
    assert_eq!(keys(&s).last(), Some(&app.key));
    s.act(Act::First(app.clone())).unwrap();
    s.act(Act::Shift(app.clone(), 1)).unwrap();
    assert_eq!(keys(&s)[1], app.key);
    s.act(Act::Unpin(app.clone())).unwrap();
    assert_eq!(s.pins, apps(18));
    assert_eq!(s.requests().iter().filter(|r| matches!(r, Request::Pins(_))).count(), 4);

    // Typing goes to the launcher, and closes this.
    s.handle(&Event::Typed { win, text: "w".into() }).unwrap();
    assert!(!s.is_open());
    assert!(matches!(&s.requests()[..], [Request::Shown(false), Request::Search(q)] if q == "w"));
    settle(session.id(), 200);
}

/// Draws the panel into `target/pictures`, without a window: cargo test -p start pictures -- --ignored
#[test]
#[ignore = "makes pictures to look at"]
fn pictures() {
    let _session = start().unwrap().expect("another copy is running");
    let g = Gfx::new().unwrap();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pictures");
    std::fs::create_dir_all(&dir).unwrap();
    let names = ["Browser", "Files", "Windows Settings", "Store", "Mail", "Word", "Excel", "PowerPoint", "Photos", "Calculator", "Notepad", "Paint", "Snipping Tool", "Visual Studio Code", "Terminal", "7-Zip File Manager", "Access", "Adobe Reader", "Audacity", "Blender", "Clock", "Camera", "Calendar"];
    let all: Vec<App> = names.iter().map(|n| App::new(n, None, None)).collect();
    let list = List::new(&all);
    let now = 10_000_000;
    let files: Vec<File> = [("Quarterly plan.docx", 900), ("Trip budget 2027 with a long name that goes on.xlsx", 7300), ("Harbour at low tide.jpg", 100_000)].iter().map(|(n, ago)| File { path: n.to_string(), name: n.to_string(), at: now - ago }).collect();
    let s = 1.5;
    for (name, dark, lit, bare) in [("dark", true, Some(Spot::Pin(6)), false), ("light", false, Some(Spot::App(4)), false), ("empty", true, None, true)] {
        let sys = platform::theme::System { dark, accent: [0, 120, 212], transparency: false, animations: true, energy_saver: false, contrast: None, wall: None };
        let t = Theme::new(&sys, &Default::default());
        let plan = Plan::new(Shape { search: true, files: true, phone: !bare }, 700.);
        let empty = List::default();
        let f = if bare { Facts { list: &empty, pins: &[], files: &[], person: "", now } } else { Facts { list: &list, pins: &all[..14], files: &files, person: "Ada Lovelace", now } };
        let (w, h) = ((shell_core::start::WIDTH * s) as u32, (plan.height * s) as u32);
        let px = g.pixels(w, h, |c| panel::sketch(&g, c, &t, &plan, &f, lit, s)).unwrap();
        let mut b = b"BM".to_vec();
        for v in [54 + px.len() as u32, 0, 54, 40, w, (h as i32).wrapping_neg() as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { b.extend(v.to_le_bytes()) }
        b.extend(px);
        std::fs::write(dir.join(format!("start-{name}.bmp")), b).unwrap();
    }
}
