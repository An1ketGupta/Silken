//! Which wallpaper goes where, so that the user always gets their own back.
use serde::{Deserialize, Serialize};

/// The user's own wallpaper on one monitor. An empty path means a plain colour.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Old { pub monitor: String, pub path: String }
/// What was there before ours.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept { pub position: i32, pub old: Vec<Old> }

/// What to change now. `now` is what each monitor shows, `ours` are our pictures and `want` is the one to show, if any.
/// Returns the changes, what to keep from here on, and whether the user has since chosen another wallpaper everywhere.
pub fn plan(now: &[Old], kept: &Kept, position: i32, ours: &[String], want: Option<&str>) -> (Vec<Old>, Kept, bool) {
    let is_ours = |o: &Old| ours.iter().any(|p| p.eq_ignore_ascii_case(&o.path));
    let any = now.iter().any(is_ours);
    let Some(want) = want else {
        // Only what still shows our picture goes back.
        let back = now.iter().filter(|n| is_ours(n)).filter_map(|n| kept.old.iter().find(|o| o.monitor == n.monitor).or(kept.old.first()).map(|o| Old { monitor: n.monitor.clone(), path: o.path.clone() })).collect();
        return (back, Kept::default(), !kept.old.is_empty() && !any);
    };
    let fresh = kept.old.is_empty();
    if !fresh && !any { return (vec![], Kept::default(), true) }
    let mut keep = if fresh { Kept { position, old: vec![] } } else { kept.clone() };
    let mut set = vec![];
    for n in now {
        let known = keep.old.iter().any(|o| o.monitor == n.monitor);
        if !known && !is_ours(n) { keep.old.push(n.clone()) } else if known && !is_ours(n) { continue }
        if !n.path.eq_ignore_ascii_case(want) { set.push(Old { monitor: n.monitor.clone(), path: want.into() }) }
    }
    (set, keep, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(m: &str, p: &str) -> Old { Old { monitor: m.into(), path: p.into() } }
    fn ours() -> Vec<String> { vec!["our-light".into(), "our-dark".into()] }

    #[test]
    fn the_users_own_comes_back() {
        let mine = [at("1", "cat"), at("2", "")];
        let (set, kept, _) = plan(&mine, &Kept::default(), 3, &ours(), Some("our-light"));
        assert_eq!((set.len(), kept.position, &kept.old[..]), (2, 3, &mine[..]));
        // Dark mode changes ours and keeps theirs.
        let (dark, same, _) = plan(&set, &kept, 4, &ours(), Some("our-dark"));
        assert_eq!((dark.len(), &same), (2, &kept));
        assert_eq!(plan(&dark, &kept, 4, &ours(), Some("our-dark")), (vec![], kept.clone(), false));
        assert_eq!(plan(&dark, &kept, 4, &ours(), None), (mine.to_vec(), Kept::default(), false));
    }
    #[test]
    fn a_wallpaper_chosen_since_stays() {
        let kept = Kept { position: 4, old: vec![at("1", "cat"), at("2", "dog")] };
        let now = [at("1", "bird"), at("2", "our-light")];
        assert_eq!(plan(&now, &kept, 4, &ours(), Some("our-dark")).0, [at("2", "our-dark")]);
        assert_eq!(plan(&now, &kept, 4, &ours(), None).0, [at("2", "dog")]);
        let both = [at("1", "bird"), at("2", "fish")];
        for want in [Some("our-dark"), None] { let (set, _, theirs) = plan(&both, &kept, 4, &ours(), want); assert!(set.is_empty() && theirs) }
    }
    #[test]
    fn a_new_monitor_gets_ours_and_never_a_lost_original() {
        let kept = Kept { position: 4, old: vec![at("1", "cat")] };
        let (set, keep, _) = plan(&[at("1", "our-dark"), at("3", "tree")], &kept, 4, &ours(), Some("our-dark"));
        assert_eq!((set, keep.old), (vec![at("3", "our-dark")], vec![at("1", "cat"), at("3", "tree")]));
        // Windows repeated our picture on a monitor we never saw.
        assert_eq!(plan(&[at("1", "our-dark"), at("4", "our-dark")], &kept, 4, &ours(), None).0, [at("1", "cat"), at("4", "cat")]);
        // Ours is there, but the note about theirs is lost: nothing can be promised, so nothing changes.
        assert_eq!(plan(&[at("1", "our-dark")], &Kept::default(), 4, &ours(), None).0, []);
    }
}
