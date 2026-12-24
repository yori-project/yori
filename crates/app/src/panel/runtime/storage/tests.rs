use super::{
    store::Store,
    vault::{NONCE, STATE, Vault},
    *,
};
use zeroize::Zeroizing;

#[test]
fn one_writer_authenticated_recovery_and_no_silent_reset() {
    let root = std::env::temp_dir().join(format!("yori-panel-test-{}", std::process::id()));
    assert!(!root.exists());
    let directory = Directory::lock(root.clone()).unwrap();
    assert!(Directory::lock(root.clone()).is_err());
    let key = |_| Ok(Zeroizing::new(vec![17; 32]));
    let (vault, mut state) = Vault::open(&directory, "sample/main", key).unwrap();
    state.fields.push(crate::panel::protocol::Field { id: 1, value: "draft\nbody".into() });
    state.state = "record".into();
    vault.save(&directory, &state).unwrap();
    let one = directory.read(STATE).unwrap().unwrap();
    assert!(!one.windows(5).any(|w| w == b"draft"));
    vault.save(&directory, &state).unwrap();
    assert_ne!(one, directory.read(STATE).unwrap().unwrap());
    assert!(directory.replace(STATE, b"bad", 0o600, |_| Err(says::not_notarised())).is_err());
    drop(directory);
    let dir = Directory::lock(root.clone()).unwrap();
    assert_eq!(Vault::open(&dir, "sample/main", key).unwrap().1.fields, state.fields);
    assert!(Vault::open(&dir, "sample/main", |_| Ok(Zeroizing::new(vec![18; 32]))).is_err());
    assert!(
        Vault::open(&dir, "sample/main", |exists| {
            assert!(exists);
            Err(says::no_key())
        })
        .is_err()
    );
    assert!(Vault::open(&dir, "sample/other", key).is_err());
    vault.seal(&dir, br#"{"title":"paper","text":"draft","state":"record"}"#.to_vec()).unwrap();
    let legacy = dir.read(STATE).unwrap().unwrap();
    for _ in 0..2 {
        assert!(Vault::open(&dir, "sample/main", key).is_err());
        assert_eq!(dir.read(STATE).unwrap().unwrap(), legacy);
    }
    vault.seal(&dir, br#"{"api":5,"fields":[],"state":"saved"}"#.to_vec()).unwrap();
    let newer = dir.read(STATE).unwrap().unwrap();
    assert!(Vault::open(&dir, "sample/main", key).unwrap().1.opening().is_err());
    assert_eq!(dir.read(STATE).unwrap().unwrap(), newer);
    let mut corrupt = one;
    corrupt[NONCE] ^= 1;
    fs::write(dir.path(STATE), &corrupt).unwrap();
    assert!(Vault::open(&dir, "sample/main", key).is_err());
    assert_eq!(dir.read(STATE).unwrap().unwrap(), corrupt);
    std::os::unix::fs::symlink(dir.path(STATE), dir.path("alias")).unwrap();
    assert!(dir.read("alias").is_err());
    drop(dir);
    fs::remove_dir_all(root).unwrap();
}

#[cfg(target_os = "linux")]
#[test]
fn stalled_guest_close_preserves_the_draft_and_reaps_the_child() {
    use super::super::{BWRAP, Sandbox, next_action, opening};
    use crate::panel::{
        Session, Work, Workers,
        protocol::{API, Action, Field, Request},
    };
    use std::{
        sync::{Arc, mpsc},
        time::{Duration, Instant},
    };
    let root = std::env::temp_dir().join(format!("panel-drain-{}", std::process::id()));
    let directory = Directory::lock(root.clone()).unwrap();
    let key = |_| Ok(Zeroizing::new(vec![12; 32]));
    let (vault, mut current) = Vault::open(&directory, "example", key).unwrap();
    let (sender, requests) = mpsc::sync_channel(3);
    let fields = vec![Field { id: 1, value: "last accepted".into() }];
    let latest = super::super::Latest::default();
    *latest.lock().unwrap() = super::super::Draft::Queued(fields.clone());
    let (ready, started) = mpsc::channel();
    let (done, finished) = mpsc::channel();
    let mut session = Session { instance: Arc::new(()), sender: Some(sender), worker: None, latest: latest.clone() };
    session.worker = Some(std::thread::spawn(move || {
        let mut sandbox =
            Sandbox::launch(include_bytes!("../../../../tests/fixtures/isolation-x86_64-unknown-linux-musl"), BWRAP)
                .unwrap();
        let mut store = Some(Store::encrypted(directory, "example", vault));
        assert!(matches!(
            next_action(&requests, &latest, &mut current, &mut store, || false),
            Ok(Some(Work::Submit(_)))
        ));
        ready.send(sandbox.0.id()).unwrap();
        let result = sandbox.exchange(b"stall\n", Instant::now() + Duration::from_millis(500));
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert!(opening(&requests).is_err());
        done.send(()).unwrap();
    }));
    assert!(session.send(Work::SaveDraft));
    let mut stage = session.submit(Work::Submit(Request {
        api: API,
        turn: 1,
        action: Action::Submit { id: 1 },
        fields: fields.clone(),
        state: String::new(),
    }));
    let mut workers = Workers::default();
    workers.track(&mut stage);
    let pid = started.recv_timeout(Duration::from_secs(5)).unwrap();
    let start = Instant::now();
    drop(stage);
    assert!(start.elapsed() < Duration::from_millis(200));
    workers.finish();
    finished.try_recv().unwrap();
    // SAFETY: nonblocking status check on our own child.
    assert_eq!(unsafe { libc::waitpid(pid as _, std::ptr::null_mut(), libc::WNOHANG) }, -1);
    assert_eq!(io::Error::last_os_error().raw_os_error(), Some(libc::ECHILD));
    let directory = Directory::lock(root.clone()).unwrap();
    let (_, restored) = Vault::open(&directory, "example", key).unwrap();
    assert_eq!(restored.fields, fields);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn supervisor_stop_preserves_save_revoke_and_remove_order() {
    use crate::panel::{Session, Work, protocol::Field};
    use std::sync::mpsc;

    let root = std::env::temp_dir().join(format!("panel-stop-{}", std::process::id()));
    let key = |_| Ok(Zeroizing::new(vec![17; 32]));
    for revoke_first in [false, true] {
        let directory = Directory::lock(root.clone()).unwrap();
        let (vault, mut current) = Vault::open(&directory, "example", key).unwrap();
        let mut store = Some(Store::encrypted(directory, "example", vault));
        let (sender, requests) = mpsc::sync_channel(3);
        let session =
            Session { instance: Default::default(), sender: Some(sender), worker: None, latest: Default::default() };
        let fields = vec![Field { id: 1, value: "accepted".into() }];
        *session.latest.lock().unwrap() = super::super::Draft::Queued(fields.clone());
        if revoke_first {
            assert!(session.send(Work::RevokeStorage));
        }
        assert!(session.send(Work::SaveDraft));
        if !revoke_first {
            assert!(session.send(Work::RevokeStorage));
        }
        assert!(session.send(Work::Remove));
        let result = super::super::drain_stopped(&requests, &session.latest, &mut current, &mut store);
        assert!(matches!(result, Ok(Some(Work::Remove))));
        assert!(!session.send(Work::Remove));
        assert!(store.is_none());
        let directory = Directory::lock(root.clone()).unwrap();
        let (_, restored) = Vault::open(&directory, "example", key).unwrap();
        assert_eq!(restored.fields, if revoke_first { vec![] } else { fields });
        drop(directory);
        fs::remove_dir_all(&root).unwrap();
    }
}
