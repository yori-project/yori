use super::*;
use crate::model::persist::{STATE_FILE, Saved, Saver, Store};

fn saved() -> Saved {
    serde_json::from_str(include_str!("../../../golden/0.1.1/layout.json")).unwrap()
}

#[test]
fn the_last_save_is_on_the_disk_before_another_app_can_have_the_state_and_a_reopened_one_can() {
    let folder = std::env::temp_dir().join(format!("yori-app-shutdown-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let another = || StateLock::take(&folder, Duration::ZERO);
    let lock = another().unwrap();
    let saver = Saver::start(Store::open(&folder).store, |_| ()).unwrap();
    saver.save(saved());
    let end = || {
        assert!(another().is_err(), "not while the last save is under way");
        drop(saver);
        assert!(folder.join(STATE_FILE).exists(), "the last save is on the disk");
        assert!(another().is_err(), "nor before everything has ended");
    };
    let reopened = let_go(end, lock, another);
    assert!(reopened.is_ok(), "the app started in its place has the state at once");
    std::fs::remove_dir_all(&folder).unwrap();
}
