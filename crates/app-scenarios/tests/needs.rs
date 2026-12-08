//! `yori-app-scenario needs`: it asks for the static Linux build for
//! servers (`server`) when a selected scenario reaches a server, Docker
//! answers and `YORI_BIN` is a local build (a released one sends its
//! release's build), and for nothing otherwise. Docker and `yori` here are
//! stand-ins, Docker on the runner's `PATH`, that answer as each case says,
//! so each runs the same on every host.

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn needs_says_server_for_a_scenario_with_a_server_where_docker_answers() {
    let out = needs(&["S-095"], Docker::Answers, Yori::Local);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "server\n");
}

#[test]
fn needs_says_nothing_for_a_scenario_without_a_server() {
    let out = needs(&["S-130"], Docker::Answers, Yori::Local);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "");
}

#[test]
fn needs_says_nothing_where_docker_does_not_answer_as_the_scenario_would_skip() {
    let out = needs(&["S-095", "S-130"], Docker::Silent, Yori::Local);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "");
}

#[test]
fn needs_says_nothing_under_a_released_yori_which_sends_its_releases_build() {
    let out = needs(&["S-095"], Docker::Answers, Yori::Released);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "");
}

#[test]
fn needs_refuses_an_id_this_end_does_not_hold() {
    let out = needs(&["S-004"], Docker::Answers, Yori::Local);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "");
}

/// What the stand-in `docker` does when asked its version.
#[derive(Clone, Copy, Debug)]
enum Docker {
    Answers,
    Silent,
}

/// What the stand-in `yori` `YORI_BIN` names is, by its `--version`.
#[derive(Clone, Copy, Debug)]
enum Yori {
    Local,
    Released,
}

/// `yori-app-scenario needs <args>`, with `docker` the stand-in `docker`
/// and `yori` the stand-in `YORI_BIN` names.
fn needs(args: &[&str], docker: Docker, yori: Yori) -> Output {
    let bin = stand_ins(docker, yori);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut paths = vec![bin.clone()];
    paths.extend(std::env::split_paths(&path));
    let out = Command::new(env!("CARGO_BIN_EXE_yori-app-scenario"))
        .arg("needs")
        .args(args)
        .env("PATH", std::env::join_paths(paths).unwrap())
        .env(yori_scenario::YORI_BIN, bin.join("yori"))
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&bin);
    out
}

/// A folder of its own holding a `docker` that does as `docker` says, and
/// a `yori` that says it is as `yori` says: its own for each call, as tests
/// of one process (`cargo test`) run at once and each deletes its folder
/// when done.
fn stand_ins(docker: Docker, yori: Yori) -> PathBuf {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let n = MADE.fetch_add(1, Ordering::Relaxed);
    let bin = std::env::temp_dir().join(format!("yori-docker-{docker:?}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&bin).unwrap();
    let script = match docker {
        Docker::Answers => "#!/bin/sh\necho 27.0.0\n",
        Docker::Silent => "#!/bin/sh\necho 'Cannot connect to the Docker daemon' >&2\nexit 1\n",
    };
    write_executable(&bin.join("docker"), script);
    let says = match yori {
        Yori::Local => "#!/bin/sh\necho 'yori 0.4.38 (a1b2c3d, local build)'\n",
        Yori::Released => "#!/bin/sh\necho 'yori 0.4.38 (a1b2c3d)'\n",
    };
    write_executable(&bin.join("yori"), says);
    bin
}

fn write_executable(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}
