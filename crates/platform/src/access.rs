//! Screen reader support through AccessKit.
use crate::events::{Event, WinId, post};
use crate::window::Surface;
use accesskit::*;
use std::sync::{Arc, Mutex};

pub struct Control { pub id: u64, pub label: String, pub role: Role, pub rect: shell_core::fullscreen::Rect }

struct Shared(Arc<Mutex<Option<TreeUpdate>>>);
impl ActivationHandler for Shared { fn request_initial_tree(&mut self) -> Option<TreeUpdate> { self.0.lock().unwrap().clone() } }
struct Actions(WinId);
impl ActionHandler for Actions {
    fn do_action(&mut self, r: ActionRequest) {
        if matches!(r.action, Action::Click | Action::Focus) { post(Event::Access { win: self.0, id: r.target_node.0, focus: r.action == Action::Focus }) }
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
    /// Control ids start at 1. `focus` is a control id, or 0 for none.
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
            if c.role != Role::Label { n.add_action(Action::Click); n.add_action(Action::Focus) }
            nodes.push((NodeId(c.id), n));
        }
        let t = TreeUpdate { nodes, tree: Some(TreeInfo::new(NodeId(0))), tree_id: TreeId::ROOT, focus: NodeId(focus) };
        *self.tree.lock().unwrap() = Some(t.clone());
        if let Some(q) = self.adapter.update_if_active(|| t) { q.raise() }
    }
}
pub use accesskit::Role;
