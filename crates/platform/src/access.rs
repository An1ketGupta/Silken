//! Screen reader support through AccessKit.
use crate::events::{Event, Value, WinId, post};
use crate::window::Surface;
use accesskit::*;
use std::sync::{Arc, Mutex};

/// What a control says beyond its name.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default] None,
    On(bool),
    Range { now: f64, min: f64, max: f64, step: f64, shown: String },
}

pub struct Control { id: u64, label: String, role: Role, rect: shell_core::fullscreen::Rect, state: State, help: String, disabled: bool }

impl Control {
    /// Ids start at 1.
    pub fn new(id: u64, label: impl Into<String>, role: Role, rect: shell_core::fullscreen::Rect) -> Self { Self { id, label: label.into(), role, rect, state: State::None, help: String::new(), disabled: false } }
    pub fn state(mut self, s: State) -> Self { self.state = s; self }
    pub fn help(mut self, s: impl Into<String>) -> Self { self.help = s.into(); self }
    pub fn disabled(mut self, yes: bool) -> Self { self.disabled = yes; self }
}

struct Shared(Arc<Mutex<Option<TreeUpdate>>>);
impl ActivationHandler for Shared { fn request_initial_tree(&mut self) -> Option<TreeUpdate> { self.0.lock().unwrap().clone() } }
struct Actions(WinId);
impl ActionHandler for Actions {
    fn do_action(&mut self, r: ActionRequest) {
        let (win, id) = (self.0, r.target_node.0);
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
    pub fn set(&mut self, label: &str, role: Role, controls: &[Control], focus: u64) {
        let mut root = Node::new(role);
        root.set_label(label);
        root.set_children(controls.iter().map(|c| NodeId(c.id)).collect::<Vec<_>>());
        let mut nodes = vec![(NodeId(0), root)];
        for c in controls {
            let mut n = Node::new(c.role);
            // Plain text is read from its value, controls from their label.
            if c.role == Role::Label { n.set_value(c.label.clone()) } else { n.set_label(c.label.clone()) }
            n.set_bounds(accesskit::Rect { x0: c.rect.left as f64, y0: c.rect.top as f64, x1: c.rect.right as f64, y1: c.rect.bottom as f64 });
            if !c.help.is_empty() { n.set_description(c.help.clone()) }
            if c.disabled { n.set_disabled() }
            match &c.state {
                State::None => {}
                State::On(on) => n.set_toggled(if *on { Toggled::True } else { Toggled::False }),
                State::Range { now, min, max, step, shown } => {
                    n.set_numeric_value(*now);
                    n.set_min_numeric_value(*min);
                    n.set_max_numeric_value(*max);
                    n.set_numeric_value_step(*step);
                    n.set_value(shown.clone());
                    for a in [Action::Increment, Action::Decrement, Action::SetValue] { n.add_action(a) }
                }
            }
            if c.role != Role::Label { n.add_action(Action::Click); n.add_action(Action::Focus) }
            nodes.push((NodeId(c.id), n));
        }
        let t = TreeUpdate { nodes, tree: Some(TreeInfo::new(NodeId(0))), tree_id: TreeId::ROOT, focus: NodeId(focus) };
        *self.tree.lock().unwrap() = Some(t.clone());
        if let Some(q) = self.adapter.update_if_active(|| t) { q.raise() }
    }
}
pub use accesskit::Role;
