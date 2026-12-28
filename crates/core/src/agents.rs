//! What Claude Code and Codex tell the notch through their hooks, and how the hooks get into their settings.
//! The hooks: https://code.claude.com/docs/en/hooks and https://learn.chatgpt.com/docs/hooks

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// Our program, started with this, passes on what a hook says.
pub const FLAG: &str = "--agent-hook";
/// The same for what Claude Code gives to a status line.
pub const LINE: &str = "--agent-line";
/// A turn that took this long is worth a word when it ends, in milliseconds.
const LONG: i64 = 20_000;
/// Sessions that said nothing for this long are forgotten, as nobody may have told us that they ended.
const OLD: i64 = 12 * 3_600_000;
const SESSIONS: usize = 20;
/// How long Claude Code waits for an answer from here, in seconds. Its own question stays.
const WAIT: u32 = 600;
/// Longer texts are cut before anything else is done with them.
const MOST: usize = 4000;

/// Who works for the user, usually in a terminal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Agent { #[default] Claude, Codex }
impl Agent {
    pub const ALL: [Self; 2] = [Self::Claude, Self::Codex];
    pub fn name(self) -> &'static str { match self { Self::Claude => "Claude Code", Self::Codex => "Codex" } }
    /// Where there is little room.
    pub fn short(self) -> &'static str { match self { Self::Claude => "Claude", Self::Codex => "Codex" } }
    /// What follows [`FLAG`] on the command line. Claude Code's came first and has nothing there.
    pub fn from_word(word: Option<&str>) -> Self { if word == Some(CODEX) { Self::Codex } else { Self::Claude } }
}
const CODEX: &str = "codex";

/// Something an agent wants to do.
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
    /// The same in a few words, once it is done, such as "Ran npm test".
    #[serde(default)]
    pub did: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum What { /** It waits for an answer. */ Ask(Ask), /** It did this, so it no longer waits for it. */ Did(Ask), /** The user sent something, so it works. */ Began, /** It is done and waits for the user. */ Done, /** It needs the user, in its own window. */ Needs, Ended, /** How much of its plan is used. */ Used(Limits) }

/// All that our program passes on. Prompts, answers and the contents of files are left out of it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said { #[serde(default)] pub agent: Agent, pub session: String, /** The name of its folder. */ pub project: String, /** The window it runs in, if known. */ pub window: isize, /** That is certain, and not only the most likely one. */ #[serde(default)] pub sure: bool, pub what: What }
impl Said {
    pub fn pack(&self) -> Vec<u8> { serde_json::to_vec(self).unwrap_or_default() }
    pub fn unpack(b: &[u8]) -> Option<Self> { serde_json::from_slice(b).ok() }
}
/// Never tells what it is about, so that it can't get into a log.
impl std::fmt::Debug for Said {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(match self.what { What::Ask(_) => "Ask", What::Did(_) => "Did", What::Began => "Began", What::Done => "Done", What::Needs => "Needs", What::Ended => "Ended", What::Used(_) => "Used" }) }
}

/// Reads what a hook got. None if it is of no use here.
pub fn read(agent: Agent, text: &str) -> Option<Said> {
    let v: Value = serde_json::from_str(text).ok()?;
    let of = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default();
    let what = match of("hook_event_name") {
        "PermissionRequest" => What::Ask(ask(of("tool_name"), v.get("tool_input").unwrap_or(&Value::Null))),
        "PostToolUse" | "PostToolUseFailure" => What::Did(ask(of("tool_name"), v.get("tool_input").unwrap_or(&Value::Null))),
        "UserPromptSubmit" => What::Began,
        "Stop" | "StopFailure" | "Interrupt" => What::Done,
        "Notification" => What::Needs,
        "SessionEnd" => What::Ended,
        _ => return None,
    };
    let session = of("session_id");
    if session.is_empty() { return None }
    let folder = of("cwd").trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or_default();
    Some(Said { agent, session: session.into(), project: if folder.is_empty() { agent.name().into() } else { visible(folder).0 }, window: 0, sure: false, what })
}

