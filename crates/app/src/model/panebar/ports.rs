//! A pane's port chips (client.md, Pane bar): the ports its terminal's
//! programs listen on, as its machine's daemon tells them, each opened in
//! the browser with one click; through a forward on another machine, where
//! a chip says the port here when it differs.

use super::super::catalog::Catalog;
use super::super::forwards::Forwards;
use super::super::machines::MachineId;
use crate::language::messages::panes;
use crate::language::{Said, Theirs};
use std::collections::BTreeMap;
use yori_client::{Port, Program};

/// The most chips a bar draws; past it, the first and "+N", whose menu has
/// the rest.
pub const PORTS_DRAWN: usize = 2;

/// Start of the OS ephemeral port range (Linux 32768..60999, macOS 49152..65535):
/// non-ephemeral dev ports sort ahead of ephemeral ports so they aren't pushed
/// into "+N" overflow.
pub const EPHEMERAL_PORT_START: u16 = 32_768;

/// A port a pane's program listens on, as its chip says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortChip {
    /// The port on the pane's machine.
    pub port: u16,
    /// Where its forward listens here, when it is forwarded at another
    /// port.
    pub local: Option<u16>,
    /// The listening process's display label (script name for an interpreter,
    /// otherwise its short executable name), when known.
    pub program: Option<String>,
}

impl PortChip {
    /// As drawn: `3000 ↗`, or `3000 → 3001 ↗` forwarded at another port.
    pub fn text(&self) -> String {
        match self.local {
            Some(local) => format!("{} → {local} ↗", self.port),
            None => format!("{} ↗", self.port),
        }
    }

    /// Tooltip / accessible name: includes the listening program when known.
    pub fn tooltip(&self, machine_name: &str) -> Said {
        let (port, machine) = (Theirs::number(self.port), Theirs::name(machine_name));
        match self.program.as_deref() {
            Some(program) => panes::open_programs_port(port, Theirs::name(program), machine).into(),
            None => panes::open_port(port, machine).into(),
        }
    }
}

/// Short label for a listening [`Program`]: script name for an interpreter
/// (e.g. `vite`, `server.py`), otherwise the executable name.
fn program_label(program: &Program) -> String {
    program.script.as_deref().unwrap_or(&program.name).to_string()
}

/// What is known about a listening port number across all addresses it binds.
struct PortEntry {
    has_non_agent: bool,
    program: Option<String>,
}

/// The chips of a terminal on `machine` listening on `ports`, each port once;
/// `forwards` says where each forwarded one listens here. Ports owned solely by
/// a catalog agent harness (`catalog.is_agent_program`) are hidden unless the
/// user manually forwarded them. Non-ephemeral dev ports sort ahead of
/// ephemeral ports (`>= EPHEMERAL_PORT_START`).
pub fn port_chips(ports: &[Port], machine: &MachineId, forwards: &Forwards, catalog: &Catalog) -> Vec<PortChip> {
    let mut grouped: BTreeMap<u16, PortEntry> = BTreeMap::new();
    for p in ports {
        let is_agent = p.program.as_ref().is_some_and(|pr| catalog.is_agent_program(pr));
        let label = p.program.as_ref().map(program_label);
        grouped
            .entry(p.port)
            .and_modify(|entry| {
                if !is_agent {
                    if !entry.has_non_agent {
                        entry.program = label.clone();
                    }
                    entry.has_non_agent = true;
                } else if entry.program.is_none() {
                    entry.program = label.clone();
                }
            })
            .or_insert_with(|| PortEntry { has_non_agent: !is_agent, program: label });
    }
    let mut chips: Vec<PortChip> = grouped
        .into_iter()
        .filter_map(|(port, entry)| {
            let forward = forwards.of(machine, port);
            if !entry.has_non_agent && forward.is_none() {
                return None;
            }
            let local = forward.map(|f| f.local).filter(|local| *local != port);
            Some(PortChip { port, local, program: entry.program })
        })
        .collect();
    chips.sort_by_key(|c| (c.port >= EPHEMERAL_PORT_START, c.port));
    chips
}

