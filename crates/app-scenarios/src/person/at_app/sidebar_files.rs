//! Working on files in the sidebar: a row's right-click menu, the field that
//! names an entry, rows dragged onto others, and files dragged in from the OS.

use super::app_state::machine_row;
use super::clicking::settled;
use crate::app::App;
use crate::person::at_app::AppExpecting as _;
use crate::person::at_app::TheirApp as _;
use anyhow::{Result, anyhow};
use serde_json::{Value, json};
use std::path::Path;
use yori_automation::state;
use yori_scenario::{Expect, Person};

/// An app person working on files in the sidebar. A `row` is a machine's
/// name, or the label of a pin, folder or file row ("Folder src on build").
pub trait SidebarFileSteps {
    /// They right-click `row`, and its menu opens.
    fn right_clicks_the_row(&self, row: &str) -> impl Future<Output = Result<()>> + Send;

    /// They right-click `row` and pick `item` from its menu.
    fn picks_from_the_row(&self, row: &str, item: &str) -> impl Future<Output = Result<()>> + Send;

    /// The open menu lists exactly `items`, in order, each dimmed or not.
    fn sees_the_row_menu(&self, items: &[(&str, bool)]) -> Expect<'_>;

    /// They type `name` in the field open in the sidebar, and press Enter. A
    /// file being renamed keeps its extension: only its stem is selected.
    fn names_the_entry(&self, name: &str) -> impl Future<Output = Result<()>> + Send;

    /// The field open in the sidebar is refused, saying `why`, and stays open.
    fn sees_the_name_refused(&self, why: &str) -> Expect<'_>;

    /// They press on `row` and drag it over the row `onto`, still held.
    fn drags_the_row_over(&self, row: &str, onto: &str) -> impl Future<Output = Result<()>> + Send;

    /// They let go of what they drag over the row `onto`.
    fn lets_go_over(&self, onto: &str) -> impl Future<Output = Result<()>> + Send;

    /// The folder `folder` ("" for a home) is marked as where what is dragged
    /// would go; `None`: none is.
    fn sees_the_drop_marked(&self, folder: Option<&str>) -> Expect<'_>;

    /// They drag files from the OS over `row`, still held.
    fn holds_files_over(&self, row: &str) -> impl Future<Output = Result<()>> + Send;

    /// They drop `files` from the OS on `row`, together.
    fn drops_files_on(&self, files: &[&Path], row: &str) -> impl Future<Output = Result<()>> + Send;

    /// They drop `files` from the OS on the window, off the sidebar.
    fn drops_files_in_the_window(&self, files: &[&Path]) -> impl Future<Output = Result<()>> + Send;
}

