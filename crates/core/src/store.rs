//! Small TOML files that survive crashes and damage.
use serde::{Serialize, de::DeserializeOwned};
use std::{fs, io, path::Path};

/// Reads a file. A damaged one is kept beside the original as `.bad`, and defaults are used.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Ok(text) = fs::read_to_string(path) else { return T::default() };
    toml::from_str(&text).unwrap_or_else(|_| {
        let _ = fs::rename(path, path.with_extension("bad"));
        T::default()
    })
}

/// Writes to a temporary file, then swaps it in.
pub fn save<T: Serialize>(path: &Path, value: &T) -> io::Result<()> { save_bytes(path, toml::to_string_pretty(value).map_err(io::Error::other)?.as_bytes()) }
pub fn save_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(d) = path.parent() { fs::create_dir_all(d)? }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    #[test]
    fn saves_loads_and_recovers() {
        let dir = std::env::temp_dir().join(format!("shell-store-{}", std::process::id()));
        let p = dir.join("settings.toml");
        assert_eq!(load::<Settings>(&p), Settings::default());
        let mut s = Settings::default();
        s.dock.size = 60.;
        save(&p, &s).unwrap();
        assert_eq!(load::<Settings>(&p), s);
        fs::write(&p, "not [ toml").unwrap();
        assert_eq!(load::<Settings>(&p), Settings::default());
        assert!(p.with_extension("bad").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
