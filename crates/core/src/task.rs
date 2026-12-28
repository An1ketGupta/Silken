//! Tasks: what to do, by when, and how long it may take.
use crate::calendar::Day;
use serde::{Deserialize, Serialize};

/// More would be a job for another program.
pub const LIMIT: usize = 200;
/// Done ones stay to look back at, but not for ever.
const DONE: usize = 30;
const LONGEST: usize = 200;
/// The most minutes a task can be planned for.
const MOST: u32 = 24 * 60;

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Task { pub id: u32, pub title: String, pub due: Option<Day>, /** In minutes. 0 is no plan. */ pub estimate: u32, /** Minutes of focus that went into it. */ pub spent: u32, pub done: bool }
/// Never tells what it is about, so that it can't get into a log.
impl std::fmt::Debug for Task { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Task {}", self.id) } }

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tasks { tasks: Vec<Task> }

/// When something is due, seen from today.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When { Late(i32), Today, Tomorrow, /** Within a week: the day of the week, where 0 is Monday. */ Soon(u32), Later(Day) }
pub fn when(due: Day, today: Day) -> When { match due.number() - today.number() { n @ ..0 => When::Late(-n), 0 => When::Today, 1 => When::Tomorrow, 2..7 => When::Soon(due.weekday()), _ => When::Later(due) } }

pub const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

/// Minutes as people write them: 90 is "1 h 30".
pub fn span(minutes: u32) -> String { match (minutes / 60, minutes % 60) { (0, m) => format!("{m} min"), (h, 0) => format!("{h} h"), (h, m) => format!("{h} h {m}") } }

/// "30m", "45min", "2h" or "1h30".
fn minutes(word: &str) -> Option<u32> {
    let w = word.to_lowercase();
    let number = |s: &str| s.bytes().all(|b| b.is_ascii_digit()).then(|| s.parse::<u32>().ok()).flatten();
    let n = if let Some((h, m)) = w.split_once('h') { number(h)? * 60 + if matches!(m, "" | "r" | "rs") { 0 } else { number(m.trim_end_matches('m'))? } } else { number(w.strip_suffix("min").or(w.strip_suffix('m'))?)? };
    (1..=MOST).contains(&n).then_some(n)
}
fn day(word: &str, today: Day) -> Option<Day> {
    let w = word.to_lowercase();
    match w.as_str() {
        "today" => Some(today),
        "tomorrow" => Some(today.plus(1)),
        _ => {
            let at = DAYS.iter().position(|d| { let d = d.to_lowercase(); d == w || d[..3] == w })? as u32;
            // On a Monday, "Monday" is the next one.
            Some(today.plus((at + 6 - today.weekday()) % 7 + 1))
        }
    }
}
/// Reads what was typed. A day and a length count only at the end, so "Buy today's paper" stays as it is.
pub fn read(text: &str, today: Day) -> Option<Task> {
    let mut words: Vec<&str> = text.split_whitespace().collect();
    let mut t = Task::default();
    while words.len() > 1 {
        let last = words[words.len() - 1];
        if t.estimate == 0 && let Some(n) = minutes(last) { t.estimate = n }
        else if t.due.is_none() && let Some(d) = day(last, today) { t.due = Some(d) }
        else { break }
        words.pop();
        // "by Friday", "for 30m"
        if words.len() > 1 && ["by", "on", "for"].contains(&words[words.len() - 1].to_lowercase().as_str()) { words.pop(); }
    }
    t.title = words.join(" ").chars().take(LONGEST).collect();
    (!t.title.is_empty()).then_some(t)
}

impl Tasks {
    /// Leaves out what a damaged file could say.
    pub fn tidy(mut self) -> Self {
        self.tasks.truncate(LIMIT);
        for t in &mut self.tasks { t.due = t.due.filter(|d| d.real()); t.estimate = t.estimate.min(MOST); t.title = t.title.chars().filter(|c| !c.is_control()).take(LONGEST).collect() }
        self.tasks.retain(|t| !t.title.trim().is_empty());
        for i in 0..self.tasks.len() { if self.tasks[i].id == 0 || self.tasks[..i].iter().any(|t| t.id == self.tasks[i].id) { self.tasks[i].id = self.free() } }
        self
    }
    fn free(&self) -> u32 { self.tasks.iter().map(|t| t.id).max().unwrap_or(0).wrapping_add(1).max(1) }
    pub fn get(&self, id: u32) -> Option<&Task> { self.tasks.iter().find(|t| t.id == id) }
    fn change(&mut self, id: u32, f: impl FnOnce(&mut Task)) { if let Some(t) = self.tasks.iter_mut().find(|t| t.id == id) { f(t) } }
    /// In the order they are shown: what is due first, then what has no day, and what is done at the end.
    pub fn all(&self) -> Vec<&Task> { let mut v: Vec<&Task> = self.tasks.iter().collect(); v.sort_by_key(|t| (t.done, t.due.is_none(), t.due)); v }
    pub fn open(&self) -> usize { self.tasks.iter().filter(|t| !t.done).count() }
    /// The one that was done last.
    pub fn latest(&self) -> Option<u32> { self.tasks.iter().rfind(|t| t.done).map(|t| t.id) }
    pub fn is_empty(&self) -> bool { self.tasks.is_empty() }
    /// Those that are due today or should have been done before.
    pub fn pressing(&self, today: Day) -> usize { self.tasks.iter().filter(|t| !t.done && t.due.is_some_and(|d| d <= today)).count() }
    /// Whether something is due on this day.
    pub fn on(&self, day: Day) -> bool { self.tasks.iter().any(|t| !t.done && t.due == Some(day)) }