impl SidebarFileSteps for Person {
    async fn right_clicks_the_row(&self, row: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("right-clicks {row:?} in the sidebar"), opens_row_menu(app, row)).await
    }

    async fn picks_from_the_row(&self, row: &str, item: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("picks {item:?} from the menu of {row:?}"), async {
            opens_row_menu(app, row).await?;
            // Drawn over everything: the last of that label.
            let find = |s: &Value| {
                s["buttons"].as_array()?.iter().rev().find(|b| b["label"] == item).map(|b| b["rect"].clone())
            };
            let s = app.state().await?;
            let rect = find(&s).ok_or_else(|| anyhow!("the menu has no {item:?}: {}", s["sidebar"]["menu"]))?;
            let rect = settled(app, rect, find).await?.ok_or_else(|| anyhow!("{item:?} went before the click"))?;
            app.click(&rect).await
        })
        .await
    }

    fn sees_the_row_menu(&self, items: &[(&str, bool)]) -> Expect<'_> {
        let wanted: Vec<(String, bool)> = items.iter().map(|(label, dimmed)| (label.to_string(), *dimmed)).collect();
        self.app_expect(format!("sees the menu {wanted:?}"), move |s| {
            let items = s["sidebar"]["menu"]["items"].as_array()?;
            let shown = items.iter().map(|i| (i["label"].as_str().unwrap_or_default(), !i["dimmed"].is_null()));
            shown.eq(wanted.iter().map(|(label, dimmed)| (label.as_str(), *dimmed))).then_some(())
        })
    }

    async fn names_the_entry(&self, name: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("names it {name:?}"), async {
            app.until(yori_scenario::CHECK_TIMEOUT, |s| (!s["sidebar"]["field"].is_null()).then_some(()))
                .await
                .map_err(|seen| anyhow!("no field is open in the sidebar\n{seen}"))?;
            app.input(json!([{"type": "text", "text": name}, {"type": "key", "key": "enter"}])).await
        })
        .await
    }

    fn sees_the_name_refused(&self, why: &str) -> Expect<'_> {
        let why = why.to_string();
        self.app_expect(format!("is told {why:?} at the field, still open"), move |s| {
            let field = &s["sidebar"]["field"];
            (field["error"].as_str()?.contains(&why) && field["waiting"] == false).then_some(())
        })
    }

    async fn drags_the_row_over(&self, row: &str, onto: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("drags {row:?} over {onto:?}"), async {
            let ((x0, y0), (x, y)) = (row_point(app, row).await?, row_point(app, onto).await?);
            app.input(json!([
                {"type": "pointer", "action": "down", "x": x0, "y": y0},
                {"type": "pointer", "action": "move", "x": (x0 + x) / 2.0, "y": (y0 + y) / 2.0},
                {"type": "pointer", "action": "move", "x": x, "y": y},
            ]))
            .await
        })
        .await
    }

    async fn lets_go_over(&self, onto: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("lets go over {onto:?}"), async {
            let (x, y) = row_point(app, onto).await?;
            app.input(json!([{"type": "pointer", "action": "up", "x": x, "y": y}])).await
        })
        .await
    }

    fn sees_the_drop_marked(&self, folder: Option<&str>) -> Expect<'_> {
        let folder = json!(folder);
        self.app_expect(format!("sees the folder {folder} marked for the drop"), move |s| {
            (s["sidebar"]["drop"]["folder"] == folder).then_some(())
        })
    }

    async fn holds_files_over(&self, row: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("drags files from the OS over {row:?}"), async {
            let (x, y) = row_point(app, row).await?;
            app.input(json!([{"type": "files", "action": "over", "x": x, "y": y}])).await
        })
        .await
    }

    async fn drops_files_on(&self, files: &[&Path], row: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("drops {} on {row:?} from the OS", names(files)), async {
            let (x, y) = row_point(app, row).await?;
            app.input(json!([{"type": "files", "action": "drop", "x": x, "y": y, "paths": files}])).await
        })
        .await
    }

    async fn drops_files_in_the_window(&self, files: &[&Path]) -> Result<()> {
        let app = self.app()?;
        self.step(format!("drops {} in the window from the OS", names(files)), async {
            let s = app.state().await?;
            let size = |side: &str| s["window"][side].as_f64().ok_or_else(|| anyhow!("the window has no {side}"));
            let (x, y) = (size("width")? * 0.75, size("height")? / 2.0);
            app.input(json!([{"type": "files", "action": "drop", "x": x, "y": y, "paths": files}])).await
        })
        .await
    }
}

/// Right-click `row` and wait for its menu.
async fn opens_row_menu(app: &App, row: &str) -> Result<()> {
    let (x, y) = row_point(app, row).await?;
    app.input(json!([{"type": "pointer", "action": "click", "button": "right", "x": x, "y": y}])).await?;
    app.until(yori_scenario::CHECK_TIMEOUT, |s| (!s["sidebar"]["menu"].is_null()).then_some(()))
        .await
        .map_err(|seen| anyhow!("a right click on {row:?} opened no menu\n{seen}"))
}

/// How far into a row its icon and name are, before any button of its own.
const INTO_ROW: f64 = 24.0;

/// Where they point at the sidebar's row `row`, once it is drawn and still.
async fn row_point(app: &App, row: &str) -> Result<(f64, f64)> {
    let find = |s: &Value| {
        let drawn = machine_row(s, row).or_else(|| state::button(s, row))?;
        (!drawn["rect"].is_null()).then(|| drawn["rect"].clone())
    };
    let rect = app
        .until(yori_scenario::CHECK_TIMEOUT, find)
        .await
        .map_err(|seen| anyhow!("the sidebar draws no {row:?}\n{seen}"))?;
    let rect = settled(app, rect, find).await?.ok_or_else(|| anyhow!("{row:?} went from the sidebar"))?;
    let (_, y) = yori_automation::centre(&rect).ok_or_else(|| anyhow!("{row:?} has no place: {rect}"))?;
    let left = rect["x"].as_f64().ok_or_else(|| anyhow!("{row:?} has no left: {rect}"))?;
    Ok((left + INTO_ROW, y))
}

/// The files' names, for a step's words: their folders are a run's own.
fn names(files: &[&Path]) -> String {
    let names: Vec<_> = files.iter().filter_map(|f| Some(f.file_name()?.to_string_lossy())).collect();
    names.join(", ")
}
