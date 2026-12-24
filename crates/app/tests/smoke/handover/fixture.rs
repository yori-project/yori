use super::*;
use std::io::{Read, Write};

const ARGUMENTS: [&str; 4] = ["--ignored", "--exact", "handover::fixture::agent_fixture", "--nocapture"];

pub(super) fn application(name: &'static str) -> Smoke {
    let (mut app, executable) = Smoke::with_stand_in_unlaunched(name, (960.0, 640.0));
    let artifacts = app.root.join("handover-fixture");
    std::fs::create_dir_all(&artifacts).unwrap();
    std::fs::copy(std::env::current_exe().unwrap(), &executable).unwrap();
    app.set_env("YORI_HANDOVER_FIXTURE", artifacts.to_str().unwrap());
    let catalog_path = app.root.join("catalog.toml");
    let catalog = std::fs::read_to_string(&catalog_path).unwrap();
    let command = std::iter::once("yori-fake-agent").chain(ARGUMENTS).collect::<Vec<_>>();
    let start = format!("start = {}", serde_json::to_string(&command).unwrap());
    std::fs::write(catalog_path, catalog.replace("start = [\"yori-fake-agent\"]", &start)).unwrap();
    app.launch();
    app.until_ready();
    app.until("stand-in catalog detection", |state| {
        state["sidebar"]["machines"].as_array().is_some_and(|machines| {
            machines.iter().any(|machine| {
                machine["installed"]
                    .as_array()
                    .is_some_and(|installed| installed.iter().any(|program| program == "yori-fake-agent"))
            })
        })
    });
    app
}

pub(super) fn expected_argv(app: &Smoke) -> Vec<String> {
    std::iter::once(app.h().join(".bin/yori-fake-agent").display().to_string())
        .chain(ARGUMENTS.map(str::to_string))
        .collect()
}

pub(super) fn received(app: &Smoke) -> Vec<u8> {
    std::fs::read(app.root.join("handover-fixture/received")).unwrap_or_default()
}

#[test]
#[ignore = "PTY stand-in launched only by the handover smoke test"]
fn agent_fixture() {
    let Some(folder) = std::env::var_os("YORI_HANDOVER_FIXTURE") else { return };
    let folder = PathBuf::from(folder);
    let raw = Command::new("stty").args(["raw", "-echo"]).status().unwrap();
    assert!(raw.success());
    std::fs::write(folder.join("cwd"), std::env::current_dir().unwrap().as_os_str().as_encoded_bytes()).unwrap();
    std::fs::write(folder.join("argv"), serde_json::to_vec(&std::env::args().collect::<Vec<_>>()).unwrap()).unwrap();
    let mut received = std::fs::File::create(folder.join("received")).unwrap();
    print!("\r\n\x1b[?2004hhandover stand-in prompt ready\r\n");
    std::io::stdout().flush().unwrap();
    let mut buffer = [0; 4096];
    loop {
        let count = std::io::stdin().read(&mut buffer).unwrap();
        if count == 0 {
            return;
        }
        received.write_all(&buffer[..count]).unwrap();
        received.flush().unwrap();
    }
}
