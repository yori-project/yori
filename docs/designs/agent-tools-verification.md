# Agent tools verification

[Gate M10g](../gates/M10g.md) · [Design](agent-tools.md) · 2026-12-27

## Inputs

Linux x86-64, app base `7f8748fc2ab4ee69a0c7f99238802a7411b1843c`
plus this change. The combined run used staged archives with Cargo's
own registry records and the companion debug program. The checked-in
manifests still require registry versions starting at 0.1.34. The
production lock still resolves the published 0.1.42 archives, which
lack the required API. Shipping needs supporting published crates and
a daemon with `agent-tools`.

| Input | SHA-256 |
|---|---|
| yori-client-0.1.42.crate | 06af7b5b77cf3cb4ef7fdecb42287631d5a580b8ca2ca207bbad092a77d1d6ac |
| yori-proto-0.1.42.crate | e94fe0e7c98b62e81b96ef563491293b086d799c73a8c80523357654af2f9ca4 |
| yori-scenario-0.1.42.crate | 27ef73f37a8de25f09086a1deb586e97fdfe4ca8f80bb8f51fa6466e0dc98e55 |
| yori (initial run) | 77170100199d93c78d4c35a8f1b0ea271aa8d059a6671cb251decf94f654f2c4 |
| yori (review fixes) | 0ee42be2884eb4e4f0e10b24fc05e27649468830637d544a348b09baa2e3de8f |

## Disposable registry

Run from the app checkout with `DAEMON` naming the approved packaging
input. Use a fresh directory for `p`. Only the copy's lock and private
sparse cache receive the staged checksums. Cargo resolves the changed
client dependency list there, including tempfile. No source override or
cross-repository dependency is involved.

```sh
app=$PWD
s=$(mktemp -d /tmp/yori-XXXX)
export YORI_HOME=$s/home YORI_APP_HOME=$s/app YORI_CONFIG_HOME=$s/cfg
export NEXTEST_TEST_THREADS=4 YORI_BIN=$DAEMON/target/debug/yori
export YORI_RELAY_BIN=$HOME/.cache/yori/relay-releases/0.2.1/yori-relay-linux-x86_64
p=/tmp/yori-m10g-pkg
export CARGO_HOME=$p/cargo CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=6
unset CARGO_TARGET_DIR
mkdir -p "$CARGO_HOME/registry"
cp -r ~/.cargo/registry/{cache,index} "$CARGO_HOME/registry/"
cp -r ~/.cargo/advisory-dbs "$CARGO_HOME/"
rsync -a --exclude=.git --exclude=/target ./ "$p/app/"
(cd "$DAEMON" && cargo package --offline --allow-dirty --no-verify \
  --target-dir "$p" -p yori-proto -p yori-client -p yori-scenario)
cd "$p/app"
reg=index.crates.io-1949cf8c6b5b557f
for name in yori-proto yori-client yori-scenario; do
  archive=$p/package/tmp-registry/$name-0.1.42.crate
  record=$p/package/tmp-registry/index/yo/ri/$name
  sum=$(sha256sum "$archive" | cut -d' ' -f1)
  grep -q "$sum" "$record" || exit 1
  cp "$archive" "$CARGO_HOME/registry/cache/$reg/"
  { printf '\003\002\0\0\0etag: "yori-staged"\0000.1.42\0'; cat "$record"; printf '\0'; } > "$CARGO_HOME/registry/index/$reg/.cache/yo/ri/$name"
  sed -i "/^name = \"$name\"$/,+3 s/^checksum = .*/checksum = \"$sum\"/" Cargo.lock
done
sha256sum "$p"/package/tmp-registry/*.crate "$YORI_BIN"
cargo metadata --offline --format-version=1 --filter-platform=x86_64-unknown-linux-gnu >/dev/null
```

The metadata step wrote the isolated lock and reported missing cached
packages. Fetching the locked Linux inputs downloaded yori-release and
yori-scenario-macros. The verification builds ran offline.

```sh
CARGO_NET_OFFLINE=false cargo fetch --locked --target x86_64-unknown-linux-gnu
cd "$app"
cargo fmt --all --check
rsync -a --exclude=Cargo.lock --exclude=.git --exclude=/target ./ "$p/app/"
cd "$p/app"
cargo tree --locked --offline --workspace -e features -i serde_json
scripts/capped.sh cargo check --locked --offline --workspace --all-targets
scripts/capped.sh cargo clippy --locked --offline --workspace --all-targets -- -D warnings
just check
just scenario run S-219 S-220 S-221 S-054 S-055 S-058 --json
just scenario run S-052 S-057 S-101 S-103 S-211 --json
just app-smoke both 1 opens tabs viewer editor changes
cd "$app"
rsync -rlnci crates/ "$p/app/crates/"
git diff HEAD -- Cargo.toml Cargo.lock
git diff --cached --check
```

