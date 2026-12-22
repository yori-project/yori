use super::super::{Active, approval, browse, cache, discovery, signed};
use super::samples::{release, seal};
use super::{fixture::read, *};
use crate::panel::{
    package::{Approval, Scope, Source},
    protocol::{API, Action, Request, View},
};
use serde_json::{Value, json};
use std::{fs, path::PathBuf, sync::mpsc};

fn signed_by(publisher: u8, value: &Value) -> Result<Package> {
    Package::verified(&seal(value, publisher), Source::Signed, None)
}

#[test]
fn a_portable_manifest_is_exact() {
    assert!(signed_by(47, &release("v1.0.0")).unwrap().portable());
    for (field, value) in [
        ("team", "SAMPLE1234"),
        ("team", ""),
        ("source", "abc"),
        ("source", ""),
        ("asset", "native-aarch64-apple-darwin"),
        ("target", "aarch64-apple-darwin"),
        ("digest", "short"),
    ] {
        let mut bad = release("v1.0.0");
        bad[field] = json!(value);
        assert!(signed_by(47, &bad).is_err(), "{field} = {value}");
    }
}

#[test]
fn storage_never_crosses_native_publisher_or_plugin_boundaries() {
    let panel = signed_by(47, &release("v1.0.0")).unwrap();
    let mut changed = release("v1.0.1");
    assert_eq!(signed_by(47, &changed).unwrap().account(), panel.account());
    assert_ne!(signed_by(48, &changed).unwrap().account(), panel.account());
    changed["id"] = json!("another");
    assert_ne!(signed_by(47, &changed).unwrap().account(), panel.account());
    changed["id"] = json!("garden");
    changed.as_object_mut().unwrap().remove("source");
    changed["team"] = json!("SAMPLE1234");
    changed["target"] = json!("aarch64-apple-darwin");
    changed["asset"] = json!("garden-aarch64-apple-darwin");
    let native = signed_by(47, &changed).unwrap();
    assert_ne!(native.account(), panel.account());
    assert_eq!(native.runs_here(), cfg!(target_os = "macos"));
}

#[test]
fn module_is_bounded_data() {
    let empty = b"\0asm\x01\0\0\0";
    assert_eq!(frame(empty).unwrap(), b"\x08\0\0\0\0asm\x01\0\0\0");
    assert!(frame(b"native program").is_err());
    let mut oversize = empty.to_vec();
    oversize.resize(MAX_LINE - 3, 0);
    assert!(frame(&oversize).is_err());
}

fn scratch_home() -> PathBuf {
    let dir = PathBuf::from(std::env::var_os("YORI_APP_HOME").unwrap());
    assert!(dir.is_absolute() && crate::panel::fixture() && super::fixture::enabled());
    fs::create_dir(&dir).expect("supply a new scratch app home");
    dir
}

#[test]
#[ignore = "needs an independently pinned test catalogue and an unused scratch app home"]
fn catalog_install_offline_reopen_and_block() {
    let home = scratch_home();
    let respond = |file| fs::write(home.join("test-response.json"), read(file, signed::LIMIT).unwrap()).unwrap();
    fs::write(home.join("test-catalog.json"), read("catalog.json", MAX_LINE).unwrap()).unwrap();
    respond("listed.json");
    let catalog = browse().unwrap();
    assert!(catalog.available, "{}", catalog.status);
    let entry = &catalog.listed[0].package;
    assert_eq!(entry.approval, Approval::Unlisted);
    assert!(entry.grants.is_empty());
    let url = &entry.repository;
    let selected = discovery::inspect_choice(url, Some(entry)).unwrap();
    assert_eq!(selected.fingerprint, entry.fingerprint);
    respond("approvals.json");
    assert!(discovery::inspect_choice(url, Some(entry)).is_err());
    let approved = discovery::inspect(url).unwrap();
    assert_eq!(approved.approval, Approval::Approved);
    assert!(approved.grants.is_empty());
    open_and_edit(&approved, 1);

    let directory = cache::directory(&approved).unwrap();
    let original = directory.read(MODULE).unwrap().unwrap();
    directory.replace(MODULE, b"changed", 0o600, |_| Ok(())).unwrap();
    assert!(module(&directory, &approved).is_err());
    directory.replace(MODULE, &original, 0o600, |_| Ok(())).unwrap();
    drop(directory);
    fs::remove_file(home.join("test-response.json")).unwrap();
    let offline = discovery::inspect(url).unwrap();
    assert_eq!(offline.approval, Approval::Offline(true));
    open_and_edit(&offline, 1);

    respond("blocked.json");
    let blocked = discovery::inspect(url).unwrap();
    assert_eq!(blocked.approval, Approval::Blocked);
    assert!(approval::revalidate(&offline).is_err());
    super::super::remove_cache(&blocked).unwrap();
    assert!(cache::directory(&blocked).unwrap().read(MODULE).unwrap().is_none());
}

