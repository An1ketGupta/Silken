//! Claude Code's settings on this PC: puts our hooks in and takes them out, when the user says so.
use shell_core::{agents::{Link, connect, connected, known}, store};
use std::{fs, io, path::{Path, PathBuf}};

/// Where the settings are, if Claude Code was used here. Tests never reach the user's own.
fn file() -> Option<PathBuf> {
    let dir = match std::env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()) {
        Some(d) => PathBuf::from(d),
        None if crate::testing() => return None,
        None => PathBuf::from(std::env::var_os("USERPROFILE")?).join(".claude"),
    };
    dir.is_dir().then(|| dir.join("settings.json"))
}
fn read(f: &Path) -> io::Result<String> { match fs::read_to_string(f) { Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()), r => r } }

fn write(f: &Path, exe: Option<&str>) -> io::Result<()> {
    let was = read(f)?;
    let new = connect(&was, exe).ok_or(io::ErrorKind::InvalidData)?;
    if new == was { return Ok(()) }
    // The file itself may be somewhere else, with only a link here.
    let f = fs::canonicalize(f).unwrap_or(f.into());
    // Claude Code writes to it too.
    if read(&f)? != was { return Err(io::ErrorKind::ResourceBusy.into()) }
    store::save_bytes(&f, new.as_bytes())
}
fn exe() -> Option<String> { std::env::current_exe().ok()?.to_str().map(str::to_string) }

/// Connects Claude Code, or takes our hooks out again.
pub fn set(on: bool) -> Link {
    let Some(f) = file() else { return if on { Link::Missing } else { Link::Off } };
    let Some(exe) = exe() else { return Link::Failed };
    match write(&f, on.then_some(&exe)) { Ok(()) if on => Link::On, Ok(()) => Link::Off, Err(_) => Link::Failed }
}

/// How things stand when we start. `on` is what the user chose before. Whoever took the hooks out by hand doesn't get
/// them back, but if our program is somewhere else now, they follow it.
pub fn look(on: bool) -> Link {
    let Some(f) = file() else { return Link::Missing };
    if !on { return Link::Off }
    let (Ok(text), Some(exe)) = (read(&f), exe()) else { return Link::Failed };
    if connected(&text, &exe) { Link::On } else if known(&text) { set(true) } else { Link::Off }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changes_only_our_part_of_the_file() {
        let dir = std::env::temp_dir().join(format!("shell-agents-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let f = dir.join("settings.json");
        write(&f, Some("a.exe")).unwrap();
        assert!(connected(&read(&f).unwrap(), "a.exe"));
        fs::write(&f, "{\n  \"model\": \"opus\"\n}\n").unwrap();
        write(&f, Some("a.exe")).unwrap();
        write(&f, None).unwrap();
        assert_eq!(read(&f).unwrap(), "{\n  \"model\": \"opus\"\n}\n");
        fs::write(&f, "{ broken").unwrap();
        assert!(write(&f, Some("a.exe")).is_err());
        assert_eq!(read(&f).unwrap(), "{ broken");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(&dir).unwrap();
    }
}
