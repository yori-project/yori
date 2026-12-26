use super::super::{Effect, Workspace};
use crate::model::catalog;
use crate::model::handover::protocol::{Brief, Call, Destination, Key, Phase, Request};

impl Workspace {
    pub(crate) fn inspect_handover(&mut self) -> Result<(), String> {
        let draft = self.win().handover.as_ref().ok_or("there's no handover brief open")?;
        if !matches!(draft.phase, Phase::Inspecting | Phase::Unavailable | Phase::Editing) {
            return Err("this handover already has a destination or an uncertain outcome".into());
        }
        let source = draft.source.clone();
        self.check_handover_source(&source)?;
        let old = Key { window: self.layout.current(), generation: draft.generation };
        self.effects.push(Effect::Handover(Call { key: old, request: Request::Forget }));
        self.version += 1;
        let generation = self.version;
        let draft = self.win_mut().handover.as_mut().unwrap();
        draft.generation = generation;
        draft.phase = Phase::Inspecting;
        draft.notice = Some("checking the exact private source; existing edits are preserved".into());
        self.handover_call(Request::Observe(source));
        Ok(())
    }

    pub(crate) fn choose_handover_agent(&mut self) -> Result<(), String> {
        let draft = self.win().handover.as_ref().ok_or("there's no handover brief open")?;
        if draft.phase != Phase::Editing {
            return Err("check the source before choosing an agent".into());
        }
        let choices = self.installed_agents_on(draft.machine());
        if choices.is_empty() {
            return Err("no catalog agents are known to be installed on the source machine".into());
        }
        let next = draft
            .agent
            .as_ref()
            .and_then(|id| choices.iter().position(|entry| &entry.id == id))
            .map_or(0, |index| (index + 1) % choices.len());
        let chosen = choices[next].id.clone();
        self.win_mut().handover.as_mut().unwrap().agent = Some(chosen);
        Ok(())
    }

    pub(crate) fn start_handover(&mut self) -> Result<(), String> {
        let draft = self.win().handover.as_ref().ok_or("there's no handover brief open")?;
        if draft.phase != Phase::Editing {
            return Err("check and review the source before starting an agent".into());
        }
        self.check_handover_source(&draft.source)?;
        let machine = draft.machine().clone();
        let entry = self
            .installed_agents_on(&machine)
            .into_iter()
            .find(|entry| Some(&entry.id) == draft.agent.as_ref())
            .ok_or("choose an installed agent first")?;
        let installed = self.installs.of(&machine).ok_or("installed agents aren't known")?;
        let mut command = catalog::command_argv(entry, installed, draft.source.folder.to_str())
            .ok_or("the chosen agent's absolute executable isn't known")?;
        let executable = command.remove(0).into();
        let pane = self.provisional_tab(&machine, true).map_err(|why| self.languages.show(&why).text().to_owned())?;
        let size = self.panes[&pane].cells;
        self.win_mut().handover.as_mut().unwrap().phase = Phase::Starting(pane);
        self.handover_call(Request::Start { executable, arguments: command, size, keep: self.keep_terminals });
        Ok(())
    }

    pub(crate) fn paste_handover(&mut self) -> Result<(), String> {
        let draft = self.win().handover.as_ref().ok_or("there's no handover brief open")?;
        let Phase::Destination(destination) = &draft.phase else {
            return Err("there's no unused checked destination".into());
        };
        self.check_handover_destination(destination)?;
        self.check_handover_source(&draft.source)?;
        let text = draft.editor.text();
        if text.is_empty() {
            return Err("write and review the brief before pasting".into());
        }
        let destination = destination.clone();
        self.win_mut().handover.as_mut().unwrap().phase = Phase::Sending(destination);
        self.handover_call(Request::Paste(Brief(text)));
        Ok(())
    }

    pub(crate) fn show_handover_destination(&mut self) -> Result<(), String> {
        let draft = self.win().handover.as_ref().ok_or("there's no handover brief open")?;
        let destination = match &draft.phase {
            Phase::Destination(destination) | Phase::Sent(destination) => destination,
            _ => return Err("the destination hasn't started".into()),
        };
        self.check_handover_destination(destination)?;
        if !self.layout.focus(destination.pane) {
            return Err("the destination tab is no longer open".into());
        }
        self.win_mut().handover.as_mut().unwrap().shown = false;
        Ok(())
    }

    fn check_handover_destination(&self, destination: &Destination) -> Result<(), String> {
        self.layout.tab_of(destination.pane).ok_or("the exact destination tab is no longer open; nothing was sent")?;
        if !self.panes.get(&destination.pane).is_some_and(|pane| {
            pane.status == crate::model::pane::Status::Live
                && pane.machine == destination.place.machine
                && pane.session.as_ref() == Some(&destination.place.session)
                && pane.terminal.as_ref() == Some(&destination.terminal)
        }) {
            return Err("the exact destination is no longer displayed and connected; nothing was sent".into());
        }
        Ok(())
    }

    fn handover_call(&mut self, request: Request) {
        let Some(draft) = &self.win().handover else { return };
        let key = Key { window: self.layout.current(), generation: draft.generation };
        self.effects.push(Effect::Handover(Call { key, request }));
    }
}
