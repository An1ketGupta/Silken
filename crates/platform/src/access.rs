//! Screen reader support through AccessKit.
use crate::events::{Event, Value, WinId, post};
use crate::window::Surface;
use accesskit::*;
use shell_core::edit::Line;
use std::sync::{Arc, Mutex};

/// What a control says beyond its name.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default] None,
    On(bool),
    Chosen(bool),
    Range { now: f64, min: f64, max: f64, step: f64, shown: String },
    Text { line: Line, hint: String },
    /// Read out whenever it changes.
    Live,
}

pub struct Control { id: u64, label: String, role: Role, rect: shell_core::fullscreen::Rect, state: State, help: String, parent: u64, disabled: bool }

impl Control {
    /// Ids start at 1 and stay below 10,000.
    pub fn new(id: u64, label: impl Into<String>, role: Role, rect: shell_core::fullscreen::Rect) -> Self { Self { id, label: label.into(), role, rect, state: State::None, help: String::new(), parent: 0, disabled: false } }
    pub fn state(mut self, s: State) -> Self { self.state = s; self }
    pub fn help(mut self, s: impl Into<String>) -> Self { self.help = s.into(); self }
    /// Puts it inside another control, such as an option in a list.
    pub fn inside(mut self, id: u64) -> Self { self.parent = id; self }
    pub fn disabled(mut self, yes: bool) -> Self { self.disabled = yes; self }
}

/// The text inside a field is a node of its own. A long one needs several, as each counts its letters in one byte.
const RUN: u64 = 10_000;
const LETTERS: usize = 200;

struct Shared(Arc<Mutex<Option<TreeUpdate>>>);
impl ActivationHandler for Shared { fn request_initial_tree(&mut self) -> Option<TreeUpdate> { self.0.lock().unwrap().clone() } }
struct Actions(WinId);
impl ActionHandler for Actions {
    fn do_action(&mut self, r: ActionRequest) {
        let (win, id) = (self.0, r.target_node.0 % RUN);
        match (r.action, r.data) {
            (Action::Click | Action::Focus, _) => post(Event::Access { win, id, focus: r.action == Action::Focus }),
            (Action::Increment, _) => post(Event::Set { win, id, value: Value::Step(1) }),
            (Action::Decrement, _) => post(Event::Set { win, id, value: Value::Step(-1) }),
            (Action::SetValue, Some(ActionData::Value(v))) => post(Event::Set { win, id, value: Value::Text(v.into()) }),
            (Action::SetValue, Some(ActionData::NumericValue(v))) => post(Event::Set { win, id, value: Value::Number(v) }),
            _ => {}
        }
    }
}

pub struct Access { adapter: accesskit_windows::SubclassingAdapter, tree: Arc<Mutex<Option<TreeUpdate>>> }

impl Access {
    /// Must be called before the window is first shown.
    pub fn new(s: &Surface) -> Self {
        let tree = Arc::new(Mutex::new(None));
        // AccessKit uses the same `windows` version, so the handle type matches.
        Self { adapter: accesskit_windows::SubclassingAdapter::new(s.hwnd(), Shared(tree.clone()), Actions(s.id())), tree }
    }
    /// `focus` is a control id, or 0 for none.
    pub fn set(&mut self, label: &str, role: Role, controls: &[Control], focus: u64) { self.set_with(label, role, controls, focus, 0) }

