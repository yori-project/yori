//! An agent's conversation in the app (S-131): the stand-in
//! agent started from the app with an id of the app's making, and resumed
//! by that id from the session history. Starting one through the protocol,
//! and the refusal of a second, are the core's (`Person::is_refused_resuming`).

use crate::person::at_app::AppExpecting as _;
use anyhow::Result;
use serde_json::Value;
use yori_automation::state;
use yori_scenario::FAKE_AGENT as STAND_IN;
use yori_scenario::Person;

/// An app person and an agent's conversation in the app (S-131).
pub trait ConversationSteps {
    /// The focused pane runs the stand-in agent in a folder whose path
    /// ends `folder`, started with `form` (`--session-id` or `--resume`)
    /// and a UUID: that id, and the pane's session (`#…`).
    fn sees_the_agent_conversing(
        &self,
        form: &str,
        folder: &str,
    ) -> impl Future<Output = Result<(String, String)>> + Send;

    /// The history tab shown offers Resume on `offered` entries, each to
    /// run the stand-in agent now (and on none, with `offered` 0).
    fn sees_resume_offered(&self, offered: usize) -> impl Future<Output = Result<()>> + Send;

    /// The sidebar lists a session called `name`: its id (`#…`).
    fn sees_the_session_id(&self, name: &str) -> impl Future<Output = Result<String>> + Send;
}

impl ConversationSteps for Person {
    async fn sees_the_agent_conversing(&self, form: &str, folder: &str) -> Result<(String, String)> {
        let (form, folder) = (form.to_string(), folder.to_string());
        let what = format!("sees the stand-in agent in …{folder}, started with {form} and an id");
        self.app_expect(what, move |s| focused_agent(s, &form, &folder)).await
    }

    async fn sees_resume_offered(&self, offered: usize) -> Result<()> {
        let what = format!("sees Resume offered on {offered} entries of the history");
        self.app_expect(what, move |s| (s["history"].is_object() && resumable(s) == offered).then_some(())).await
    }

    async fn sees_the_session_id(&self, name: &str) -> Result<String> {
        let name = name.to_string();
        self.app_expect(format!("sees a session called {name}"), move |s| {
            let sessions = s["sidebar"]["sessions"].as_array()?;
            sessions.iter().find(|x| x["name"] == name.as_str()).and_then(|x| x["id"].as_str()).map(String::from)
        })
        .await
    }
}

/// The focused pane's conversation id and session, while it runs the
/// stand-in agent in a folder ending `folder`, started with `form`.
fn focused_agent(s: &Value, form: &str, folder: &str) -> Option<(String, String)> {
    let panes = s["panes"].as_array()?;
    let pane = panes.iter().find(|p| p["focused"] == true && p["program"] == STAND_IN)?;
    let rows = state::screen_rows(pane);
    rows.iter().find(|r| r.starts_with("fake agent ready in ") && r.trim_end().ends_with(folder))?;
    let said = format!("fake agent conversation: {form} ");
    let id = rows.iter().find_map(|r| r.strip_prefix(&said)).map(str::trim)?;
    is_uuid(id).then(|| (id.to_string(), pane["session"].as_str().unwrap_or_default().to_string()))
}

/// How many of the history tab's entries offer Resume that runs now.
fn resumable(s: &Value) -> usize {
    let entries = s["history"]["entries"].as_array().cloned().unwrap_or_default();
    entries.iter().filter(|e| e["resume"]["program"] == STAND_IN && e["resume"]["can_run"] == true).count()
}

/// A random UUID (version 4) in its usual form.
fn is_uuid(id: &str) -> bool {
    let groups: Vec<&str> = id.split('-').collect();
    let lengths = groups.iter().map(|g| g.len()).collect::<Vec<_>>() == [8, 4, 4, 4, 12];
    let hex = groups.iter().all(|g| g.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
    lengths && hex && groups[2].starts_with('4') && groups[3].starts_with(['8', '9', 'a', 'b'])
}
