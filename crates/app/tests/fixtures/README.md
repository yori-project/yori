# Native panel fixtures

API 4 uses two unrelated, locally reproduced executables and an independent
app probe. These files are test inputs only. Never use these public keys,
clocks, ad hoc signatures or pins as distribution authority.

Use the [operator workflow](../../panels/README.md) with separate synthetic
publisher and operator seeds. Reproduce the guest with `just check reproduce`.
Copy reviewed binaries as mode 0644. Set each manifest's target, digest
and asset basename to match the chosen file. Seal a manifest per target
and include those exact signed envelopes as an array in packages.json.
The harness pins that array in the test build. Its synthetic GitHub response
uses the normal release selection and manifest validation path. The
isolation executable is never selectable.

For the approval proof retain the signed empty, approved Linux Notebook
and withdrawn generations in releases/. Store the synthetic public
operator key and a fixed test time inside the validity intervals as key
and now in root.json. The test harness simulates successive HTTPS replies
using those artifacts. It cannot select arbitrary files or unpinned code.
Run `just panel-proof` and `just panel-demo`. The Mac test executables
use the automatic ad hoc linker step. See the [verification report](../../../../docs/panel-verification.md).

The registry proof uses outputs of the standalone operator's offline
sample in registry/. The first release is the same pinned Notebook.
For the synthetic v0.4.1 replacement build the same source twice with
`CARGO_PROFILE_RELEASE_OPT_LEVEL=z` and the reproducible build recipe.
Compare the bytes, name the fixture notebook-update-x86_64-unknown-linux-musl,
and sign the new asset, digest and version with the same test publisher.
No production tag exists. The release envelope stays in releases/update.json.
Use the synthetic app screenshot and that operator's sample instructions.
Check the staged pairs against these inputs before running
`just registry-proof`. This launch also uses a private disposable copy of
the executable for the failed download case. It never opens a browser.

## Check bytes against source

Use clean target directories in reviewed local source exports. No
repository path dependency or download is required. Use Rust 1.99.1
with the Linux musl and Apple silicon targets and bundled rust-lld.
Set GUEST to the absolute root of the reviewed guest export. Prepare
its target/MacOSX.sdk/usr/lib as described below. From the app root run

```sh
(cd "$GUEST" && just fixtures)
(cd crates/app/panels/probe && just fixtures "$GUEST/target/MacOSX.sdk")
cargo run --locked -p yori-app --example verify-panel-fixtures -- "$GUEST"
```

The verifier reads the two build trees. It binds the sorted relative
input paths and SHA-256 of each source, manifest, lock, toolchain file
and recipe. It compares all seven outputs byte for byte, checks both
probe pins, the package array, update fingerprint and each signed
release digest. A mismatch is a review failure. Never regenerate pins
from the candidate as a substitute for review. The comparison assumes
a trusted builder and fresh outputs, and cannot attest a prefilled target.

The Linux cross build uses macOS 13.0 import stubs for linking only.
Take Zig 0.17.0 lib/libc/darwin/libSystem.tbd with source SHA-256
`01089e97e7372fdda64ef480f2c99d483daf0c7fc99298a137425ee3230588ab`.
In the local copy replace every literal `arm64e.x1` with `arm64` for
the bundled linker. Use that same file for libc.tbd and libm.tbd.
Use the following libiconv.tbd with LF endings and a final newline.

```yaml
--- !tapi-tbd
tbd-version: 4
targets: [ arm64-macos ]
install-name: '/usr/lib/libiconv.2.dylib'
...
```

The verifier checks the resulting stub hashes. The stubs are external
build inputs. Automatic ad hoc linking applies to local fixtures only.
This provides no evidence of native execution or production signing.
