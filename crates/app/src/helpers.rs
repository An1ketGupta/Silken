//! The settings of Claude Code and Codex on this PC: puts our hooks in and takes them out, when the user says so.
use shell_core::{agents::{Agent, Link, connect, connected, known}, store};
use std::{fs, io, path::{Path, PathBuf}};

/// Where the settings are, if the agent was used here. Tests never reach the user's own.
fn file(a: Agent) -> Option<PathBuf> {
    // Codex keeps hooks in a file of their own, which may not be there yet.
    let (home, usual, name) = match a { Agent::Claude => ("CLAUDE_CONFIG_DIR", ".claude", "settings.json"), Agent::Codex => ("CODEX_HOME", ".codex", "hooks.json") };
    let dir = match std::env::var_os(home).filter(|d| !d.is_empty()) {
        Some(d) => PathBuf::from(d),
        None if crate::testing() => return None,
        None => PathBuf::from(std::env::var_os("USERPROFILE")?).join(usual),
    };
    dir.is_dir().then(|| dir.join(name))
}
fn read(f: &Path) -> io::Result<String> { match fs::read_to_string(f) { Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()), r => r } }

fn write(a: Agent, f: &Path, exe: Option<&str>) -> io::Result<()> {
    let was = read(f)?;
    let new = connect(a, &was, exe).ok_or(io::ErrorKind::InvalidData)?;
    if new == was { return Ok(()) }
    // The file itself may be somewhere else, with only a link here.
    let f = fs::canonicalize(f).unwrap_or(f.into());
    // The agent writes to it too.
    if read(&f)? != was { return Err(io::ErrorKind::ResourceBusy.into()) }
    // Codex's was only there for us.
    if a == Agent::Codex && exe.is_none() && new.trim() == "{}" { return fs::remove_file(&f) }
    store::save_bytes(&f, new.as_bytes())
}
fn exe() -> Option<String> { std::env::current_exe().ok()?.to_str().map(str::to_string) }

/// Connects an agent, or takes our hooks out again.
pub fn set(a: Agent, on: bool) -> Link {
    let Some(f) = file(a) else { return if on { Link::Missing } else { Link::Off } };
    let Some(exe) = exe() else { return Link::Failed };
    match write(a, &f, on.then_some(&exe)) { Ok(()) if on => Link::On, Ok(()) => Link::Off, Err(_) => Link::Failed }
}

/// How things stand when we start. `on` is what the user chose before. Whoever took the hooks out by hand doesn't get
/// them back, but if our program is somewhere else now, they follow it.
pub fn look(a: Agent, on: bool) -> Link {
    let Some(f) = file(a) else { return Link::Missing };
    if !on { return Link::Off }
    let (Ok(text), Some(exe)) = (read(&f), exe()) else { return Link::Failed };
    if connected(a, &text, &exe) { Link::On } else if known(&text) { set(a, true) } else { Link::Off }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changes_only_our_part_of_the_file() {
        let dir = std::env::temp_dir().join(format!("shell-agents-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let f = dir.join("settings.json");
        write(Agent::Claude, &f, Some("a.exe")).unwrap();
        assert!(connected(Agent::Claude, &read(&f).unwrap(), "a.exe"));
        fs::write(&f, "{\n  \"model\": \"opus\"\n}\n").unwrap();
        write(Agent::Claude, &f, Some("a.exe")).unwrap();
        write(Agent::Claude, &f, None).unwrap();
        assert_eq!(read(&f).unwrap(), "{\n  \"model\": \"opus\"\n}\n");
        fs::write(&f, "{ broken").unwrap();
        assert!(write(Agent::Claude, &f, Some("a.exe")).is_err());
        assert_eq!(read(&f).unwrap(), "{ broken");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        // A file that was only there for us goes away again, and one with something else in it stays.
        let f = dir.join("hooks.json");
        write(Agent::Codex, &f, Some("a.exe")).unwrap();
        assert!(connected(Agent::Codex, &read(&f).unwrap(), "a.exe"));
        write(Agent::Codex, &f, None).unwrap();
        assert!(!f.exists());
        fs::write(&f, r#"{"description":"mine"}"#).unwrap();
        write(Agent::Codex, &f, Some("a.exe")).unwrap();
        write(Agent::Codex, &f, None).unwrap();
        assert!(read(&f).unwrap().contains("mine"));
        fs::remove_dir_all(&dir).unwrap();
    }
}
