//! The automation socket's `files` input event (files dragged from the OS
//! over the window), and what `state` says of the sidebar's own editing: the
//! field open among its rows, and the folder a drag would go into.

use super::App;
use super::sidebar_drop::DropHighlight;
use super::view_keys::{Field, FieldFor};
use serde_json::{Value, json};
use std::path::PathBuf;

impl App {
    /// `{"type": "files", "action": "over", "x", "y"}`, `"leave"`, or
    /// `{"action": "drop", "x", "y", "paths": […]}`: as the OS says a drag
    /// from another program, its position before anything else.
    pub(super) fn automation_files(&mut self, event: &Value) -> Result<(), String> {
        let action = event["action"].as_str();
        if action == Some("leave") {
            self.os_files_left();
            return Ok(());
        }
        let at = |key: &str| event[key].as_f64().ok_or("a files event needs `x` and `y`");
        self.pointer_move(at("x")? as f32, at("y")? as f32);
        self.os_files_over();
        match action {
            Some("over") => {}
            Some("drop") => {
                let paths = event["paths"].as_array().ok_or("a drop needs `paths`")?;
                for path in paths {
                    self.os_file_dropped(PathBuf::from(path.as_str().ok_or("each of `paths` is a path")?));
                }
            }
            _ => return Err("a files event's `action` is `over`, `leave` or `drop`".into()),
        }
        self.rebuild();
        Ok(())
    }

    /// The field open among the sidebar's rows (a new entry's name, or an
    /// entry's new one), or null: its text, why it was refused, and whether
    /// it waits for its answer.
    pub(super) fn sidebar_field_json(&self) -> Value {
        let Some(field) = &self.ui().field else { return Value::Null };
        let Field { what, text, error, asked, .. } = field;
        let (kind, path) = match what {
            FieldFor::NewEntry { parent, folder: true, .. } => ("new_folder", parent),
            FieldFor::NewEntry { parent, .. } => ("new_file", parent),
            FieldFor::RenameEntry { at, .. } => ("rename", &at.path),
            FieldFor::Find(_) | FieldFor::Rename(..) => return Value::Null,
        };
        let error = error.as_ref().map(|why| self.workspace.languages.show(why).text().to_string());
        json!({"for": kind, "path": path, "text": text.as_str(), "error": error, "waiting": asked.is_some()})
    }

    /// The folder marked as where what is dragged would go, or null.
    pub(super) fn sidebar_drop_json(&self) -> Value {
        let ui = self.ui();
        let Some(onto) = ui.entry_drop.as_ref().or(ui.os_drop.as_ref()) else { return Value::Null };
        let row = match onto.highlight {
            DropHighlight::Machine(_) => "machine",
            DropHighlight::Pin(..) => "pin",
            DropHighlight::Entry(_) => "folder",
            DropHighlight::FolderNav { .. } => "nav",
        };
        json!({"machine": onto.machine.as_str(), "folder": onto.folder, "row": row})
    }
}
