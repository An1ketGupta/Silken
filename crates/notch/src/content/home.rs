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
    /// The same in the user's language.
    pub name: &'a str,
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
        let mut s = Sheet::new(g, self.name, "");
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

        s.add(Item::plain([X, HEAD, SIDE, MUSIC], Look::Tile));
        let open: Vec<_> = self.tasks.all().into_iter().filter(|t| !t.done).collect();
        for (i, t) in open.iter().take(FIT).enumerate() {
            let (y, (due, ink)) = (HEAD + 9. + i as f32 * 24., due(t, self.today));
            s.add(Item::plain([X + 8., y, SIDE - 16., 24.], Look::Task { title: t.title.clone(), due, ink, plan: String::new(), done: false, small: true }));
            s.add(check(t, self.today, [X + 8., y, 24., 24.]));
        }
        if open.is_empty() { s.add(Item::new(Part::Said(7), [X, HEAD + 8., SIDE, 74.], Look::Count { icon: "\u{E9D5}", text: "Nothing to do".into(), ink: Ink::Quiet }, "Nothing to do")) }
        s.add(new([X + 8., HEAD + MUSIC - 34., SIDE - 16., 26.], self.line, "Add a task", self.typing));

        // Below both, the timer from the left to the right.
        const TOP: f32 = HEAD + MUSIC + GAP;
        const LOW: f32 = LEAST - 14. - TOP;
        const RULER: f32 = PAD + 168.;
        let f = &self.times.focus;
        s.add(Item::plain([PAD, TOP, WIDE, LOW], Look::Tile));
        let name = if f.over() { if f.rests() { "Break's over" } else { "Time's up" } } else { self.task.filter(|_| !f.rests()).unwrap_or(f.name()) };
        s.add(Item::new(Part::Said(3), [PAD + 14., TOP + 9., 148., 18.], text(name, Font::Text, 12., Ink::Quiet), name));
        let left = down(f.left(self.ticks));
        s.add(Item::new(Part::Said(5), [PAD + 14., TOP + 26., 140., 40.], text(&left, Font::Title, 32., super::timer::ink(f)), format!("{left} left")));
        s.add(super::timer::length(f, self.ticks, [RULER, TOP + (LOW - 56.) / 2., RIGHT - 104. - RULER, 56.]));
        if f.started() && !f.over() { s.add(super::timer::reset([RIGHT - 94., TOP + (LOW - 36.) / 2., 36., 36.])) }
        s.add(super::timer::focus(f, [RIGHT - 54., TOP + (LOW - 40.) / 2., 40., 40.]));
        s.page_of(LEAST)
    }
}
