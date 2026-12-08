//! The app's notifications: those shown and withdrawn, one for a terminal, and
//! clicking it.

use super::app_state::terminal_id;
use crate::person::at_app::TheirApp as _;
use crate::person::at_app::expectations::AppExpecting as _;
use anyhow::{Result, bail};
use serde_json::{Value, json};
use yori_scenario::Expect;
use yori_scenario::Person;
use yori_scenario::Terminal;

// Notifications: `notifications` in `state`
// (`setting`, `shown`, `withdrawn`, `clicked`, `last`, and `showing[]`,
// each `machine`, `terminal`, `kind`, `title`, `body`). A harness build
// counts them there and shows none.
/// An app person and the app's notifications.
pub trait NotificationSteps {
    /// The app has shown `shown` notifications since it opened, and
    /// withdrawn `withdrawn` of them (`notifications.shown`, `.withdrawn`).
    fn sees_notifications_counted(&self, shown: u64, withdrawn: u64) -> Expect<'_>;

    /// A notification of `t`'s agent shows, of `kind` (`"needs_you"` or
    /// `"finished"`), titled `title`, its body saying `body` among its lines.
    fn sees_notification_of(&self, t: &Terminal, kind: &str, title: &str, body: &str) -> Expect<'_>;

    /// No notification of `t`'s agent shows (`notifications.showing`).
    fn sees_no_notification_of(&self, t: &Terminal) -> Expect<'_>;

    /// They click the notification of `t`'s agent, as the OS says when
    /// they do (an `input` event of type `notification`).
    fn clicks_the_notification_of(&self, t: &Terminal) -> impl Future<Output = Result<()>> + Send;
}

impl NotificationSteps for Person {
    fn sees_notifications_counted(&self, shown: u64, withdrawn: u64) -> Expect<'_> {
        self.drawn_expect(
            format!("has had {shown} notifications shown and {withdrawn} withdrawn"),
            "notifications",
            move |s| {
                let n = &s["notifications"];
                (n["shown"] == shown && n["withdrawn"] == withdrawn).then_some(())
            },
        )
    }

    fn sees_notification_of(&self, t: &Terminal, kind: &str, title: &str, body: &str) -> Expect<'_> {
        let (t2, kind, title, body) = (t.clone(), kind.to_string(), title.to_string(), body.to_string());
        self.drawn_expect(format!("sees a notification of {t}'s agent, {kind}: {title:?}"), "notifications", move |s| {
            let note = notification_of(s, &t2)?;
            let said = note["body"].as_str().is_some_and(|b| b.lines().any(|l| l == body));
            (note["kind"] == kind.as_str() && note["title"] == title.as_str() && said).then_some(())
        })
    }

    fn sees_no_notification_of(&self, t: &Terminal) -> Expect<'_> {
        let t2 = t.clone();
        self.drawn_expect(format!("sees no notification of {t}'s agent"), "notifications", move |s| {
            let id = terminal_id(s, &t2)?;
            let showing = s["notifications"]["showing"].as_array()?;
            (!showing.iter().any(|n| n["terminal"] == id.as_str())).then_some(())
        })
    }

    async fn clicks_the_notification_of(&self, t: &Terminal) -> Result<()> {
        let app = self.app()?;
        self.step(format!("clicks the notification of {t}'s agent"), async {
            let s = app.state().await?;
            let Some(note) = notification_of(&s, t) else { bail!("no notification of {t}'s agent shows\n{s}") };
            let event = json!({"type": "notification", "action": "click", "id": note["id"]});
            app.input(json!([event])).await
        })
        .await
    }
}

/// The notification of `t`'s agent the app shows now, if one is.
fn notification_of<'a>(s: &'a Value, t: &Terminal) -> Option<&'a Value> {
    let id = terminal_id(s, t)?;
    s["notifications"]["showing"].as_array()?.iter().find(|n| n["terminal"] == id.as_str())
}