const NOTEBOOK: &str = "https://github.com/yori-project/yori-notebook-plugin";

#[test]
#[ignore = "standalone Notebook timing run with fresh scratch home and reviewed fixtures"]
fn notebook_round_trips() {
    scratch_home();
    let package = discovery::inspect(NOTEBOOK).unwrap();
    assert!(package.portable());
    open_and_edit(&package, 1000);
}

fn open_and_edit(package: &Package, saves: u64) {
    let (_sender, requests) = mpsc::sync_channel(1);
    let start = Instant::now();
    let _lease = discovery::preflight(package).unwrap();
    approval::revalidate(package).unwrap();
    let mut panel = Active::start(package, &requests).unwrap();
    let mut view = panel.sandbox.open(package, &mut panel.current, &requests).unwrap();
    let opened = start.elapsed();
    let mut times = vec![];
    for turn in 1..=saves {
        let mut fields = view.fields();
        let note = format!("Edit {turn}");
        fields[1].value.clone_from(&note);
        let request = Request { api: API, turn, action: Action::Submit { id: 1 }, fields, state: String::new() };
        let start = Instant::now();
        view = panel.sandbox.submit(request, &mut panel.current, None).unwrap();
        times.push(start.elapsed().as_micros());
        assert_eq!(view.fields()[1].value, note);
    }
    times.sort_unstable();
    println!("open_us={} save_p95_us={}", opened.as_micros(), times[(times.len() * 95).div_ceil(100) - 1]);
}

const NEW: u16 = 3;
const FIRST_CARD: u16 = 10;
const CAPACITY: u64 = 32;

/// Every note at its limit, in the text that grows most when encoded.
#[test]
#[ignore = "needs an independently pinned test catalogue and an unused scratch app home"]
fn a_full_notebook_saves_moves_and_reopens() {
    scratch_home();
    let mut package = discovery::inspect(NOTEBOOK).unwrap();
    package.grants.insert(Scope::Storage);
    let mut slowest = std::time::Duration::ZERO;
    let mut exchange = |panel: &mut Active, action, view: &View, note: bool| {
        let mut fields = view.fields();
        if note {
            fields[0].value = "\"".repeat(256);
            fields[1].value = "\\".repeat(8192);
        }
        let request = Request { api: API, turn: view.turn + 1, action, fields, state: String::new() };
        let start = Instant::now();
        let next = panel.sandbox.submit(request, &mut panel.current, panel.store.as_ref()).unwrap();
        slowest = slowest.max(start.elapsed());
        next
    };
    let (mut panel, mut view) = open(&package);
    for _ in 1..CAPACITY {
        view = exchange(&mut panel, Action::Submit { id: NEW }, &view, true);
    }
    view = exchange(&mut panel, Action::Move { item: FIRST_CARD, column: 2 }, &view, true);
    let (fields, state) = (view.fields(), panel.current.state.clone());
    assert!(state.len() > 512 * 1024, "{} bytes is not a full notebook", state.len());
    drop(panel);

    package.previous = Some(package.fingerprint.clone());
    let start = Instant::now();
    let (panel, reopened) = open(&package);
    println!(
        "state_bytes={} slowest_ms={} reopen_ms={}",
        state.len(),
        slowest.as_millis(),
        start.elapsed().as_millis()
    );
    assert_eq!(reopened.fields(), fields);
    assert_eq!(panel.current.state, state);
}

fn open(package: &Package) -> (Active<'_>, View) {
    let (_sender, requests) = mpsc::sync_channel(1);
    let mut panel = Active::start(package, &requests).unwrap();
    let view = panel.sandbox.open(package, &mut panel.current, &requests).unwrap();
    (panel, view)
}
