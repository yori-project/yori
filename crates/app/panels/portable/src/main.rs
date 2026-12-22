use std::process::ExitCode;

fn main() -> ExitCode {
    // Never forward a diagnostic containing guest-controlled names or panel inputs.
    match panel_runner::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
