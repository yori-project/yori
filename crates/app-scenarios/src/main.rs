//! `yori-app-scenario`: list the app's scenarios, or run some of them, with
//! the app's end (`yori_app_scenarios::end`) through the core's runner
//! (`yori_scenario::runner::command_line`, whose doc says the exit codes).

use std::process::ExitCode;

fn main() -> ExitCode {
    yori_scenario::runner::command_line(yori_app_scenarios::end())
}
