//! Forwards in the workspace: a port chip, a link to a machine's loopback,
//! a machine's card and the `forward.*` commands each ask this device's
//! daemon for a forward, or to stop one, and what it answers goes back to
//! whoever asked: the browser opened at the forward, or the daemon's
//! refusal said where it was asked. The forwards themselves are the
//! daemon's, as it tells them ([`ForwardsNotice::Told`]).

use super::{CardField, CardLine, Effect, SystemOpen, Typing, Workspace};
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::{files, machines, refusals};
use crate::model::browser::url_allowed;
use crate::model::commands::Command;
use crate::model::forwards::loopback::LoopbackLink;
use crate::model::forwards::{Asker, ForwardsEffect, ForwardsNotice, Hit, page_here, port_number};
use crate::model::layout::PaneId;
use crate::model::layout_card::Asked;
use crate::model::link::is_file_url;
use crate::model::machines::MachineId;
use crate::model::settings::LinkBrowser;
use yori_client::forwards::Forwarded;

/// How a clicked link was routed by [`Workspace::open_link`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkAction {
    /// Remote loopback link: waiting for a port forward before opening.
    Forwarded,
    /// Opened directly inside Yori's embedded browser.
    OpenedInBrowser,
    /// Hand off to the operating system's default link opener.
    System,
    /// Refused (e.g. a `file://` URL that doesn't belong to the pane's machine).
    Refused,
}

impl Workspace {
    /// What this device's daemon said about forwards.
    pub fn on_forwards(&mut self, notice: ForwardsNotice) {
        match notice {
            ForwardsNotice::Told(told) => {
                self.machines.forwards.told = told;
                self.refresh_jump();
            }
            ForwardsNotice::Opened { machine, port, asker, result } => self.on_opened(&machine, port, asker, result),
            ForwardsNotice::Stopped { machine, port, asker, result } => self.on_stopped(&machine, port, asker, result),
        }
    }

    /// A click on a port chip, "+N", or a forward on a card, at `at` in
    /// the window.
    pub fn forwards_click(&mut self, hit: Hit, at: (f32, f32)) -> Result<(), Said> {
        match hit {
            Hit::Port(pane, port) => self.open_port(pane, port),
            Hit::MorePorts(pane) => {
                self.open_ports_menu(pane, at);
                Ok(())
            }
            Hit::Open(machine, port) => self.open_forward_page(&machine, port),
            Hit::Stop(machine, port) => {
                self.stop_forward(machine, port, Asker::Card);
                Ok(())
            }
            Hit::ForwardAPort(machine) => self.forward_from_card(&machine),
        }
    }

    /// A port chip, or its row in the ports menu, clicked: opens in Yori's
    /// embedded browser Preview when `open_links_in == LinkBrowser::Yori`,
    /// else in the system browser through a forward (or directly if local).
    pub fn open_port(&mut self, pane: PaneId, port: u16) -> Result<(), Said> {
        if self.open_links_in == LinkBrowser::Yori {
            return self.preview_port(pane, port).map(|_| ());
        }
        let machine = self.panes.get(&pane).ok_or_else(refusals::pane_closed)?.machine.clone();
        if &machine == self.machines.local_id() {
            self.browse(page_here(port));
            return Ok(());
        }
        self.ask_to_forward(machine, port, Asker::Chip(pane));
        Ok(())
    }

