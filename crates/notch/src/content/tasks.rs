//! What to do.
use super::*;
use shell_core::calendar::Day;
use shell_core::task::{DAYS, Task, Tasks, When, span, when};

pub struct List<'a> {
    pub tasks: &'a Tasks,
    pub today: Day,
    pub first: usize,
    pub line: &'a Line,
    pub typing: bool,
    /// The one that the focus timer is for, and whether that can be changed now.
    pub on: Option<u32>,
    pub free: bool,
}
pub const FIT: usize = 5;
pub const HINT: &str = "Add a task, such as: Call Ada tomorrow 30m";
const PLUS: &str = "\u{E710}";

/// A day in short words, and how much it matters.
pub fn due(t: &Task, today: Day) -> (String, Ink) {
    let Some(d) = t.due else { return (String::new(), Ink::Quiet) };
    let (says, ink) = match when(d, today) {
        When::Late(1) => ("Yesterday".into(), Ink::Bad), When::Late(n) => (format!("{n} days late"), Ink::Bad),
        When::Today => ("Today".into(), Ink::Accent), When::Tomorrow => ("Tomorrow".into(), Ink::Quiet), When::Soon(n) => (DAYS[n as usize].into(), Ink::Quiet),
        When::Later(d) => (platform::system::written(d, "d MMM"), Ink::Quiet),
    };
    (says, if t.done { Ink::Quiet } else { ink })
}
/// How long it may take, and how long it took.
fn plan(t: &Task) -> String { match (t.spent, t.estimate) { (0, 0) => String::new(), (0, n) => span(n), (n, 0) => format!("{} spent", span(n)), (n, m) => format!("{} of {}", span(n), span(m)) } }
pub fn check(t: &Task, today: Day, area: [f32; 4]) -> Item {
    let label = [t.title.clone(), if t.due.is_some() { format!("due {}", due(t, today).0) } else { String::new() }, plan(t)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    Item { state: State::On(t.done), help: "Done", ..Item::new(Part::Check(t.id), area, Look::Box(t.done), label) }
}
pub fn new(area: [f32; 4], line: &Line, hint: &'static str, typing: bool) -> Item { field(Part::NewTask, area, PLUS, line, hint, typing) }

impl List<'_> {
    pub fn page(&self, g: &Gfx) -> Page {
        let all = self.tasks.all();
        let mut s = Sheet::new(g, "Tasks", &if all.is_empty() { String::new() } else { match self.tasks.open() { 0 => "All done".into(), n => format!("{n} open") } });
        if all.iter().any(|t| t.done) { s.chip(Part::Clear, "Clear done", false, "Forgets the ones that are done"); }
        let shown = rows(self.first, all.len(), FIT, 1);
        s.pager(&shown, all.len(), ["Tasks before", "More tasks"]);
        s.add(new([PAD, HEAD, WIDE, 34.], self.line, HINT, self.typing));
        const TOP: f32 = HEAD + 42.;
        if all.is_empty() {
            let (title, more) = ("Nothing to do", "A day and a length at the end are understood. Start one to work on it with the focus timer.");
            s.add(Item::new(Part::Said(9), [PAD, TOP, WIDE, FOOT - TOP], Look::Drop { over: false, icon: "\u{E9D5}", title, more }, format!("{title}. {more}")));
            return s.page();
        }
        const EACH: f32 = (FOOT - TOP - 4. * 6.) / FIT as f32;
        for (at, i) in shown.enumerate() {
            let (t, y) = (all[i], TOP + at as f32 * (EACH + 6.));
            let (due, ink) = due(t, self.today);
            s.add(Item::plain([PAD, y, WIDE, EACH], Look::Task { title: t.title.clone(), due, ink, plan: plan(t), done: t.done, small: false }));
            s.add(check(t, self.today, [PAD + 6., y + (EACH - 30.) / 2., 30., 30.]));
            if !t.done {
                let here = self.on == Some(t.id);
                s.add(Item { disabled: !self.free || here, help: "Starts the focus timer for it", ..Item::new(Part::Begin(t.id), [RIGHT - 72., y + (EACH - 30.) / 2., 32., 30.], Look::Icon(if here { WATCH } else { "\u{F5B0}" }, 13., if here { Ink::Warm } else { Ink::Strong }), if here { format!("The timer is for {}", t.title) } else { format!("Start {}", t.title) }) });
            }
            s.add(Item::new(Part::More(t.id), [RIGHT - 38., y + (EACH - 30.) / 2., 32., 30.], Look::Icon("\u{E712}", 14., Ink::Strong), format!("More for {}", t.title)));
        }
        s.page()
    }
}
