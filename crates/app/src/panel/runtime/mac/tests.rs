//! Run the native launcher with ephemeral keys and controlled assets.
use super::super::storage::vault::Vault;
use super::*;
use crate::language::messages::extensions as says;
use std::io;
use std::time::Instant;
use zeroize::Zeroizing;

mod cpu;

fn only_guest(supervisor: u32) -> libc::pid_t {
    let mut children = [0 as libc::pid_t; 2];
    // SAFETY: the kernel may write at most two child identifiers to this buffer.
    let count = unsafe {
        libc::proc_listchildpids(supervisor as _, children.as_mut_ptr().cast(), std::mem::size_of_val(&children) as _)
    };
    assert_eq!(count, 1, "supervisor must own exactly one guest");
    assert!(children[0] > 0);
    children[0]
}

#[test]
fn confined_packages_restore_private_drafts_offline() {
    let root = std::env::temp_dir().join(format!("yori-native-test-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let key = |_| Ok(Zeroizing::new(vec![42; 32]));
    let packages = crate::panel::package::fixtures();
    let ids: std::collections::BTreeSet<_> = packages.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["notebook", "results"].into_iter().collect());
    for package in packages {
        let path = root.join(&package.id);
        let directory = Directory::lock(path.clone()).unwrap();
        let bytes =
            std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(&package.asset))
                .unwrap();
        cache::install(&directory, package.digest.as_str(), |_| Ok(bytes), |_| Ok(())).unwrap();
        drop(directory);
        let mut previous = None;
        for pass in 0..2 {
            let directory = Directory::lock(path.clone()).unwrap();
            let (vault, snapshot) = Vault::open(&directory, package.account(), key).unwrap();
            if let Some(expected) = previous.take() {
                assert_eq!(snapshot.fields, expected);
            }
            let installed = Installed { directory, package: &package };
            let (sender, requests) = std::sync::mpsc::sync_channel(1);
            let executable = installed.verified_executable(&requests).unwrap();
            drop(sender);
            assert!(installed.launch(&requests).is_err());
            let deadline = Instant::now() + super::super::WITHIN;
            let mut sandbox = Supervisor::launch(&executable).unwrap();
            let view = sandbox.turn(snapshot.opening().unwrap(), deadline).unwrap();
            let child = only_guest(sandbox.process().id());
            assert_reaped(sandbox);
            assert_gone(child);
            let mut saved = snapshot;
            saved.accept(&view).unwrap();
            if package.id == "notebook" {
                assert!(!saved.fields.is_empty());
            }
            if pass == 0
                && let Some(field) = saved.fields.first_mut()
            {
                field.value = "Garden".into();
            }
            vault.save(&installed.directory, &saved).unwrap();
            previous = Some(saved.fields);
        }
    }
    std::fs::remove_dir_all(&root).unwrap();
}

fn assert_gone(pid: libc::pid_t) {
    // SAFETY: signal zero queries existence without sending a signal.
    assert_eq!(unsafe { libc::kill(pid, 0) }, -1);
    assert_eq!(io::Error::last_os_error().raw_os_error(), Some(libc::ESRCH));
}

fn assert_reaped(mut sandbox: Supervisor) {
    let pid = sandbox.process().id() as libc::pid_t;
    drop(sandbox);
    // SAFETY: query only this test's direct child and do not request a status buffer.
    let result = unsafe { libc::waitpid(pid, std::ptr::null_mut(), libc::WNOHANG) };
    assert_eq!(result, -1);
    assert_eq!(io::Error::last_os_error().raw_os_error(), Some(libc::ECHILD));
}

#[test]
fn an_intact_test_signature_cannot_authorize_distribution() {
    let manifest = include_bytes!("../../../../tests/fixtures/releases/notebook-aarch64-apple-darwin.json");
    let package = Package::verified(manifest, Source::Signed, None).unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(&package.asset);
    assert!(
        std::process::Command::new("/usr/bin/codesign")
            .args(["--verify", "--strict", "--all-architectures"])
            .arg(&path)
            .status()
            .unwrap()
            .success()
    );
    let (sender, requests) = std::sync::mpsc::sync_channel(1);
    let check = || verify(&package, &path, &package.team, &requests);
    assert_eq!(check(), Err(says::not_notarised()));
    drop(sender);
    assert_eq!(check(), Err(says::stopped()));
}
