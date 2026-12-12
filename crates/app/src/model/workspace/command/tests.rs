use crate::model::commands::Command;
use crate::model::workspace::tests::connected_one;

#[test]
fn every_command_reaches_its_familys_handler() {
    // A command routed to a family that doesn't handle it panics there.
    let (mut w, _) = connected_one();
    for command in Command::all() {
        let _ = w.command(command, &[]);
    }
}
