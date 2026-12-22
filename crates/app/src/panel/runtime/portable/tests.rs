use super::*;
use crate::panel::package::{Package, Source};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value, json};

fn release() -> Value {
    json!({"id":"garden","name":"Garden","repository":"https://github.com/example/garden",
        "version":"v1.0.0","target":"wasm32-wasip1","api":4,"asset":"panel-v4.wasm",
        "source":"b".repeat(40),"scopes":["storage"],"digest":"a".repeat(64)})
}

fn signed_release(value: Value, source: Source) -> Result<Package> {
    sign_with(value, source, &[47; 32])
}

fn sign_with(value: Value, source: Source, seed: &[u8; 32]) -> Result<Package> {
    let key = Ed25519KeyPair::from_seed_unchecked(seed).unwrap();
    let payload = value.to_string();
    let signature = key.sign(format!("{}{payload}", signed::RELEASE).as_bytes());
    let envelope = signed::Envelope {
        key: key.public_key().as_ref().try_into().unwrap(),
        signature: signature.as_ref().to_vec(),
        payload,
    };
    Package::verified(&serde_json::to_vec(&envelope).unwrap(), source, None)
}

#[test]
fn only_test_transport_can_use_a_portable_release() {
    let fixture = |value| signed_release(value, Source::Fixture);
    let original = fixture(release()).unwrap();
    assert!(signed_release(release(), Source::Signed).is_err());
    for (field, value) in [
        ("team", "SAMPLE1234"),
        ("team", ""),
        ("source", "abc"),
        ("source", ""),
        ("asset", "native-aarch64-apple-darwin"),
        ("target", "aarch64-apple-darwin"),
    ] {
        let mut bad = release();
        bad[field] = json!(value);
        assert!(fixture(bad).is_err(), "{field} = {value}");
    }
    let mut changed = release();
    changed["version"] = json!("v1.0.1");
    changed["source"] = json!("c".repeat(40));
    assert!(fixture(changed.clone()).unwrap().replaces(&original));
    changed["id"] = json!("another");
    assert_ne!(fixture(changed).unwrap().account(), original.account());
}

#[test]
fn storage_never_crosses_native_or_publisher_boundaries() {
    let panel = signed_release(release(), Source::Fixture).unwrap();
    let mut change = release();
    change["version"] = json!("v1.0.1");
    let other = sign_with(change.clone(), Source::Fixture, &[48; 32]).unwrap();
    assert!(!other.replaces(&panel));
    assert_ne!(panel.account(), other.account());
    change.as_object_mut().unwrap().remove("source");
    let target = crate::panel::package::TARGET;
    change["team"] = json!("SAMPLE1234");
    change["target"] = json!(target);
    change["asset"] = json!(format!("panel-v4-{target}"));
    let native = signed_release(change, Source::Fixture).unwrap();
    assert!(!native.replaces(&panel));
    assert_ne!(panel.account(), native.account());
}

#[test]
fn fixture_reads_refuse_links_directories_and_oversize_files() {
    let dir = std::env::temp_dir().join(format!("panel-asset-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let module = dir.join("example.wasm");
    let link = dir.join("link");
    fs::write(&module, b"example").unwrap();
    std::os::unix::fs::symlink(&module, &link).unwrap();
    assert_eq!(read_regular(&module, 7).unwrap(), b"example");
    assert!(read_regular(&module, 6).is_err());
    assert!(read_regular(&link, 7).is_err());
    assert!(read_regular(&dir, 7).is_err());
    fs::remove_dir_all(dir).unwrap();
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

use super::super::{Active, approval, browse, cache, discovery};
use crate::panel::{
    package::Approval,
    protocol::{API, Action, Request},
};
use std::{fs, sync::mpsc};

fn scratch_home() -> PathBuf {
    let dir = PathBuf::from(std::env::var_os("YORI_APP_HOME").unwrap());
    assert!(dir.is_absolute() && crate::panel::fixture());
    fs::create_dir(&dir).expect("supply a new scratch app home");
    dir
}

#[test]
#[ignore = "needs an independently pinned test catalogue and an unused scratch app home"]
fn catalog_install_offline_reopen_and_block() {
    assert!(enabled());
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

#[test]
#[ignore = "standalone Notebook timing run with fresh scratch home and reviewed fixtures"]
fn notebook_round_trips() {
    scratch_home();
    let package = discovery::inspect("https://github.com/yori-project/yori-notebook-plugin").unwrap();
    assert_eq!(package.portable(), enabled());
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
