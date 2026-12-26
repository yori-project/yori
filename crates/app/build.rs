//! Stamps the version `yori-app` says: this package's own version and the
//! commit its folder is at (`yori_version::stamp`), and embeds the portable
//! panel runner a `panels` build is given. Makes a function for each text
//! of the English language pack (`build/messages.rs`).

#[cfg(feature = "distributed-panels")]
mod distribution;
#[path = "build/messages.rs"]
mod messages;

use std::{env, fs, path::PathBuf};

const RUNNER: &str = "YORI_PANEL_RUNNER";
const PIN: &str = "YORI_PANEL_RUNNER_SHA256";

fn main() {
    yori_version::stamp();
    embed_runner();
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    messages::generate(&out);
}

/// Write the runner and its independent pin for `panel/runtime/runner.rs`,
/// which checks one against the other before every launch.
fn embed_runner() {
    for name in [RUNNER, PIN] {
        println!("cargo::rerun-if-env-changed={name}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    #[cfg(feature = "distributed-panels")]
    let given = Some(distribution::runner(&out));
    #[cfg(not(feature = "distributed-panels"))]
    let given = development_runner();
    let source = match given {
        None => "None".to_owned(),
        Some((bytes, pin)) => {
            fs::write(out.join("panel-runner"), bytes).expect("copy the panel runner");
            format!("Some((include_bytes!(concat!(env!(\"OUT_DIR\"), \"/panel-runner\")), {pin:?}))")
        }
    };
    fs::write(out.join("panel-runner.rs"), source).expect("describe the panel runner");
}

#[cfg(not(feature = "distributed-panels"))]
fn development_runner() -> Option<(Vec<u8>, String)> {
    env::var_os("CARGO_FEATURE_PANELS")?;
    match (env::var_os(RUNNER), env::var(PIN).ok()) {
        (None, None) => None,
        (Some(path), Some(pin)) => {
            let path = PathBuf::from(path);
            assert!(path.is_absolute(), "{RUNNER} must be an absolute path");
            println!("cargo::rerun-if-changed={}", path.display());
            let bytes = fs::read(&path).unwrap_or_else(|why| panic!("cannot read {RUNNER}: {why}"));
            Some((bytes, pin))
        }
        _ => panic!("set both {RUNNER} and {PIN}, or neither"),
    }
}
