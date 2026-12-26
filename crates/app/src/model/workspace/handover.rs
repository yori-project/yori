use super::Workspace;
use crate::model::handover::protocol::{Call, Key, Phase, Request};
use crate::model::handover::{Context, Draft, Source};
use crate::model::layout::PaneId;
use crate::model::machines::Place;
use yori_client::{Role, TerminalState};
mod answers;
mod operations;
mod ownership;

const RECENT_LINES: usize = 100;

impl Workspace {
    pub(crate) fn on_session_privacy_known(&mut self, machine: &crate::model::machines::MachineId, known: bool) {
        if let Some(machine) = self.machines.get_mut(machine) {
            machine.session_privacy_known = known;
        }
    }

    pub(crate) fn open_handover(&mut self, pane: PaneId) -> Result<(), String> {
        if self.win().handover.is_some() {
            return Err("finish or close the existing handover brief first".into());
        }
        let source = self.handover_source(pane)?;
        self.version += 1;
        let draft = Draft::new(source, self.layout.current(), self.version);
        self.win_mut().handover = Some(draft);
        self.inspect_handover()?;
        Ok(())
    }

    pub(crate) fn handover_source(&self, pane: PaneId) -> Result<Source, String> {
        self.layout.tab_of(pane).ok_or("the source pane is no longer open")?;
        let pane = self.panes.get(&pane).ok_or("the source pane is no longer open")?;
        if pane.status != crate::model::pane::Status::Live {
            return Err("the source terminal isn't connected and running".into());
        }
        let machine = self.private_owner_machine(&pane.machine)?;
        let (session_id, terminal_id, folder) = private_owner_terminal(machine, pane)?;
        Ok(Source { pane: pane.id, place: Place::new(pane.machine.clone(), session_id), terminal: terminal_id, folder })
    }

    fn private_owner_machine(
        &self,
        id: &crate::model::machines::MachineId,
    ) -> Result<&crate::model::machines::MachineView, String> {
        let machine = self.machines.get(id).ok_or("the source machine is no longer listed")?;
        if !machine.reach.answers() {
            return Err("the source machine isn't answering".into());
        }
        if !machine.session_privacy_known || machine.is_shared() {
            return Err("the source machine hasn't confirmed private owner sessions".into());
        }
        Ok(machine)
    }

    pub(crate) fn handover_copy(&self) -> Result<String, String> {
        let draft = self.win().handover.as_ref().ok_or("there's no handover brief open")?;
        Ok(draft.editor.text())
    }

    pub(crate) fn include_handover(&mut self, kind: Context) -> Result<(), String> {
        self.require_handover_observation()?;
        let source = self.win().handover.as_ref().ok_or("there's no handover brief open")?.source.clone();
        self.check_handover_source(&source)?;
        let text = self.handover_context(&source, kind)?;
        self.win_mut().handover.as_mut().ok_or("there's no handover brief open")?.append_context(kind, &text)
    }

    fn check_handover_source(&self, source: &Source) -> Result<(), String> {
        let current = self.handover_source(source.pane)?;
        if current.folder != source.folder {
            return Err("the source folder changed; close this brief and review a new handover".into());
        }
        if current != *source {
            return Err("the source terminal changed; close this brief and review a new handover".into());
        }
        Ok(())
    }

    pub(crate) fn close_handover(&mut self) {
        if let Some(draft) = &mut self.win_mut().handover {
            if matches!(draft.phase, Phase::Starting(_) | Phase::Sending(_)) {
                draft.notice = Some("wait for the dispatched operation; it cannot safely be cancelled".into());
                return;
            }
            if draft.has_unsaved_text() && !draft.confirm_close {
                draft.confirm_close = true;
                draft.notice = Some("unsaved brief edits — press Escape or click Close brief again to discard".into());
                return;
            }
        }
        if let Some(draft) = self.win_mut().handover.take() {
            let key = Key { window: self.layout.current(), generation: draft.generation };
            self.effects.push(super::Effect::Handover(Call { key, request: Request::Forget }));
        }
    }

    pub(super) fn handover_holds_quit(&mut self) -> bool {
        let windows = self.layout.windows().to_vec();
        if self.any_busy_handover(&windows, "wait for the dispatched handover operation before quitting") {
            self.snippets.quit = Some(false);
            return true;
        }
        for window in windows {
            if !self.has_unsaved_handover(window) {
                continue;
            }
            if self.view_of(window).is_some_and(|w| w.prompt.is_some()) {
                self.snippets.quit = Some(false);
                return true;
            }
            self.enter(window);
            self.bring(window);
            let prompt = handover_discard_prompt(
                "Discard the unsaved handover brief and quit?",
                super::Asked::DiscardHandoverQuit,
            );
            self.change_view(window, |w| w.prompt = Some(prompt));
            self.version += 1;
            return true;
        }
        false
    }

    pub(super) fn answer_handover_quit(&mut self, yes: bool) {
        if !yes {
            self.snippets.quit = Some(false);
            return;
        }
        let windows = self.layout.windows().to_vec();
        if self.any_busy_handover(&windows, "wait for the dispatched handover operation before quitting") {
            self.snippets.quit = Some(false);
            return;
        }
        for window in windows {
            self.discard_handover_in(window);
        }
        self.snippets.quit = Some(true);
    }

