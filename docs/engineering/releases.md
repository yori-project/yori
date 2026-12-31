# Releases of the app

The app's part of each release of Yori, and the signing of it. A release
is joint: version `v0.3.0` of this repository's releases, at
<https://github.com/yori-project/yori/releases>, holding the daemon
repository's eight builds (three `yori` binaries, `yori-vm-macos-aarch64`,
`yori-sandbox-guest.tar.gz`, and three `yori-browser-tools-*.tar.zst`
packages) and this repository's seven desktop artifacts, with a signed
`SHA256SUMS` covering all fifteen plus a signed `browser-manifest.toml` for
on-demand Chromium downloads. Which files `yori update` requires, and how a
machine checks a release before it installs it, is the daemon's release's to
say; the pipeline here is `.github/workflows/release.yml` and its read-only
build and check workflows.

| File | What |
|---|---|
| `Yori-macos-aarch64.dmg` | drag-to-Applications disk image containing `Yori.app` (with matching `yori`, `yori-vm`, `YoriBrowser`, and `yori-browser-tools-macos-aarch64.tar.zst` bundled), signed and notarized |
| `Yori-macos-aarch64.zip` | the app (`yori-app`), its installer (`yori-app-install`), `YoriBrowser`, and the verified daemon-built `yori-vm`, assembled by `collect` and used by `yori update` |
| `Yori-windows-x86_64.zip` | standalone portable Windows x86_64 app (`Yori.exe`, `YoriBrowser.dll`, and licence notices) for connecting to remote Linux Yori servers over QUIC/relay (Gate M9e, T10h.7) |
| `Yori-linux-amd64.deb`, `Yori-linux-arm64.deb` | self-contained Debian/Ubuntu packages installing `/usr/bin/yori-app`, `/usr/bin/yori`, `/usr/lib/yori/yori-browser-tools-*.tar.zst`, `/opt/yori-browser/`, `/etc/apparmor.d/yori-browser`, desktop launcher, hicolor icons, and licence notices |
| `Yori-linux-x86_64.rpm`, `Yori-linux-aarch64.rpm` | self-contained Fedora/RHEL/openSUSE packages installing `/usr/bin/yori-app`, `/usr/bin/yori`, `/usr/lib/yori/yori-browser-tools-*.tar.zst`, `/opt/yori-browser/`, `/etc/apparmor.d/yori-browser`, desktop launcher, hicolor icons, and licence notices |
| `browser-manifest.toml`, `browser-manifest.toml.minisig` | release-signed manifest (`yori-browser <cef-version> <sequence>`) for verified on-demand Chromium downloads on macOS and Windows |

