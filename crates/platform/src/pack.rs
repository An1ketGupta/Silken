//! Packs files into a ZIP archive beside the first of them, as Explorer does.
use shell_core::{shelf::name, zip::{Zip, dos}};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
use windows::Win32::UI::Shell::{FOLDERID_Downloads, KF_FLAG_DEFAULT, SHGetKnownFolderPath};

/// The path of the new archive.
pub(crate) fn pack(paths: &[String]) -> io::Result<String> {
    let first = Path::new(paths.first().ok_or(io::ErrorKind::NotFound)?);
    let called = if paths.len() > 1 { "Files".into() } else if first.is_dir() { name(&paths[0]).to_string() } else { first.file_stem().map_or("Files".into(), |s| s.to_string_lossy().into_owned()) };
    let downloads = || unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None) }.ok().and_then(crate::apps::take).map(PathBuf::from);
    // Some folders can't be written to.
    let (path, file) = match first.parent().map(|d| new(d, &called)) { Some(Ok(f)) => f, _ => new(&downloads().ok_or(io::ErrorKind::NotFound)?, &called)? };
    let mut z = Zip::new(BufWriter::new(file));
    let done = paths.iter().try_for_each(|p| add(&mut z, Path::new(p), name(p), &path)).and_then(|_| z.finish()).map(|_| ());
    // Half an archive is of no use.
    if let Err(e) = done { let _ = fs::remove_file(&path); return Err(e) }
    Ok(path.to_string_lossy().into_owned())
}
/// A file with a name that is still free.
fn new(dir: &Path, called: &str) -> io::Result<(PathBuf, File)> {
    for n in 1..1000 {
        let path = dir.join(if n == 1 { format!("{called}.zip") } else { format!("{called} ({n}).zip") });
        match OpenOptions::new().write(true).create_new(true).open(&path) { Ok(f) => return Ok((path, f)), Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {} Err(e) => return Err(e) }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}
fn add(z: &mut Zip<BufWriter<File>>, path: &Path, inside: &str, own: &Path) -> io::Result<()> {
    let m = fs::metadata(path)?;
    let time = m.modified().map_or(0, |t| dos(crate::system::local(t)));
    if !m.is_dir() { return if path == own { Ok(()) } else { z.add(inside, time, File::open(path)?) } }
    z.add(&format!("{inside}/"), time, io::empty())?;
    for e in fs::read_dir(path)? {
        let e = e?;
        // A link to a folder could lead back to where we are.
        let linked = e.metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 && e.file_type()?.is_symlink();
        if !linked { add(z, &e.path(), &format!("{inside}/{}", e.file_name().to_string_lossy()), own)? }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Windows itself has to be able to read it.
    #[test]
    fn windows_unpacks_what_was_packed() {
        let dir = std::env::temp_dir().join(format!("shell-pack-{}", std::process::id()));
        fs::create_dir_all(dir.join("folder/größe")).unwrap();
        let text = "Lines that repeat, and repeat.\r\n".repeat(20_000);
        fs::write(dir.join("notes.txt"), &text).unwrap();
        fs::write(dir.join("folder/größe/a.bin"), (0..70_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect::<Vec<_>>()).unwrap();
        fs::write(dir.join("empty.log"), "").unwrap();
        let path = |n: &str| dir.join(n).to_string_lossy().into_owned();
        let all = [path("notes.txt"), path("folder"), path("empty.log")];
        let (one, two) = (pack(&all).unwrap(), pack(&all).unwrap());
        assert!(one.ends_with(r"\Files.zip") && two.ends_with(r"\Files (2).zip") && fs::metadata(&one).unwrap().len() < 90_000);
        assert!(pack(&all[..1]).unwrap().ends_with(r"\notes.zip"));
        let out = dir.join("out");
        let ask = format!("Expand-Archive -LiteralPath '{one}' -DestinationPath '{}'", out.display());
        let done = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &ask]).output().unwrap();
        assert!(done.status.success() && done.stderr.is_empty(), "{}", String::from_utf8_lossy(&done.stderr));
        for f in ["notes.txt", "folder/größe/a.bin", "empty.log"] { assert!(fs::read(out.join(f)).unwrap() == fs::read(dir.join(f)).unwrap(), "{f}") }
        // A file that is gone leaves no half archive behind.
        assert!(pack(&[path("notes.txt"), path("gone.txt")]).is_err() && !dir.join("Files (3).zip").exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
