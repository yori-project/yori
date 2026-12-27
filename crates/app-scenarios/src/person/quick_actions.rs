//! Quick actions in the app: the file an editor leaves, and what each
//! surface shows, read from `state`'s `quick_actions` (`items` and
//! `surfaces`).

use crate::person::at_app::AppExpecting as _;
use crate::person::at_app::TheirApp as _;
use anyhow::Result;
use serde_json::{Value, json};
use yori_automation::state;
use yori_scenario::{Expect, Person};

/// An app person and their quick actions.
pub trait QuickActionSteps {
    /// Their `actions.toml` holds `text`, as an editor or a sync tool leaves
    /// it.
    fn leaves_in_the_actions_file(&self, text: &str) -> impl Future<Output = Result<()>> + Send;

    /// What their `actions.toml` holds.
    fn actions_file(&self) -> Result<String>;

    /// Their settings name `editor` as the editor.
    fn names_the_editor(&self, editor: &str) -> impl Future<Output = Result<()>> + Send;

    /// The app has exactly the quick actions with these labels, in order.
    fn sees_quick_actions(&self, labels: &[&str]) -> Expect<'_>;

    /// The list of `surface` (`pane_bar`, `new_tab_menu`, `pin`, `folder` or
    /// `file`) is exactly `placed`, as the file names each.
    fn sees_placed(&self, surface: &'static str, placed: &[&str]) -> Expect<'_>;

    /// The app says something is wrong, beginning with `problem`.
    fn sees_the_problem(&self, problem: &str) -> Expect<'_>;

    /// Buttons with these labels, beside one another in this order, left to
    /// right.
    fn sees_buttons_in_a_row(&self, labels: &[&str]) -> Expect<'_>;

    /// No button's label begins with `label`.
    fn sees_no_button_like(&self, label: &str) -> Expect<'_>;

    /// The open `···` of a row lists exactly `actions`, in order.
    fn sees_more_actions(&self, actions: &[&str]) -> Expect<'_>;

    /// The open `+` menu's rows are exactly these, each its name and what it
    /// says at its end (its key, or why it has none), with `selected` the one
    /// Enter picks.
    fn sees_the_new_tab_menu(&self, rows: &[(&str, &str)], selected: &str) -> Expect<'_>;

    /// A pane whose program ended with `code` shows `line`.
    fn sees_a_command_ended(&self, code: i32, line: &str) -> Expect<'_>;
}

impl QuickActionSteps for Person {
    async fn leaves_in_the_actions_file(&self, text: &str) -> Result<()> {
        let app = self.app()?;
        self.step("leaves actions.toml changed".into(), async { app.writes_actions(text) }).await
    }

    fn actions_file(&self) -> Result<String> {
        self.app()?.actions()
    }

    async fn names_the_editor(&self, editor: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("names {editor:?} as the editor in settings.toml"), async { app.writes_editor(editor) }).await
    }

    fn sees_quick_actions(&self, labels: &[&str]) -> Expect<'_> {
        let wanted: Vec<String> = labels.iter().map(ToString::to_string).collect();
        self.app_expect(format!("sees the quick actions {labels:?}"), move |s| {
            let items = s["quick_actions"]["items"].as_array()?;
            (items.iter().map(|i| i["label"].as_str().unwrap_or_default()).eq(wanted.iter())).then_some(())
        })
    }

    fn sees_placed(&self, surface: &'static str, placed: &[&str]) -> Expect<'_> {
        let wanted = json!(placed);
        self.app_expect(format!("sees {placed:?} on {surface}"), move |s| {
            (s["quick_actions"]["surfaces"][surface] == wanted).then_some(())
        })
    }

    fn sees_the_problem(&self, problem: &str) -> Expect<'_> {
        let wanted = problem.to_string();
        self.app_expect(format!("sees the problem {problem:?}"), move |s| {
            let problems = s["problems"].as_array()?;
            problems.iter().any(|p| p.as_str().is_some_and(|p| p.starts_with(&wanted))).then_some(())
        })
    }

    fn sees_buttons_in_a_row(&self, labels: &[&str]) -> Expect<'_> {
        let wanted: Vec<String> = labels.iter().map(ToString::to_string).collect();
        self.app_expect(format!("sees {labels:?} side by side"), move |s| {
            let rects: Vec<_> =
                wanted.iter().map(|l| state::button(s, l).map(|b| &b["rect"])).collect::<Option<_>>()?;
            let beside = |a: &Value, b: &Value| a["y"] == b["y"] && a["x"].as_f64() < b["x"].as_f64();
            rects.windows(2).all(|pair| beside(pair[0], pair[1])).then_some(())
        })
    }

    fn sees_no_button_like(&self, label: &str) -> Expect<'_> {
        let label = label.to_string();
        self.app_expect(format!("sees no button like {label:?}"), move |s| {
            (!state::labels(s).iter().any(|l| l.starts_with(&label))).then_some(())
        })
    }

    fn sees_more_actions(&self, actions: &[&str]) -> Expect<'_> {
        let wanted: Vec<String> = actions.iter().map(ToString::to_string).collect();
        self.app_expect(format!("sees {actions:?} under ···"), move |s| {
            let items = s["quick_actions"]["more"]["items"].as_array()?;
            items.iter().map(|i| i["name"].as_str().unwrap_or_default()).eq(wanted.iter()).then_some(())
        })
    }

    fn sees_the_new_tab_menu(&self, rows: &[(&str, &str)], selected: &str) -> Expect<'_> {
        let wanted: Vec<Value> = rows
            .iter()
            .map(|(name, says)| json!({"name": name, "says": says, "selected": *name == selected}))
            .collect();
        self.app_expect(format!("sees the new-tab menu's rows {rows:?}, {selected:?} selected"), move |s| {
            (s["new_tab_menu"]["rows"] == json!(wanted)).then_some(())
        })
    }

    fn sees_a_command_ended(&self, code: i32, line: &str) -> Expect<'_> {
        let line = line.to_string();
        self.app_expect(format!("sees {line:?} in a pane whose command ended with {code}"), move |s| {
            let shows = |p: &Value| {
                p["state"] == "exited"
                    && p["exit_code"] == code
                    && p["rows"].as_array().is_some_and(|r| r.iter().any(|r| r.as_str() == Some(line.as_str())))
            };
            s["panes"].as_array()?.iter().any(shows).then_some(())
        })
    }
}
