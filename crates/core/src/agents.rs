//! What Claude Code tells the notch through its hooks, and how the hooks get into its settings.
//! The hooks: https://code.claude.com/docs/en/hooks

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// Our program, started with this, passes on what a hook says.
pub const FLAG: &str = "--agent-hook";
/// A turn that took this long is worth a word when it ends, in milliseconds.
const LONG: i64 = 20_000;
/// Sessions that said nothing for this long are forgotten, as nobody may have told us that they ended.
const OLD: i64 = 12 * 3_600_000;
const SESSIONS: usize = 20;
/// How long Claude Code waits for an answer from here, in seconds. Its own question stays.
const WAIT: u32 = 600;
/// Longer texts are cut before anything else is done with them.
const MOST: usize = 4000;

/// Something Claude Code wants to do.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    /// What it is about, such as "Run a command?".
    pub title: String,
    /// All that matters about it, or as much as says that the rest is missing.
    pub text: String,
    /// It can be answered here. A question or a plan needs more than yes or no.
    pub yes_or_no: bool,
    /// `text` is complete and shows as what it is. Only then may it be allowed here.
    pub whole: bool,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum What { /** It waits for an answer. */ Ask(Ask), /** It did this, so it no longer waits for it. */ Did(Ask), /** The user sent something, so it works. */ Began, /** It is done and waits for the user. */ Done, /** It needs the user, in its own window. */ Needs, Ended }

/// All that our program passes on. Prompts, answers and the contents of files are left out of it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said { pub session: String, /** The name of its folder. */ pub project: String, /** The window it runs in, if known. */ pub window: isize, pub what: What }
impl Said {
    pub fn pack(&self) -> Vec<u8> { serde_json::to_vec(self).unwrap_or_default() }
    pub fn unpack(b: &[u8]) -> Option<Self> { serde_json::from_slice(b).ok() }
}
/// Never tells what it is about, so that it can't get into a log.
impl std::fmt::Debug for Said {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(match self.what { What::Ask(_) => "Ask", What::Did(_) => "Did", What::Began => "Began", What::Done => "Done", What::Needs => "Needs", What::Ended => "Ended" }) }
}

/// Reads what a hook got. None if it is of no use here.
pub fn read(text: &str) -> Option<Said> {
    let v: Value = serde_json::from_str(text).ok()?;
    let of = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default();
    let what = match of("hook_event_name") {
        "PermissionRequest" => What::Ask(ask(of("tool_name"), v.get("tool_input").unwrap_or(&Value::Null))),
        "PostToolUse" | "PostToolUseFailure" => What::Did(ask(of("tool_name"), v.get("tool_input").unwrap_or(&Value::Null))),
        "UserPromptSubmit" => What::Began,
        "Stop" | "StopFailure" => What::Done,
        "Notification" => What::Needs,
        "SessionEnd" => What::Ended,
        _ => return None,
    };
    let session = of("session_id");
    if session.is_empty() { return None }
    let folder = of("cwd").trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or_default();
    Some(Said { session: session.into(), project: if folder.is_empty() { "Claude Code".into() } else { visible(folder).0 }, window: 0, what })
}

/// Characters that nobody sees or that change the order of others could hide what a command does. They show as a sign.
fn visible(s: &str) -> (String, bool) {
    let odd = |c: char| c.is_control() && c != '\n' || matches!(c as u32, 0xAD | 0x34F | 0x61C | 0x115F..=0x1160 | 0x17B4..=0x17B5 | 0x180B..=0x180F | 0x200B..=0x200F | 0x2028..=0x202E | 0x2060..=0x206F | 0x3164 | 0xFE00..=0xFE0F | 0xFEFF | 0xFFA0 | 0xFFF0..=0xFFFB | 0xE0000..=0xE0FFF);
    let s = s.replace("\r\n", "\n").replace('\t', "    ");
    // Many blank ones in a row push the rest out of sight.
    let far = s.contains(&" ".repeat(12)) || s.contains("\n\n\n");
    // Letters that run from right to left turn the signs around them around too.
    let turned = s.chars().any(|c| matches!(c as u32, 0x590..=0x8FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFC | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF));
    let clean = !far && !turned && !s.chars().any(odd);
    (s.chars().map(|c| if odd(c) { '\u{FFFD}' } else { c }).collect(), clean)
}

