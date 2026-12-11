//! `yori-app`: the desktop app's binary, kept apart from
//! `yori` so the command line and servers never link a UI.
//! `yori-app --version` says which build it is and opens nothing (the
//! install recipe checks a build with it).

fn main() {
    if std::env::args_os().nth(1).is_some_and(|a| a == "--version") {
        println!("yori-app {}", yori_version::Version::parse(yori_version::stamped!()).shown());
        return;
    }
    yori_app::library_warnings::log_library_warnings();
    if let Err(why) = yori_app::ui::run() {
        eprintln!("yori-app: {why}");
        std::process::exit(1);
    }
}
