//! The files an app keeps and reads, as a person or their tools change
//! them, and what an app is started with beside every other's.

use super::App;
use anyhow::{Context as _, Result, bail};
use serde_json::Value;
use std::os::unix::fs::PermissionsExt as _;

/// What every app's `settings.toml` starts with: the stand-in editor,
/// never a real one.
pub(super) const FIRST_SETTINGS: &str = "editor = \"yori-fake-editor\"\n";

impl App {
    /// Start it with `name` set to `value` in its environment, from its
    /// next start on.
    pub fn is_started_with(&self, name: &'static str, value: &str) -> Result<()> {
        if self.is_open() {
            bail!("{}'s app is open already", self.person);
        }
        self.environment.lock().unwrap().insert(name, value.to_string());
        Ok(())
    }

    pub(crate) fn layout_text(&self, name: &str) -> Result<String> {
        std::fs::read_to_string(self.layout_folder(name)?.join("layout.json")).context("reading the layout")
    }

    fn layout_folder(&self, name: &str) -> Result<std::path::PathBuf> {
        if std::path::Path::new(name).file_name() != Some(name.as_ref()) {
            bail!("expected a layout folder name");
        }
        Ok(self.dir.join("config/layouts").join(name))
    }

    /// Save a layout in this app person's config folder.
    pub fn write_layout(&self, name: &str, text: &str) -> Result<()> {
        let folder = self.layout_folder(name)?;
        std::fs::create_dir_all(&folder)?;
        std::fs::write(folder.join("layout.json"), text).context("saving the layout")
    }

    /// Write `settings.toml` afresh, with `more` after what it starts with.
    pub fn writes_settings(&self, more: &str) -> Result<()> {
        let file = self.dir.join("config/settings.toml");
        // A link there is replaced, not written through.
        let _ = std::fs::remove_file(&file);
        std::fs::write(&file, format!("{FIRST_SETTINGS}{more}")).context("writing the app's settings")
    }

    /// Name `editor` as the editor in `settings.toml`, in the stand-in's place.
    pub fn writes_editor(&self, editor: &str) -> Result<()> {
        let file = self.dir.join("config/settings.toml");
        let text = std::fs::read_to_string(&file).context("reading the app's settings")?;
        let others = text.lines().filter(|l| !l.starts_with("editor =")).map(|l| format!("{l}\n")).collect::<String>();
        std::fs::write(&file, format!("editor = {editor:?}\n{others}")).context("writing the app's settings")
    }

    /// Take `settings.toml` away.
    pub fn removes_settings(&self) -> Result<()> {
        std::fs::remove_file(self.dir.join("config/settings.toml")).context("removing the app's settings")
    }

    /// Let nothing be saved in the settings' folder, or `can` again.
    pub fn settings_can_be_saved(&self, can: bool) -> Result<()> {
        let mode = if can { 0o700 } else { 0o500 };
        std::fs::set_permissions(self.dir.join("config"), std::fs::Permissions::from_mode(mode))
            .context("the settings' folder")
    }

    /// Make `settings.toml` a link to a file that isn't there.
    pub fn links_settings_to_nothing(&self) -> Result<()> {
        let file = self.dir.join("config/settings.toml");
        self.removes_settings()?;
        std::os::unix::fs::symlink(self.dir.join("not-mounted/settings.toml"), &file).context("linking the settings")
    }

    /// Let `layout.json` not be written, or `can` be again: a folder is in
    /// the place of the file its new text goes to first.
    pub fn layout_copy_can_be_written(&self, can: bool) -> Result<()> {
        let new = self.dir.join("app/layout.json.new");
        let done = if can { std::fs::remove_dir(&new) } else { std::fs::create_dir(&new) };
        done.with_context(|| format!("the folder {}", new.display()))
    }

    /// Write `snippets.toml` in place, as an editor does.
    pub fn writes_snippets(&self, text: &str) -> Result<()> {
        std::fs::write(self.dir.join("config/snippets.toml"), text).context("writing the app's snippets")
    }

    /// What its `snippets.toml` holds.
    pub fn snippets(&self) -> Result<String> {
        std::fs::read_to_string(self.dir.join("config/snippets.toml")).context("reading the app's snippets")
    }

    /// Write `actions.toml` in place, as an editor does.
    pub fn writes_actions(&self, text: &str) -> Result<()> {
        std::fs::write(self.dir.join("config/actions.toml"), text).context("writing the app's quick actions")
    }

    /// What its `actions.toml` holds.
    pub fn actions(&self) -> Result<String> {
        std::fs::read_to_string(self.dir.join("config/actions.toml")).context("reading the app's quick actions")
    }

    /// Where its file for the language `tag` is.
    pub fn language_file(&self, tag: &str) -> std::path::PathBuf {
        self.dir.join("config/languages").join(format!("{tag}.toml"))
    }

    /// Who may read and write its `snippets.toml`.
    pub fn snippets_mode(&self) -> Result<u32> {
        let file = std::fs::metadata(self.dir.join("config/snippets.toml")).context("the app's snippets")?;
        Ok(file.permissions().mode() & 0o777)
    }

    /// What its `usage.json` holds.
    pub fn usage(&self) -> Result<Value> {
        let text = std::fs::read(self.dir.join("app/usage.json")).context("reading usage.json")?;
        serde_json::from_slice(&text).context("usage.json")
    }

    /// The names of `usage.json` and of anything written for it.
    pub fn usage_files(&self) -> Result<Vec<String>> {
        let entries = std::fs::read_dir(self.dir.join("app")).context("the app's own folder")?;
        let names = entries.filter_map(|entry| Some(entry.ok()?.file_name().to_string_lossy().into_owned()));
        Ok(names.filter(|name| name.contains("usage")).collect())
    }
}

impl App {
    /// A downloaded layout whose picture may contain arbitrary bytes.
    pub fn writes_layout_picture(&self, picture: &[u8]) -> Result<()> {
        let folder = self.dir.join("config/layouts/hills");
        std::fs::create_dir_all(&folder)?;
        std::fs::write(folder.join("sky.png"), picture)?;
        Ok(())
    }

    /// Give both sides of an image comparison identical font files.
    pub fn writes_layout_fonts(&self, layout: &str) -> Result<()> {
        let folder = self.dir.join("config/layouts").join(layout);
        std::fs::create_dir_all(&folder)?;
        for (name, bytes) in [
            ("regular", include_bytes!("../../../app/fonts/JetBrainsMono-Regular.ttf").as_slice()),
            ("bold", include_bytes!("../../../app/fonts/JetBrainsMono-Bold.ttf").as_slice()),
            ("italic", include_bytes!("../../../app/fonts/JetBrainsMono-Italic.ttf").as_slice()),
            ("both", include_bytes!("../../../app/fonts/JetBrainsMono-BoldItalic.ttf").as_slice()),
        ] {
            std::fs::write(folder.join(format!("{name}.ttf")), bytes)?;
        }
        Ok(())
    }
}