## Evidence

Before implementation the background split command moved focus to a
new pane. S-219 reached the CLI, which reported no listening app.
The queued reload test failed when an ordinary read consumed a
confirmed reload. It now exercises both the confirmed edit and a
subsequent edit that must survive.
The regression tests also exercise unchanged reads, late edits, zoom,
cross-window focus, local divider movement, viewer limits, sharing and
a Changes target received during a read.

- S-219 uses a real shell to open lines 2–3, verifies the independent
  tint, empty selection and unchanged keyboard focus, edits two files,
  asks for the deletion in Changes and closes the host. Both drafts
  remain in tabs. A shared shell keeps its size and opens a tab.
- S-220 exercises a helper shell and a pane too narrow to split.
- S-221 opens the paired machine's content beside its own terminal.
- S-054, S-055 and S-058 cover sharing, remote files and remote Changes.
- S-052, S-057, S-101, S-103 and S-211 exercise shared and solo layouts,
  the pane bar, attention marks and quick actions.

## Review fixes on `17c41d4`

The review pass reused the staged archives above with the rebuilt
daemon. Only the disposable app copy used the staged lock. The checks
ran there with the scratch homes and environment above.

```sh
cargo fmt --all --check
scripts/capped.sh cargo clippy --locked --offline --workspace --all-targets -- -D warnings
scripts/capped.sh scripts/with-test-yori.sh cargo nextest run --workspace --locked --offline --no-fail-fast \
  -E 'test(agent_tools) | test(viewer) | test(changes) | test(closing) | test(daemon_told)'
just scenario run S-219 S-221 --json
```

Formatting and Clippy passed. Nextest passed 186 tests across 11 binaries
in 17.246 s with 1,768 skipped. S-219 passed in 4.167 s. It now opens
the same draft again through `..` and targets a deleted file through
`..` in Changes. S-221 passed in 2.430 s on a paired machine.
The full suite and smoke results below belong to the initial run.
The compared app sources matched. The branch manifests and lock were
unchanged. Independent review of this pass is pending.

Before the fixes, confirming an end removed the draft and a changed read
moved the caret from (80, 5) to (0, 0) in zero-based coordinates.
The model tests now check both watched and unwatched closes, cancellation
of a window close, a changed document with a backwards selection, shorter
text, focus gained during a read, scroll and tint. They also cover a
deferred Changes jump, zoom, pending tab selection and a save at capacity.
The bridge test plays a daemon that gives an unexpected first answer,
then accepts the retry and sends a real protocol message. The ownership
test excludes shared and unknown machines.

## Initial results

- Offline workspace check and all-target Clippy passed with warnings denied.
- `just check` exited successfully. Nextest ran 1,816 tests in 156.445 s,
  all passed, with 128 skipped. Both doctests passed. The recipe ran
  `scripts/capped.sh scripts/with-test-yori.sh cargo nextest run --locked --no-fail-fast`
  with offline mode set above.
- Cargo deny passed advisories, bans, licenses and sources. It warned
  about 29 duplicate-version groups. It could not check yank status for
  the three staged crates because Cargo wrote `yanked: null` in the
  packaging index. Verify the published records before release.
- All 11 scenarios passed. The smoke filters selected six tests each
  on X11 under Xvfb and Wayland under headless sway. All 12 passed.
- The feature tree shows `yori-client` enabling `serde_json/preserve_order`.
  The JSON tests passed without any ordering changes. The state key
  list gained `viewers` for the new automation field.
- The source comparison and the production manifest and lock diff
  were empty. Only the disposable copy used the staged checksums.

## Earlier runs

The first broad run caught a scroll expectation beyond the maximum
viewport offset and a catalog mix-up between scenario tags and client
kinds. The fixture now has enough lines and the catalog lists app and
CLI clients. S-220 starts wide enough to create the narrow third pane.
The reload regression also exposed a stale attention mark on focus
without a layout pass. Both click and keyboard focus now clear it.
During that failing run a rebuild replaced an integration binary before
25 cases could launch. The full suite was run again from the completed
build. No failed case was waived.