    /// `active` is the list option the arrow keys are on while `focus`, a text field, keeps the keyboard.
    pub fn set_with(&mut self, label: &str, role: Role, controls: &[Control], focus: u64, active: u64) {
        let children = |p: u64| controls.iter().filter(|c| c.parent == p).map(|c| NodeId(c.id)).collect::<Vec<_>>();
        let mut root = Node::new(role);
        root.set_label(label);
        root.set_children(children(0));
        let mut nodes = vec![(NodeId(0), root)];
        for c in controls {
            let mut n = Node::new(c.role);
            let live = c.state == State::Live;
            // Plain text is read from its value, controls from their label.
            if c.role == Role::Label { n.set_value(c.label.clone()) } else { n.set_label(c.label.clone()) }
            let area = accesskit::Rect { x0: c.rect.left as f64, y0: c.rect.top as f64, x1: c.rect.right as f64, y1: c.rect.bottom as f64 };
            n.set_bounds(area);
            if !c.help.is_empty() { n.set_description(c.help.clone()) }
            if c.disabled { n.set_disabled() }
            let mut kids = children(c.id);
            match &c.state {
                State::None => {}
                State::Live => n.set_live(Live::Polite),
                State::On(on) => n.set_toggled(if *on { Toggled::True } else { Toggled::False }),
                State::Chosen(on) => {
                    if c.role == Role::RadioButton { n.set_toggled(if *on { Toggled::True } else { Toggled::False }) } else { n.set_selected(*on) }
                    let same: Vec<u64> = controls.iter().filter(|o| o.parent == c.parent && o.role == c.role).map(|o| o.id).collect();
                    n.set_position_in_set(same.iter().position(|i| *i == c.id).unwrap_or(0) + 1);
                    n.set_size_of_set(same.len());
                }
                State::Range { now, min, max, step, shown } => {
                    n.set_numeric_value(*now);
                    n.set_min_numeric_value(*min);
                    n.set_max_numeric_value(*max);
                    n.set_numeric_value_step(*step);
                    n.set_value(shown.clone());
                    for a in [Action::Increment, Action::Decrement, Action::SetValue] { n.add_action(a) }
                }
                State::Text { line, hint } => {
                    let letters: Vec<char> = line.text().chars().collect();
                    let runs = letters.len().div_ceil(LETTERS).max(1);
                    let run = |n: usize| NodeId(RUN * (n as u64 + 1) + c.id);
                    let at = |byte: usize| { let n = line.text()[..byte].chars().count(); let r = (n / LETTERS).min(runs - 1); TextPosition { node: run(r), character_index: n - r * LETTERS } };
                    let starts: Vec<bool> = letters.iter().scan(true, |gap, c| { let s = *gap && !c.is_whitespace(); *gap = c.is_whitespace(); Some(s) }).collect();
                    for n in 0..runs {
                        let part = n * LETTERS..((n + 1) * LETTERS).min(letters.len());
                        let mut t = Node::new(Role::TextRun);
                        t.set_value(letters[part.clone()].iter().collect::<String>());
                        t.set_bounds(area);
                        t.set_character_lengths(letters[part.clone()].iter().map(|c| c.len_utf8() as u8).collect::<Vec<_>>());
                        t.set_word_starts(starts[part].iter().enumerate().filter(|x| *x.1).map(|x| x.0 as u8).collect::<Vec<_>>());
                        if n > 0 { t.set_previous_on_line(run(n - 1)) }
                        if n + 1 < runs { t.set_next_on_line(run(n + 1)) }
                        nodes.push((run(n), t));
                        kids.push(run(n));
                    }
                    n.set_text_selection(TextSelection { anchor: at(line.anchor()), focus: at(line.cursor()) });
                    n.set_placeholder(hint.clone());
                    n.add_action(Action::SetValue);
                }
            }
            n.set_children(kids);
            if c.id == focus && active > 0 { n.set_active_descendant(NodeId(active)) }
            if c.role != Role::Label && !live { n.add_action(Action::Click); n.add_action(Action::Focus) }
            nodes.push((NodeId(c.id), n));
        }
        let t = TreeUpdate { nodes, tree: Some(TreeInfo::new(NodeId(0))), tree_id: TreeId::ROOT, focus: NodeId(focus) };
        *self.tree.lock().unwrap() = Some(t.clone());
        if let Some(q) = self.adapter.update_if_active(|| t) { q.raise() }
    }
}
pub use accesskit::Role;
