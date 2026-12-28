//! What the companion does and where it is. It draws nothing.
use crate::agents::Agent;

/// What it is doing, from what matters least to what matters most.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mood { #[default] Watches, Listens, Focuses, Types, Dry, Sleeps, Cheers, Calls }
pub const MOODS: [Mood; 8] = [Mood::Watches, Mood::Types, Mood::Listens, Mood::Focuses, Mood::Calls, Mood::Dry, Mood::Cheers, Mood::Sleeps];

/// What goes on around it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Around { pub plays: bool, /** The focus timer runs. */ pub focus: bool, /** Something was typed a moment ago. */ pub types: bool, /** The battery is nearly empty. */ pub dry: bool, /** Nobody has used the PC for a while. */ pub away: bool, /** Something was finished a moment ago. */ pub cheers: bool, /** Claude Code or Codex waits for an answer. */ pub waits: bool }
impl Around {
    pub fn mood(&self) -> Mood {
        [(self.plays, Mood::Listens), (self.focus, Mood::Focuses), (self.types, Mood::Types), (self.dry, Mood::Dry), (self.away, Mood::Sleeps), (self.cheers, Mood::Cheers), (self.waits, Mood::Calls)]
            .into_iter().filter(|m| m.0).map(|m| m.1).max().unwrap_or_default()
    }
}
/// Whether its eyes can be anywhere. In some moods they are closed or drawn differently.
impl Mood { pub fn sees(self) -> bool { !matches!(self, Self::Listens | Self::Cheers | Self::Sleeps) } }

/// A battery this low makes it thirsty, in percent, while the PC isn't plugged in.
pub const DRY: u8 = 15;

/// Where it looks, as parts of how far its pupils go. `(dx, dy)` is where the pointer is, seen from its eyes. The nearer that is, the straighter it looks.
pub fn gaze((dx, dy): (f32, f32), reach: f32) -> [f32; 2] {
    let far = (dx * dx + dy * dy).sqrt();
    if far < 1. { return [0.; 2] }
    let k = (far / reach.max(1.)).min(1.) / far;
    [dx * k, dy * k]
}

/// Where it stands: the middle of its feet. `at` is how far along the screen, `wide` how much room it needs, `floor` the
/// free area as left, right and bottom. The dock is what it can stand on, as left, right and top.
pub fn stand(at: f32, wide: f32, [left, right, bottom]: [f32; 3], dock: Option<[f32; 3]>) -> [f32; 2] {
    let half = (wide / 2.).min((right - left) / 2.);
    let x = (left + (right - left) * at).clamp(left + half, right - half);
    let Some([a, b, top]) = dock else { return [x, bottom] };
    // One foot in the air would look as if it fell, and right at the end it would cover an icon. So it takes a step, to
    // whichever side is nearer and has room.
    let (on, beside) = ([a + half * 0.6, b - half * 0.6], [a - half * 1.1, b + half * 1.1]);
    if on[0] > on[1] || x <= beside[0] || x >= beside[1] { return [x, bottom] }
    if x >= on[0] && x <= on[1] { return [x, top] }
    let end = usize::from(x > on[1]);
    let room = beside[end] >= left + half && beside[end] <= right - half;
    if room && (x - beside[end]).abs() < (x - on[end]).abs() { [beside[end], bottom] } else { [on[end], top] }
}
/// The other way round, after it was put somewhere.
pub fn at(x: f32, [left, right, _]: [f32; 3]) -> f32 { if right > left { ((x - left) / (right - left)).clamp(0., 1.) } else { 0.5 } }
/// Until the user moves it: near the right end of the dock.
pub const HOME: f32 = 0.66;

/// Who waits for the user, as the notch knows.
#[derive(Clone, PartialEq, Eq)]
pub struct Wait { pub agent: Agent, pub project: String, /** What it asks, such as "Run a command?". Empty if it only says that it waits. */ pub what: String, /** Allowing or denying is all it takes. */ pub simple: bool, pub window: isize }
/// Never tells what it is about, so that it can't get into a log.
impl std::fmt::Debug for Wait { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Wait") } }

/// What the notch knows that others show too.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Glance {
    /// What is to be done next, and when that is due.
    pub tasks: Vec<(crate::task::Task, Option<crate::task::When>)>,
    /// Days of this month on which something is due.
    pub days: Vec<u32>,
    pub timer: Option<crate::timer::Brief>,
    pub focus: bool,
    pub waits: Option<Wait>,
    /// An agent is at work.
    pub works: Option<Agent>,
    /// How many tasks are done and which was the last, whether the focus timer has run out, and when an agent was last done after a long turn, with its project.
    pub done: usize, pub last: Option<u32>, pub rang: bool, pub finished: Option<(i64, Agent, String)>,
}

