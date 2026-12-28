//! What a notification offers besides being read: its app's own buttons, and a box for an answer.
//! Only what can be handed over is offered. A button that does nothing would be worse than none.

/// A box in a notification, as its app wrote it down.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Input { pub id: String, /** Otherwise it is a list to choose from. */ pub text: bool, pub hint: String, pub value: String }
/// A button in a notification, as its app wrote it down.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Action { pub name: String, /** What it says when it has only a picture. */ pub tip: String, pub arguments: String, pub kind: String, /** The box it belongs to. */ pub input: String, /** Only in the menu that Windows shows for the notification. */ pub menu: bool }

/// Where a press goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way { /** To the app itself, which then does it. */ App, /** An address that Windows opens. */ Address }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button { pub name: String, pub arguments: String, pub way: Way }
/// The box for an answer, and the button that sends it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply { pub id: String, pub hint: String, pub send: Button }

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Offer {
    pub reply: Option<Reply>,
    pub buttons: Vec<Button>,
    /// What choosing the notification itself does, such as opening that conversation.
    pub open: Option<Button>,
    /// All boxes and what is in them. Windows sends them along with every button.
    pub given: Vec<(String, String)>,
}
impl Offer {
    /// What to send along with a button, with the answer in its box.
    pub fn given(&self, answer: &str) -> Vec<(String, String)> {
        self.given.iter().map(|(k, v)| (k.clone(), if self.reply.as_ref().is_some_and(|r| r.id == *k) { answer.into() } else { v.clone() })).collect()
    }
}

/// Windows allows five.
const MOST: usize = 5;
/// Longer names don't fit on a button anyway.
const LONG: usize = 40;

/// An address that something else than a file answers to.
fn address(s: &str) -> bool {
    let Some((kind, _)) = s.split_once(':') else { return false };
    // One letter is a drive.
    kind.len() > 1 && kind.starts_with(|c: char| c.is_ascii_alphabetic()) && kind.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) && !["file", "shell", "javascript"].contains(&kind.to_ascii_lowercase().as_str())
}
fn button(name: &str, arguments: &str, kind: &str, app: bool) -> Option<Button> {
    let way = match kind.to_ascii_lowercase().as_str() {
        "" | "foreground" | "background" if app => Way::App,
        "protocol" if address(arguments) => Way::Address,
        // Snoozing and dismissing are up to Windows, which has no way to ask it for them.
        _ => return None,
    };
    Some(Button { name: name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LONG).collect(), arguments: arguments.into(), way })
}

/// `app` is whether the app can be told about a press. `launch` and `kind` are what the notification says about itself.
pub fn offer(launch: &str, kind: &str, inputs: &[Input], actions: &[Action], app: bool) -> Offer {
    let mut all: Vec<(&Action, Button)> = actions.iter().filter(|a| !a.menu).filter_map(|a| Some((a, button(if a.name.trim().is_empty() { &a.tip } else { &a.name }, &a.arguments, &a.kind, app)?))).filter(|b| !b.1.name.is_empty()).collect();
    let reply = inputs.iter().find(|i| i.text).and_then(|i| {
        let to_app = |b: &(&Action, Button)| b.1.way == Way::App;
        // Without a button that says it belongs to the box, only a single one is certain. An answer must not end as "Mark as read".
        let at = all.iter().position(|b| to_app(b) && b.0.input == i.id).or_else(|| (all.iter().filter(|b| to_app(b)).count() == 1).then(|| all.iter().position(to_app)).flatten())?;
        Some(Reply { id: i.id.clone(), hint: if i.hint.trim().is_empty() { "Reply".into() } else { i.hint.trim().chars().take(LONG).collect() }, send: all.remove(at).1 })
    });
    Offer { reply, buttons: all.into_iter().map(|b| b.1).take(MOST).collect(), open: button("Open", launch, kind, app).filter(|b| b.way == Way::Address || !launch.is_empty()), given: inputs.iter().map(|i| (i.id.clone(), i.value.clone())).collect() }
}

