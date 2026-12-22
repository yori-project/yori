//! `yori-app`: the desktop app's binary, kept apart from
//! `yori` so the command line and servers never link a UI.
//! `yori-app --version` says which build it is and opens nothing (the
//! install recipe checks a build with it).

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    if let Some(status) = yori_app::panel_supervisor() {
        std::process::exit(status);
    }
    if std::env::args_os().nth(1).is_some_and(|a| a == "--version") {
        attach_parent_console();
        println!("yori-app {}", yori_version::Version::parse(yori_version::stamped!()).shown());
        return;
    }
    yori_app::library_warnings::log_library_warnings();
    if let Err(why) = yori_app::ui::run() {
        attach_parent_console();
        eprintln!("yori-app: {why}");
        std::process::exit(1);
    }
}

/// On Windows release builds (`windows_subsystem = "windows"`), attach to the
/// caller's console when printing `--version` or a startup error so CLI/CI
/// invocations see the output without flashing a console on Explorer launch.
#[cfg(windows)]
fn attach_parent_console() {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // SAFETY: best-effort attachment to the parent console; failure is ignored
    // when launched from Explorer without a parent console.
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_parent_console() {}