/// A limit of a plan: how much of it is used, in percent, and when it starts afresh, in seconds since 1970.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limit { pub used: u8, pub until: i64 }
/// Those of the last hours and of the week. A plan may have only one of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits { pub session: Option<Limit>, pub week: Option<Limit> }
impl Limits {
    pub fn any(&self) -> bool { self.session.is_some() || self.week.is_some() }
    /// Without those that have started afresh meanwhile, as nobody knows how much of them is used.
    pub fn at(self, now: i64) -> Self { let still = |l: Option<Limit>| l.filter(|l| l.until > now); Self { session: still(self.session), week: still(self.week) } }
}
fn limit(v: &Value, used: &str, until: &str) -> Option<Limit> {
    let n = v.get(used)?.as_f64().filter(|n| n.is_finite())?;
    Some(Limit { used: n.round().clamp(0., 100.) as u8, until: v.get(until)?.as_f64()? as i64 })
}
/// Reads what Claude Code gives to a status line: https://code.claude.com/docs/en/statusline
/// Returns what to pass on, if there is anything, and the line itself.
pub fn line(text: &str) -> (Option<Said>, String) {
    let v: Value = serde_json::from_str(text).unwrap_or_default();
    let of = |k: &str| v["rate_limits"].get(k).and_then(|w| limit(w, "used_percentage", "resets_at"));
    let l = Limits { session: of("five_hour"), week: of("seven_day") };
    let shown = [v["model"]["display_name"].as_str().map(|m| visible(m).0.replace('\n', " ")), l.session.map(|s| format!("session {}%", s.used)), l.week.map(|w| format!("week {}%", w.used))];
    (l.any().then(|| Said { agent: Agent::Claude, session: String::new(), project: String::new(), window: 0, sure: false, what: What::Used(l) }), shown.into_iter().flatten().collect::<Vec<_>>().join(" · "))
}
/// The folder that an agent works in, as it tells its hooks.
pub fn folder(text: &str) -> Option<String> { serde_json::from_str::<Value>(text).ok()?.get("cwd")?.as_str().map(str::to_string) }
/// Where Codex writes down its session, as it tells its hooks.
pub fn transcript(text: &str) -> Option<String> { serde_json::from_str::<Value>(text).ok()?.get("transcript_path")?.as_str().map(str::to_string) }
/// The limits that Codex noted last, near the end of such a file. Nothing else in it is looked at. The format isn't
/// documented and may change, and then there are none. `now` is in seconds since 1970.
pub fn noted(end: &str, now: i64) -> Option<Limits> {
    end.lines().rev().filter(|l| l.contains("\"rate_limits\"")).find_map(|l| {
        let v: Value = serde_json::from_str(l).ok()?;
        let all = v.get("payload")?.get("rate_limits")?;
        let mut out = Limits::default();
        for w in ["primary", "secondary"].iter().filter_map(|k| all.get(k)) {
            // Older ones say how long it takes instead of when.
            let Some(l) = limit(w, "used_percent", "resets_at").or_else(|| limit(w, "used_percent", "resets_in_seconds").map(|l| Limit { until: now + l.until, ..l })) else { continue };
            // Some plans only have one for the week, which then comes first.
            if w.get("window_minutes").and_then(Value::as_i64).is_some_and(|m| m > 24 * 60) { out.week = Some(l) } else { out.session = Some(l) }
        }
        out.any().then_some(out)
    })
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

/// The files that a patch of Codex changes, one on each line. Empty if it isn't what we know.
fn patched(patch: &str) -> Vec<String> {
    let kinds = [("*** Update File: ", "Change"), ("*** Add File: ", "Add"), ("*** Delete File: ", "Delete"), ("*** Move to: ", "Move it to")];
    let known = ["*** Begin Patch", "*** End Patch", "*** End of File"];
    let mut all = vec![];
    for l in patch.lines().map(str::trim_end).filter(|l| l.starts_with("***")) {
        match kinds.iter().find_map(|(k, does)| Some(format!("{does} {}", l.strip_prefix(k)?))) { Some(f) => all.push(f), None if known.contains(&l) => {} None => return vec![] }
    }
    all
}
/// The last part of a path.
fn file(path: &str) -> &str { path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or_default() }
/// What a tool did, in a few words on one line.
fn deed(tool: &str, of: &dyn Fn(&str) -> String) -> String {
    let s = match tool {
        "Bash" | "PowerShell" => format!("Ran {}", of("command").trim().lines().next().unwrap_or_default()),
        "Write" => format!("Wrote {}", file(&of("file_path"))),
        "Edit" => format!("Changed {}", file(&of("file_path"))),
        "Read" => format!("Read {}", file(&of("file_path"))),
        "apply_patch" => match &patched(&of("command"))[..] { [] => "Changed files".into(), [one] => format!("Changed {}", file(one.split_once(' ').map_or("", |p| p.1))), more => format!("Changed {} files", more.len()) },
        "WebFetch" => format!("Opened {}", of("url").split("://").last().unwrap_or_default().split('/').next().unwrap_or_default()),
        "AskUserQuestion" => "Asked you something".into(),
        "ExitPlanMode" => "Made a plan".into(),
        _ => format!("Used {}", tool.rsplit("__").next().unwrap_or(tool)),
    };
    let short: String = visible(&s).0.replace('\n', " ").chars().take(80).collect();
    short.trim_end().into()
}

fn ask(tool: &str, input: &Value) -> Ask {
    let none = Map::new();
    let all = input.as_object().unwrap_or(&none);
    let of = |k: &str| all.get(k).and_then(Value::as_str).unwrap_or_default();
    let lines = |k: &str| of(k).lines().count();
    let count = |n: usize| format!("{n} line{}", if n == 1 { "" } else { "s" });
    let did = deed(tool, &|k| of(k).to_string());
    // The main thing, and the fields that say no more or are told in words. Any other field shows with its name.
    let (title, main, told): (String, String, &[&str]) = match tool {
        "Bash" | "PowerShell" => ("Run a command?".into(), of("command").into(), &["command", "description", "timeout", "run_in_background"]),
        "Write" => ("Write a file?".into(), format!("{}\n{} of text, which isn't shown here.", of("file_path"), count(lines("content"))), &["file_path", "content"]),
        "Edit" => ("Change a file?".into(), format!("{}\n{} replaced by {}{}. The text isn't shown here.", of("file_path"), count(lines("old_string")), count(lines("new_string")), if all.get("replace_all") == Some(&Value::Bool(true)) { ", everywhere in the file" } else { "" }), &["file_path", "old_string", "new_string", "replace_all"]),
        "apply_patch" => {
            let files = patched(of("command"));
            (if files.len() == 1 { "Change a file?" } else { "Change files?" }.into(), if files.is_empty() { String::new() } else { format!("{}\nThe text isn't shown here.", files.join("\n")) }, &["command", "description"])
        }
        "Read" => ("Read a file?".into(), of("file_path").into(), &["file_path", "offset", "limit"]),
        "WebFetch" => ("Open a web page?".into(), of("url").into(), &["url", "prompt", "offset"]),
        "AskUserQuestion" => {
            let q = all.get("questions").and_then(|q| q.get(0)).and_then(|q| q.get("question")).and_then(Value::as_str).unwrap_or_default();
            return Ask { title: "It has a question".into(), text: visible(&cut(q)).0, yes_or_no: false, whole: true, did };
        }
        "ExitPlanMode" => return Ask { title: "Its plan is ready".into(), text: "Read it in Claude Code and decide there.".into(), yes_or_no: false, whole: true, did },
        _ => (match tool.strip_prefix("mcp__").and_then(|t| t.split_once("__")) { Some((server, t)) => format!("Use {t} from {server}?"), None => format!("Use {tool}?") }, String::new(), &[]),
    };
    let more = all.iter().filter(|(k, _)| !told.contains(&k.as_str())).map(|(k, v)| format!("{k}: {}", v.as_str().map_or_else(|| v.to_string(), str::to_string)));
    let text = std::iter::once(main).filter(|m| !m.is_empty()).chain(more).collect::<Vec<_>>().join("\n");
    let ((title, a), (shown, b)) = (visible(&title), visible(&cut(&text)));
    let title_fits = title.chars().count() <= 60;
    Ask { title: if title_fits { title } else { "Use a tool?".into() }, yes_or_no: true, whole: a && b && title_fits && !shown.trim().is_empty() && shown.len() >= text.trim_end().len().min(MOST) && text.len() <= MOST, text: shown.trim_end().into(), did }
}
fn cut(s: &str) -> String { if s.len() <= MOST { s.into() } else { s.char_indices().take_while(|(i, _)| *i < MOST).map(|(_, c)| c).chain(['…']).collect() } }

/// What both expect from a hook that decides.
pub fn answer(allow: bool) -> String {
    let decision = if allow { json!({ "behavior": "allow" }) } else { json!({ "behavior": "deny", "message": "The user denied this. Don't try to do the same in another way. Ask what to do instead." }) };
    json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": decision } }).to_string()
}

/// Whether an agent tells us anything.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Link { /** The user doesn't want it, or not yet. */ #[default] Off, On, /** It was never used on this PC. */ Missing, /** Its settings can't be read or changed. */ Failed, /** There is a status line already, which is the user's own. */ Taken }

/// How things stand with each of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Links { pub claude: Link, pub codex: Link, /** The status line that tells how much of Claude's plan is used. */ pub line: Link }
impl Links {
    pub fn of(&self, a: Agent) -> Link { match a { Agent::Claude => self.claude, Agent::Codex => self.codex } }
    pub fn set(&mut self, a: Agent, l: Link) { match a { Agent::Claude => self.claude = l, Agent::Codex => self.codex = l } }
    pub fn on(&self, a: Agent) -> bool { self.of(a) == Link::On }
    pub fn any(&self) -> bool { Agent::ALL.iter().any(|a| self.on(*a)) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State { Works, Done, Needs }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session { id: String, pub agent: Agent, pub project: String, /** What it did last in this turn, in a few words. */ pub doing: String, pub window: isize, pub state: State, /** Since when, in milliseconds since 1970. */ pub since: i64 }

/// A request that waits, and who sent it.
#[derive(Clone, PartialEq, Eq)]
pub struct Waiting { pub id: u64, session: String, pub agent: Agent, pub project: String, pub window: isize, pub ask: Ask }

/// Something an agent wanted to be noticed for: that it waited, or else that it was done after a long turn.
#[derive(Clone, PartialEq, Eq)]
pub struct Alert { pub agent: Agent, pub project: String, pub waited: bool, /** What for, such as "Run a command?". */ pub what: String, /** In milliseconds since 1970. */ pub at: i64, pub window: isize }
const ALERTS: usize = 30;

/// All sessions that said something, what they wait for, and what they were noticed for before.
#[derive(Default)]
pub struct Agents { sessions: Vec<Session>, waiting: Vec<Waiting>, alerts: Vec<Alert>, limits: [Limits; 2] }

impl Agents {
    /// The one that spoke last comes first.
    pub fn sessions(&self) -> &[Session] { &self.sessions }
    /// The one that has waited longest comes first, so a new one never takes the place of what the user is about to answer.
    pub fn waiting(&self) -> &[Waiting] { &self.waiting }

    /// The latest first.
    pub fn alerts(&self) -> &[Alert] { &self.alerts }
    pub fn forget_alerts(&mut self) { self.alerts.clear() }
    /// How much of a plan is used, as far as it is known.
    pub fn limits(&self, a: Agent, now: i64) -> Limits { self.limits[a as usize].at(now / 1000) }
    /// Those that are at work or wait.
    pub fn busy(&self) -> usize { self.sessions.iter().filter(|s| s.state != State::Done).count() }

    /// The window that a session runs in, or 0.
    pub fn window_of(&self, session: &str) -> isize { self.sessions.iter().find(|x| x.id == session).map_or(0, |x| x.window) }

    /// `id` is the connection, on which an answer goes back. Returns the project whose long turn is done.
    pub fn hear(&mut self, id: u64, s: Said, now: i64) -> Option<String> {
        if let What::Used(l) = s.what { self.limits[s.agent as usize] = l; return None }
        // What is only likely never takes the place of what is known already.
        let known = self.window_of(&s.session);
        let window = if s.window != 0 && (s.sure || known == 0) { s.window } else { known };
        let alert = |waited, what: &str| Alert { agent: s.agent, project: s.project.clone(), waited, what: what.into(), at: now, window };
        match &s.what {
            What::Ask(a) => self.alerts.insert(0, alert(true, &a.title)),
            // It says so again after a while, and right after it has asked.
            What::Needs if !self.sessions.iter().any(|x| x.id == s.session && x.state == State::Needs) && !self.waiting.iter().any(|w| w.session == s.session) => self.alerts.insert(0, alert(true, "")),
            What::Done if self.sessions.iter().any(|x| x.id == s.session && x.state != State::Done && now - x.since >= LONG) => self.alerts.insert(0, alert(false, "")),
            _ => {}
        }
        self.alerts.truncate(ALERTS);
        self.sessions.retain(|x| now - x.since < OLD);
        let at = self.sessions.iter().position(|x| x.id == s.session);
        if let What::Did(did) = &s.what {
            // Answered in its own window. This comes often, so it changes nothing else.
            if let Some(i) = self.waiting.iter().position(|w| w.session == s.session && w.ask == *did) { self.waiting.remove(i); }
            if let Some(x) = at.map(|i| &mut self.sessions[i]) {
                x.doing.clone_from(&did.did);
                if x.state == State::Needs { x.state = State::Works }
            }
            return None;
        }
        let was = at.map(|i| self.sessions.remove(i));
        let state = match s.what {
            What::Did(_) | What::Used(_) => return None,
            What::Ended => { self.waiting.retain(|w| w.session != s.session); return None }
            What::Ask(ask) => {
                self.waiting.push(Waiting { id, session: s.session.clone(), agent: s.agent, project: s.project.clone(), window, ask });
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
        let doing = was.as_ref().filter(|w| state != State::Done && w.state != State::Done).map_or(String::new(), |w| w.doing.clone());
        // How long a turn takes is counted from its beginning.
        let since = was.filter(|w| state != State::Done && w.state != State::Done && state != State::Works || w.state == state).map_or(now, |w| w.since);
        self.sessions.insert(0, Session { id: s.session, agent: s.agent, project: s.project.clone(), doing, window, state, since });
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
    /// Forgets those of agents that aren't heard any more.
    pub fn only(&mut self, heard: impl Fn(Agent) -> bool) { self.sessions.retain(|s| heard(s.agent)); self.waiting.retain(|w| heard(w.agent)); self.alerts.retain(|a| heard(a.agent)); for a in Agent::ALL { if !heard(a) { self.limits[a as usize] = Limits::default() } } }
    /// Forgets sessions whose window is gone, as they may not have said that they ended.
    pub fn tidy(&mut self, there: impl Fn(isize) -> bool) { let w = &self.waiting; self.sessions.retain(|s| s.window == 0 || there(s.window) || w.iter().any(|w| w.session == s.id)) }
    /// The user answered it here, so the session goes on.
    pub fn answered(&mut self, id: u64) {
        let Some(i) = self.waiting.iter().position(|w| w.id == id) else { return };
        let w = self.waiting.remove(i);
        if let Some(x) = self.sessions.iter_mut().find(|x| x.id == w.session && x.state == State::Needs) { x.state = State::Works }
    }
}

/// The events that our program is told about, and whether the agent waits for it. Those that decide nothing don't hold it up.
type Heard = &'static [(&'static str, Option<&'static str>, bool)];
const CLAUDES: Heard = &[
    ("PermissionRequest", None, true), ("Notification", Some("permission_prompt|elicitation_dialog|elicitation_url_dialog"), false),
    ("PostToolUse", None, false), ("PostToolUseFailure", None, false), ("UserPromptSubmit", None, false), ("Stop", None, false), ("StopFailure", None, false), ("SessionEnd", None, true),
];
/// A run that ends at once, as with "codex exec", would take a hook at its end with it, so Codex waits for that one.
const CODEXS: Heard = &[("PermissionRequest", None, true), ("PostToolUse", None, false), ("UserPromptSubmit", None, false), ("Stop", None, true), ("Interrupt", None, true), ("SessionEnd", None, true)];
fn events(a: Agent) -> Heard { match a { Agent::Claude => CLAUDES, Agent::Codex => CODEXS } }

/// What starts our program. Codex gives it to PowerShell as one line, where a path in quotes alone would only be a text.
/// PowerShell waits for a program with windows, and passes on what it answers, only if its output goes somewhere.
fn command(a: Agent, exe: &str) -> String { match a { Agent::Claude => exe.into(), Agent::Codex => format!("& '{}' {FLAG} {CODEX} | Write-Output", exe.replace('\'', "''")) } }
fn hook(a: Agent, exe: &str, event: &str, waits: bool) -> Value {
    let mut h = json!({ "type": "command", "command": command(a, exe) });
    if a == Agent::Claude { h["args"] = json!([FLAG]) }
    // A run without anyone at the screen, as with "claude -p", waits this long before it goes on without.
    if event == "PermissionRequest" { h["timeout"] = json!(WAIT) }
    // Codex gives these one second otherwise, and allows no more than three.
    if a == Agent::Codex && matches!(event, "Interrupt" | "SessionEnd") { h["timeout"] = json!(3) }
    if !waits { h["async"] = json!(true) }
    h
}
fn ours(hook: &Value) -> bool { hook.get("args").and_then(|a| a.get(0)).and_then(Value::as_str) == Some(FLAG) || hook["command"].as_str().is_some_and(|c| c.contains(&format!("' {FLAG} {CODEX}"))) }

/// Whether our hooks are in these settings and start this program.
pub fn connected(a: Agent, settings: &str, exe: &str) -> bool {
    let (v, exe) = (serde_json::from_str::<Value>(settings).unwrap_or_default(), command(a, exe));
    events(a).iter().all(|(e, ..)| v["hooks"][e].as_array().is_some_and(|g| g.iter().any(|g| g["hooks"].as_array().is_some_and(|h| h.iter().any(|h| ours(h) && h["command"] == exe)))))
}

/// Whether hooks of ours are there at all, even from another place.
pub fn known(settings: &str) -> bool {
    let v: Value = serde_json::from_str(settings).unwrap_or_default();
    v["hooks"].as_object().is_some_and(|h| h.values().filter_map(Value::as_array).flatten().filter_map(|g| g["hooks"].as_array()).flatten().any(ours))
}

/// Puts our hooks into an agent's settings, or takes them out. Everything else stays as it is. None if the settings
/// aren't what we know, so that nothing can get lost. `on` is where our program is.
pub fn connect(a: Agent, settings: &str, on: Option<&str>) -> Option<String> {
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
        for (event, matcher, waits) in events(a) {
            let mut group = json!({ "hooks": [hook(a, exe, event, *waits)] });
            if let Some(m) = matcher { group = json!({ "matcher": m, "hooks": group["hooks"] }) }
            hooks.entry(*event).or_insert_with(|| json!([])).as_array_mut()?.push(group);
        }
    }
    if hooks.is_empty() { all.shift_remove("hooks"); }
    serde_json::to_string_pretty(&v).ok().map(|s| s + "\n")
}

/// What Claude Code runs for its status line. It hands this to Git Bash or, without that, to PowerShell, so it has to mean the
/// same in both. None if the path has something in it that one of them would read as more than a letter.
fn line_command(exe: &str) -> Option<String> { (!exe.contains(['"', '$', '`'])).then(|| format!("powershell -NoProfile -Command \"& '{}' {LINE} | Write-Output\"", exe.replace('\\', "/").replace('\'', "''"))) }
/// Whether a status line is there, and whether it is ours.
pub fn has_line(settings: &str) -> Option<bool> { let v: Value = serde_json::from_str(settings).unwrap_or_default(); v.get("statusLine").filter(|l| !l.is_null()).map(|l| l["command"].as_str().is_some_and(|c| c.contains(LINE))) }
/// Puts our status line into Claude Code's settings, or takes it out. One that the user has stays, and so does everything else.
/// None if that isn't possible.
pub fn set_line(settings: &str, on: Option<&str>) -> Option<String> {
    let ours = has_line(settings);
    if ours == Some(false) { return if on.is_some() { None } else { Some(settings.into()) } }
    if ours.is_none() && on.is_none() { return Some(settings.into()) }
    let mut v: Value = if settings.trim().is_empty() { json!({}) } else { serde_json::from_str(settings).ok()? };
    let all = v.as_object_mut()?;
    match on { Some(exe) => { all.insert("statusLine".into(), json!({ "type": "command", "command": line_command(exe)? })); } None => { all.shift_remove("statusLine"); } }
    let text = serde_json::to_string_pretty(&v).ok()? + "\n";
    if text == settings { Some(settings.into()) } else { Some(text) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_what_a_status_line_gets() {
        let (said, shown) = line(r#"{"model":{"display_name":"Opus"},"rate_limits":{"five_hour":{"used_percentage":23.5,"resets_at":1738425600},"seven_day":{"used_percentage":41.2,"resets_at":1738857600}}}"#);
        assert_eq!(shown, "Opus · session 24% · week 41%");
        assert!(said.is_some_and(|s| s.what == What::Used(Limits { session: Some(Limit { used: 24, until: 1738425600 }), week: Some(Limit { used: 41, until: 1738857600 }) }) && Said::unpack(&s.pack()) == Some(s.clone())));
        // Without a plan, or before the first answer.
        assert!(line(r#"{"model":{"display_name":"Opus"}}"#).0.is_none() && line("rubbish") == (None, String::new()));
    }
    #[test]
    fn finds_what_codex_noted_last() {
        let row = |s: u32, w: &str| format!(r#"{{"type":"event_msg","payload":{{"type":"token_count","rate_limits":{{"primary":{{"used_percent":{s}.4,"window_minutes":300,"resets_at":900}},"secondary":{w}}}}}}}"#);
        let end = [r#"used_percent":9}"#.to_string(), row(5, "null"), row(12, r#"{"used_percent":30,"window_minutes":10080,"resets_in_seconds":50}"#), r#"{"payload":{"text":"\"rate_limits\""}}"#.into(), "{ half".into()].join("\n");
        assert_eq!(noted(&end, 100), Some(Limits { session: Some(Limit { used: 12, until: 900 }), week: Some(Limit { used: 30, until: 150 }) }));
        assert_eq!(noted("", 0), None);
        let l = noted(&end, 100).unwrap();
        assert!(l.at(200).week.is_none() && l.at(200).session.is_some() && !l.at(900).any());
        assert_eq!(transcript(r#"{"transcript_path":"C:\\a.jsonl"}"#).as_deref(), Some(r"C:\a.jsonl"));
    }
    #[test]
    fn a_status_line_of_the_user_stays() {
        let mine = r#"{ "statusLine": { "type": "command", "command": "mine.sh" } }"#;
        assert_eq!((has_line(mine), set_line(mine, Some("a.exe")), set_line(mine, None).as_deref()), (Some(false), None, Some(mine)));
        let before = "{\n  \"model\": \"opus\"\n}\n";
        let with = set_line(before, Some(r"C:\Program Files\it's\a.exe")).unwrap();
        assert!(has_line(&with) == Some(true) && with.contains("& 'C:/Program Files/it''s/a.exe' --agent-line | Write-Output"));
        assert_eq!(set_line(&with, Some(r"C:\Program Files\it's\a.exe")).as_deref(), Some(&with[..]));
        assert_eq!(set_line(&with, None).as_deref(), Some(before));
        assert!(set_line("{ broken", Some("a.exe")).is_none() && set_line("", Some("a$b.exe")).is_none());
    }
    #[test]
    fn remembers_what_it_was_noticed_for() {
        let mut a = Agents::default();
        a.hear(1, said("s", What::Began), 0);
        a.hear(2, Said { what: What::Ask(asked("Bash", json!({ "command": "ls" }))), ..said("s", What::Began) }, 10);
        a.hear(3, said("s", What::Needs), 11);
        a.hear(4, said("s", What::Done), LONG + 20);
        a.hear(5, said("s", What::Done), LONG + 30);
        assert_eq!(a.alerts().iter().map(|x| (x.waited, x.what.as_str(), x.at)).collect::<Vec<_>>(), [(false, "", LONG + 20), (true, "Run a command?", 10)]);
        assert_eq!(a.busy(), 0);
        a.hear(6, said("", What::Used(Limits { session: Some(Limit { used: 5, until: 100 }), week: None })), 0);
        assert!(a.sessions().len() == 1 && a.limits(Agent::Claude, 99_000).any() && !a.limits(Agent::Claude, 100_000).any());
        a.only(|_| false);
        assert!(a.alerts().is_empty() && !a.limits(Agent::Claude, 0).any());
    }
    fn asked(tool: &str, input: Value) -> Ask {
        match read(Agent::Claude, &json!({ "session_id": "s", "cwd": r"C:\work\garden", "hook_event_name": "PermissionRequest", "tool_name": tool, "tool_input": input }).to_string()).unwrap().what { What::Ask(a) => a, _ => panic!() }
    }
    fn said(session: &str, what: What) -> Said { Said { agent: Agent::Claude, session: session.into(), project: "garden".into(), window: 0, sure: false, what } }

    #[test]
    fn reads_what_hooks_say() {
        let s = read(Agent::Claude, r#"{"session_id":"a","cwd":"/home/me/garden/","hook_event_name":"Stop","last_assistant_message":"x"}"#).unwrap();
        assert!(s.project == "garden" && s.what == What::Done);
        for bad in ["", "[]", "{}", r#"{"session_id":"a","hook_event_name":"PreToolUse"}"#, r#"{"hook_event_name":"Stop"}"#] { assert!(read(Agent::Claude, bad).is_none(), "{bad}") }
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
    fn keeps_the_window_it_is_sure_of() {
        let mut a = Agents::default();
        let mut hear = |window, sure, what| { a.hear(1, Said { window, sure, ..said("x", what) }, 0); (a.window_of("x"), a.sessions()[0].window) };
        assert_eq!(hear(5, false, What::Began), (5, 5), "better than none");
        assert_eq!(hear(7, true, What::Began), (7, 7));
        assert_eq!(hear(5, false, What::Ask(asked("Bash", json!({ "command": "ls" })))), (7, 7), "only likely");
        assert_eq!(hear(0, false, What::Done), (7, 7));
        assert_eq!(hear(9, true, What::Began), (9, 9), "the user went on with it elsewhere");
        assert_eq!((a.alerts()[0].window, a.window_of("y")), (7, 0));
        // One from an older version of our program doesn't say.
        assert!(Said::unpack(br#"{"session":"x","project":"p","window":3,"what":"Began"}"#).is_some_and(|s| !s.sure && s.window == 3));
        assert_eq!(folder(r#"{"cwd":"C:\\work\\garden"}"#).as_deref(), Some(r"C:\work\garden"));
    }
    #[test]
    fn passes_on_no_contents() {
        let of = |v: Value| String::from_utf8(read(Agent::Claude, &v.to_string()).unwrap().pack()).unwrap();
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
        let on = connect(Agent::Claude, THEIRS, Some(r"C:\a b\app.exe")).unwrap();
        assert!(connected(Agent::Claude, &on, r"C:\a b\app.exe") && !connected(Agent::Claude, &on, "other.exe") && !connected(Agent::Claude, THEIRS, "bell") && !connected(Agent::Claude, "", "x"));
        let v: Value = serde_json::from_str(&on).unwrap();
        assert_eq!(v["hooks"]["Stop"][0]["hooks"][0]["command"], "bell");
        assert_eq!(v["hooks"]["Stop"][1]["hooks"][0], json!({ "type": "command", "command": r"C:\a b\app.exe", "args": [FLAG], "async": true }));
        // The one that decides has to be waited for.
        assert_eq!(v["hooks"]["PermissionRequest"][0]["hooks"][0].get("async"), None);
        assert_eq!(v.as_object().unwrap().keys().collect::<Vec<_>>(), ["model", "hooks", "permissions", "z"]);
        // Twice is the same as once, also from another place.
        let moved = connect(Agent::Claude, &on, Some("other.exe")).unwrap();
        assert_eq!(moved.matches(FLAG).count(), CLAUDES.len());
        let off: Value = serde_json::from_str(&connect(Agent::Claude, &moved, None).unwrap()).unwrap();
        assert_eq!(off, serde_json::from_str::<Value>(THEIRS).unwrap());
    }
    #[test]
    fn leaves_settings_alone_that_it_does_not_understand() {
        for odd in ["{", "[]", r#"{"hooks":[]}"#, r#"{"hooks":{"Stop":{}}}"#, "// note\n{}"] { assert_eq!(connect(Agent::Claude, odd, Some("a.exe")), None, "{odd}") }
        assert_eq!(connect(Agent::Claude, r#"{"a":1}"#, None).as_deref(), Some(r#"{"a":1}"#));
        let new = connect(Agent::Claude, "", Some("a.exe")).unwrap();
        assert!(connected(Agent::Claude, &new, "a.exe") && known(&new) && !known(THEIRS));
        assert_eq!(connect(Agent::Claude, &new, None).unwrap().trim(), "{}");
    }
    #[test]
    fn codex_gets_a_line_for_powershell() {
        let theirs = r#"{"description":"mine","hooks":{"Stop":[{"hooks":[{"type":"command","command":"bell --agent-hook"}]}]}}"#;
        let exe = r"C:\it's a b\app.exe";
        let on = connect(Agent::Codex, theirs, Some(exe)).unwrap();
        assert!(connected(Agent::Codex, &on, exe) && known(&on) && !connected(Agent::Claude, &on, exe) && !known(theirs));
        let v: Value = serde_json::from_str(&on).unwrap();
        assert_eq!(v["hooks"]["PermissionRequest"][0]["hooks"][0], json!({ "type": "command", "command": r"& 'C:\it''s a b\app.exe' --agent-hook codex | Write-Output", "timeout": WAIT }));
        assert_eq!(v["hooks"]["SessionEnd"][0]["hooks"][0]["timeout"], 3);
        assert_eq!(v["hooks"].as_object().unwrap().len(), CODEXS.len());
        assert_eq!(connect(Agent::Codex, &on, Some("other.exe")).unwrap().matches("--agent-hook codex").count(), CODEXS.len());
        assert_eq!(serde_json::from_str::<Value>(&connect(Agent::Codex, &on, None).unwrap()).unwrap(), serde_json::from_str::<Value>(theirs).unwrap());
        assert_eq!((Agent::from_word(Some("codex")), Agent::from_word(None)), (Agent::Codex, Agent::Claude));
    }
    #[test]
    fn says_which_files_a_patch_changes() {
        let of = |p: &str| asked("apply_patch", json!({ "command": p }));
        let a = of("*** Begin Patch\n*** Update File: src/a.rs\n*** Move to: src/b.rs\n@@\n-secret\n+*** no header\n*** Delete File: c.txt\n*** End Patch");
        assert_eq!((a.title.as_str(), a.text.as_str(), a.whole), ("Change files?", "Change src/a.rs\nMove it to src/b.rs\nDelete c.txt\nThe text isn't shown here.", true));
        // What we can't read can't be allowed.
        for odd in ["", "rm -rf /", "*** Begin Patch\n*** Update File: a\n*** Something New: b\n*** End Patch"] { assert!(!of(odd).whole, "{odd}") }
    }
    #[test]
    fn says_what_was_done_last() {
        let did = |tool: &str, v: Value| asked(tool, v).did;
        assert_eq!(did("Bash", json!({ "command": "npm test\nls" })), "Ran npm test");
        assert_eq!(did("Edit", json!({ "file_path": r"C:\work\a.rs" })), "Changed a.rs");
        assert_eq!(did("apply_patch", json!({ "command": "*** Add File: x/new.rs" })), "Changed new.rs");
        assert_eq!(did("WebFetch", json!({ "url": "https://example.com/a?b" })), "Opened example.com");
        assert_eq!(did("mcp__mail__send", json!({})), "Used send");
        assert!(did("Bash", json!({ "command": "x".repeat(900) })).len() <= 80);
        let mut a = Agents::default();
        a.hear(1, said("x", What::Began), 0);
        a.hear(2, Said { agent: Agent::Codex, ..said("y", What::Began) }, 0);
        a.hear(3, said("x", What::Did(asked("Bash", json!({ "command": "ls" })))), 1);
        assert_eq!(a.sessions().iter().map(|s| (s.agent, s.doing.as_str())).collect::<Vec<_>>(), [(Agent::Codex, ""), (Agent::Claude, "Ran ls")]);
        a.only(|a| a == Agent::Claude);
        assert_eq!(a.sessions().len(), 1);
        a.hear(4, said("x", What::Done), 2);
        assert_eq!(a.sessions()[0].doing, "");
    }
}
