//! `yori-app-install`: what `just install` runs to
//! install the app it built. It is run from the build and
//! never installed itself.
//!
//! ```text
//! yori-app-install [--real] check <install folder>
//! yori-app-install [--real] app <built yori-app> <install folder>
//! yori-app-install [--real] running <install folder>
//! yori-app-install bundle <built yori-app> <built yori> <out folder>
//! yori-app-install stage-linux <built yori-app> <built yori> <out root>
//! yori-app-install deb-control <arch> <installed-kib> <min-glibc>
//! yori-app-install rpm-spec <stage root> <license dir>
//!
//! --real   The folders given are your real setup, not a trial install:
//!          install there even outside the defaults (a relative or empty
//!          folder is still refused)
//! ```
//!
//! `check` says whether an install into that folder may go ahead as far as
//! the app's own folders go: in a trial install (the install folder,
//! `YORI_HOME` or `HOME` not the default) each of them must be given, none
//! a real one (`install::places`); the `yori` being installed checks its
//! own; `just install --real` passes `--real` to every step. A real
//! install, said or not, updates the agents' instructions in HOME; a trial
//! never does. `app` installs it: on Linux the icons
//! and launcher in `$XDG_DATA_HOME` (else `~/.local/share`), then the
//! binary in the install folder beside `yori`; on macOS `Yori.app` in
//! `$YORI_APPS_DIR` (else `~/Applications`), signed ad hoc. `running`
//! exits 0 when an app answers on its automation socket (in
//! `$YORI_APP_HOME`, else the app's own default) within a second, 1 when
//! none does.

use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;
use yori_app::install::{self, places};
use yori_install_folders::check::Asked;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn places_for(bin_dir: &Path, asked: Asked) -> Result<places::Places, String> {
    places::places(|name| std::env::var_os(name), bin_dir, places::Platform::current(), asked)
}

fn install_app(built: &Path, bin_dir: &Path, asked: Asked) -> Result<(), String> {
    let places = places_for(bin_dir, asked)?;
    let yori = std::path::absolute(bin_dir.join("yori")).map_err(|e| format!("{}: {e}", bin_dir.display()))?;
    match places::Platform::current() {
        places::Platform::Mac => {
            let done = install::install_bundle(built, &places.apps_dir, VERSION, &yori, &install::sign_ad_hoc)
                .map_err(|e| format!("installing the app: {e}"))?;
            let replaced = if done.replaced { " (replaced the one there)" } else { "" };
            println!("installed Yori {VERSION} to {}{replaced}, signed ad hoc", done.app.display());
        }
        places::Platform::Linux => {
            let done = install::install_linux(built, bin_dir, &places.data_dir)
                .map_err(|e| format!("installing the app: {e}"))?;
            if let Some(launcher) = done.launcher {
                println!("added Yori's launcher, {}", launcher.display());
            }
            let replaced = if done.replaced { " (replaced the one there)" } else { "" };
            println!("installed Yori {VERSION} to {}{replaced}", done.app.display());
        }
    }
    update_agents(&places);
    Ok(())
}

fn update_agents(places: &places::Places) {
    if places.trial {
        return;
    }
    let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from).filter(|h| h.is_absolute()) else {
        return;
    };
    match install::agents::update_known_agents(&home, |name| std::env::var_os(name)) {
        Ok(updated) if !updated.is_empty() => {
            println!("updated helper-shell instructions for {}", updated.join(", "));
        }
        Ok(_) => {}
        Err(why) => eprintln!("yori-app-install: updating known agents: {why}"),
    }
    match install::agent_settings::update_agent_settings(&home, |name| std::env::var_os(name)) {
        Ok(updated) if !updated.is_empty() => {
            println!("updated agent settings for {}", updated.join(", "));
        }
        Ok(_) => {}
        Err(why) => eprintln!("yori-app-install: updating agent settings: {why}"),
    }
}

fn build_bundle(built: &Path, yori: &Path, out_dir: &Path) -> Result<(), String> {
    let dest = install::build_portable_bundle(built, yori, out_dir, VERSION)
        .map_err(|e| format!("building the bundle: {e}"))?;
    println!("built Yori {VERSION} bundle at {}", dest.display());
    Ok(())
}

fn stage_linux(built: &Path, yori: &Path, out_root: &Path) -> Result<(), String> {
    let dest =
        install::stage_linux_package(built, yori, out_root).map_err(|e| format!("staging the Linux package: {e}"))?;
    println!("staged Yori {VERSION} Linux root at {}", dest.display());
    Ok(())
}

fn print_deb_control(arch: &OsString, kib: &OsString, min_glibc: &OsString) -> Result<(), String> {
    let arch = install::LinuxArch::parse(arch.to_str().ok_or("arch isn't UTF-8")?)?;
    let kib: u64 =
        kib.to_str().ok_or("installed-kib isn't UTF-8")?.parse().map_err(|e| format!("parsing installed-kib: {e}"))?;
    let min_glibc = min_glibc.to_str().ok_or("min-glibc isn't UTF-8")?;
    let text = install::deb_control(VERSION, arch, kib, min_glibc).map_err(|e| format!("deb control: {e}"))?;
    print!("{text}");
    Ok(())
}

fn print_rpm_spec(stage_root: &Path, license_dir: &Path) -> Result<(), String> {
    let text = install::rpm_spec(VERSION, stage_root, license_dir).map_err(|e| format!("rpm spec: {e}"))?;
    print!("{text}");
    Ok(())
}

const USAGE: &str = "usage: yori-app-install [--real] check <install folder> \
    | app <built yori-app> <install folder> | running <install folder> \
    | bundle <built yori-app> <built yori> <out folder> \
    | stage-linux <built yori-app> <built yori> <out root> \
    | deb-control <arch> <installed-kib> <min-glibc> \
    | rpm-spec <stage root> <license dir>";

fn run_command(args: &[OsString], asked: Asked) -> Result<(), String> {
    match (args.first().and_then(|a| a.to_str()), args.len()) {
        (Some("check"), 2) => places_for(Path::new(&args[1]), asked).map(|_| ()),
        (Some("app"), 3) => install_app(Path::new(&args[1]), Path::new(&args[2]), asked),
        (Some("bundle"), 4) => build_bundle(Path::new(&args[1]), Path::new(&args[2]), Path::new(&args[3])),
        (Some("stage-linux"), 4) => stage_linux(Path::new(&args[1]), Path::new(&args[2]), Path::new(&args[3])),
        (Some("deb-control"), 4) => print_deb_control(&args[1], &args[2], &args[3]),
        (Some("rpm-spec"), 3) => print_rpm_spec(Path::new(&args[1]), Path::new(&args[2])),
        _ => Err(USAGE.to_string()),
    }
}

fn main() -> ExitCode {
    let (asked, args) = said_real(std::env::args_os().skip(1).collect());
    if args.first().and_then(|a| a.to_str()) == Some("running") && args.len() == 2 {
        return match places_for(Path::new(&args[1]), asked) {
            Ok(p) if install::app_answers(&p.app_home.join("app.sock")) => ExitCode::SUCCESS,
            _ => ExitCode::FAILURE,
        };
    }
    match run_command(&args, asked) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) if why == USAGE => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
        Err(why) => {
            eprintln!("yori-app-install: {why}");
            ExitCode::FAILURE
        }
    }
}

/// The arguments without `--real`, wherever it is, and whether it was given.
fn said_real(mut args: Vec<OsString>) -> (Asked, Vec<OsString>) {
    let given = args.len();
    args.retain(|arg| arg != "--real");
    let asked = if args.len() < given { Asked::Real } else { Asked::Decide };
    (asked, args)
}
