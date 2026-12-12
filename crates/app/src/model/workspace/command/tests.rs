use super::super::tests::connected;
use super::*;

#[test]
fn every_command_is_run_by_one_of_the_groups() {
    // One model for all: a group takes its own commands whatever state
    // the ones before left (a question open, a window more).
    let mut w = connected(None, vec![]);
    // A command routed to a group that doesn't run it reaches that
    // group's last arm, which panics.
    for command in Command::all() {
        let _ = w.command(command, &[]);
    }
}
