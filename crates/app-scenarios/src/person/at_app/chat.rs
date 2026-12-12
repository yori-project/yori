//! A session's chat in the app: opening its panel, what
//! it shows, its unread count and its notifications, its chat button and
//! where this home stands, as `state`'s `chat`, `panes` and
//! `notifications` say them (docs/client.md, "Chat in the app").

use crate::person::at_app::TheirApp as _;
use crate::person::at_app::expectations::AppExpecting as _;
use crate::person::at_app::terminal_steps::InTheAppsPanes as _;
use anyhow::{Result, bail};
use serde_json::Value;
use yori_scenario::Expect;
use yori_scenario::Person;
use yori_scenario::Terminal;

/// An app person and a session's chat in the app.
pub trait AppChatSteps {
    /// They open `t`'s session's chat panel: its pane focused, then
    /// `chat.toggle` (⌘⇧C).
    fn opens_the_chat_in_the_app(&self, t: &Terminal) -> impl Future<Output = Result<()>> + Send;

    /// The chat panel shown is `t`'s session's, and shows `text` (a
    /// message's words, or a line's).
    fn sees_in_the_chat_panel(&self, t: &Terminal, text: &str) -> Expect<'_>;

    /// The app counts `unread` messages of `t`'s session's chat unread,
    /// as its machine told it to a home in the chat: the count on its row
    /// and on its panes' chat buttons.
    fn sees_the_chat_unread(&self, t: &Terminal, unread: u64) -> Expect<'_>;

    /// A notification of `t`'s session's chat shows, its title starting
    /// `who` ("kai in pair").
    fn sees_a_chat_notification(&self, t: &Terminal, who: &str) -> Expect<'_>;

    /// No notification of a chat shows.
    fn sees_no_chat_notification(&self) -> Expect<'_>;

    /// A pane of `t`'s session in the tab shown has the chat button.
    fn sees_the_chat_button(&self, t: &Terminal) -> Expect<'_>;

    /// The app watches `t`'s session's chat, and its status says this
    /// home stands `standing` there (`unopened`, `waiting`, `inside`, ...).
    fn sees_the_chat_standing(&self, t: &Terminal, standing: &str) -> Expect<'_>;

    /// The chat panel shown is `t`'s session's, its banner says `banner`
    /// and its empty composer `hint`.
    fn sees_the_chat_banner(&self, t: &Terminal, banner: &str, hint: &str) -> Expect<'_>;
}

impl AppChatSteps for Person {
    async fn opens_the_chat_in_the_app(&self, t: &Terminal) -> Result<()> {
        let app = self.app()?;
        self.step(format!("opens {}'s chat in the app", t.session()), async {
            self.focuses(app, t).await?;
            app.run("chat.toggle", &[]).await?;
            let s = app.state().await?;
            if s["chat"]["shown"].is_null() {
                bail!("no chat panel shows\n{}", s["chat"]);
            }
            Ok(())
        })
        .await
    }

    fn sees_in_the_chat_panel(&self, t: &Terminal, text: &str) -> Expect<'_> {
        let (session, text) = (t.session().to_string(), text.to_string());
        self.drawn_expect(format!("sees {text:?} in {session}'s chat panel"), "chat", move |s| {
            let shown = &s["chat"]["shown"];
            (shown["session_name"] == session.as_str() && said(shown).iter().any(|l| l.contains(&text))).then_some(())
        })
    }

    fn sees_the_chat_unread(&self, t: &Terminal, unread: u64) -> Expect<'_> {
        let session = t.session().to_string();
        self.drawn_expect(format!("sees {unread} unread in {session}'s chat"), "chat", move |s| {
            let chats = s["chat"]["chats"].as_array()?;
            let told = |c: &&Value| c["session_name"] == session.as_str() && c["standing"] == "inside";
            chats.iter().any(|c| told(&c) && c["unread"] == unread).then_some(())
        })
    }

    fn sees_a_chat_notification(&self, t: &Terminal, who: &str) -> Expect<'_> {
        let title = format!("{who} in {}", t.session());
        self.drawn_expect(format!("sees a notification titled {title:?}"), "notifications", move |s| {
            let showing = s["notifications"]["showing"].as_array()?;
            showing.iter().any(|n| n["kind"] == "chat" && n["title"] == title.as_str()).then_some(())
        })
    }

    fn sees_no_chat_notification(&self) -> Expect<'_> {
        self.drawn_expect("sees no chat notification".into(), "notifications", move |s| {
            let showing = s["notifications"]["showing"].as_array()?;
            (!showing.iter().any(|n| n["kind"] == "chat")).then_some(())
        })
    }

    fn sees_the_chat_button(&self, t: &Terminal) -> Expect<'_> {
        let session = t.session().to_string();
        self.drawn_expect(format!("sees the chat button on {session}'s pane"), "chat", move |s| {
            let panes = s["panes"].as_array()?;
            let of_session = |id: &Value| panes.iter().any(|p| p["id"] == *id && p["session_name"] == session.as_str());
            s["chat"]["buttons"].as_array()?.iter().any(|b| of_session(&b["pane"])).then_some(())
        })
    }

    fn sees_the_chat_standing(&self, t: &Terminal, standing: &str) -> Expect<'_> {
        let (session, standing) = (t.session().to_string(), standing.to_string());
        self.drawn_expect(format!("sees {session}'s chat stand {standing}"), "chat", move |s| {
            let chats = s["chat"]["chats"].as_array()?;
            chats
                .iter()
                .any(|c| c["session_name"] == session.as_str() && c["standing"] == standing.as_str())
                .then_some(())
        })
    }

    fn sees_the_chat_banner(&self, t: &Terminal, banner: &str, hint: &str) -> Expect<'_> {
        let (session, banner, hint) = (t.session().to_string(), banner.to_string(), hint.to_string());
        self.drawn_expect(format!("sees {banner:?} over {session}'s composer"), "chat", move |s| {
            let shown = &s["chat"]["shown"];
            let says = shown["banner"] == banner.as_str() && shown["hint"] == hint.as_str();
            (shown["session_name"] == session.as_str() && says).then_some(())
        })
    }
}

/// The words of every row a chat panel shows: a group's bubbles one each.
fn said(shown: &Value) -> Vec<String> {
    let rows = shown["rows"].as_array().cloned().unwrap_or_default();
    let mut out = Vec::new();
    for row in rows {
        match row["bubbles"].as_array() {
            Some(bubbles) => out.extend(bubbles.iter().filter_map(|b| b["text"].as_str().map(str::to_string))),
            None => out.extend(row["line"].as_str().map(str::to_string)),
        }
    }
    out
}
