//! Viewer tabs: a file of a machine opened in a tab of its own, read
//! off the window's thread, laid out and read again when it changes.

use super::super::super::highlight::Span;
use super::super::super::layout::{PaneId, Rect};
use super::super::super::machines::MachineId;
use super::super::super::viewer::{MAX_VIEWERS, Shown, Viewer};
use super::super::Workspace;
use super::super::effect::Effect;
use super::super::prompt::{Asked, Prompt, ViewerAsked};
use super::super::tabs::MAX_TABS;
use super::{Read, WriteError, WrittenFile};
use crate::language::Said;
use std::collections::HashMap;
use std::path::PathBuf;

/// Give `viewer` a read's answer: its text, that it is unchanged, or why
/// it couldn't be read.
pub(in super::super) fn give_read(viewer: &mut Viewer, result: Result<Read, String>) {
    viewer.reads += 1;
    match result {
        Ok(Read { file, stamp, doc: Some(doc) }) => {
            viewer.take_read(file, stamp, doc);
        }
        Ok(Read { file, .. }) => {
            viewer.reading = false;
            viewer.file = Some(file);
        }
        Err(why) => viewer.take_failure(why),
    }
}

impl Workspace {
    /// Open `path` (from home, or absolute) of `machine` in a viewer tab,
    /// or go to its tab and read it again (shown again). A new one
    /// goes in the focused pane's session's group if that session is on
    /// the file's machine, else under "files · machine" at the strip's
    /// end; the 33rd closes the least recently shown.
    pub fn open_file(&mut self, machine: &MachineId, path: &str) -> Result<(), Said> {
        if let Some(why) = self.refused_on(machine) {
            return Err(why);
        }
        if path.is_empty() {
            return Err("that is a folder: expand it in the sidebar".into());
        }
        let existing =
            self.viewers.iter().find(|(_, v)| self.same_file(&v.machine, &v.path, (machine, path))).map(|(p, _)| *p);
        if let Some(pane) = existing {
            self.show_viewer(pane);
            if self.viewers.get(&pane).is_some_and(Viewer::rereads) {
                self.read_viewer(pane);
            }
            return Ok(());
        }
        let open = self.layout.tabs().len() + self.strip.unshown;
        if open >= MAX_TABS {
            return Err(format!("at most {MAX_TABS} tabs are open on this device: close some first").into());
        }
        if self.viewers.len() >= MAX_VIEWERS
            && let Some(oldest) =
                self.viewers.iter().filter(|(_, v)| !v.is_dirty()).min_by_key(|(_, v)| v.shown_at).map(|(p, _)| *p)
        {
            self.close_viewer(oldest);
        }
        let place = self.layout.focused().and_then(|p| self.place_of_pane(p).cloned()).or_else(|| {
            let focused = self.layout.focused()?;
            self.viewers.get(&focused).and_then(|v| v.place.clone())
        });
        let place = place.filter(|p| &p.machine == machine);
        let pane = self.layout.new_pane_id();
        let tab = self.layout.new_tab_id();
        self.viewers.insert(pane, Viewer::new(machine.clone(), path.to_string(), place));
        self.viewer_tabs.push((tab, pane));
        self.rebuild();
        self.show_viewer(pane);
        self.read_viewer(pane);
        self.layout_changed = true;
        Ok(())
    }

    /// Whether `path` on `machine` and `other` (a machine and a path) are
    /// one file: on the same machine, the same path once each is written
    /// as the tree keys it (from home where it is under home), so a file
    /// opened from any tree, or before home was known, is one viewer.
    pub fn same_file(&self, machine: &MachineId, path: &str, other: (&MachineId, &str)) -> bool {
        if machine != other.0 {
            return false;
        }
        match self.files.trees.get(machine) {
            Some(tree) => tree.key(path) == tree.key(other.1),
            None => path == other.1,
        }
    }

    /// Show viewer `pane`'s tab, marking it shown now.
    fn show_viewer(&mut self, pane: PaneId) {
        self.layout.focus(pane);
        self.relayout();
        self.layout_changed = true;
    }

    /// Read viewer `pane`'s file (again), unless a read is in flight.
    pub(in super::super) fn read_viewer(&mut self, pane: PaneId) {
        self.read_viewer_inner(pane, false);
    }