fn ask(tool: &str, input: &Value) -> Ask {
    let none = Map::new();
    let all = input.as_object().unwrap_or(&none);
    let of = |k: &str| all.get(k).and_then(Value::as_str).unwrap_or_default();
    let lines = |k: &str| of(k).lines().count();
    let count = |n: usize| format!("{n} line{}", if n == 1 { "" } else { "s" });
    // The main thing, and the fields that say no more or are told in words. Any other field shows with its name.
    let (title, main, told): (String, String, &[&str]) = match tool {
        "Bash" | "PowerShell" => ("Run a command?".into(), of("command").into(), &["command", "description", "timeout", "run_in_background"]),
        "Write" => ("Write a file?".into(), format!("{}\n{} of text, which isn't shown here.", of("file_path"), count(lines("content"))), &["file_path", "content"]),
        "Edit" => ("Change a file?".into(), format!("{}\n{} replaced by {}{}. The text isn't shown here.", of("file_path"), count(lines("old_string")), count(lines("new_string")), if all.get("replace_all") == Some(&Value::Bool(true)) { ", everywhere in the file" } else { "" }), &["file_path", "old_string", "new_string", "replace_all"]),
        "Read" => ("Read a file?".into(), of("file_path").into(), &["file_path", "offset", "limit"]),
        "WebFetch" => ("Open a web page?".into(), of("url").into(), &["url", "prompt", "offset"]),
        "AskUserQuestion" => {
            let q = all.get("questions").and_then(|q| q.get(0)).and_then(|q| q.get("question")).and_then(Value::as_str).unwrap_or_default();
            return Ask { title: "It has a question".into(), text: visible(&cut(q)).0, yes_or_no: false, whole: true };
        }
        "ExitPlanMode" => return Ask { title: "Its plan is ready".into(), text: "Read it in Claude Code and decide there.".into(), yes_or_no: false, whole: true },
        _ => (match tool.strip_prefix("mcp__").and_then(|t| t.split_once("__")) { Some((server, t)) => format!("Use {t} from {server}?"), None => format!("Use {tool}?") }, String::new(), &[]),
    };
    let more = all.iter().filter(|(k, _)| !told.contains(&k.as_str())).map(|(k, v)| format!("{k}: {}", v.as_str().map_or_else(|| v.to_string(), str::to_string)));
    let text = std::iter::once(main).filter(|m| !m.is_empty()).chain(more).collect::<Vec<_>>().join("\n");
    let ((title, a), (shown, b)) = (visible(&title), visible(&cut(&text)));
    let title_fits = title.chars().count() <= 60;
    Ask { title: if title_fits { title } else { "Use a tool?".into() }, yes_or_no: true, whole: a && b && title_fits && !shown.trim().is_empty() && shown.len() >= text.trim_end().len().min(MOST) && text.len() <= MOST, text: shown.trim_end().into() }
}
fn cut(s: &str) -> String { if s.len() <= MOST { s.into() } else { s.char_indices().take_while(|(i, _)| *i < MOST).map(|(_, c)| c).chain(['…']).collect() } }

/// What Claude Code expects from a hook that decides.
pub fn answer(allow: bool) -> String {
    let decision = if allow { json!({ "behavior": "allow" }) } else { json!({ "behavior": "deny", "message": "The user denied this. Don't try to do the same in another way. Ask what to do instead." }) };
    json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": decision } }).to_string()
}

/// Whether Claude Code tells us anything.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Link { /** The user doesn't want it, or not yet. */ #[default] Off, On, /** Claude Code was never used on this PC. */ Missing, /** Its settings can't be read or changed. */ Failed }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State { Works, Done, Needs }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session { id: String, pub project: String, pub window: isize, pub state: State, /** Since when, in milliseconds since 1970. */ pub since: i64 }

/// A request that waits, and who sent it.
#[derive(Clone, PartialEq, Eq)]
pub struct Waiting { pub id: u64, session: String, pub project: String, pub window: isize, pub ask: Ask }

/// All sessions that said something, and what they wait for.
#[derive(Default)]
pub struct Agents { sessions: Vec<Session>, waiting: Vec<Waiting> }