    pub(super) fn handover_holds_window_close(&mut self, window: super::WindowId) -> bool {
        if self.any_busy_handover(&[window], "wait for the dispatched handover operation before closing this window") {
            self.say_in(
                window,
                crate::language::Said::AsSent("wait for the dispatched handover operation before closing".into()),
            );
            return true;
        }
        if !self.has_unsaved_handover(window) {
            return false;
        }
        self.enter(window);
        self.bring(window);
        if self.view_of(window).is_some_and(|w| w.prompt.is_some()) {
            return true;
        }
        let prompt = handover_discard_prompt(
            "Discard the unsaved handover brief and close this window?",
            super::Asked::DiscardHandoverWindow(window),
        );
        self.change_view(window, |w| w.prompt = Some(prompt));
        self.version += 1;
        true
    }

    pub(super) fn answer_handover_window(&mut self, window: super::WindowId) {
        if self.any_busy_handover(&[window], "wait for the dispatched handover operation before closing this window") {
            return;
        }
        self.discard_handover_in(window);
        if let Err(why) = self.close_window(Some(window)) {
            self.say(why);
        }
    }

    fn any_busy_handover(&mut self, windows: &[super::WindowId], notice: &str) -> bool {
        let mut busy = false;
        for &window in windows {
            if self.view_of(window).and_then(|w| w.handover.as_ref()).is_some_and(|d| d.phase.busy()) {
                busy = true;
                self.change_view(window, |w| {
                    if let Some(d) = &mut w.handover {
                        d.notice = Some(notice.into());
                    }
                });
            }
        }
        busy
    }

    fn has_unsaved_handover(&self, window: super::WindowId) -> bool {
        self.view_of(window).and_then(|w| w.handover.as_ref()).is_some_and(Draft::has_unsaved_text)
    }

    fn discard_handover_in(&mut self, window: super::WindowId) {
        let mut forgotten = None;
        self.change_view(window, |w| {
            if let Some(draft) = w.handover.take() {
                forgotten = Some(Key { window, generation: draft.generation });
            }
        });
        if let Some(key) = forgotten {
            self.effects.push(super::Effect::Handover(Call { key, request: Request::Forget }));
        }
    }

    fn require_handover_observation(&self) -> Result<(), String> {
        let draft = self.win().handover.as_ref().ok_or("there's no handover brief open")?;
        if !matches!(draft.phase, Phase::Editing | Phase::Destination(_) | Phase::Sent(_)) {
            return Err("the daemon must confirm this source before including or copying context".into());
        }
        Ok(())
    }

    fn handover_context(&self, source: &Source, kind: Context) -> Result<String, String> {
        let pane = self.panes.get(&source.pane).ok_or("the source pane is no longer open")?;
        match kind {
            Context::Selection => pane
                .screen
                .selection_text()
                .filter(|text| !text.is_empty())
                .ok_or_else(|| "select text in the source terminal before including it".into()),
            Context::Recent => {
                let plain = pane.screen.plain(RECENT_LINES).map_err(|_| "couldn't read the source terminal")?;
                let lines: Vec<_> = plain.history.iter().chain(&plain.lines).collect();
                Ok(lines[lines.len().saturating_sub(RECENT_LINES)..]
                    .iter()
                    .map(|line| line.as_str())
                    .collect::<Vec<_>>()
                    .join("\n"))
            }
            Context::Git => {
                let status = self
                    .git
                    .status(&source.place.machine, &source.folder)
                    .ok_or("Git context isn't available for the source folder")?;
                Ok(format!(
                    "Folder: {}\nBranch: {}\nHEAD: {}\n{} changed files; +{} -{} lines{}",
                    source.folder.display(),
                    status.branch.as_deref().unwrap_or("detached"),
                    status.head.as_deref().unwrap_or("no commit"),
                    status.files.len(),
                    status.added,
                    status.removed,
                    if status.cut { " (partial Git read)" } else { "" }
                ))
            }
        }
    }
}

fn private_owner_terminal(
    machine: &crate::model::machines::MachineView,
    pane: &crate::model::pane::Pane,
) -> Result<(yori_client::SessionId, yori_client::TerminalId, std::path::PathBuf), String> {
    let session = machine
        .sessions
        .iter()
        .find(|session| Some(&session.id) == pane.session.as_ref())
        .ok_or("the source session is no longer listed")?;
    if session.listed_role() != Some(Role::Owner) || session.shared {
        return Err("handover is available only in a private session you own".into());
    }
    let terminal = session
        .terminals
        .iter()
        .find(|terminal| Some(&terminal.id) == pane.terminal.as_ref())
        .ok_or("the source terminal is no longer listed")?;
    if terminal.state != TerminalState::Running {
        return Err("the source terminal is no longer running".into());
    }
    let folder = terminal.folder.clone().ok_or("the source folder isn't known yet")?;
    Ok((session.id.clone(), terminal.id.clone(), folder))
}

fn handover_discard_prompt(text: &str, action: super::Asked) -> super::Prompt {
    super::Prompt {
        text: crate::language::Said::AsSent(text.into()),
        confirm: crate::language::messages::files::discard().into(),
        dimmed: None,
        action,
        pane: None,
    }
}

#[cfg(test)]
mod tests;
