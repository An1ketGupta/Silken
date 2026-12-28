//! The first page: a little of everything.
use super::*;
use super::tasks::{check, due, new};
use shell_core::calendar::Day;
use shell_core::task::Tasks;
use shell_core::timer::{Times, down};

pub struct Home<'a> {
    pub media: Option<&'a Media>,
    /// Milliseconds since 1970, and the clock that the times use.
    pub now: i64,
    pub ticks: i64,
    pub times: &'a Times,
    /// What the focus timer is for.
    pub task: Option<&'a str>,
    pub tasks: &'a Tasks,
    pub today: Day,
    /// The first day of the month that is shown.
    pub month: Day,
    /// Today and that month in the user's language, the day a week starts on and the names of the days from Monday on.
    pub names: [&'a str; 2],
    pub week: &'a (u32, [String; 7]),
    pub line: &'a Line,
    pub typing: bool,
    /// The PC is kept awake. None if that isn't possible.
    pub awake: Option<bool>,
}
/// So many tasks fit.
const FIT: usize = 3;

impl Home<'_> {
    pub fn page(&self, g: &Gfx) -> Page {
        const LEFT: f32 = 272.;
        const X: f32 = PAD + LEFT + GAP;
        const SIDE: f32 = WIDE - LEFT - GAP;
        let mut s = Sheet::new(g, self.names[0], "");
        if self.media.is_some() { s.sign(Part::Hide, "\u{E711}", "Hide the notch", HIDE); }
        if let Some(on) = self.awake {
            let i = s.sign(Part::Awake, "\u{EC32}", "Keep awake", "The screen stays on until this is turned off or the notch's app exits");
            i.state = State::On(on);
            i.look = Look::Icon("\u{EC32}", 16., if on { Ink::Warm } else { Ink::Strong });
            if on { let x = s.right - 74.; s.v.insert(s.head, Item::plain([x, 9., 76., 30.], at_right("Stays awake", 12., Ink::Quiet))); s.right = x - 6. }
        }

        const MUSIC: f32 = 124.;
        s.add(Item::plain([PAD, HEAD, LEFT, MUSIC], Look::Tile));
        if let Some(m) = self.media {
            s.add(Item { help: "Opens the page with the track", ..Item::new(Part::Track, [PAD, HEAD, LEFT, 66.], Look::Playing { cover: m.cover.clone(), title: m.title.clone(), artist: m.artist.clone() }, format!("{} {}", if m.playing { "Playing" } else { "Paused" }, named(m))) });
            if let Some(t) = m.time { s.add(Item::plain([PAD + 14., HEAD + 71., LEFT - 28., 4.], Look::Bar { part: t.part(m.playing, self.now), ink: Ink::Strong })) }
            let mid = PAD + LEFT / 2.;
            for (part, icon, x, off, name) in [(Part::Previous, "\u{E892}", mid - 66., !m.previous, "Previous track"), (Part::Play, if m.playing { "\u{F8AE}" } else { "\u{F5B0}" }, mid - 18., false, if m.playing { "Pause" } else { "Play" }), (Part::Next, "\u{E893}", mid + 30., !m.next, "Next track")] {
                s.add(Item { disabled: off, ..Item::new(part, [x, HEAD + 82., 36., 34.], Look::Icon(icon, if part == Part::Play { 19. } else { 15. }, Ink::Strong), name) });
            }
        } else {
            s.add(Item::new(Part::Said(2), [PAD, HEAD, LEFT, MUSIC], Look::Count { icon: "\u{E8D6}", text: "Nothing is playing".into(), ink: Ink::Quiet }, "Nothing is playing"));
        }

        const TOP: f32 = HEAD + MUSIC + GAP;
        let f = &self.times.focus;
        s.add(Item::plain([PAD, TOP, LEFT, FOOT - TOP], Look::Tile));
        let name = if f.over() { if f.rests() { "Break's over" } else { "Time's up" } } else { self.task.filter(|_| !f.rests()).unwrap_or(f.name()) };
        s.add(Item::new(Part::Said(3), [PAD + 14., TOP + 9., 150., 18.], text(name, Font::Text, 12., Ink::Quiet), name));
        let left = down(f.left(self.ticks));
        s.add(Item::new(Part::Said(5), [PAD + 14., TOP + 26., 140., 40.], text(&left, Font::Title, 32., super::timer::ink(f)), format!("{left} left")));
        if f.started() && !f.over() { s.add(super::timer::reset([PAD + LEFT - 94., TOP + 18., 36., 36.])) }
        s.add(super::timer::focus(f, [PAD + LEFT - 52., TOP + 16., 40., 40.]));
        s.add(super::timer::length(f, self.ticks, [PAD + 6., TOP + 70., LEFT - 12., 56.]));

        const MONTH: f32 = 150.;
        s.add(Item::plain([X, HEAD, SIDE, MONTH], Look::Tile));
        let name = self.names[1];
        s.add(Item { help: "Back to this month", ..Item::new(Part::Today, [X + 8., HEAD + 5., (g.text_width(name, Font::Bold, 12.).ceil() + 18.).min(190.), 24.], Look::Text { text: format!(" {name}"), font: Font::Bold, px: 12., ink: Ink::Strong, right: false }, name) });
        for (part, icon, x, name) in [(Part::MonthBack, "\u{E76B}", 60., "Month before"), (Part::MonthOn, "\u{E76C}", 34., "Month after")] { s.add(Item::new(part, [X + SIDE - x, HEAD + 5., 26., 24.], Look::Icon(icon, 11., Ink::Strong), name)) }
        let same = (self.month.year, self.month.month) == (self.today.year, self.today.month);
        let weeks = self.month.weeks(self.week.0);
        let dots: Vec<u32> = weeks.iter().flatten().copied().filter(|d| self.tasks.on(Day { day: *d, ..self.month })).collect();
        let said = format!("{name}{}{}", if same { format!(", today is {}", self.names[0]) } else { String::new() }, if dots.is_empty() { String::new() } else { format!(", tasks due on {}", dots.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")) });
        s.add(Item::new(Part::Said(6), [X + 8., HEAD + 30., SIDE - 16., MONTH - 34.], Look::Month { names: std::array::from_fn(|i| self.week.1[(i + self.week.0 as usize) % 7].clone()), weeks, today: same.then_some(self.today.day), dots }, said));

        const TASKS: f32 = HEAD + MONTH + GAP;
        s.add(Item::plain([X, TASKS, SIDE, FOOT - TASKS], Look::Tile));
        let open: Vec<_> = self.tasks.all().into_iter().filter(|t| !t.done).collect();
        for (i, t) in open.iter().take(FIT).enumerate() {
            let (y, (due, ink)) = (TASKS + 5. + i as f32 * 22., due(t, self.today));
            s.add(Item::plain([X + 8., y, SIDE - 16., 22.], Look::Task { title: t.title.clone(), due, ink, plan: String::new(), done: false, small: true }));
            s.add(check(t, self.today, [X + 8., y, 24., 22.]));
        }
        if open.is_empty() { s.add(Item::new(Part::Said(7), [X, TASKS + 6., SIDE, 62.], Look::Count { icon: "\u{E9D5}", text: "Nothing to do".into(), ink: Ink::Quiet }, "Nothing to do")) }
        s.add(new([X + 8., FOOT - 34., SIDE - 16., 26.], self.line, "Add a task", self.typing));
        s.page()
    }
}