impl Agents {
    /// The one that spoke last comes first.
    pub fn sessions(&self) -> &[Session] { &self.sessions }
    /// The one that has waited longest comes first, so a new one never takes the place of what the user is about to answer.
    pub fn waiting(&self) -> &[Waiting] { &self.waiting }

    /// `id` is the connection, on which an answer goes back. Returns the project whose long turn is done.
    pub fn hear(&mut self, id: u64, s: Said, now: i64) -> Option<String> {
        self.sessions.retain(|x| now - x.since < OLD);
        let at = self.sessions.iter().position(|x| x.id == s.session);
        if let What::Did(did) = &s.what {
            // Answered in its own window. This comes often, so it changes nothing else.
            if let Some(i) = self.waiting.iter().position(|w| w.session == s.session && w.ask == *did) { self.waiting.remove(i); }
            if let Some(x) = at.map(|i| &mut self.sessions[i]).filter(|x| x.state == State::Needs) { x.state = State::Works }
            return None;
        }
        let was = at.map(|i| self.sessions.remove(i));
        let window = if s.window != 0 { s.window } else { was.as_ref().map_or(0, |w| w.window) };
        let state = match s.what {
            What::Did(_) => return None,
            What::Ended => { self.waiting.retain(|w| w.session != s.session); return None }
            What::Ask(ask) => {
                self.waiting.push(Waiting { id, session: s.session.clone(), project: s.project.clone(), window, ask });
                // It goes on with the same turn afterwards.
                was.as_ref().map_or(State::Works, |w| w.state)
            }
            What::Needs => State::Needs,
            What::Began => State::Works,
            What::Done => State::Done,
        };
        // It has gone on, so nothing it asked before still waits.
        if matches!(state, State::Done) || state == State::Works && was.as_ref().is_some_and(|w| w.state == State::Done) { self.waiting.retain(|w| w.session != s.session || w.id == id) }
        let long = state == State::Done && was.as_ref().is_some_and(|w| w.state != State::Done && now - w.since >= LONG);
        // How long a turn takes is counted from its beginning.
        let since = was.filter(|w| state != State::Done && w.state != State::Done && state != State::Works || w.state == state).map_or(now, |w| w.since);
        self.sessions.insert(0, Session { id: s.session, project: s.project.clone(), window, state, since });
        self.sessions.truncate(SESSIONS);
        long.then_some(s.project)
    }
    /// The one who asked is gone: it was answered elsewhere, or given up. Returns whether that was one of ours.
    pub fn gone(&mut self, id: u64) -> bool {
        let Some(i) = self.waiting.iter().position(|w| w.id == id) else { return false };
        let w = self.waiting.remove(i);
        // Its own question may still be open. If not, the session soon says what it does.
        if let Some(x) = self.sessions.iter_mut().find(|x| x.id == w.session) { x.state = State::Needs }
        true
    }
    /// Forgets sessions whose window is gone, as they may not have said that they ended.
    pub fn tidy(&mut self, there: impl Fn(isize) -> bool) { let w = &self.waiting; self.sessions.retain(|s| s.window == 0 || there(s.window) || w.iter().any(|w| w.session == s.id)) }
    /// The user answered it here, so the session goes on.
    pub fn answered(&mut self, id: u64) {
        let Some(i) = self.waiting.iter().position(|w| w.id == id) else { return };
        let w = self.waiting.remove(i);
        if let Some(x) = self.sessions.iter_mut().find(|x| x.id == w.session && x.state == State::Needs) { x.state = State::Works }
    }
}

/// The events that our program is told about. Those that decide nothing don't hold Claude Code up.
const EVENTS: [(&str, Option<&str>, bool); 8] = [
    ("PermissionRequest", None, true), ("Notification", Some("permission_prompt|elicitation_dialog|elicitation_url_dialog"), false),
    ("PostToolUse", None, false), ("PostToolUseFailure", None, false), ("UserPromptSubmit", None, false), ("Stop", None, false), ("StopFailure", None, false), ("SessionEnd", None, true),
];
fn ours(hook: &Value) -> bool { hook.get("args").and_then(|a| a.get(0)).and_then(Value::as_str) == Some(FLAG) }

