use super::*;
use crate::language::messages::extensions as says;

#[test]
fn only_a_missing_ticket_on_a_verified_portable_helper_allows_a_lookup() {
    use TicketPolicy::{CachedOnly, PortableHelper};
    let team = "TEST123456";
    let full = trust::requirement(team);
    let identity = full.strip_suffix(" and notarized").unwrap();
    let local = (full.as_str(), false);
    let signer = (identity, false);
    let lookup = (full.as_str(), true);
    for (policy, exits, checks, accepted) in [
        (PortableHelper, vec![0], vec![local], true),
        (CachedOnly, vec![3], vec![local], false),
        (PortableHelper, vec![1], vec![local], false),
        (PortableHelper, vec![2], vec![local], false),
        (PortableHelper, vec![3, 3], vec![local, signer], false),
        (PortableHelper, vec![3, 0, 3], vec![local, signer, lookup], false),
        (PortableHelper, vec![3, 0, 1], vec![local, signer, lookup], false),
        (PortableHelper, vec![3, 0, 0], vec![local, signer, lookup], true),
    ] {
        let mut expected = checks.into_iter().zip(exits);
        let result = verify_ticket(Path::new("/pending"), team, policy, |command| {
            let ((rule, fetch), exit) = expected.next().expect("unexpected verification");
            let mut args = vec!["--verify", "--strict", "--all-architectures"];
            if fetch {
                args.push("--check-notarization");
            }
            args.extend([rule, "/pending"]);
            assert_eq!(command.get_program(), "/usr/bin/codesign");
            assert!(command.get_args().eq(args));
            Ok(exit)
        });
        assert_eq!(result.is_ok(), accepted);
        assert!(expected.next().is_none());
    }
}

#[test]
fn an_expired_deadline_or_closed_panel_stops_verification() {
    let (sender, requests) = std::sync::mpsc::sync_channel(1);
    let mut command = Command::new("/usr/bin/true");
    assert_eq!(run_check(&mut command, &requests, Instant::now()), Err(says::not_notarised()));
    drop(sender);
    assert_eq!(run_check(&mut command, &requests, Instant::now() + Duration::from_secs(1)), Err(says::stopped()));
}
