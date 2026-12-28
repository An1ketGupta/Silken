use super::*;
use crate::content::{Clocks, Closed, Copied, Heights, Helpers, Home, List, Pack, Page, Part, Thumbs, View, Waiting, Written, filter, music, named_after, news, rail, tests::{NOW, hook, laptop, used}};
use crate::shape::{CLOSED_ROUND, EAR};
use platform::status::{Cover, Media};
use platform::theme::System;
use shell_core::agents::{Agent, Agents, Link, Links, Said};
use shell_core::calendar::Day;
use shell_core::clips::{Clips, Copy, Picture};
use shell_core::note::{Notes, Pad};
use shell_core::notch::News;
use shell_core::settings::Settings;
use shell_core::shelf::Shelf;
use shell_core::task::Tasks;
use shell_core::timer::Times;
use std::sync::Arc;

/// Every tile, colour and word can be told from what is behind it, in each theme.
#[test]
fn colours_stand_out() {
    let sys = System { dark: true, accent: [0, 120, 212], transparency: true, animations: true, energy_saver: false, contrast: None, wall: None };
    for look in ui::themes::LOOKS.iter() {
        for dark in [true, false] {
            let t = own(&Theme::of(look, &System { dark, ..sys.clone() }, &Settings::default()));
            for back in [t.solid, t.card] { for i in [Ink::Strong, Ink::Quiet, Ink::Accent, Ink::Alert, Ink::Warm, Ink::Good, Ink::Bad] { assert!(contrast(colour(&t, i), back) >= 4.4, "{} {dark} {i:?}: {}", look.id, contrast(colour(&t, i), back)) } }
            assert!(contrast(t.on_accent, t.accent) >= 4., "{} {dark}: {}", look.id, contrast(t.on_accent, t.accent));
        }
    }
}

