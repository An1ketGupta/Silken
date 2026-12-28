//! What Claude Code and Codex do, what they wait for, and how much of their plans is used.
use super::*;
use shell_core::agents::{Agents, Limit, Link, Links, State as Doing};
use shell_core::calendar::{ago, long_ago};

/// What the page shows while nobody waits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View { #[default] Sessions, Usage, Alerts }

pub struct Helpers<'a> {
    pub agents: &'a Agents,
    pub links: Links,
    /// Codex has just been connected and said nothing yet, as the user has to trust our hooks there first.
    pub fresh: bool,
    /// What is asked has been in sight for a moment, so a click is meant for it.
    pub ready: bool,
    pub view: View,
    pub first: usize,
    /// Milliseconds since 1970.
    pub now: i64,
}
/// The most sessions that are shown, in two columns, and the most alerts.
pub const SESSIONS: usize = 8;
pub const ALERTS: usize = 6;
/// What is asked, and the space around the text inside.
const ASKED: [f32; 4] = [PAD, HEAD, WIDE, 216.];
pub const ASKED_ROOM: [f32; 2] = [14., 12.];
pub const ASKED_TEXT: f32 = 12.5;
/// All of it can be read, so it may be allowed.
fn legible(g: &Gfx, text: &str) -> bool { g.fits(text, Font::Text, ASKED_TEXT, ASKED[2] - 2. * ASKED_ROOM[0], ASKED[3] - 2. * ASKED_ROOM[1]) }

fn connect(a: Agent) -> (Part, &'static str, &'static str) {
    match a { Agent::Claude => (Part::Connect, "Connect Claude Code", "Adds hooks to Claude Code's settings file"), Agent::Codex => (Part::ConnectCodex, "Connect Codex", "Adds a file with hooks to Codex's settings") }
}
/// When a limit starts afresh, in few words.
fn afresh(l: Limit, now: i64) -> String {
    use platform::system::{day_of, time_of, written};
    let (time, day) = (time_of(l.until), day_of(l.until));
    if day == day_of(now / 1000) { format!("Resets at {time}") } else { format!("Resets {} at {time}", written(day, "ddd")) }
}