    /// Force a fresh read of viewer `pane`'s file, discarding any local edits.
    pub(in super::super) fn force_reload_viewer(&mut self, pane: PaneId) {
        self.read_viewer_inner(pane, true);
    }

    fn read_viewer_inner(&mut self, pane: PaneId, force: bool) {
        if self.viewers.get(&pane).is_some_and(|v| self.removed(&v.machine).is_some()) {
            return;
        }
        let Some(v) = self.viewers.get_mut(&pane) else { return };
        if v.reading {
            return;
        }
        v.reading = true;
        let known = if force { None } else { v.stamp };
        let (machine, path) = (v.machine.clone(), v.path.clone());
        self.effects.push(Effect::ReadFile { machine, pane, path, known });
    }

    /// Ask before closing a dirty viewer tab.
    pub(in super::super) fn ask_to_close_viewer(&mut self, pane: PaneId) {
        let Some(v) = self.viewers.get(&pane) else { return };
        let name = v.name();
        self.win_mut().prompt = Some(Prompt {
            text: format!("Close {name} and discard unsaved changes?").into(),
            confirm: "Discard".into(),
            dimmed: None,
            action: Asked::Viewer(ViewerAsked::Close(pane)),
            pane: Some(pane),
        });
    }

    /// Ask before reloading a dirty viewer tab from disk.
    pub(in super::super) fn ask_to_reload_viewer(&mut self, pane: PaneId) {
        let Some(v) = self.viewers.get(&pane) else { return };
        let name = v.name();
        self.win_mut().prompt = Some(Prompt {
            text: format!("Reload {name} from disk and discard unsaved changes?").into(),
            confirm: "Reload".into(),
            dimmed: None,
            action: Asked::Viewer(ViewerAsked::Reload(pane)),
            pane: Some(pane),
        });
    }

    /// Save viewer `pane`'s buffer to its machine's daemon (`force` skips the
    /// stamp check to overwrite a file changed on disk).
    pub fn save_viewer(&mut self, pane: PaneId, force: bool) -> Result<(), Said> {
        let Some(v) = self.viewers.get(&pane) else { return Err("no file is shown".into()) };
        let machine = v.machine.clone();
        if let Some(why) = self.removed(&machine) {
            return Err(why);
        }
        let Some(v) = self.viewers.get_mut(&pane) else { return Err("no file is shown".into()) };
        if v.saving {
            return Ok(());
        }
        let Some(ed) = &v.editor else {
            return Err("this file is read-only".into());
        };
        let bytes = ed.to_bytes();
        if bytes.len() as u64 > yori_client::files::MAX_WRITE {
            return Err(format!("file is too big to save (over {} MiB)", yori_client::files::MAX_WRITE >> 20).into());
        }
        let generation = ed.generation();
        let path = v.file.as_ref().and_then(|p| p.to_str()).unwrap_or(&v.path).to_string();
        let unchanged = if force { None } else { v.stamp };
        v.saving = true;
        v.save_gen = Some(generation);
        self.effects.push(Effect::WriteFile { machine, pane, path, bytes, unchanged, generation });
        Ok(())
    }

    /// A save of viewer `pane` finished, or failed.
    pub fn on_written(&mut self, pane: PaneId, generation: u64, result: Result<WrittenFile, WriteError>) {
        let Some(v) = self.viewers.get_mut(&pane) else { return };
        match result {
            Ok(written) => v.take_saved(written.file, written.stamp, written.size, generation),
            Err(err) => {
                let name = v.name();
                v.take_save_failure(err.message.clone(), err.changed_on_disk);
                if err.changed_on_disk {
                    self.win_mut().prompt = Some(Prompt {
                        text: format!(
                            "{name} changed on disk since you opened it. Overwrite with your changes, or cancel and reload?"
                        )
                        .into(),
                        confirm: "Overwrite".into(),
                        dimmed: None,
                        action: Asked::Viewer(ViewerAsked::Overwrite(pane)),
                        pane: Some(pane),
                    });
                } else {
                    self.say(format!("couldn't save {name}: {}", err.message));
                }
            }
        }
    }

    /// Queue a background highlight pass for `pane` if its spans are stale.
    pub fn maybe_highlight_viewer(&mut self, pane: PaneId) {
        let Some(v) = self.viewers.get_mut(&pane) else { return };
        if !v.highlight_stale {
            return;
        }
        let Some(ed) = &v.editor else { return };
        let generation = ed.generation();
        let path = v.file.clone().unwrap_or_else(|| PathBuf::from(&v.path));
        let Some(lines) = v.doc().map(|d| d.lines.clone()) else { return };
        v.highlight_stale = false;
        self.effects.push(Effect::HighlightFile { pane, path, lines, generation });
    }