/// Draws the notch in all its forms into `target/pictures`, without a window: cargo test -p notch pictures -- --ignored
#[test]
#[ignore = "makes pictures to look at"]
fn pictures() {
    let _session = platform::window::start().unwrap().expect("another copy is running");
    let (g, s) = (Gfx::new().unwrap(), 1.5);
    let g = &g;
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pictures");
    std::fs::create_dir_all(&dir).unwrap();
    let n = 352;
    let art: Vec<u8> = (0..n * n).flat_map(|i| { let (x, y) = ((i % n) as f32 / n as f32, (i / n) as f32 / n as f32); let sun = (((x - 0.55).powi(2) + (y - 0.42).powi(2)).sqrt() < 0.2) as u8 as f32; let sea = (y > 0.62) as u8 as f32; [40. + 60. * sea, 70. + 110. * sun * (1. - sea), 214. + 40. * sun - 90. * sea, 255.].map(|v: f32| v as u8) }).collect();
    let small = shrink(&art, (n, n), (176, 176));
    let st = Media { cover: Some(Arc::new(Cover { size: (n, n), pixels: art })), ..laptop().media.unwrap() };
    // What a browser gives for a video, which is this small. A real one can stand in for it.
    let (vw, vh) = (150, 83);
    let video: Vec<u8> = (0..vw * vh).flat_map(|i| { let (x, y) = (i % vw, i / vw); if (x / 6 + y / 6) % 2 == 0 && y > 50 { [240, 240, 240, 255] } else if x < vw / 2 { [30, 170, 230, 255] } else { [120, 50, 20, 255] } }).collect();
    let video = Media { cover: Some(Arc::new(Cover { size: (vw, vh), pixels: std::env::var("SHELL_COVER").ok().and_then(|f| platform::picture::read(&std::fs::read(f).unwrap(), (vw, vh))).unwrap_or(video) })), title: "A Whole Evening at the Harbour | FULL RECORDING | December 27, 2026".into(), artist: "The Tidelines".into(), previous: false, next: false, shuffle: None, repeat: None, ..st.clone() };
    let plain = Media { cover: None, title: "A Rather Long Title That Needs Two Lines".into(), ..st.clone() };
    let live = Media { time: None, seek: false, shuffle: None, repeat: None, previous: false, ..Media { cover: st.cover.clone(), ..plain.clone() } };
    let long = Media { title: "How We Restored a Hundred-Year-Old Sailing Boat From Nothing, and What It Took in the End".into(), artist: "The Slow Harbour Workshop".into(), shuffle: None, time: Some(shell_core::track::Time { at: 4_210_000, length: 7_930_000, seen: 0, rate: 1000 }), ..st.clone() };
    let paused = Media { playing: false, ..st.clone() };
    // A wide and a high picture.
    let made = |w: u32, h: u32| Arc::new(Thumb { size: (w, h), pixels: (0..w * h).flat_map(|i| { let y = (i / w * 255 / h) as u8; [200 - y / 2, 90 + y / 3, 60 + y / 2, 255] }).collect() });
    let (wide, high) = (made(120, 68), made(84, 119));
    let files = |n: usize, over, chosen: Option<usize>, pack| {
        let (mut shelf, mut thumbs) = (Shelf::default(), Thumbs::new());
        let names = ["Screenshot 2026-12-26 101500.png", "Invoice March.pdf", "Holiday.jpg", "notes.txt"];
        shelf.add(&(0..n).map(|i| format!(r"C:\a\{i}\{}", names[i % 4])).collect::<Vec<_>>());
        for (i, p) in shelf.paths().into_iter().enumerate() { if i % 4 != 3 { thumbs.insert(p, if i % 4 == 0 { wide.clone() } else { high.clone() }); } }
        let picked = chosen.map(|n| shelf.paths().into_iter().step_by(2).take(n).collect());
        Waiting { shelf: &shelf, thumbs: &thumbs, first: 0, over, comes: true, picked: picked.as_ref(), pack }.page(g)
    };
    let clips = |n: usize, find: &str, only: u8, typing, on| {
        let texts = ["Meeting moved to Thursday at 3 pm, room 214. Please bring the printed drafts and the budget from last month.", "https://example.com/a/long/path?with=many&parts=in-it", "#1E90FF", "fn main() {\n    let greeting = \"hello\";\n    println!(\"{greeting}\");\n}\n\n// done", "+44 20 7946 0958"];
        let mut c = Clips::default();
        for i in (0..n).rev() {
            let what = match i % 7 { 2 => Copy::Picture(Arc::new(Picture { size: (1600, 1600), file: vec![i as u8], small: (176, 176), pixels: small.clone() })), 4 => Copy::Files(vec![format!(r"C:\a\Invoice {i}.pdf"), r"C:\a\Holiday.jpg".into()]), k => Copy::Text(format!("{}{}", texts[k - (k > 2) as usize - (k > 4) as usize], " ".repeat(i / 7))) };
            c.take(what, 1_000_000 - i as i64 * 95_000);
        }
        if n > 8 { c.pin(3) }
        let line = Line::new(find);
        Copied { clips: &c, found: &c.find(find, filter(only)), first: 0, line: &line, typing, only: filter(only), on, now: 1_000_000 }.page(g)
    };
    let agents = |how: u8, view: View| {
        let mut a = Agents::default();
        let mut say = |id, e: &str, who: &str, tool: &str, input: &str, at| { let agent = if who == "holiday-planner" { Agent::Codex } else { Agent::Claude }; a.hear(id, Said { agent, ..hook(e, who, who, tool, input) }, at); };
        if how == 8 { say(1, "UserPromptSubmit", "garden", "", "0", 0); say(2, "PostToolUse", "garden", "Bash", r#"{"command":"cargo test --workspace"}"#, 0); say(3, "Stop", "holiday-planner", "", "0", -500_000) }
        if how == 3 { say(1, "Stop", "shop", "", "0", -9_000_000) }
        if (3..8).contains(&how) || how >= 9 { say(1, "UserPromptSubmit", "website", "", "0", -900_000); say(1, "Stop", "website", "", "0", -500_000); say(2, "Notification", "holiday-planner", "", "0", -100_000); say(3, "UserPromptSubmit", "garden", "", "0", 0); say(3, "PostToolUse", "garden", "Edit", r#"{"file_path":"C:/work/garden/src/watering.rs"}"#, 0); }
        match how {
            4 => { say(4, "PermissionRequest", "garden", "Bash", r#"{"command":"git push origin main\nnpm publish --access public"}"#, 0); say(5, "PermissionRequest", "website", "Bash", r#"{"command":"ls"}"#, 0) }
            5 => say(4, "PermissionRequest", "garden", "Edit", r#"{"file_path":"C:\\work\\garden\\src\\plants\\watering.rs","old_string":"a\nb","new_string":"c"}"#, 0),
            6 => say(4, "PermissionRequest", "garden", "PowerShell", &format!(r#"{{"command":"{}"}}"#, "Get-ChildItem C:/work/garden -Recurse | Remove-Item -Force; ".repeat(20)), 0),
            7 => say(4, "PermissionRequest", "garden", "AskUserQuestion", r#"{"questions":[{"question":"Should the watering plan repeat every week or every month?"}]}"#, 0),
            10 => { for (i, c) in ["npm test", "ls", "cargo run"].iter().enumerate() { say(6, "PermissionRequest", "garden", "Bash", &format!(r#"{{"command":"{c}"}}"#), -90_000 + i as i64 * 30_000); } }
            _ => {}
        }
        if how == 10 { for id in [6, 6, 6] { a.answered(id) } }
        if how == 11 { a.hear(8, used(Agent::Claude, 24, 41), 0); a.hear(9, used(Agent::Codex, 86, 63), 0); }
        let on = Link::On;
        let links = match how { 0 => Links::default(), 1 => Links { claude: Link::Failed, ..Default::default() }, 2 | 8 => Links { claude: on, ..Default::default() }, _ => Links { claude: on, codex: on, line: if how == 11 { on } else { Link::Off } } };
        Helpers { agents: &a, links, fresh: how == 9, ready: true, view, first: 0, now: 0 }.page(g)
    };
    let list = |how: u8| {
        let mut t = Tasks::default();
        if how > 0 { for x in ["Send the drafts to Ada today 30m", "Call the harbour office tomorrow", "Plan the garden for spring friday 1h30", "Read the new contract 45m", "Book the train 10m"] { t.add(x, NOW); } }
        if how > 1 { t.add("Water the plants", NOW); t.check(6); t.spend(1, 25); t.due(5, Some(Day { day: 26, ..NOW })) }
        t
    };
    let tasks = |how: u8, typed: &str| { let t = list(how); List { tasks: &t, today: NOW, first: 0, line: &Line::new(typed), typing: !typed.is_empty(), on: (how > 1).then_some(4), free: true }.page(g) };
    let clock = |how: u8| {
        let mut t = Times::default();
        if how == 1 || how == 4 { t.focus.toggle(0); t.watch.toggle(-3_000_000) }
        if how == 2 { t.focus.toggle(0); t.focus.ring(i64::MAX / 2); }
        if how == 3 { t.focus.choose(true); t.focus.set(12) }
        t
    };
    let times = |how: u8, now: i64| { let t = clock(how); Clocks { times: &t, now, task: (how == 1).then_some("Send the drafts to Ada") }.page(g) };
    let home = |m: Option<&Media>, how: u8, tasks: u8, awake| {
        let (times, tasks) = (clock(how), list(tasks));
        Home { media: m, now: 0, ticks: 754_000, times: &times, task: None, tasks: &tasks, today: NOW, name: "Monday, 28 December", line: &Line::default(), typing: false, awake: Some(awake) }.page(g)
    };
    let heights = Heights::default();
    let notes = |how: u8| {
        let mut n = Notes::default();
        let texts = ["# Trip to the coast\nLeave early on Friday, before the traffic. The house is the blue one behind the harbour.\n- [x] Book the train\n- [x] Ask Ada about the keys\n- [ ] Pack the tent and the lamp\n- [ ] Water the plants\n# Ideas\n- Walk to the lighthouse\n- Smoked fish at the pier", "Shopping\n- [ ] Bread\n- [ ] Tea", "Door code for the workshop", "# Book list\n- The Slow Harbour"];
        for (i, t) in texts.iter().enumerate().take(if how == 0 { 0 } else { 4 }) { let id = n.add(0).unwrap(); n.write(id, t.to_string(), -(i as i64) * 7_000_000); }
        if how > 0 { n.pin(3) }
        let mut p = Pad::new(texts[0]);
        p.go(1, 19, false);
        p.go(1, 12, how == 1);
        if how == 3 { let id = n.add(1).unwrap(); p = Pad::default(); return Written { notes: &n, line: &Line::default(), typing: Some(Part::Row(0)), first: 0, open: Some((id, &p, 0.)), heights: &heights, now: 0, scale: s, sure: true }.page(g) }
        Written { notes: &n, line: &Line::new(if how == 2 { "xyz" } else { "" }), typing: Some(if how == 2 { Part::Find } else { Part::Row(1) }), first: 0, open: (how > 0).then_some((1, &p, 0.)), heights: &heights, now: 0, scale: s, sure: false }.page(g)
    };
    let small = |media: Option<&Media>, asks, timer: bool, task: Option<&str>, works, room| { let t = clock(timer as u8 * 4); Closed { media, asks, time: t.short(754_000).filter(|_| timer), task, works, room }.page(g, 13.) };
    let claude = Some(Agent::Claude);
    let pages: Vec<(&str, Part, Page)> = vec![
        ("home", Part::Home, home(Some(&st), 1, 2, true)), ("home-quiet", Part::Home, home(None, 0, 0, false)), ("home-plain", Part::Home, home(Some(&long), 0, 1, false)), ("home-keys", Part::Home, home(Some(&st), 0, 2, false)),
        ("music", Part::Music, music(g, Some(&st), None, 0)), ("music-plain", Part::Music, music(g, Some(&plain), None, 0)), ("music-video", Part::Music, music(g, Some(&video), None, 0)), ("music-live", Part::Music, music(g, Some(&live), None, 0)), ("music-long", Part::Music, music(g, Some(&long), None, 0)), ("music-none", Part::Music, music(g, None, None, 0)), ("music-keys", Part::Music, music(g, Some(&st), None, 0)), ("music-source", Part::Music, music(g, Some(&st), None, 0)),
        ("files-none", Part::Files, files(0, false, None, Pack::No)), ("files-over", Part::Files, files(3, true, None, Pack::No)), ("files", Part::Files, files(8, false, None, Pack::No)), ("files-many", Part::Files, files(23, false, None, Pack::Runs)), ("files-select", Part::Files, files(12, false, Some(3), Pack::No)), ("files-keys", Part::Files, files(12, false, Some(3), Pack::No)),
        ("clips-off", Part::Clips, clips(0, "", 0, false, false)), ("clips-none", Part::Clips, clips(0, "", 0, false, true)), ("clips", Part::Clips, clips(23, "", 0, false, true)), ("clips-find", Part::Clips, clips(23, "meet", 0, true, true)), ("clips-images", Part::Clips, clips(30, "", 5, false, true)), ("clips-nothing", Part::Clips, clips(23, "xyz", 0, true, true)), ("clips-keys", Part::Clips, clips(9, "", 0, false, true)),
        ("timer", Part::Timer, times(0, 0)), ("timer-runs", Part::Timer, times(1, 754_000)), ("timer-over", Part::Timer, times(2, 0)), ("timer-break", Part::Timer, times(3, 0)), ("timer-keys", Part::Timer, times(1, 754_000)),
        ("tasks", Part::Tasks, tasks(2, "")), ("tasks-new", Part::Tasks, tasks(1, "Call Ada tomorrow 30m")), ("tasks-none", Part::Tasks, tasks(0, "")), ("tasks-keys", Part::Tasks, tasks(2, "")),
        ("notes", Part::Notes, notes(1)), ("notes-none", Part::Notes, notes(0)), ("notes-find", Part::Notes, notes(2)), ("notes-new", Part::Notes, notes(3)), ("notes-keys", Part::Notes, notes(1)),
        ("agents-off", Part::Agents, agents(0, View::Sessions)), ("agents-failed", Part::Agents, agents(1, View::Sessions)), ("agents-none", Part::Agents, agents(2, View::Sessions)), ("agents", Part::Agents, agents(3, View::Sessions)), ("agents-asks", Part::Agents, agents(4, View::Sessions)), ("agents-asks-keys", Part::Agents, agents(4, View::Sessions)), ("agents-edit", Part::Agents, agents(5, View::Sessions)), ("agents-long", Part::Agents, agents(6, View::Sessions)), ("agents-question", Part::Agents, agents(7, View::Sessions)), ("agents-few", Part::Agents, agents(8, View::Sessions)), ("agents-fresh", Part::Agents, agents(9, View::Sessions)),
        ("agents-usage", Part::Agents, agents(11, View::Usage)), ("agents-usage-off", Part::Agents, agents(3, View::Usage)), ("agents-alerts", Part::Agents, agents(10, View::Alerts)), ("agents-alerts-none", Part::Agents, agents(2, View::Alerts)), ("agents-keys", Part::Agents, agents(3, View::Sessions)),
        ("c-named", Part::None, named_after(g, 13., "Ada", 900.)), ("c-named-long", Part::None, named_after(g, 13., "Wolfeschlegelsteinhausenbergerdorff", 900.)),
        ("c-playing", Part::None, small(Some(&st), None, false, None, 0, 900.)), ("c-paused", Part::None, small(Some(&paused), None, false, None, 0, 180.)), ("c-playing-timer", Part::None, small(Some(&st), None, true, None, 0, 900.)), ("c-playing-all", Part::None, small(Some(&st), None, true, None, 2, 900.)), ("c-playing-waits", Part::None, small(Some(&st), claude, true, None, 2, 900.)),
        ("c-timer", Part::None, small(None, None, true, None, 0, 900.)), ("c-timer-task", Part::None, small(None, None, true, Some("Send the drafts to Ada"), 1, 900.)), ("c-waits", Part::None, small(None, claude, false, None, 0, 900.)), ("c-waits-timer", Part::None, small(None, claude, true, None, 0, 900.)),
        ("c-charging", Part::None, news(g, 13., &News::Charging(64), None)), ("c-low", Part::None, news(g, 13., &News::Low(20), None)), ("c-headphones", Part::None, news(g, 13., &News::Headphones("WH-1000XM5".into()), None)), ("c-shot", Part::None, news(g, 13., &News::Shot, Some(wide.clone()))), ("c-download", Part::None, news(g, 13., &News::Download, Some(high.clone()))), ("c-time", Part::None, news(g, 13., &News::Time(25, false), None)), ("c-rest", Part::None, news(g, 13., &News::Time(5, true), None)), ("c-copied", Part::None, news(g, 13., &News::Copied, None)), ("c-packed", Part::None, news(g, 13., &News::Packed(true), None)), ("c-unpacked", Part::None, news(g, 13., &News::Packed(false), None)),
        ("c-asks", Part::None, news(g, 13., &News::Waits(Agent::Codex, "garden".into()), None)), ("c-finished", Part::None, news(g, 13., &News::Finished(Agent::Claude, "holiday-planner".into()), None)), ("c-attention", Part::None, news(g, 13., &News::Attention("WhatsApp".into()), None)),
    ];
    let only = std::env::var("SHELL_ONLY").unwrap_or_default();
    // For the README, in the colours of another theme.
    let theme = std::env::var("SHELL_THEME").ok();
    let set = Settings { theme: theme.clone().unwrap_or(Settings::default().theme), ..Settings::default() };
    let theme = theme.map_or(String::new(), |t| format!("-{t}"));
    let sys = System { dark: true, accent: [0, 120, 212], transparency: false, animations: true, energy_saver: false, contrast: None, wall: None };
    for (mode, sys) in [("-dark", sys.clone()), ("-light", System { dark: false, ..sys.clone() }), ("-contrast", System { contrast: Some([[0; 3], [255; 3], [26, 235, 255], [0; 3]]), ..sys })] {
        let t = own(&Theme::new(&sys, &set));
        for (name, page, (items, w, h)) in pages.iter().filter(|p| p.0.starts_with(&only)) {
            let (edge, foot) = (40. * s, 24. * s);
            let below: Vec<Item> = if *page == Part::None { vec![] } else { rail(g, *page, [8, 2, 1]) };
            let (w, h) = (w * s, h * s);
            let (pw, ph) = ((w + 2. * edge) as u32, (if below.is_empty() { h } else { h + (crate::content::MOST[1] - crate::content::OPEN[1]) * s } + foot) as u32);
            let px = g.pixels(pw, ph, |c| {
                let behind = [0.45, 0.6, 0.66, 1.];
                c.fill([0., 0., pw as f32, ph as f32], 0., behind)?;
                let r = if h > 100. * s && !t.contrast { t.radius.panel } else { CLOSED_ROUND } * s;
                // The flares are drawn as a band with round cut-outs.
                let e = EAR * s;
                let paper = items.iter().find(|i| i.look == Look::Player(player::Look::Paper)).and_then(|i| toned(&t, i.tone)).map_or(t.solid, |t| t.solid);
                if !t.contrast { c.fill([edge - e, 0., w + 2. * e, e], 0., paper)?; for x in [edge - 2. * e, edge + w] { c.fill([x, 0., 2. * e, 2. * e], e, behind)? } }
                c.fill([edge, -r, w, h + r], r, t.solid)?;
                if t.contrast { outline(c, [edge, -r, w, h + r], r, 1., t.edge)? }
                for i in items.iter().chain(&below) {
                    let own = toned(&t, i.tone);
                    let t = own.as_ref().unwrap_or(&t);
                    if i.look == Look::Player(player::Look::Paper) { if own.is_some() { c.fill([edge, -r, w, h + r], r, t.solid)? } continue }
                    c.at([(edge + i.area[0] * s).round(), (i.area[1] * s).round()], |c| paint(g, t, i, s, c))?
                }
                if *name == "music-source" { for i in items.iter().filter(|i| i.part == Part::Source) { let ([x, y, w, h], _) = glow(i, false, s); c.within([edge + x, y, w, h], |c| leads(c, toned(&t, i.tone).as_ref().unwrap_or(&t), [edge + x, y, w, h], false, s))? } }
                // The keyboard is only ever on one of them.
                for i in items.iter().chain(&below).filter(|i| name.ends_with("-keys") && i.active() && !i.part.typed()) { let ([x, y, w, h], r) = glow(i, true, s); ui::paint::ring(c, toned(&t, i.tone).as_ref().unwrap_or(&t), [edge + x, y, w, h], r, s)? }
                Ok(())
            }).unwrap();
            let mut f = b"BM".to_vec();
            for v in [54 + px.len() as u32, 0, 54, 40, pw, (ph as i32).wrapping_neg() as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { f.extend(v.to_le_bytes()) }
            f.extend(px);
            std::fs::write(dir.join(format!("Notch-{name}{theme}{mode}.bmp")), f).unwrap();
        }
    }
}
