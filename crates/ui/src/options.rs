//! The rows of a menu that Start and the launcher share.
use crate::Row;
use shell_core::{apps::App, options::{Offer, Options, Verb}};

/// What an app offers besides being opened, and what was opened in it lately.
pub fn offers<A>(app: &App, o: &Options, act: impl Fn(Offer) -> A) -> Vec<Row<A>> {
    let mut rows: Vec<_> = o.verbs.iter().map(|v: &Verb| Row::new(v.label(), act(Offer::Do(app.clone(), *v)))).collect();
    if !o.recent.is_empty() {
        rows.push(Row::Title("Recent".into()));
        rows.extend(o.recent.iter().map(|r| Row::new(&r.name, act(Offer::With(app.clone(), r.path.clone())))));
    }
    rows
}