/// What the user wants to see when a notification comes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pop { /** A card at the top, unless Windows is asked not to disturb. */ #[default] Calm, /** The card always. */ Always, /** Only the icon on the bar. */ Never }
impl Pop { pub fn shows(self, disturb: bool) -> bool { match self { Self::Calm => disturb, Self::Always => true, Self::Never => false } } }

#[cfg(test)]
mod tests {
    use super::*;
    fn action(name: &str, arguments: &str, kind: &str, input: &str) -> Action { Action { name: name.into(), arguments: arguments.into(), kind: kind.into(), input: input.into(), ..Default::default() } }
    fn field(id: &str, text: bool) -> Input { Input { id: id.into(), text, hint: "Write a message".into(), value: if text { "" } else { "15" }.into() } }
    fn names(o: &Offer) -> Vec<&str> { o.buttons.iter().map(|b| b.name.as_str()).collect() }

    #[test]
    fn a_chat_gets_its_box_and_its_buttons() {
        let o = offer("chat=1", "", &[field("text", true)], &[action("Send", "reply", "background", "text"), action("Mark as read", "read", "background", ""), action("Mute", "mute", "", "")], true);
        let r = o.reply.as_ref().unwrap();
        assert_eq!((r.id.as_str(), r.hint.as_str(), r.send.arguments.as_str()), ("text", "Write a message", "reply"));
        assert_eq!(names(&o), ["Mark as read", "Mute"]);
        assert_eq!(o.open.as_ref().unwrap().arguments, "chat=1");
        assert_eq!(o.given("On my way"), [("text".to_string(), "On my way".to_string())]);
    }
    #[test]
    fn an_answer_never_goes_to_the_wrong_button() {
        let two = [action("Mark as read", "read", "", ""), action("Send", "reply", "", "")];
        let o = offer("", "", &[field("text", true)], &two, true);
        assert!(o.reply.is_none() && names(&o) == ["Mark as read", "Send"]);
        assert_eq!(offer("", "", &[field("text", true)], &two[1..], true).reply.unwrap().send.arguments, "reply");
    }
    #[test]
    fn only_what_can_be_delivered_is_offered() {
        let all = [action("Snooze", "snooze", "system", "time"), action("Reply", "reply", "background", "text"), action("Join", "https://example.com/call", "protocol", ""), action("Open file", "file:///C:/a.exe", "protocol", ""), action("Drive", r"C:\a.exe", "protocol", ""), action("", "x", "", "")];
        // An app that doesn't listen gets nothing, but addresses still open.
        let o = offer("chat=1", "", &[field("text", true)], &all, false);
        assert!(o.reply.is_none() && o.open.is_none() && names(&o) == ["Join"]);
        assert_eq!(names(&offer("", "", &[], &all, true)), ["Reply", "Join"]);
        assert_eq!(offer("mail:1", "protocol", &[], &[], false).open.unwrap().way, Way::Address);
    }
    #[test]
    fn hidden_and_nameless_ones_stay_away() {
        let menu = Action { menu: true, ..action("Settings", "s", "", "") };
        let picture = Action { tip: "Like".into(), ..action(" ", "like", "", "") };
        assert_eq!(names(&offer("", "", &[], &[menu, picture], true)), ["Like"]);
        assert_eq!(offer("", "", &[], &vec![action("A", "a", "", ""); 9], true).buttons.len(), MOST);
    }
    #[test]
    fn lists_keep_their_choice() {
        let o = offer("", "", &[field("time", false), field("text", true)], &[action("Later", "later", "", "time"), action("Send", "send", "", "text")], true);
        assert_eq!(o.given("Yes"), [("time".to_string(), "15".to_string()), ("text".to_string(), "Yes".to_string())]);
    }
    #[test]
    fn pops_up_as_asked() {
        assert_eq!([Pop::Calm, Pop::Always, Pop::Never].map(|p| (p.shows(true), p.shows(false))), [(true, false), (true, true), (false, false)]);
    }
}
