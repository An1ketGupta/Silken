//! What the launcher can do besides opening something.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command { /** Our own look, dark or light. */ Look(bool), /** Whether it is muted now. */ Mute(bool), /** Whether something plays now. */ Play(bool), Next, Previous, Desktop, Overview, Settings, Lock, Sleep, SignOut, Restart, ShutDown }

/// How things stand, for what is offered and what it is called. What isn't known isn't offered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State { pub dark: bool, pub overview: bool, pub muted: Option<bool>, /** Something plays or is paused: whether it plays, and whether there is a track before and after. */ pub track: Option<(bool, bool, bool)> }

/// One of them, as it is shown and found.
pub struct Offer {
    pub what: Command,
    pub name: String,
    pub detail: &'static str,
    pub icon: &'static str,
    /// Other words for it.
    pub words: &'static str,
    /// Typing the start of one of these means this, rather than something that only has the word in it.
    pub calls: &'static [&'static str],
}

pub fn icon(c: Command) -> &'static str {
    match c {
        Command::Look(true) => "\u{E708}", Command::Look(false) => "\u{E706}", Command::Mute(false) => "\u{E74F}", Command::Mute(true) => "\u{E767}", Command::Play(false) => "\u{E768}", Command::Play(true) => "\u{E769}", Command::Next => "\u{E893}", Command::Previous => "\u{E892}", Command::Desktop => "\u{E7F4}",
        Command::Overview => "\u{E7C4}", Command::Settings => "\u{E713}", Command::Lock => "\u{E72E}", Command::Sleep => "\u{E708}", Command::SignOut => "\u{F3B1}", Command::Restart => "\u{E777}", Command::ShutDown => "\u{E7E8}",
    }
}

/// Those that make sense now.
pub fn offers(s: &State) -> Vec<Offer> {
    let of = |what, name: &str, detail, words, calls| Offer { what, name: name.into(), detail, icon: icon(what), words, calls };
    let mut v = vec![
        if s.dark { of(Command::Look(false), "Switch to the light look", "Bar, dock and panels", "dark light mode theme day turn off", &["light mode", "light look", "dark mode"] as &[_]) }
        else { of(Command::Look(true), "Switch to the dark look", "Bar, dock and panels", "dark light mode theme night turn on", &["dark mode", "dark look", "light mode"]) },
        of(Command::Lock, "Lock the PC", "This PC", "lock screen", &["lock", "lock screen", "lock pc"]),
        of(Command::Sleep, "Put the PC to sleep", "This PC", "sleep standby suspend", &["sleep"]),
        of(Command::SignOut, "Sign out...", "Asks first", "log off logout logoff signout", &["sign out", "log out", "log off", "logout"]),
        of(Command::Restart, "Restart the PC...", "Asks first", "reboot", &["restart", "reboot"]),
        of(Command::ShutDown, "Shut down the PC...", "Asks first", "shutdown power off turn off", &["shut down", "shutdown", "power off", "turn off"]),
        of(Command::Desktop, "Show the desktop", "Again brings the windows back", "minimise minimize all windows", &["show desktop", "show the desktop"]),
        of(Command::Settings, &format!("{} settings", crate::product::NAME), "Settings", "preferences options themes dock notch launcher bar", &[]),
    ];
    if s.overview { v.push(of(Command::Overview, "Show all open windows", "Overview", "overview task view switch", &["overview", "task view", "show all"])) }
    if let Some(m) = s.muted { v.push(of(Command::Mute(m), if m { "Turn the sound back on" } else { "Mute the sound" }, "Sound", "mute unmute silence quiet volume", &["mute", "unmute"])) }
    if let Some((plays, before, after)) = s.track {
        v.push(of(Command::Play(plays), if plays { "Pause the music" } else { "Play the music" }, "Music and videos", "play pause resume stop media video", &["pause", "play"]));
        if after { v.push(of(Command::Next, "Next track", "Music and videos", "skip song media", &["next track", "next song", "skip"])) }
        if before { v.push(of(Command::Previous, "Previous track", "Music and videos", "back song last media", &["previous track", "previous song"])) }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offers_only_what_makes_sense() {
        let names = |s: State| offers(&s).into_iter().map(|o| o.what).collect::<Vec<_>>();
        let few = names(State::default());
        assert!(few.contains(&Command::Look(true)) && few.contains(&Command::Lock) && ![Command::Mute(false), Command::Play(false), Command::Next, Command::Overview].iter().any(|c| few.contains(c)));
        let all = names(State { dark: true, overview: true, muted: Some(false), track: Some((true, false, true)) });
        assert!(all.contains(&Command::Look(false)) && all.contains(&Command::Next) && !all.contains(&Command::Previous) && !all.contains(&Command::Look(true)));
        // What can lose work says that it asks.
        assert!(offers(&State::default()).iter().all(|o| matches!(o.what, Command::SignOut | Command::Restart | Command::ShutDown) == (o.detail == "Asks first")));
    }
}
