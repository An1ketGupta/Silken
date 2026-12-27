//! What an app offers besides being opened.
use crate::apps::App;

/// Something that Windows can do with an app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb { Admin, Window, Place }

impl Verb {
    pub const ALL: [Verb; 3] = [Verb::Admin, Verb::Window, Verb::Place];
    /// What Windows calls it, in every language.
    pub fn name(self) -> &'static str { match self { Verb::Admin => "runas", Verb::Window => "opennewwindow", Verb::Place => "openfilelocation" } }
    pub fn label(self) -> &'static str { match self { Verb::Admin => "Run as administrator", Verb::Window => "New window", Verb::Place => "Open file location" } }
    /// The ones we show among those that Windows offers, in our order.
    pub fn among(offered: &[String]) -> Vec<Verb> { Self::ALL.into_iter().filter(|v| offered.iter().any(|o| o.eq_ignore_ascii_case(v.name()))).collect() }
}

/// How many of the files that were opened in an app its menu shows.
pub const RECENT: usize = 5;

/// A file or folder that was opened lately in one app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recent { pub name: String, pub path: String }

/// What one app offers. `key` says which.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options { pub key: String, pub verbs: Vec<Verb>, pub recent: Vec<Recent> }

/// One of them, chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Offer { Do(App, Verb), /** Opens a file or folder in the app. */ With(App, String) }

impl Offer {
    /// Whether Windows asks the user first. Its question only comes to the front if our window is still there.
    pub fn asks(&self) -> bool { matches!(self, Offer::Do(_, Verb::Admin)) }
    /// Whether this opens the app, rather than only showing where it is.
    pub fn starts(&self) -> bool { !matches!(self, Offer::Do(_, Verb::Place)) }
}

/// Whether a file is a program, or a list of commands, that can run as administrator.
pub fn is_program(path: &str) -> bool {
    path.rsplit('\\').next().and_then(|n| n.rsplit_once('.')).is_some_and(|(_, e)| ["exe", "bat", "cmd", "msc"].iter().any(|p| e.eq_ignore_ascii_case(p)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_what_windows_offers_in_our_order() {
        let said = |v: &[&str]| Verb::among(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        // As Windows lists them for a desktop app, a packaged one, and one that can't run as administrator.
        assert_eq!(said(&["open", "OpenFileLocation", "OpenNewWindow", "RunAs", "link"]), Verb::ALL);
        assert_eq!(said(&["open", "runas", "Uninstall"]), [Verb::Admin]);
        assert_eq!(said(&["open", "Uninstall", "link"]), []);
    }
    #[test]
    fn programs_by_their_ending() {
        for (p, yes) in [("C:\\a\\Setup.EXE", true), ("C:\\run.cmd", true), ("C:\\my.exe\\notes.txt", false), ("C:\\my.exe\\notes", false), ("C:\\exe", false)] { assert_eq!(is_program(p), yes, "{p}") }
    }
    #[test]
    fn showing_a_place_starts_nothing() {
        let a = App::new("a", None, None);
        assert!(Offer::Do(a.clone(), Verb::Admin).asks() && !Offer::With(a.clone(), String::new()).asks());
        assert!(!Offer::Do(a.clone(), Verb::Place).starts() && Offer::Do(a, Verb::Window).starts());
    }
}
