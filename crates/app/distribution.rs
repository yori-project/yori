//! Distribution inputs for the standalone app only. The build and launch
//! checks use the same reviewed digests.
use sha2::{Digest, Sha256};
use std::{env, fs, path::Path};

const AUTHORITY: &str = "fd0f2eec6e667245cfb5eaa8daa25267e265647be234070e7a161ea2322e116e";
const MAC_PROBE: &str = "20385dcc08e0918d1dfa18b8baa7446f8f6c0c0da6814772844c01881b44bdce";
const MAC_RUNNER: &str = "c246d59cdda45cadd721e9e20ef95ce88486257469013fa3819611a2c49ec110";
const LINUX_RUNNER: &str = "ad4a30f5250b5ffb09ef17adbec2cebdcc222ac46058afb8d0ffbfd31f78527b";

pub(super) fn runner(out: &Path) -> (Vec<u8>, &'static str) {
    assert!(env::var_os("CARGO_FEATURE_HARNESS").is_none(), "distribution cannot include the harness");
    assert!(env::var_os(super::RUNNER).is_none() && env::var_os(super::PIN).is_none(), "runner override");
    let authority = checked("panels/distribution/approval-key.json", AUTHORITY);
    fs::write(out.join("authority"), authority).expect("embed the public catalogue key");
    match env::var("TARGET").as_deref() {
        Ok("aarch64-apple-darwin") => {
            let probe = checked("panels/distribution/yori-isolation-probe", MAC_PROBE);
            fs::write(out.join("probe"), probe).expect("embed the signed probe");
            println!("cargo::rustc-env=YORI_PROBE_DIGEST={MAC_PROBE}");
            (checked("panels/distribution/panel-runner", MAC_RUNNER), MAC_RUNNER)
        }
        Ok("x86_64-unknown-linux-gnu") => {
            let runner = "panels/portable/target/x86_64-unknown-linux-musl/release/panel-runner";
            (checked(runner, LINUX_RUNNER), LINUX_RUNNER)
        }
        _ => panic!("unsupported extension distribution target"),
    }
}

fn checked(file: &str, pin: &str) -> Vec<u8> {
    println!("cargo::rerun-if-changed={file}");
    let bytes = fs::read(file).unwrap_or_else(|why| panic!("cannot read {file}: {why}"));
    assert_eq!(Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect::<String>(), pin, "unreviewed {file}");
    bytes
}
