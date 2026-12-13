//! A pane's port chips (client.md, Pane bar): the ports its terminal's
//! programs listen on, as its machine's daemon tells them, each opened in
//! the browser with one click; through a forward on another machine, where
//! a chip says the port here when it differs.

use super::super::forwards::Forwards;
use super::super::machines::MachineId;
use yori_client::Port;

/// The most chips a bar draws; past it, the first and "+N", whose menu has
/// the rest.
pub const PORTS_DRAWN: usize = 2;

/// A port a pane's program listens on, as its chip says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PortChip {
    /// The port on the pane's machine.
    pub port: u16,
    /// Where its forward listens here, when it is forwarded at another
    /// port.
    pub local: Option<u16>,
}

impl PortChip {
    /// As drawn: `3000 ↗`, or `3000 → 3001 ↗` forwarded at another port.
    pub fn text(self) -> String {
        match self.local {
            Some(local) => format!("{} → {local} ↗", self.port),
            None => format!("{} ↗", self.port),
        }
    }
}

/// The chips of a terminal on `machine` listening on `ports` (sorted, a
/// port once for each address it listens at), each once; `forwards`
/// says where each forwarded one listens here.
pub fn port_chips(ports: &[Port], machine: &MachineId, forwards: &Forwards) -> Vec<PortChip> {
    let mut chips: Vec<PortChip> = Vec::new();
    for p in ports {
        if chips.last().is_some_and(|c| c.port == p.port) {
            continue;
        }
        let local = forwards.of(machine, p.port).map(|f| f.local).filter(|local| *local != p.port);
        chips.push(PortChip { port: p.port, local });
    }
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
        ports.iter().map(|(port, address)| Port { port: *port, address: address.parse().unwrap() }).collect()
    }

    #[test]
    fn each_port_is_one_chip_saying_where_its_forward_listens_when_elsewhere() {
        let build = MachineId::of(&fingerprint(3));
        let forwards = Forwards { told: Some(vec![forward(3000, 3000), forward(5173, 5174)]) };
        let ports = listening(&[(3000, "127.0.0.1"), (3000, "::1"), (5173, "127.0.0.1"), (8080, "0.0.0.0")]);
        let chips = port_chips(&ports, &build, &forwards);
        let texts: Vec<String> = chips.iter().map(|c| c.text()).collect();
        assert_eq!(texts, ["3000 ↗", "5173 → 5174 ↗", "8080 ↗"]);
        // Another machine's forwards of the same ports aren't its.
        let other = MachineId::of(&fingerprint(4));
        assert!(port_chips(&ports, &other, &forwards).iter().all(|c| c.local.is_none()));
    }

    #[test]
    fn past_two_the_first_is_drawn_and_the_rest_are_in_the_menu() {
        let chip = |port| PortChip { port, local: None };
        let two = [chip(3000), chip(5173)];
        assert_eq!((drawn(&two), in_menu(&two), more_text(&two)), (&two[..], &[][..], None));
        let three = [chip(3000), chip(5173), chip(8080)];
        assert_eq!((drawn(&three), in_menu(&three)), (&three[..1], &three[1..]));
        assert_eq!(more_text(&three).as_deref(), Some("+2"));
        assert_eq!(drawn(&[]), &[]);
    }
}