    /// A link to `target` clicked in `pane`: one to the loopback of another
    /// machine this home owns opens through a forward of its port; any other
    /// `http(s)` URL opens in Yori's embedded browser when `open_links_in` is
    /// `LinkBrowser::Yori`, else hands off to the system opener. One to a file
    /// of no machine of the pane's is refused: this device's opener would take
    /// a path a program elsewhere chose.
    pub fn open_link(&mut self, pane: PaneId, target: &str) -> LinkAction {
        if is_file_url(target) {
            self.say(files::no_file_at(Theirs::path(target)));
            return LinkAction::Refused;
        }
        let Some(machine) = self.panes.get(&pane).map(|p| p.machine.clone()) else {
            return LinkAction::System;
        };
        let owned = self.machines.get(&machine).is_some_and(|m| !m.is_shared());
        if owned
            && &machine != self.machines.local_id()
            && let Some(link) = LoopbackLink::parse(target)
        {
            self.ask_to_forward(machine, link.port(), Asker::Link(pane, link));
            return LinkAction::Forwarded;
        }
        if self.open_web_link_in_browser(Some(pane), target) { LinkAction::OpenedInBrowser } else { LinkAction::System }
    }

    /// Open an `http(s)` link in Yori's browser when `open_links_in == LinkBrowser::Yori`.
    pub fn open_web_link_in_browser(&mut self, from_pane: Option<PaneId>, target: &str) -> bool {
        if self.open_links_in != LinkBrowser::Yori || !url_allowed(target) {
            return false;
        }
        self.show_page(from_pane, target.to_string());
        true
    }

    /// Show the page at `url` in Yori's browser, from `pane` if given.
    fn show_page(&mut self, pane: Option<PaneId>, url: String) {
        if self.place_for(Asked::page(Some(&url))).is_ok() {
            self.open_url_in_browser(pane, url);
        }
    }

    /// A card's "Forward a port of build…", or `forward.open build`: the
    /// Machines section shows its card, whose field takes the port.
    pub fn forward_from_card(&mut self, machine: &MachineId) -> Result<(), Said> {
        self.type_in_card(machine, CardField::Forward)?;
        self.machine_settings.reveal = Some(machine.clone());
        Ok(())
    }

    /// A card's forward's Open: its page here, in the configured browser.
    pub fn open_forward_page(&mut self, machine: &MachineId, port: u16) -> Result<(), Said> {
        let local = self.machines.forwards.of(machine, port).ok_or_else(refusals::forward_stopped)?.local;
        let url = page_here(local);
        if self.open_links_in == LinkBrowser::Yori {
            self.show_page(None, url);
        } else {
            self.browse(url);
        }
        Ok(())
    }

    /// Stop forwarding `port` of `machine`, for `asker`.
    pub fn stop_forward(&mut self, machine: MachineId, port: u16, asker: Asker) {
        self.effects.push(Effect::Forwards(ForwardsEffect::Stop { machine, port, asker }));
    }