    /// A background highlight pass for `pane` finished.
    pub fn on_highlighted(&mut self, pane: PaneId, generation: u64, spans: Vec<Vec<Span>>, language: &'static str) {
        if let Some(v) = self.viewers.get_mut(&pane) {
            v.take_highlight(generation, spans, language);
        }
    }

    /// A read of viewer `pane`'s file came, or why not.
    pub fn on_read(&mut self, pane: PaneId, result: Result<Read, String>) {
        let Some(result) = self.on_worktree_text_read(pane, result) else { return };
        let Some(v) = self.viewers.get_mut(&pane) else { return };
        give_read(v, result);
        self.relayout_viewers();
    }

    /// The viewer shown, if the tab shown is one.
    pub fn shown_viewer(&self) -> Option<(PaneId, &Viewer)> {
        let pane = self.layout.focused()?;
        self.viewers.get(&pane).map(|v| (pane, v))
    }

    /// Whether find's keys (⌘F, ⌘G) are the viewer's: while a viewer or a
    /// changes view has the focus. Otherwise they find in the focused
    /// terminal pane (`find_keys`).
    pub fn finds_here(&self) -> bool {
        self.layout.focused().is_some_and(|p| self.viewers.contains_key(&p) || self.changes.contains_key(&p))
    }

    /// Close viewer `pane`'s tab.
    pub(in super::super) fn close_viewer(&mut self, pane: PaneId) {
        self.viewers.remove(&pane);
        self.viewer_tabs.retain(|(_, p)| *p != pane);
        self.rebuild();
        self.layout_changed = true;
    }

    /// Size each viewer's view from the geometry (how many lines fit), and
    /// note a viewer tab shown again: it is read again if small.
    pub(in super::super) fn relayout_viewers(&mut self) {
        let Some(g) = self.win().geometry else { return };
        let rects: HashMap<PaneId, Rect> =
            self.layout.tabs().iter().flat_map(|t| t.root.rects(g.pane_area, g.gap)).collect();
        for (pane, v) in self.viewers.iter_mut() {
            if let Some(r) = rects.get(pane) {
                let inner = g.terminal_rect(*r);
                let lines = v.doc().map_or(1, |d| d.lines.len());
                let digits = lines.max(1).to_string().len().max(3) as f32;
                let gutter = digits * g.cell_w + 12.0;
                v.rows = ((inner.h / g.cell_h.max(1.0)).floor() as usize).max(1);
                v.cols = (((inner.w - gutter) / g.cell_w.max(1.0)).floor() as usize).max(4);
                v.scroll(0);
            }
        }
        let shown = self.shown_viewer().map(|(p, _)| p);
        if shown != self.last_viewer {
            self.last_viewer = shown;
            if let Some(pane) = shown {
                self.shown_count += 1;
                let n = self.shown_count;
                let again = self.viewers.get_mut(&pane).is_some_and(|v| {
                    let again = v.shown_at > 0 && v.rereads();
                    v.shown_at = n;
                    again
                });
                if again {
                    self.read_viewer(pane);
                }
            }
        }
    }

    /// The window gained focus: the viewer shown is read again if small, and
    /// the folders on screen.
    pub(in super::super) fn files_on_focus(&mut self) {
        if let Some((pane, v)) = self.shown_viewer()
            && v.rereads()
        {
            self.read_viewer(pane);
        }
        self.read_folders_again(true);
    }

    /// `machine` listed its sessions: viewers of it waiting for it (from
    /// `layout.json`, or failed while it wasn't reached) are read now.
    pub(in super::super) fn read_waiting_viewers(&mut self, machine: &MachineId) {
        if self.refused_on(machine).is_some() {
            return;
        }
        let waiting: Vec<PaneId> = self
            .viewers
            .iter()
            .filter(|(_, v)| {
                &v.machine == machine && !v.reading && matches!(v.shown, Shown::Reading | Shown::Failed(_))
            })
            .map(|(p, _)| *p)
            .collect();
        for pane in waiting {
            self.read_viewer(pane);
        }
    }
}