    /// Returns whether there was room for it.
    pub fn add(&mut self, text: &str, today: Day) -> bool {
        let Some(t) = read(text, today).filter(|_| self.tasks.len() < LIMIT) else { return false };
        let id = self.free();
        self.tasks.push(Task { id, ..t });
        true
    }
    pub fn check(&mut self, id: u32) {
        self.change(id, |t| t.done ^= true);
        // The one that was just done is the last to go.
        if let Some(i) = self.tasks.iter().position(|t| t.id == id && t.done) { let t = self.tasks.remove(i); self.tasks.push(t) }
        let mut extra = self.tasks.iter().filter(|t| t.done).count().saturating_sub(DONE);
        self.tasks.retain(|t| !(t.done && extra > 0 && { extra -= 1; true }));
    }
    pub fn due(&mut self, id: u32, on: Option<Day>) { self.change(id, |t| t.due = on) }
    pub fn plan(&mut self, id: u32, minutes: u32) { self.change(id, |t| t.estimate = minutes.min(MOST)) }
    pub fn spend(&mut self, id: u32, minutes: u32) { self.change(id, |t| t.spent = t.spent.saturating_add(minutes)) }
    pub fn remove(&mut self, id: u32) { self.tasks.retain(|t| t.id != id) }
    /// Forgets what is done.
    pub fn clear(&mut self) { self.tasks.retain(|t| !t.done) }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A Monday.
    const NOW: Day = Day { year: 2026, month: 12, day: 28 };

    #[test]
    fn reads_a_day_and_a_length_at_the_end() {
        let of = |s| read(s, NOW).map(|t| (t.title, t.due.map(|d| when(d, NOW)), t.estimate));
        assert_eq!(of("Call Ada tomorrow 30m"), Some(("Call Ada".into(), Some(When::Tomorrow), 30)));
        assert_eq!(of("Write the report by Friday"), Some(("Write the report".into(), Some(When::Soon(4)), 0)));
        assert_eq!(of("Paint for 1h30 today"), Some(("Paint".into(), Some(When::Today), 90)));
        assert_eq!(of("Buy today's paper"), Some(("Buy today's paper".into(), None, 0)));
        assert_eq!(of("Move Sunday lunch"), Some(("Move Sunday lunch".into(), None, 0)));
        assert_eq!(of("tomorrow"), Some(("tomorrow".into(), None, 0)));
        assert_eq!(of("Run 5km 0m"), Some(("Run 5km 0m".into(), None, 0)));
        assert_eq!(of("Rest monday").unwrap().1, Some(When::Later(NOW.plus(7))));
        assert_eq!(of("  "), None);
    }
    #[test]
    fn says_when_and_how_long() {
        assert_eq!([when(Day { day: 26, ..NOW }, NOW), when(NOW, NOW), when(NOW.plus(6), NOW), when(NOW.plus(7), NOW)], [When::Late(2), When::Today, When::Soon(6), When::Later(NOW.plus(7))]);
        assert_eq!([5, 60, 90].map(span), ["5 min", "1 h", "1 h 30"]);
        assert_eq!(["45min", "2h", "2hrs", "1h5m", "h", "9999h", "é"].map(minutes), [Some(45), Some(120), Some(120), Some(65), None, None, None]);
    }
    #[test]
    fn what_is_due_comes_first_and_what_is_done_last() {
        let mut t = Tasks::default();
        for s in ["later", "friday fri", "now today", "done today"] { assert!(t.add(s, NOW)) }
        let id = t.all().iter().find(|t| t.title == "done").unwrap().id;
        assert_eq!(t.pressing(NOW), 2);
        t.check(id);
        assert_eq!(t.all().iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["now", "friday", "later", "done"]);
        assert!((t.open(), t.pressing(NOW)) == (3, 1) && t.on(NOW) && !t.on(NOW.plus(1)));
        t.spend(id, 25);
        assert_eq!(t.get(id).unwrap().spent, 25);
        t.clear();
        assert!(t.get(id).is_none() && t.open() == 3);
    }
    #[test]
    fn there_are_never_too_many() {
        let mut t = Tasks::default();
        for i in 0..LIMIT { assert!(t.add(&format!("t{i}"), NOW)) }
        assert!(!t.add("one more", NOW));
        for id in t.all().iter().map(|t| t.id).collect::<Vec<_>>() { t.check(id) }
        assert_eq!(t.all().len(), DONE);
        assert_eq!(t.all().last().unwrap().title, format!("t{}", LIMIT - 1), "the ones done last stay");
    }
    #[test]
    fn a_damaged_file_is_put_right() {
        let bad = Task { id: 1, title: "a\nb".into(), due: Some(Day { year: 1, month: 40, day: 2 }), estimate: 9_999_999, ..Default::default() };
        let t = Tasks { tasks: vec![bad.clone(), bad, Task::default()] }.tidy();
        assert!(t.tasks.len() == 2 && t.tasks[0].id != t.tasks[1].id && t.tasks[0].due.is_none() && t.tasks[0].title == "ab");
        let text = toml::to_string(&Tasks { tasks: vec![Task { id: 3, title: "x".into(), due: Some(NOW), ..Default::default() }] }).unwrap();
        assert_eq!(toml::from_str::<Tasks>(&text).unwrap().tidy().get(3).unwrap().due, Some(NOW));
        assert!(!format!("{t:?}").contains("ab"));
    }
}