/// The chips drawn of `chips`: all of them up to [`PORTS_DRAWN`], else the
/// first.
pub fn drawn(chips: &[PortChip]) -> &[PortChip] {
    if chips.len() <= PORTS_DRAWN { chips } else { &chips[..1] }
}

/// The chips in "+N"'s menu: those not drawn.
pub fn in_menu(chips: &[PortChip]) -> &[PortChip] {
    &chips[drawn(chips).len()..]
}

/// "+N" after the drawn chips, for the `N` in its menu; none while every
/// chip is drawn.
pub fn more_text(chips: &[PortChip]) -> Option<String> {
    let more = in_menu(chips).len();
    (more > 0).then(|| format!("+{more}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::forwards::tests::forward;
    use crate::model::machines::tests_support::fingerprint;

    fn listening(ports: &[(u16, &str)]) -> Vec<Port> {
        ports.iter().map(|(port, address)| Port::at(*port, address.parse().unwrap())).collect()
    }

    fn named(port: u16, name: &str, script: Option<&str>) -> Port {
        Port {
            port,
            address: "127.0.0.1".parse().unwrap(),
            program: Some(Program { name: name.into(), script: script.map(str::to_string) }),
        }
    }

    #[test]
    fn each_port_is_one_chip_saying_where_its_forward_listens_when_elsewhere() {
        let build = MachineId::of(&fingerprint(3));
        let catalog = Catalog::shipped();
        let forwards = Forwards { told: Some(vec![forward(3000, 3000), forward(5173, 5174)]) };
        let ports = listening(&[(3000, "127.0.0.1"), (3000, "::1"), (5173, "127.0.0.1"), (8080, "0.0.0.0")]);
        let chips = port_chips(&ports, &build, &forwards, &catalog);
        let texts: Vec<String> = chips.iter().map(PortChip::text).collect();
        assert_eq!(texts, ["3000 ↗", "5173 → 5174 ↗", "8080 ↗"]);
        // Another machine's forwards of the same ports aren't its.
        let other = MachineId::of(&fingerprint(4));
        assert!(port_chips(&ports, &other, &forwards, &catalog).iter().all(|c| c.local.is_none()));
    }

    #[test]
    fn agent_harness_ports_are_hidden_unless_manually_forwarded_and_dev_ports_sort_first() {
        let build = MachineId::of(&fingerprint(3));
        let catalog = Catalog::shipped();
        let agent = catalog.agents().next().expect("catalog ships agents").matches[0].as_str();
        let ports = vec![
            named(39739, agent, None),
            named(43751, "node", Some(agent)),
            named(49999, "node", Some("vite")),
            named(8765, "python3", None),
        ];
        let chips = port_chips(&ports, &build, &Forwards::default(), &catalog);
        assert_eq!(
            chips,
            [
                PortChip { port: 8765, local: None, program: Some("python3".into()) },
                PortChip { port: 49999, local: None, program: Some("vite".into()) },
            ]
        );
        assert_eq!(chips[0].tooltip("desktop").in_english(), "Open port 8765 (python3) of desktop");
        assert_eq!(chips[1].tooltip("desktop").in_english(), "Open port 49999 (vite) of desktop");

        // Manually forwarding a harness port brings it back as an active chip.
        let forwards = Forwards { told: Some(vec![forward(39739, 39739)]) };
        let chips = port_chips(&ports, &build, &forwards, &catalog);
        let port_nums: Vec<u16> = chips.iter().map(|c| c.port).collect();
        assert_eq!(port_nums, [8765, 39739, 49999]);
    }

    #[test]
    fn past_two_the_first_is_drawn_and_the_rest_are_in_the_menu() {
        let chip = |port| PortChip { port, local: None, program: None };
        let two = [chip(3000), chip(5173)];
        assert_eq!((drawn(&two), in_menu(&two), more_text(&two)), (&two[..], &[][..], None));
        let three = [chip(3000), chip(5173), chip(8080)];
        assert_eq!((drawn(&three), in_menu(&three)), (&three[..1], &three[1..]));
        assert_eq!(more_text(&three).as_deref(), Some("+2"));
        assert_eq!(drawn(&[]), &[]);
    }
}
