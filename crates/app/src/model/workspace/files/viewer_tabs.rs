//! Viewer tabs: a file of a machine opened in a tab of its own, read
//! off the window's thread, laid out and read again when it changes.

use super::super::super::highlight::Span;
use super::super::super::layout::PaneId;
use super::super::super::machines::MachineId;
use super::super::super::viewer::{ReadMode, Shown, Viewer};
use super::super::Workspace;
use super::super::effect::Effect;
use super::super::prompt::{Asked, Prompt, ViewerAsked};
use super::{Read, WriteError, WrittenFile};
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::{files, refusals};
use std::path::PathBuf;

/// Give `viewer` a read's answer: its text, that it is unchanged, or why
/// it couldn't be read.
pub(in super::super) fn give_read(viewer: &mut Viewer, result: Result<Read, Said>) {
    viewer.reads += 1;
    match result {
        Ok(Read { file, stamp, doc: Some(doc) }) => {
            viewer.take_read(file, stamp, doc);
        }
        Ok(Read { file, .. }) => {
            viewer.reading = false;
            viewer.file = Some(file);
            viewer.apply_location();
        }
        Err(why) => viewer.take_failure(why),
    }
}

impl Workspace {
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

    /// Read viewer `pane`'s file (again), unless a read is in flight.
    pub(in super::super) fn read_viewer(&mut self, pane: PaneId) {
        self.read_viewer_inner(pane, ReadMode::Refresh);
    }

    /// Force a fresh read of viewer `pane`'s file, discarding any local edits.
    pub(in super::super) fn force_reload_viewer(&mut self, pane: PaneId) {
        let Some(editor) = self.viewers.get(&pane).and_then(|v| v.editor.as_ref()) else { return };
        self.read_viewer_inner(pane, ReadMode::Discard(editor.generation()));
    }

    fn read_viewer_inner(&mut self, pane: PaneId, mode: ReadMode) {
        if self.viewers.get(&pane).is_some_and(|v| self.removed(&v.machine).is_some()) {
            return;
        }
        let Some(v) = self.viewers.get_mut(&pane) else { return };
        if v.reading {
            if matches!(mode, ReadMode::Discard(_)) {
                v.read_again = Some(mode);
            }
            return;
        }
        v.reading = true;
        v.read_stamp = v.stamp;
        let known = match mode {
            ReadMode::Refresh => v.stamp,
            ReadMode::Discard(generation) => {
                v.reload_generation = Some(generation);
                None
            }
        };
        let (machine, path) = (v.machine.clone(), v.path.clone());
        self.effects.push(Effect::ReadFile { machine, pane, path, known });
    }

    /// Ask before closing a dirty viewer tab.
    pub(in super::super) fn ask_to_close_viewer(&mut self, pane: PaneId) {
        let Some(v) = self.viewers.get(&pane) else { return };
        let name = v.name();
        self.win_mut().prompt = Some(Prompt {
            text: files::close_question(Theirs::name(name)).into(),
            confirm: files::discard().into(),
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
            text: files::reload_question(Theirs::name(name)).into(),
            confirm: files::reload().into(),
            dimmed: None,
            action: Asked::Viewer(ViewerAsked::Reload(pane)),
            pane: Some(pane),
        });
    }

    /// Save viewer `pane`'s buffer to its machine's daemon (`force` skips the
    /// stamp check to overwrite a file changed on disk).
    pub fn save_viewer(&mut self, pane: PaneId, force: bool) -> Result<(), Said> {
        let Some(v) = self.viewers.get(&pane) else { return Err(refusals::no_file_shown().into()) };
        let machine = v.machine.clone();
        if let Some(why) = self.removed(&machine) {
            return Err(why);
        }
        let Some(v) = self.viewers.get_mut(&pane) else { return Err(refusals::no_file_shown().into()) };
        if v.saving {
            return Ok(());
        }
        let Some(ed) = &v.editor else {
            return Err(refusals::read_only_file().into());
        };
        let bytes = ed.to_bytes();
        if bytes.len() as u64 > yori_client::files::MAX_WRITE {
            let most = Theirs::number(yori_client::files::MAX_WRITE >> 20);
            return Err(refusals::too_big_to_save(Theirs::name(v.name()), most).into());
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
                        text: files::overwrite_question(Theirs::name(name)).into(),
                        confirm: files::overwrite().into(),
                        dimmed: None,
                        action: Asked::Viewer(ViewerAsked::Overwrite(pane)),
                        pane: Some(pane),
                    });
                } else {
                    self.say(files::cant_save(Theirs::name(name), err.message));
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
    pub fn on_read(&mut self, pane: PaneId, result: Result<Read, Said>) {
        let Some(result) = self.on_worktree_text_read(pane, result) else { return };
        let active = self.pane_active(pane);
        let Some(v) = self.viewers.get_mut(&pane) else { return };
        if active {
            v.protect_focused_cursor();
        }
        let confirmed = v.reload_generation.take().is_some_and(|g| v.confirmed(g));
        let saved = v.read_stamp != v.stamp;
        if saved {
            // A save supersedes even a confirmed reload of the old buffer.
            v.read_again = Some(ReadMode::Refresh);
        }
        if v.saving || saved || (v.is_dirty() && !confirmed) {
            v.reads += 1;
            v.reading = false;
        } else {
            give_read(v, result);
        }
        if let Some(mode) = v.next_read() {
            self.read_viewer_inner(pane, mode);
        }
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
        self.detach_viewer(pane);
        self.viewers.remove(&pane);
        self.viewer_tabs.retain(|(_, p)| *p != pane);
        self.rebuild();
        self.layout_changed = true;
    }

    pub(in super::super) fn relayout_viewers(&mut self) {
        for window in self.layout.windows() {
            let Some(g) = self.view_of(*window).and_then(|v| v.geometry) else { continue };
            for tab in self.layout.tabs_in(*window) {
                for (pane, rect) in tab.root.rects(g.pane_area, g.gap) {
                    let Some(v) = self.viewers.get_mut(&pane) else { continue };
                    let inner = g.terminal_rect(rect);
                    let lines = v.doc().map_or(1, |d| d.lines.len());
                    let gutter = lines.to_string().len().max(3) as f32 * g.cell_w + 12.0;
                    v.rows = ((inner.h / g.cell_h.max(1.0)).floor() as usize).max(1);
                    v.cols = (((inner.w - gutter) / g.cell_w.max(1.0)).floor() as usize).max(4);
                    v.apply_location();
                    v.scroll(0);
                }
            }
        }
        self.viewer_visibility();
    }

    fn viewer_visibility(&mut self) {
        let previous = std::mem::take(&mut self.presentation.visible_viewers);
        for pane in self.shown_panes() {
            let Some(v) = self.viewers.get_mut(&pane) else { continue };
            self.presentation.visible_viewers.insert(pane);
            if previous.contains(&pane) {
                continue;
            }
            self.presentation.shown_count += 1;
            let again = v.shown_at > 0 && v.rereads();
            v.shown_at = self.presentation.shown_count;
            if again {
                self.read_viewer(pane);
            }
        }
        self.clear_seen_opens();
    }

    pub(super) fn refresh_visible(&mut self, except: Option<PaneId>) {
        for pane in self.shown_panes() {
            if Some(pane) != except && self.viewers.get(&pane).is_some_and(Viewer::rereads) {
                self.read_viewer(pane);
            }
        }
    }

    pub(in super::super) fn files_on_focus(&mut self) {
        self.refresh_visible(None);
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
