//! The move with the real Notebook, native and portable, in their sandboxes.
use super::super::super::{Active, approval, fixture, signed};
use super::*;
use crate::panel::{
    package::PORTABLE_TARGET,
    protocol::{API, Action, MAX_LINE, Request, View},
};
use serde_json::json;
use std::{path::Path, sync::mpsc};

const CHILD: &str = "panel::runtime::handover::tests::sandboxed::native_then_portable";
const TITLE: &str = "Written natively";

#[test]
#[ignore = "needs an independently pinned test catalogue of Notebook"]
fn a_native_notebook_moves_with_its_notes() {
    let folder = std::env::temp_dir().join(format!("handover-notebook-{}", std::process::id()));
    fs::create_dir(&folder).unwrap();
    let home = folder.join("home");
    fs::create_dir(&home).unwrap();
    let module = fixture::releases().unwrap().iter().find_map(|release| {
        let manifest: Value = serde_json::from_str(&release.payload).unwrap();
        (manifest["target"] == PORTABLE_TARGET).then(|| manifest["digest"].as_str().unwrap().to_owned())
    });
    let module = fixture::read(&module.unwrap(), MAX_LINE).unwrap();
    let asset = format!("notebook-v4-{TARGET}");
    let native = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(asset)).unwrap();
    fs::create_dir(folder.join("listed")).unwrap();
    for name in ["root.json", "listed/approvals.json"] {
        fs::write(folder.join(name), fixture::read(name, signed::LIMIT).unwrap()).unwrap();
    }
    // The harness finds an asset by its digest.
    for (name, bytes) in [("native", native), ("portable", module)] {
        fs::write(folder.join(name), signed::hash(&bytes)).unwrap();
        fs::write(folder.join(signed::hash(&bytes)), bytes).unwrap();
    }
    let (passed, said) = run_alone(CHILD, Some(&folder), &home);
    fs::remove_dir_all(folder).unwrap();
    assert!(passed, "{said}");
}

fn notebook(mut manifest: Value, kind: &str, asset: &str) -> Package {
    let folder = PathBuf::from(std::env::var_os("YORI_TEST_PANEL").unwrap());
    manifest["digest"] = json!(fs::read_to_string(folder.join(kind)).unwrap());
    manifest["asset"] = json!(asset);
    manifest["id"] = json!("notebook");
    let mut package = package(&manifest, PUBLISHER);
    approval::review(&mut package);
    package
}

fn launch(package: &Package) -> (Active<'_>, View) {
    let (_sender, requests) = mpsc::sync_channel(1);
    let mut panel = Active::start(package, &requests).unwrap();
    let view = panel.sandbox.open(package, &mut panel.current, panel.store.as_ref(), &requests).unwrap();
    (panel, view)
}

fn title(package: &Package, change: Option<&str>) -> String {
    let (mut panel, mut view) = launch(package);
    if let Some(title) = change {
        let mut fields = view.fields();
        fields[0].value = title.into();
        let request = Request { api: API, turn: 1, action: Action::Submit { id: 1 }, fields, state: String::new() };
        view = panel.sandbox.submit(request, &mut panel.current, panel.store.as_ref()).unwrap();
    }
    view.fields()[0].value.clone()
}

#[test]
#[ignore = "run by a_native_notebook_moves_with_its_notes"]
fn native_then_portable() {
    let old = review(notebook(native("v1.0.0", TARGET), "native", &format!("notebook-v4-{TARGET}")), None);
    title(&old, Some(TITLE));
    let before = saved(&old);
    let asked = review(notebook(release("v1.1.0"), "portable", "panel-v4.wasm"), None);
    // Preflight also needs a pinned release, which these are not.
    assert_eq!(discovery::still_reviewed(&asked), Err(says::notes_undecided()));
    let bring = review(asked, Some(Notes::Bring));
    discovery::still_reviewed(&bring).unwrap();
    assert_eq!(title(&bring, None), TITLE);
    let again = review(bring, None);
    assert!(again.installed());
    assert_eq!(title(&again, Some("Edited portably")), "Edited portably");
    let again = review(again, None);
    assert!(again.handover.is_none());
    assert_eq!(title(&again, None), "Edited portably");
    assert_eq!(saved(&old), before);
    assert!(String::from_utf8(before).unwrap().contains(TITLE));
}
