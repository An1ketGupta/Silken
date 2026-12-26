//! Finding where something plays: which windows belong to the player, and which window or tab shows the track.
use crate::apps::App;

/// How well an app fits the id that a player gives itself, higher being better. None if it is another app.
/// The id is an AppUserModelID or the file name of a program. `exe` is the program it stands for, if Windows knows one.
pub fn fits(id: &str, exe: Option<&str>, app: &App) -> Option<u8> {
    let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
    if id.is_empty() { return None }
    if app.aumid.as_deref().is_some_and(|a| same(a, id)) { return Some(2) }
    let own = app.exe.as_deref()?;
    let file = own.rsplit('\\').next().unwrap_or(own);
    // Browsers call themselves by their program's name, and add the profile for all but the first one.
    let stem = file.rsplit_once('.').map_or(file, |f| f.0);
    (exe.is_some_and(|e| same(e, own)) || same(id, file) || same(id, stem)).then_some(1)
}

/// Whether the name of a window or tab holds this title, as whole words. Players and pages add their own name to it.
pub fn shows(name: &str, title: &str) -> bool {
    let plain = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let (name, title) = (plain(name), plain(title));
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    // Where the title itself ends in a sign, anything may follow.
    let open = |c: Option<char>| c.is_some_and(|c| !c.is_alphanumeric());
    !title.is_empty() && name.match_indices(&title).any(|(at, _)| {
        (open(title.chars().next()) || edge(name[..at].chars().next_back())) && (open(title.chars().next_back()) || edge(name[at + title.len()..].chars().next()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_are_known_by_id_or_program() {
        let chrome = App::new("Chrome", Some("Chrome"), Some(r"C:\Chrome\chrome.exe"));
        let work = App::new("Chrome", Some("Chrome.UserData.Profile1"), Some(r"C:\Chrome\chrome.exe"));
        let fox = App::new("Firefox", None, Some(r"C:\Firefox\firefox.exe"));
        assert_eq!([&chrome, &work, &fox].map(|a| fits("Chrome", None, a)), [Some(2), Some(1), None]);
        assert_eq!(fits("308046B0AF4A39CB", Some(r"c:\firefox\Firefox.exe"), &fox), Some(1));
        assert_eq!(fits("308046B0AF4A39CB", None, &fox), None);
        assert_eq!(fits("Firefox.exe", None, &fox), Some(1));
        let store = App::new("Player", Some("Maker.Player_abc!App"), None);
        assert_eq!((fits("maker.player_abc!app", None, &store), fits("Maker.Other_abc!App", None, &store), fits("", None, &fox)), (Some(2), None, None));
    }
    #[test]
    fn titles_are_found_among_other_words() {
        assert!(shows("(3) Low  Water - YouTube - Audio playing", "Low Water"));
        assert!(shows("Größe (Live)", "größe (live)") && shows("Why?! - Site", "Why?!"));
        assert!(!shows("Yellow Waterfall - YouTube", "low water") && !shows("Low Water", "") && !shows("Halo", "a"));
        assert!(shows("Halo a", "a"), "a later one counts, too");
    }
}