/// Whether our hooks are in these settings and start this program.
pub fn connected(settings: &str, exe: &str) -> bool {
    let v: Value = serde_json::from_str(settings).unwrap_or_default();
    EVENTS.iter().all(|(e, ..)| v["hooks"][e].as_array().is_some_and(|g| g.iter().any(|g| g["hooks"].as_array().is_some_and(|h| h.iter().any(|h| ours(h) && h["command"] == exe)))))
}

/// Whether hooks of ours are there at all, even from another place.
pub fn known(settings: &str) -> bool {
    let v: Value = serde_json::from_str(settings).unwrap_or_default();
    v["hooks"].as_object().is_some_and(|h| h.values().filter_map(Value::as_array).flatten().filter_map(|g| g["hooks"].as_array()).flatten().any(ours))
}

/// Puts our hooks into Claude Code's settings, or takes them out. Everything else stays as it is. None if the settings
/// aren't what we know, so that nothing can get lost. `on` is where our program is.
pub fn connect(settings: &str, on: Option<&str>) -> Option<String> {
    let mut v: Value = if settings.trim().is_empty() { json!({}) } else { serde_json::from_str(settings).ok()? };
    let all = v.as_object_mut()?;
    if !all.contains_key("hooks") { if on.is_none() { return Some(settings.into()) } all.insert("hooks".into(), json!({})); }
    let hooks = all.get_mut("hooks")?.as_object_mut()?;
    // Ours from before go first, wherever they are.
    let mut emptied = vec![];
    for (event, groups) in hooks.iter_mut() {
        let groups = groups.as_array_mut()?;
        let before = groups.len();
        groups.retain_mut(|g| {
            let Some(h) = g.get_mut("hooks").and_then(Value::as_array_mut) else { return true };
            let n = h.len();
            h.retain(|h| !ours(h));
            // A group that was empty before isn't ours.
            n == h.len() || !h.is_empty()
        });
        if groups.is_empty() && before > 0 { emptied.push(event.clone()) }
    }
    for e in emptied { hooks.shift_remove(&e); }
    if let Some(exe) = on {
        for (event, matcher, waits) in EVENTS {
            let mut hook = json!({ "type": "command", "command": exe, "args": [FLAG] });
            // A run without anyone at the screen, as with "claude -p", waits this long before it goes on without.
            if event == "PermissionRequest" { hook["timeout"] = json!(WAIT) }
            if !waits { hook["async"] = json!(true) }
            let mut group = json!({ "hooks": [hook] });
            if let Some(m) = matcher { group = json!({ "matcher": m, "hooks": group["hooks"] }) }
            hooks.entry(event).or_insert_with(|| json!([])).as_array_mut()?.push(group);
        }
    }
    if hooks.is_empty() { all.shift_remove("hooks"); }
    serde_json::to_string_pretty(&v).ok().map(|s| s + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn asked(tool: &str, input: Value) -> Ask {
        match read(&json!({ "session_id": "s", "cwd": r"C:\work\garden", "hook_event_name": "PermissionRequest", "tool_name": tool, "tool_input": input }).to_string()).unwrap().what { What::Ask(a) => a, _ => panic!() }
    }
    fn said(session: &str, what: What) -> Said { Said { session: session.into(), project: "garden".into(), window: 0, what } }

    #[test]
    fn reads_what_hooks_say() {
        let s = read(r#"{"session_id":"a","cwd":"/home/me/garden/","hook_event_name":"Stop","last_assistant_message":"x"}"#).unwrap();
        assert!(s.project == "garden" && s.what == What::Done);
        for bad in ["", "[]", "{}", r#"{"session_id":"a","hook_event_name":"PreToolUse"}"#, r#"{"hook_event_name":"Stop"}"#] { assert!(read(bad).is_none(), "{bad}") }
    }
    #[test]
    fn shows_all_of_a_command() {
        let a = asked("Bash", json!({ "command": "npm test\nrm -rf out", "description": "Tidy up", "timeout": 5 }));
        assert!(a.title == "Run a command?" && a.text == "npm test\nrm -rf out" && a.whole && a.yes_or_no);
        // A field we don't know may matter.
        assert_eq!(asked("Bash", json!({ "command": "ls", "dangerouslyDisableSandbox": true })).text, "ls\ndangerouslyDisableSandbox: true");
    }
    #[test]
    fn what_hides_something_cannot_be_allowed_here() {
        for c in ["ls \u{202E}fr- mr", "ls\u{200B}", "ls \u{5D0}/a", "ls \u{1b}[8m", "ls\u{E0041}", &format!("ls{}rm x", " ".repeat(200)), "ls\n\n\n\nrm x", &"x".repeat(MOST + 1), ""] { assert!(!asked("Bash", json!({ "command": c })).whole, "{c:?}") }
        assert!(asked("Bash", json!({ "command": "echo Größe 👍\r\n\tls" })).whole);
        assert!(!asked(&format!("mcp__a__{}", "b".repeat(90)), json!({ "x": 1 })).whole);
    }
    #[test]
    fn says_what_other_tools_do() {
        let e = asked("Edit", json!({ "file_path": r"C:\a.rs", "old_string": "1", "new_string": "1\n2", "replace_all": true }));
        assert_eq!(e.text, "C:\\a.rs\n1 line replaced by 2 lines, everywhere in the file. The text isn't shown here.");
        let m = asked("mcp__mail__send", json!({ "to": "a@b.c", "copies": 2 }));
        assert!(m.title == "Use send from mail?" && m.text == "to: a@b.c\ncopies: 2" && m.whole);
        let q = asked("AskUserQuestion", json!({ "questions": [{ "question": "Which one?" }] }));
        assert!(q.text == "Which one?" && !q.yes_or_no);
        assert!(!asked("ExitPlanMode", json!({ "plan": "x" })).yes_or_no);
    }
    #[test]
    fn answers_as_documented() {
        let v: Value = serde_json::from_str(&answer(true)).unwrap();
        assert_eq!(v, json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": { "behavior": "allow" } } }));
        assert_eq!(serde_json::from_str::<Value>(&answer(false)).unwrap()["hookSpecificOutput"]["decision"]["behavior"], "deny");
    }
    #[test]
    fn the_one_that_waits_longest_stays_first() {
        let mut a = Agents::default();
        let ask = || What::Ask(asked("Bash", json!({ "command": "ls" })));
        a.hear(1, said("x", What::Began), 0);
        a.hear(2, said("x", ask()), 10);
        a.hear(3, said("y", ask()), 20);
        assert_eq!(a.waiting().iter().map(|w| w.id).collect::<Vec<_>>(), [2, 3]);
        assert!(a.gone(2) && !a.gone(2));
        assert_eq!(a.sessions()[1].state, State::Needs);
        a.tidy(|_| false);
        assert_eq!(a.sessions().len(), 2);
        assert_eq!(a.waiting()[0].id, 3);
        // The session is over, or it has gone on without an answer from here.
        a.hear(4, said("y", What::Done), 30);
        assert!(a.waiting().is_empty());
        a.hear(5, said("x", ask()), 40);
        a.hear(6, said("x", What::Ended), 50);
        assert!(a.waiting().is_empty() && a.sessions().len() == 1);
    }
    #[test]
    fn notices_an_answer_given_elsewhere() {
        let mut a = Agents::default();
        let ask = |c| asked("Bash", json!({ "command": c }));
        a.hear(1, Said { window: 7, ..said("x", What::Ask(ask("ls"))) }, 0);
        a.hear(2, said("x", What::Ask(ask("rm a"))), 1);
        a.hear(3, said("x", What::Needs), 2);
        a.hear(4, said("y", What::Did(ask("ls"))), 3);
        assert_eq!((a.waiting().len(), a.sessions().len()), (2, 1));
        a.hear(5, said("x", What::Did(ask("ls"))), 4);
        assert_eq!(a.waiting().iter().map(|w| (w.id, w.window)).collect::<Vec<_>>(), [(2, 7)]);
        assert_eq!(a.sessions()[0].state, State::Works);
        a.hear(6, said("x", What::Needs), 5);
        a.answered(2);
        assert!(a.waiting().is_empty() && a.sessions()[0].state == State::Works);
        a.tidy(|w| w != 7);
        assert!(a.sessions().is_empty());
    }
    #[test]
    fn passes_on_no_contents() {
        let of = |v: Value| String::from_utf8(read(&v.to_string()).unwrap().pack()).unwrap();
        let w = of(json!({ "session_id": "s", "hook_event_name": "PostToolUse", "tool_name": "Write", "tool_input": { "file_path": "a", "content": "secret" }, "tool_response": "secret" }));
        let p = of(json!({ "session_id": "s", "hook_event_name": "UserPromptSubmit", "prompt": "secret" }));
        assert!(!w.contains("secret") && !p.contains("secret"));
        assert!(Said::unpack(w.as_bytes()).is_some() && Said::unpack(b"{}").is_none());
    }
    #[test]
    fn tells_only_about_long_turns() {
        let mut a = Agents::default();
        a.hear(1, said("x", What::Began), 0);
        assert_eq!(a.hear(2, said("x", What::Done), LONG - 1), None);
        a.hear(3, said("x", What::Began), 100_000);
        // Waiting for the user in between is part of it.
        a.hear(4, said("x", What::Ask(asked("Bash", json!({ "command": "ls" })))), 110_000);
        a.hear(5, said("x", What::Needs), 115_000);
        assert_eq!(a.sessions()[0].state, State::Needs);
        assert_eq!(a.hear(6, said("x", What::Done), 100_000 + LONG).as_deref(), Some("garden"));
        assert_eq!(a.sessions()[0].since, 100_000 + LONG);
        assert_eq!(a.hear(7, said("x", What::Done), 900_000), None);
        // One that began before we listened.
        assert_eq!(a.hear(8, said("new", What::Done), 900_000), None);
        a.hear(9, said("new", What::Began), 900_000 + OLD);
        assert_eq!(a.sessions().len(), 1);
    }
    #[test]
    fn never_prints_what_it_is_about() { assert_eq!(format!("{:?}", said("x", What::Ask(asked("Bash", json!({ "command": "secret" }))))), "Ask") }

    const THEIRS: &str = r#"{"model":"opus","hooks":{"Stop":[{"hooks":[{"type":"command","command":"bell"}]}],"PreToolUse":[]},"permissions":{"deny":["Read(.env)"]},"z":1.50}"#;
    #[test]
    fn connecting_keeps_everything_else() {
        let on = connect(THEIRS, Some(r"C:\a b\app.exe")).unwrap();
        assert!(connected(&on, r"C:\a b\app.exe") && !connected(&on, "other.exe") && !connected(THEIRS, "bell") && !connected("", "x"));
        let v: Value = serde_json::from_str(&on).unwrap();
        assert_eq!(v["hooks"]["Stop"][0]["hooks"][0]["command"], "bell");
        assert_eq!(v["hooks"]["Stop"][1]["hooks"][0], json!({ "type": "command", "command": r"C:\a b\app.exe", "args": [FLAG], "async": true }));
        // The one that decides has to be waited for.
        assert_eq!(v["hooks"]["PermissionRequest"][0]["hooks"][0].get("async"), None);
        assert_eq!(v.as_object().unwrap().keys().collect::<Vec<_>>(), ["model", "hooks", "permissions", "z"]);
        // Twice is the same as once, also from another place.
        let moved = connect(&on, Some("other.exe")).unwrap();
        assert_eq!(moved.matches(FLAG).count(), EVENTS.len());
        let off: Value = serde_json::from_str(&connect(&moved, None).unwrap()).unwrap();
        assert_eq!(off, serde_json::from_str::<Value>(THEIRS).unwrap());
    }
    #[test]
    fn leaves_settings_alone_that_it_does_not_understand() {
        for odd in ["{", "[]", r#"{"hooks":[]}"#, r#"{"hooks":{"Stop":{}}}"#, "// note\n{}"] { assert_eq!(connect(odd, Some("a.exe")), None, "{odd}") }
        assert_eq!(connect(r#"{"a":1}"#, None).as_deref(), Some(r#"{"a":1}"#));
        let new = connect("", Some("a.exe")).unwrap();
        assert!(connected(&new, "a.exe") && known(&new) && !known(THEIRS));
        assert_eq!(connect(&new, None).unwrap().trim(), "{}");
    }
}