The app says its version and this repository's commit (`yori-app
--version`: `yori-app 0.2.0 (a1b2c3d)`, or `local build` after it for any
other build).

## The pipeline

1. **The daemon repository's tag** puts its eight builds in the draft of
   release `v0.3.0` here, with its commit in the draft's notes.
2. **This repository's tag** of the same version (the workspace's
   version: the build refuses any other) builds the app and its
   installer in parallel for macOS (`macos-15`) and Linux (`x86_64` on
   `ubuntu-24.04`, `aarch64` on `ubuntu-24.04-arm`), plus the standalone
   Windows app (`x86_64` on `windows-latest`), each checked to say
   the tagged version and this commit, uploads the pre-test macOS desktop
   binaries (`macos-pretest`), and zips the Windows archive
   (`Yori-windows-x86_64.zip`).
   In parallel, `daemon` waits up to an hour for all eight daemon artifacts in
   an unsigned draft, records their SHA-256s and passes them to packaging.
   It checks every five seconds for ten minutes and every 30 seconds after that.
   Hosted Macs are scarce, and each job waits for one of its own, so one
   read-only job (`macos.yml`) does everything that needs a Mac before
   signing: the build, then the app rules, lint, doctests and tests using
   the latest signed daemon, then the bundle. Only its build step has the
   release's name and the address usage reports go to. A separate
   read-only Linux job runs the dependency policy check against the
   published lock, completing `just check` on the same desktop commit.

   For overlapping releases, `packages` rebuilds the registry archives
   at the daemon tag and verifies each SHA-256 against the desktop lock.
   Each build and test runner fetches the previous published lock and
   overlays these packages in its temporary registry, then runs offline.
   No staged registry is cached. When the daemon run has already succeeded,
   the tag builds directly from crates.io.
3. **Linux packaging** starts when the Linux builds and daemon files are
   ready. Two read-only jobs use the x86_64 installer to stage the matching
   daemon and app without executing the daemon. Each returns one Debian
   package and one RPM for its architecture. Install RPM tools only if missing.
4. **The bundle** is made at the end of the macOS job, from its own build
   and the daemon files. It runs `yori-app-install bundle` without Apple
   credentials or a release key and hands off four files.
5. **The independent check** follows both Linux packaging jobs, the macOS
   pre-test handoff, and the Windows ZIP build. Only a write token can read
   the draft. The `collect` job verifies `yori-vm-macos-aarch64` against
   `daemon`'s pinned SHA-256, assembles `Yori-macos-aarch64.zip` from
   `macos-pretest` plus `yori-vm`, checks the draft is still unsigned and
   private, uploads the desktop files, fetches the draft and matches the
   daemon hashes against the original inputs. It passes the files and notes
   to a read-only Linux runner to check every input, record their SHA-256s,
   match the daemon commit to its tag and verify the Linux daemon's version.
6. **One desktop approval** unlocks `sign` on Linux only after the draft
   check, the macOS job and the publication check pass. The daemon's
   tag push must have succeeded for the exact draft commit, including
   both draft and crates jobs. A fresh runner fetches the reviewed lock
   from crates.io and compares the resolved packages, features and edges
   with the build inputs. Only signing uses the protected
   `release` environment. It never runs an installer or downloaded program.
   It fetches and checks the nine inputs again. The bundle must match the
   checked daemon and zipped app. `scripts/build-dmg.sh` signs the bundle,
   builds the disk image, then signs, notarizes and staples it. Without
   every Apple credential the job fails. Its tools are pinned
   (`mac-image-tools`); the two built from source come from a job of their
   own without secrets (`image-tools.yml`).

   The job records the image hash before upload. It checks the complete
   ten-file draft against that hash and the nine earlier ones before
   signing the manifest in a separate step. It verifies the signature
   with the public key from the locked, checksum-verified `yori-release`
   crate and compares all twelve uploaded digests with the local files.
   The daemon repository still has its own approval for publishing crates.

   A separate read-only macOS job verifies the signed list, both tag
   commits, the ten checksums, both ZIPs, the disk image and Mac versions
   in scratch homes. It uses the locked key and the same run's files.
   `scripts/check-dmg.sh` has Apple's tools check the image: this team's
   signature on the app, `yori` and the image, the notarization ticket and
   Gatekeeper's answer. To move to another Apple team, change it there too.
   A failed check leaves the draft private. Recheck the asset digests
   before manual publication in case the draft changed.
7. **Publishing**: after `verify` passes, the draft is published manually, as the daemon's release's doc says. A published release never changes.

A failure blocks signing or public release. Check both runs, tags and
the draft before retrying. Published crates cannot be replaced. Use a
new patch version if their contents must change.

## Caching

Only library archives, stamps and headers travel between builds. A cache
miss lets the native build find or install the pinned Zig. Native caches
prefer the locked `yori-vt` version and fall back to the
same platform and architecture. The build checks the library stamp for the
pinned sources, Zig, target and options before reuse. Cargo prefers a matching lockfile
and reuses earlier builds only within the same platform, architecture,
toolchain and Cargo configuration. A first native build can create its
archive after Cargo starts tracking it. Separate keys for native hits
let the first subsequent rebuild save a refreshed Cargo cache even on
the same commit. A tag can restore caches saved on
`main` or by that tag. Changes to these inputs or the workflows on
`main` warm those caches. Changes confined to Yori versions
and checksums among those inputs skip the main build. So does a push that
changes the version, because its tag builds the same commit: if the
inputs changed since the previous release, the tag's run starts the main
build at its end, when it no longer needs a machine. Tags
always build and `workflow_dispatch` does it by hand (`gh workflow run
release.yml --ref main`). This repository's own crates are kept too: each
run records every tracked file's SHA-256 and time beside its build
(`scripts/ci-mtimes.py record`), and the next puts back the time of each
file whose content is the same (`restore`), so only crates whose sources
changed are rebuilt.

Windows installs the pinned Rust toolchain during cache restore. A failed
or incomplete installation stops the build. The final checks have a debug
dependency cache of their own for the same platform, toolchain and
lockfile, with fallback on version changes. They rebuild Yori and run the
tests each time.

## A self-hosted Mac

When hosted Macs queue for long, a self-hosted Apple silicon runner can
take over the build and the check of the signed draft; the project's own
is managed outside this repository. The read-only macOS build and check
job (`macos.yml`) and, for a tag, `verify` run on the repository variable
`MACOS_RUNNER`, `macos-15` when it is unset: set to a self-hosted runner's
label, those jobs go there. `sign` always stays on an ephemeral hosted Linux
runner, so signing credentials never share a host or user with third-party
build scripts. `verify` holds no credentials, but there it shares a machine
and user with the build, so a build that tampered with that machine could
fake its result. A runner that only shares the `macos-15` label is not enough, as GitHub
keeps a job it has queued for its own Macs even while that runner is
idle; a re-run reads the variable again.

Such a runner starts each job with an empty workspace, as a hosted one
does, and reaches `cargo`, `rustc`, `just`, `cargo-nextest`,
`cargo-deny`, `python3`, `gh` and `minisign` on its `PATH`: the job installs missing
tools with Homebrew, which fails if the runner's user doesn't own it.

Artifacts and caches download slowly outside GitHub's network, so there
`verify` fetches the draft over many connections (`scripts/fetch-artifact.sh`), and
the macOS job restores and saves no Cargo caches. It keeps its build in
`~/yori-target` between jobs instead, its source times recorded as above,
and empties `~/.cargo`'s registry first, so nothing a release seeds there
reaches a later job. Delete `~/yori-target` to reclaim its space.

## Once: the environment

The environment `release`, deployable from `v*` tags only and needing
the owner's approval, holds:

- **Release list signing:** `SIGNING_KEY` (the minisign secret key
  file's text) and `SIGNING_PASSWORD` (its password).
- **Apple Developer ID signing & notarization (all five are needed):**
  - `APPLE_CERTIFICATE_P12` — base64-encoded Developer ID Application `.p12`
  - `APPLE_CERTIFICATE_PASSWORD` — password protecting the `.p12`
  - `APPLE_SIGNING_IDENTITY` — certificate common name, e.g. `Developer ID Application: Name (TEAMID)`
  - `APPLE_TEAM_ID` — 10-character Apple Developer Team ID
  - `APPLE_NOTARY_KEY` — App Store Connect API key for notarization, as the
    JSON `rcodesign encode-app-store-connect-api-key <issuer> <key id>
    <AuthKey_….p8>` prints
- **Notebook staging** (`stage-notebook.yml`) also uses `APPLE_ID` and
  `APPLE_APP_PASSWORD`, an app-specific password from `appleid.apple.com`.

Turn on immutable releases.

## Rehearsing verification

On a branch whose workspace version has already shipped, use
`gh workflow run release.yml --ref BRANCH -f verify_public=true`.
This reads that public release, rebuilds and verifies the packaged inputs
and rehearses checks alongside the branch builds, including an ad-hoc
disk image made on Linux and checked on a Mac. The current published
lock seeds the rehearsal. It cannot use the signing environment, edit a
draft or publish.

## Preparing the desktop version

Use a clean release checkout with the desktop changes already committed.
For a version-only joint release, use the disposable registry produced
by the daemon's clean release commit. Run
`just prepare-release 0.2.0 "$out/package/tmp-registry"` with the new
version. This uses a fresh Cargo home, fetches the previous lock, then
checks the proposed packages offline with the pinned toolchain. Never
install these files into a developer's Cargo home. If Cargo changes its
sparse cache format, update the exporter and rerun the rehearsal.

For sequential releases, wait for successful daemon publication, then
run `just prepare-release 0.2.0` without a package directory. Use this
path when dependency changes require separate resolution.

Run the full checks before merging product changes. For a version-only
release, review `git diff -- Cargo.toml Cargo.lock` after preparation
succeeds. Keep the version commit directly on top of the prepared desktop
sources. Push the daemon tag first, then immediately push the matching
desktop tag manually. There is no need to wait for a version-only main
build. The tag launches
the final checks alongside the builds. Run the affected scenarios locally
on the tagged sources before approving signing. For an unpublished daemon
use a local build from its tag, since the release binary needs a public
signed manifest. A failed check blocks signing and may leave an unsigned
draft. Keep publication manual.

The command updates only joint package versions and their registry
checksums, and raises a joint crate's requirement in `Cargo.toml` when the
new version is outside it (0.2.0 after 0.1.50). Cargo resolves the proposed change
in a temporary checkout and checks the resulting lock with `cargo fetch
--locked`. If any required package is unavailable or dependencies have
changed, resolve and review that change separately. No commits, tags,
publication or changes to running installations are automatic.

## Extensions

Use the standalone app package. On Apple silicon and x86-64 Linux run
`cargo build --release --locked -p yori-app --features distributed-panels`.
On Linux first install the Rust target `x86_64-unknown-linux-musl` and
run this in `crates/app/panels/portable` before Cargo goes offline.

```sh
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
cargo build --locked --release --target x86_64-unknown-linux-musl
```

Keep the flags local to the runner build. The Debian and RPM x86-64
packages require Bubblewrap. On Windows and ARM Linux omit the feature.
Check each native executable before packaging with
`cargo run --release --locked -p yori-release-prep --example check-desktop -- PATH`.
It refuses a build with the scenario harness's test hooks, which any build of
the whole workspace has: build the app with `-p yori-app`.
It also refuses a build that holds the address usage reports go to, unless
`YORI_USAGE_COLLECTOR` names that address, as `desktop-builds.yml` does for
version tags alone. A build that has it is refused without the
[privacy policy](../PRIVACY.md) or the README's link to it.
Test `--third-party-notices` on the two supported builds. Check the
[independent inputs](../../crates/app/panels/distribution/README.md)
before approving a new runtime. A catalogue update needs no rebuild.
