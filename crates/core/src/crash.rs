//! What a crash report says. Nothing in it may tell anything about the user.

/// Reports are short enough to fit in the address of an email.
const FRAMES: usize = 24;
const LONGEST: usize = 240;

/// Removes everything between the first quote and the last. Rust puts the text it was working on there, which could be
/// a window title or a search, and that text can hold quotes of its own. Only a Windows error number is kept.
pub fn scrub(message: &str) -> String {
    let quote = |c: char| matches!(c, '`' | '"' | '\'');
    // An apostrophe inside a word, as in "can't", opens nothing.
    let opens = |(i, c): &(usize, char)| quote(*c) && !(*c == '\'' && message[..*i].ends_with(char::is_alphanumeric));
    let out = match message.char_indices().find(opens) {
        None => message.to_string(),
        Some((from, _)) => {
            let inside = &message[from + 1..];
            let after = inside.rfind(quote).map_or("", |i| &inside[i + 1..]);
            let number = inside.split("code: ").nth(1).map(|n| n.trim_start_matches("HRESULT(")).map(|n| n.split(|c: char| !c.is_ascii_hexdigit() && c != 'x').next().unwrap_or(""));
            let number = number.filter(|n| n.starts_with(|c: char| c.is_ascii_digit()) && n.len() <= 10).map_or(String::new(), |n| format!(" (error {n})"));
            format!("{}…{number}{after}", &message[..from])
        }
    };
    let line: String = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() > LONGEST { line.chars().take(LONGEST).chain(['…']).collect() } else { line }
}

/// The part of a source path that says where in our code it was, not where that code was built.
fn short(path: &str) -> &str {
    let at = path.rmatch_indices(['/', '\\']).nth(3).map_or(0, |m| m.0 + 1);
    &path[at..]
}

/// `place` is a source file and line, if it is known. `stack` lines look like `module+1a2b`.
pub fn report(version: &str, windows: &str, message: &str, place: Option<(&str, u32)>, stack: &[String]) -> String {
    let mut r = format!("Version {version}, Windows {windows}\n{}\n", scrub(message));
    if let Some((file, line)) = place { r += &format!("at {}:{line}\n", short(file)) }
    for s in stack.iter().take(FRAMES) { r += &format!("{s}\n") }
    r
}

/// An address that opens a new email with the report in it. The user still has to send it.
pub fn email(to: &str, subject: &str, report: &str) -> String {
    let e = crate::search::encode;
    format!("mailto:{to}?subject={}&body={}", e(subject), e(&report.replace('\n', "\r\n")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quoted_text_never_gets_out() {
        assert_eq!(scrub("byte index 3 is not a char boundary; it is inside 'é' (bytes 2..4) of `Résumé of Ann`"), "byte index 3 is not a char boundary; it is inside …");
        assert_eq!(scrub(r#"called `Result::unwrap()` on an `Err` value: Os { code: 2, message: "C:\\Users\\ann\\secret.txt" }"#), "called … (error 2) }");
        assert_eq!(scrub(r#"called `Result::unwrap()` on an `Err` value: Error { code: HRESULT(0x80070005), message: "Access is denied." }"#), "called … (error 0x80070005) }");
        for secret in ["a \" secret", "a ` secret ` b", "ann's secret isn't", "code: secret", "'"] {
            for q in ['"', '`', '\''] { let m = scrub(&format!("bad 'é' in {q}{secret}{q} end")); assert_eq!(m, "bad … end", "{secret}") }
        }
        assert_eq!(scrub("open `secret title"), "open …");
        assert_eq!(scrub("Windows can't do\nthat"), "Windows can't do that");
        assert!(scrub(&"x".repeat(999)).chars().count() <= LONGEST + 1);
    }
    #[test]
    fn a_report_has_what_is_needed_and_fits_in_an_email() {
        let stack: Vec<String> = (0..60).map(|i| format!("shell-layer.exe+{:x}", 0x123456 + i)).collect();
        let r = report("1.0.0", "10.0.26100", "index out of bounds", Some((r"C:\Users\ann\src\crates\dock\src\lib.rs", 42)), &stack);
        assert!(r.starts_with("Version 1.0.0, Windows 10.0.26100\nindex out of bounds\nat crates\\dock\\src\\lib.rs:42\nshell-layer.exe+123456\n"), "{r}");
        assert!(!r.contains("ann") && r.lines().count() == 3 + FRAMES);
        let m = email("help@example.com", "Crash report", &r);
        assert!(m.starts_with("mailto:help@example.com?subject=Crash%20report&body=Version%201.0.0%2C") && m.contains("%0D%0A") && m.len() < 2000, "{}", m.len());
    }
}
