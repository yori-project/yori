use super::*;
use crate::language::InEnglish as _;
use crate::model::machines::tests_support::fingerprint;

/// Build's (fingerprint 3) `port`, forwarded here at `local`.
pub(crate) fn forward(port: u16, local: u16) -> Forward {
    Forward { machine: "build".into(), fingerprint: fingerprint(3), port, local, listening: true }
}

#[test]
fn the_forwards_held_are_found_by_machine_and_port() {
    let build = MachineId::of(&fingerprint(3));
    let other = MachineId::of(&fingerprint(4));
    let mut forwards = Forwards::default();
    assert!(forwards.list().is_empty(), "none while the daemon hasn't told");
    forwards.told = Some(vec![forward(3000, 3000), forward(5173, 5174)]);
    assert_eq!(forwards.of(&build, 5173).map(|f| f.local), Some(5174));
    assert_eq!(forwards.of(&build, 8080), None);
    assert_eq!(forwards.of(&other, 3000), None, "another machine's 3000 isn't build's");
    assert_eq!(forwards.of_machine(&build).count(), 2);
    assert_eq!(forward_text(&forwards.list()[1]), "5173 → localhost:5174");
}

#[test]
fn a_port_is_a_number_from_1_to_65535() {
    assert_eq!(port_number("3000"), Ok(3000));
    assert_eq!(port_number("65535"), Ok(65535));
    for not in ["0", "65536", "", "30a", "-1", " 3000"] {
        assert_eq!(
            port_number(not).in_english(),
            Err(format!("{not:?} isn't a port: a port is a number from 1 to 65535"))
        );
    }
}

#[test]
fn a_forward_asked_for_and_unanswered_is_told_to_its_asker() {
    let build = MachineId::of(&fingerprint(3));
    let open = ForwardsEffect::Open { machine: build.clone(), port: 3000, asker: Asker::Card };
    assert_eq!(
        open.unanswered("not connected to the daemon".into()),
        ForwardsNotice::Opened {
            machine: build.clone(),
            port: 3000,
            asker: Asker::Card,
            result: Err("not connected to the daemon".into())
        }
    );
    let stop = ForwardsEffect::Stop { machine: build.clone(), port: 3000, asker: Asker::Command };
    assert!(matches!(stop.unanswered("gone".into()), ForwardsNotice::Stopped { result: Err(_), .. }));
}

#[test]
fn a_page_here_is_at_localhost() {
    assert_eq!(page_here(3001), "http://localhost:3001");
}