/// What it says: a line, and more below it.
#[derive(Clone, PartialEq, Eq)]
pub struct Say { pub title: String, pub more: String, /** The window to go to. Then it waits for an answer, and otherwise it falls silent by itself. */ pub window: Option<isize> }
impl std::fmt::Debug for Say { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Say") } }

pub fn calls(w: &Wait) -> Say {
    let what = w.what.trim_end_matches('?');
    let mut c = what.chars();
    let more = match c.next() {
        Some(first) if w.simple => format!("It wants to {}{} in {}.", first.to_lowercase(), c.as_str(), w.project),
        Some(_) => format!("{what}, in {}.", w.project),
        None => format!("Something in {} needs your answer.", w.project),
    };
    Say { title: format!("{} waits for you", w.agent.name()), more, window: Some(w.window) }
}

/// What has been finished since it last looked, if anything.
pub fn news(was: &Glance, now: &Glance) -> Option<Say> {
    let say = |title: String, more: String| Some(Say { title, more, window: None });
    if let Some((at, agent, project)) = &now.finished && was.finished.as_ref().is_none_or(|w| w.0 < *at) { return say(format!("{} is done", agent.name()), format!("It has finished in {project}.")) }
    if now.rang && !was.rang { return say("Time is up".into(), "Well done. Stretch a little.".into()) }
    // Only so many are kept, so the number alone doesn't tell.
    if now.done >= was.done && now.last.is_some() && now.last != was.last { return say("Done!".into(), match now.tasks.len() { 0 => "Nothing is left on your list.".into(), _ => "One thing less to do.".into() }) }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_matters_most_wins() {
        let all = Around { plays: true, focus: true, types: true, dry: true, away: true, cheers: true, waits: true };
        assert_eq!(Around::default().mood(), Mood::Watches);
        assert_eq!(all.mood(), Mood::Calls);
        assert_eq!(Around { waits: false, ..all }.mood(), Mood::Cheers);
        assert_eq!(Around { waits: false, cheers: false, ..all }.mood(), Mood::Sleeps);
        assert_eq!(Around { plays: true, types: true, ..Default::default() }.mood(), Mood::Types);
        assert!(MOODS.iter().all(|m| MOODS.iter().filter(|n| n == &m).count() == 1));
    }
    #[test]
    fn looks_at_the_pointer() {
        assert_eq!(gaze((0., 0.), 100.), [0., 0.]);
        assert_eq!([gaze((500., 0.), 100.), gaze((0., -50.), 100.)], [[1., 0.], [0., -0.5]]);
        for p in [(-900., 700.), (3., -4.), (0.2, 0.)] { let [x, y] = gaze(p, 200.); assert!(x * x + y * y <= 1.0001) }
    }
    #[test]
    fn stands_on_the_dock_or_beside_it() {
        let (floor, dock) = ([0., 1920., 1080.], Some([460., 1460., 1000.]));
        assert_eq!(stand(0.5, 100., floor, dock), [960., 1000.]);
        assert_eq!(stand(0.9, 100., floor, dock), [1728., 1080.]);
        assert_eq!(stand(0.5, 100., floor, None), [960., 1080.]);
        // Half beside the edge of the dock.
        assert_eq!(stand(1460. / 1920., 100., floor, dock)[1], 1000., "a step back onto it");
        assert_eq!(stand(1490. / 1920., 100., floor, dock)[1], 1080., "a step down, beside it");
        // Never in front of the dock, at either end of it.
        let [a, b, top] = dock.unwrap();
        for i in 0..=1000 {
            let [x, y] = stand(i as f32 / 1000., 100., floor, dock);
            assert!(if y == top { x >= a && x <= b } else { x + 50. < a || x - 50. > b }, "{i}: {x} {y}");
        }
        assert_eq!(stand(0.5, 100., [0., 1920., 1080.], Some([20., 1900., 1000.])), [960., 1000.]);
        assert_eq!(stand(1., 100., [0., 1920., 1080.], Some([20., 1900., 1000.])), [1870., 1000.], "no room beside it");
        assert_eq!([stand(0., 100., floor, dock)[0], stand(1., 100., floor, dock)[0]], [50., 1870.]);
        assert_eq!(stand(0.5, 100., [0., 40., 30.], None), [20., 30.], "hardly any room");
        for x in [60., 700., 1800.] { assert!((stand(at(x, floor), 100., floor, None)[0] - x).abs() < 0.01) }
        assert_eq!(at(5., [3., 3., 0.]), 0.5);
        assert_eq!(stand(HOME, 100., floor, dock)[1], 1000.);
    }
    #[test]
    fn says_who_waits_and_what_for() {
        let w = |what: &str, simple| calls(&Wait { agent: Agent::Codex, project: "garden".into(), what: what.into(), simple, window: 7 });
        let s = w("Run a command?", true);
        assert_eq!((s.title.as_str(), s.more.as_str(), s.window), ("Codex waits for you", "It wants to run a command in garden.", Some(7)));
        assert_eq!([w("It has a question", false).more, w("", true).more], ["It has a question, in garden.", "Something in garden needs your answer."]);
        assert_eq!(format!("{s:?} {:?}", Wait { agent: Agent::Codex, project: "garden".into(), what: "x".into(), simple: true, window: 0 }), "Say Wait");
    }
    #[test]
    fn notices_what_was_finished_once() {
        let none = Glance::default();
        let done = Glance { done: 1, last: Some(4), ..none.clone() };
        let full = |last| Glance { done: 30, last: Some(last), ..none.clone() };
        assert!(news(&full(4), &full(5)).is_some() && news(&full(4), &Glance { done: 29, last: Some(3), ..none.clone() }).is_none());
        assert!(news(&none, &none).is_none() && news(&done, &done).is_none() && news(&done, &none).is_none());
        assert_eq!(news(&none, &done).unwrap().more, "Nothing is left on your list.");
        assert_eq!(news(&none, &Glance { rang: true, ..none.clone() }).unwrap().title, "Time is up");
        let at = |n| Glance { finished: Some((n, Agent::Claude, "garden".into())), ..none.clone() };
        assert_eq!(news(&at(1), &at(2)).unwrap().more, "It has finished in garden.");
        assert!(news(&at(2), &at(2)).is_none());
    }
}