impl Helpers<'_> {
    pub fn page(&self, g: &Gfx) -> Page {
        let failed = Agent::ALL.into_iter().find(|a| self.links.of(*a) == Link::Failed);
        if !self.links.any() { return self.invite(g, failed) }
        if !self.agents.waiting().is_empty() { return self.asked(g) }
        let mut s = Sheet::new(g, "Agents", &if self.view == View::Sessions { self.sum() } else { String::new() });
        for (part, name, view) in [(Part::Alerts, "Alerts", View::Alerts), (Part::Usage, "Usage", View::Usage), (Part::Sessions, "Sessions", View::Sessions)] { let on = self.view == view; s.chip(part, name, on, "").state = State::Chosen(on) }
        match self.view { View::Sessions => self.sessions(&mut s, failed), View::Usage => self.usage(&mut s), View::Alerts => self.alerts(&mut s) }
        s.page()
    }
    fn sum(&self) -> String {
        let count = |s: Doing, what: &str| { let n = self.agents.sessions().iter().filter(|x| x.state == s).count(); (n > 0).then(|| format!("{n} {what}")) };
        [count(Doing::Needs, "waiting"), count(Doing::Works, "working"), count(Doing::Done, "done")].into_iter().flatten().collect::<Vec<_>>().join(", ")
    }
    fn invite(&self, g: &Gfx, failed: Option<Agent>) -> Page {
        let title = "Know when your coding agents wait";
        let there: Vec<Agent> = Agent::ALL.into_iter().filter(|a| self.links.of(*a) != Link::Missing).collect();
        let more = if there.is_empty() { "Neither Claude Code nor Codex was found on this PC. Use one of them once, then connect it here.".to_string() }
            else if let Some(a) = failed { format!("That didn't work. {0}'s settings can't be changed, or have something in them that isn't expected. They were left as they are.", a.name()) }
            else { "When one asks for permission, you can answer here instead of going to its window. Connecting adds hooks to its settings on this PC. You can take them out again in our settings. Nothing leaves this PC.".into() };
        let mut s = Sheet::new(g, "Agents", "");
        s.add(Item::plain([PAD, HEAD, WIDE, TALL], Look::Tile));
        s.add(Item::plain([PAD + 24., HEAD + 34., 32., 32.], Look::Icon(AGENT, 26., Ink::Quiet)));
        s.add(Item::new(Part::Said(2), [PAD + 24., HEAD + 78., WIDE - 48., 28.], text(title, Font::Title, 18., Ink::Strong), title));
        s.add(Item { state: if there.is_empty() || failed.is_some() { State::Live } else { State::None }, ..Item::new(Part::Said(3), [PAD + 24., HEAD + 110., 490., 60.], Look::Lines(more.clone()), more) });
        let mut x = PAD + 24.;
        for a in &there { let ((part, name, help), first) = (connect(*a), x == PAD + 24.); let wide = s.wide(name) + 6.; s.add(Item { help, ..Item::new(part, [x, HEAD + 184., wide, 32.], Look::Chip(name, first), name) }); x += wide + 8. }
        if there.is_empty() { s.add(Item::new(Part::Connect, [x, HEAD + 184., 96., 32.], Look::Chip("Try again", true), "Try again")) }
        s.page()
    }
    /// Someone waits, and that has the page for itself.
    fn asked(&self, g: &Gfx) -> Page {
        let all = self.agents.waiting();
        let Some(w) = all.first() else { return Sheet::new(g, "Agents", "").page() };
        let a = &w.ask;
        let mut s = Sheet::new(g, &a.title, "");
        s.v[0].state = State::Live;
        let who = format!("{} in {}{}", w.agent.name(), w.project, if all.len() > 1 { format!(", 1 of {}", all.len()) } else { String::new() });
        let wide = (g.text_width(&who, Font::Text, 12.).ceil() + 3.).min(300.);
        s.put(wide, 28., Item::new(Part::Said(1), [0.; 4], at_right(&who, 12., Ink::Quiet), who.clone()));
        s.add(Item::new(Part::Said(2), ASKED, Look::Asked(a.text.clone()), if a.text.is_empty() { "No details".into() } else { a.text.clone() }));
        const Y: f32 = ASKED[1] + ASKED[3] + 12.;
        let mut x = PAD;
        let mut chip = |s: &mut Sheet, part, wide: f32, name, on, off, help| { s.add(Item { disabled: off, help, ..Item::new(part, [x, Y, wide, 32.], Look::Chip(name, on), name) }); x += wide + 8.; };
        let whole = a.yes_or_no && a.whole && legible(g, &a.text);
        if whole { chip(&mut s, Part::Allow, 92., "Allow", true, !self.ready, "Only this once") }
        if a.yes_or_no { chip(&mut s, Part::Deny, 92., "Deny", false, !self.ready, "It asks what to do instead") }
        if w.window != 0 { chip(&mut s, Part::Show, 136., "Go to its window", false, false, "Answer there") }
        let hint = if !a.yes_or_no { "Answer this in its window." } else if !whole { "It can't all be shown here, so allow it in its window." } else { "" };
        if !hint.is_empty() { s.add(Item::new(Part::Said(3), [x + 4., Y, RIGHT - x - 4., 32.], text(hint, Font::Text, 12., Ink::Quiet), hint)) }
        s.page()
    }
    fn sessions(&self, s: &mut Sheet, failed: Option<Agent>) {
        let all = self.agents.sessions();
        // In the last line: what is still to do for the other one.
        let other = Agent::ALL.into_iter().find(|a| matches!(self.links.of(*a), Link::Off | Link::Failed));
        let mut foot = FOOT;
        if self.fresh && self.links.on(Agent::Codex) {
            let hint = "One more step: type /hooks in Codex, and trust the new ones";
            foot -= 34.;
            s.add(Item { state: State::Live, ..Item::new(Part::Said(3), [PAD, FOOT - 26., WIDE, 26.], text(hint, Font::Text, 12., Ink::Accent), hint) });
        } else if let Some(a) = other {
            let (part, name, help) = connect(a);
            foot -= 34.;
            let wide = s.wide(name);
            s.add(Item { help, ..Item::new(part, [PAD, FOOT - 26., wide, 26.], Look::Chip(name, false), name) });
            if let Some(a) = failed { let f = format!("{} couldn't be connected", a.name()); s.add(Item { state: State::Live, ..Item::new(Part::Said(4), [PAD + wide + 12., FOOT - 26., WIDE - wide - 12., 26.], text(&f, Font::Text, 12., Ink::Quiet), f) }) }
        }
        if all.is_empty() {
            let title = "Nothing is running";
            let more = match (self.links.on(Agent::Claude), self.links.on(Agent::Codex)) { (true, true) => "Claude Code and Codex show up here as soon as you send them something.", (true, false) => "Claude Code shows up here as soon as you send it something.", _ => "Codex shows up here as soon as you send it something." };
            s.add(Item::new(Part::Said(9), [PAD, HEAD, WIDE, foot - HEAD], Look::Drop { over: false, icon: AGENT, title, more }, format!("{title}. {more}")));
            return;
        }
        // Few of them get the whole width.
        const EACH: f32 = 57.;
        let (columns, fit) = (if all.len() > 3 { 2 } else { 1 }, if foot < FOOT { SESSIONS - 2 } else { SESSIONS });
        let wide = (WIDE - GAP * (columns - 1) as f32) / columns as f32;
        for (at, i) in rows(self.first, all.len(), fit, 2).enumerate() {
            let x = &all[i];
            let ago = long_ago((self.now - x.since) / 1000);
            let (says, ink, more) = match x.state {
                Doing::Works if x.doing.is_empty() => ("Working", Ink::Accent, format!("Started {}", ago.to_lowercase())),
                Doing::Works => ("Working", Ink::Accent, x.doing.clone()),
                Doing::Needs => ("Waits for you", Ink::Alert, "Answer in its window".into()),
                Doing::Done => ("Done", Ink::Good, ago),
            };
            let label = format!("{} in {}, {says}. {more}", x.agent.name(), x.project);
            let area = [PAD + (at % columns) as f32 * (wide + GAP), HEAD + (at / columns) as f32 * (EACH + GAP), wide, EACH];
            s.add(Item { disabled: x.window == 0, help: "Goes to its window", ..Item::new(Part::Session(i as u8), area, Look::Session { icon: sign(x.agent), name: x.project.clone(), more, says, ink }, label) });
        }
    }
    /// How much of each plan is used.
    fn usage(&self, s: &mut Sheet) {
        let all: Vec<Agent> = Agent::ALL.into_iter().filter(|a| self.links.on(*a)).collect();
        let wide = (WIDE - GAP * (all.len() - 1) as f32) / all.len() as f32;
        for (n, a) in all.iter().enumerate() {
            let (x, id) = (PAD + n as f32 * (wide + GAP), 10 + 10 * n as u8);
            s.add(Item::plain([x, HEAD, wide, TALL], Look::Tile));
            s.add(Item::plain([x + 16., HEAD + 14., 20., 22.], Look::Icon(sign(*a), 15., Ink::Quiet)));
            s.add(Item::new(Part::Said(id), [x + 44., HEAD + 14., wide - 60., 22.], text(a.name(), Font::Bold, 13., Ink::Strong), a.name()));
            let l = self.agents.limits(*a, self.now);
            if !l.any() {
                let (more, turn) = match (a, self.links.line) {
                    (Agent::Codex, _) => ("Shows up when Codex has finished something, if you use it with a plan.", false),
                    (_, Link::On) => ("Shows up after the next answer of Claude Code, if you use it with a Pro or Max plan.", false),
                    (_, Link::Taken) => ("Claude Code only tells this to its status line, and you have one of your own. We leave that alone.", false),
                    (_, Link::Failed | Link::Missing) => ("That didn't work. Claude Code's settings were left as they are.", true),
                    (_, Link::Off) => ("Claude Code only tells this to its status line. Turning it on adds a short one to its settings, which shows the same there.", true),
                };
                s.add(Item { state: if self.links.line == Link::Off { State::None } else { State::Live }, ..Item::new(Part::Said(id + 1), [x + 16., HEAD + 52., wide - 32., 84.], Look::Lines(more.into()), more) });
                if turn { let w = s.wide("Turn on") + 6.; s.add(Item { help: "Adds a status line to Claude Code's settings file", ..Item::new(Part::Limits, [x + 16., HEAD + 150., w, 30.], Look::Chip("Turn on", true), "Turn on") }) }
                continue;
            }
            const DIAL: f32 = 84.;
            for (k, (name, l)) in [("Session", l.session), ("Week", l.week)].into_iter().filter_map(|(n, l)| Some((n, l?))).enumerate() {
                let y = HEAD + 52. + k as f32 * (DIAL + 16.);
                let ink = if l.used >= 80 { Ink::Alert } else { Ink::Accent };
                let when = afresh(l, self.now);
                s.add(Item::plain([x + 16., y, DIAL, DIAL], Look::Dial { used: l.used, ink }));
                let left = x + 16. + DIAL + 16.;
                s.add(Item::new(Part::Said(id + 2 + k as u8), [left, y + 18., x + wide - left - 8., 24.], text(name, Font::Bold, 14., Ink::Strong), format!("{name}, {}% used. {when}", l.used)));
                s.add(Item::plain([left, y + 42., x + wide - left - 8., 20.], text(&when, Font::Text, 12., Ink::Quiet)));
            }
        }
    }
    /// What they were noticed for before.
    fn alerts(&self, s: &mut Sheet) {
        let all = self.agents.alerts();
        if all.is_empty() { return s.add(alone("\u{EA8F}", "No alerts yet", "When an agent waits for you, or is done after a while, you can look it up here.")) }
        s.chip(Part::Clear, "Clear", false, "Forgets them");
        let shown = rows(self.first, all.len(), ALERTS, 1);
        s.pager(&shown, all.len(), ["Newer alerts", "Older alerts"]);
        const EACH: f32 = (TALL - 5. * 5.) / ALERTS as f32;
        for (at, i) in shown.enumerate() {
            let a = &all[i];
            let more = if !a.waited { "Was done" } else if a.what.is_empty() { "Waited for you" } else { &a.what };
            let when = ago((self.now - a.at) / 1000);
            s.add(Item { disabled: a.window == 0, help: "Goes to its window", ..Item::new(Part::Alert(i as u8), [PAD, HEAD + at as f32 * (EACH + 5.), WIDE, EACH], Look::Alert { icon: sign(a.agent), name: a.project.clone(), more: more.into(), ago: when.clone(), ink: if a.waited { Ink::Alert } else { Ink::Good } }, format!("{} in {}. {more}, {when}", a.agent.name(), a.project)) });
        }
    }
}
