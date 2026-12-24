use super::*;
use crate::model::catalog::Catalog;

#[test]
fn handover_uses_the_detected_absolute_command_without_a_login_shell() {
    let catalog = Catalog::shipped();
    let entry = catalog.agents().next().unwrap();
    let detect = entry.detect.clone().unwrap();
    let mut installed = Installed {
        shell: Some("/bin/zsh".into()),
        paths: [(detect.clone(), "/opt/tools/fixture-agent".into())].into(),
    };
    let command = command_argv(entry, &installed, None).unwrap();
    assert_eq!(command[0], "/opt/tools/fixture-agent");
    assert_eq!(command[1..], entry.start[1..]);
    assert_eq!(start_argv(entry, &installed, None).unwrap()[5..], command);
    installed.paths.insert(detect, "fixture-agent".into());
    assert!(command_argv(entry, &installed, None).is_none());
}