    /// `forward.open <machine> [port]` and `forward.stop <machine> <port>`.
    pub(super) fn forward_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        match command {
            Command::ForwardOpen => self.forward_open_command(args),
            Command::ForwardStop => self.forward_stop_command(args),
            _ => unreachable!("only `forward.open` and `forward.stop` reach `forward_command`"),
        }
    }

    /// `forward.open <machine> <port>` asks for the forward; with no port,
    /// the machine's card takes one, Settings opening only once it can.
    fn forward_open_command(&mut self, args: &[String]) -> Result<(), Said> {
        let machine = self.machine_arg(args, "forward.open")?;
        let Some(port) = args.get(1) else {
            self.forward_from_card(&machine)?;
            self.open_machine_settings();
            return Ok(());
        };
        self.ask_to_forward(machine, port_number(port)?, Asker::Command);
        Ok(())
    }

    /// `forward.stop <machine> <port>`.
    fn forward_stop_command(&mut self, args: &[String]) -> Result<(), Said> {
        let [machine, port, ..] = args else {
            return Err(refusals::usage(Theirs::code("forward.stop <machine> <port>")).into());
        };
        let machine = self.machines.find(machine)?.id.clone();
        self.stop_forward(machine, port_number(port)?, Asker::Command);
        Ok(())
    }

    fn ask_to_forward(&mut self, machine: MachineId, port: u16, asker: Asker) {
        self.effects.push(Effect::Forwards(ForwardsEffect::Open { machine, port, asker }));
    }

    /// Open `url` in the person's browser.
    fn browse(&mut self, url: String) {
        self.effects.push(Effect::SystemOpen(SystemOpen::Page(url)));
    }

    /// A forward asked for came: the browser opens at it for a chip or a
    /// link; its card says it for the card. Refused, the daemon's words go
    /// where it was asked: the pane's bar, the card, the footer.
    fn on_opened(&mut self, machine: &MachineId, port: u16, asker: Asker, result: Result<Forwarded, Said>) {
        if let Asker::Preview(browser_pane, remote_port) = asker {
            return self.on_preview_forwarded(browser_pane, remote_port, result);
        }
        if asker == Asker::Card {
            return self.card_forwarded(machine, port, result);
        }
        let forwarded = match result {
            Ok(forwarded) => forwarded,
            Err(why) => return self.refused_for(&asker, why),
        };
        let local = forwarded.forward.local;
        match asker {
            Asker::Chip(_) => self.browse(page_here(local)),
            Asker::Link(pane, link) => {
                let url = link.through(local);
                if self.open_links_in == LinkBrowser::Yori {
                    self.show_page(Some(pane), url);
                } else {
                    self.browse(url);
                }
            }
            Asker::Card | Asker::Command | Asker::Preview(..) => {}
        }
        // Why it listens at another port here, in the daemon's words.
        if let Some(why) = forwarded.elsewhere {
            self.say(Said::AsSent(why));
        }
    }

    /// The card says what came of it. Forwarded, its field gives the
    /// keyboard back; refused, the field keeps it and the text, to fix or
    /// to send again, as the name field does.
    fn card_forwarded(&mut self, machine: &MachineId, port: u16, result: Result<Forwarded, Said>) {
        let field = &mut self.machine_settings.typing;
        let asked_here = |t: &Typing| &t.machine == machine && t.field == CardField::Forward && t.saving;
        if self.machines.get(machine).is_none() {
            if field.as_ref().is_some_and(asked_here) {
                *field = None;
            }
            return;
        }
        let said = match result {
            Ok(Forwarded { elsewhere: Some(why), .. }) => CardLine { text: Said::AsSent(why), refused: false },
            Ok(Forwarded { forward, .. }) => {
                let here = Theirs::address(format!("localhost:{}", forward.local));
                CardLine { text: machines::forwarded(Theirs::number(port), here).into(), refused: false }
            }
            Err(why) => CardLine { text: why, refused: true },
        };
        if field.as_ref().is_some_and(asked_here) {
            *field = field.take().filter(|_| said.refused).map(|t| Typing { saving: false, ..t });
        }
        self.machine_settings.card(machine).forward = Some(said);
    }

    /// Stopping one was answered: on the card for the card, a refusal in
    /// the footer for a command.
    fn on_stopped(&mut self, machine: &MachineId, port: u16, asker: Asker, result: Result<(), Said>) {
        match (asker, result) {
            (Asker::Card, Ok(())) if self.machines.get(machine).is_some() => {
                self.machine_settings.card(machine).forward =
                    CardLine::done(machines::forward_ended(Theirs::number(port)))
            }
            (Asker::Card, Err(why)) if self.machines.get(machine).is_some() => {
                self.machine_settings.card(machine).forward = CardLine::refused(why)
            }
            (Asker::Card, _) => {}
            (asker, Err(why)) => self.refused_for(&asker, why),
            (_, Ok(())) => {}
        }
    }

    /// `why` the daemon refused what `asker` asked: on the pane's bar for
    /// a chip or a link, else in the footer.
    fn refused_for(&mut self, asker: &Asker, why: Said) {
        match asker {
            Asker::Chip(pane) | Asker::Link(pane, _) => self.say_on(*pane, why),
            Asker::Card | Asker::Command | Asker::Preview(..) => self.say(why),
        }
    }
}

#[cfg(test)]
mod tests;
