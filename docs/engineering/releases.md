# Releases of the app

The app's part of each release of Yori, and the signing of it. A release
is joint: version `v0.2.0` of this repository's releases, at
<https://github.com/yori-project/yori/releases>, holding the daemon
repository's three `yori` builds and this repository's seven desktop
artifacts, with a signed list of the ten. Which files `yori update`
requires, and how a machine checks a release before it installs it, is
the daemon's release's to say; the pipeline here is
`.github/workflows/release.yml` and its read-only `desktop-builds.yml`.

| File | What |
|---|---|
| `Yori-macos-aarch64.dmg` | drag-to-Applications disk image containing `Yori.app` (with matching `yori` bundled inside `Contents/MacOS/`), signed and notarized when Apple credentials are configured |
| `Yori-macos-aarch64.zip` | the app (`yori-app`) and its installer (`yori-app-install`), used by `yori update` |
| `Yori-windows-x86_64.zip` | standalone portable Windows x86_64 app (`Yori.exe` + licence notices) for connecting to remote Linux Yori servers over QUIC/relay (Gate M9e) |
| `Yori-linux-amd64.deb`, `Yori-linux-arm64.deb` | self-contained Debian/Ubuntu packages installing `/usr/bin/yori-app`, `/usr/bin/yori`, desktop launcher, hicolor icons, and licence notices |
| `Yori-linux-x86_64.rpm`, `Yori-linux-aarch64.rpm` | self-contained Fedora/RHEL/openSUSE packages installing `/usr/bin/yori-app`, `/usr/bin/yori`, desktop launcher, hicolor icons, and licence notices |

The app says its version and this repository's commit (`yori-app
--version`: `yori-app 0.2.0 (a1b2c3d)`, or `local build` after it for any
other build).

## The pipeline

1. **The daemon repository's tag** puts its three builds in the draft of
   release `v0.2.0` here, with its commit in the draft's notes.
2. **This repository's tag** of the same version (the workspace's
   version: the build refuses any other) builds the app and its
   installer in parallel for macOS (`macos-15`) and Linux (`x86_64` on
   `ubuntu-24.04`, `aarch64` on `ubuntu-24.04-arm`), plus the standalone
   Windows app (`x86_64` on `windows-latest`), each checked to say
   the tagged version and this commit, and zips the macOS pair and the
   Windows archive (`Yori-windows-x86_64.zip`). Once the
   draft holds the daemon's three builds (it waits a bounded time, then
   fails saying so), `add` uploads both zips and passes
   `yori-macos-aarch64` and `yori-linux-*` forward to the packaging
   jobs. A published release, or a draft that holds `SHA256SUMS`, is
   refused.
3. **The Linux packaging jobs** (`linux-packages`, on `ubuntu-24.04`)
   run `scripts/build-linux-packages.sh` in parallel for `x86_64` and `aarch64`
   using the `x86_64` `yori-app-install` to stage `/usr/bin/yori-app`,
   `/usr/bin/yori` (without executing either daemon binary), the
   desktop launcher, and hicolor icons, then package them into
   `Yori-linux-amd64.deb`, `Yori-linux-arm64.deb`,
   `Yori-linux-x86_64.rpm`, and `Yori-linux-aarch64.rpm` with `dpkg-deb`
   and `rpmbuild`, and upload all four to the draft.
4. **The read-only bundle job** runs alongside Linux packaging.
   It runs `yori-app-install bundle` on macOS and hands off four files.
   The installer runs without Apple credentials or a release key.
5. **The independent check** begins when the Linux packages are ready.
   Only a write token can read a draft, so `collect` passes its files
   and notes to a read-only Linux runner. The runner checks the nine
   expected inputs, records their SHA-256s, matches the daemon commit
   to its tag and checks the Linux daemon's version.
6. **One desktop approval** unlocks `sign` on macOS after both the check
   and bundle jobs succeed. This is the only job using the protected
   `release` environment. It never runs an installer or downloaded program.
   It fetches and checks the nine inputs again. The bundle must match the
   checked daemon and zipped app. `scripts/build-dmg.sh` signs the bundle
   and builds the disk image. With all six Apple credentials set, it also
   signs, notarizes and staples the image. Missing all six produces an
   ad-hoc image with a notice. Partial configuration fails the job.

   The job records the image hash before upload. It checks the complete
   ten-file draft against that hash and the nine earlier ones before
   signing the manifest in a separate step. It verifies the signature
   with the public key from the locked, checksum-verified `yori-release`
   crate and compares all twelve uploaded digests with the local files.
   The daemon repository still has its own approval for publishing crates.

   A separate read-only macOS job verifies the signed list, both tag
   commits, the ten checksums, both ZIPs, the disk image and Mac versions
   in scratch homes. It uses the locked key and the same run's files.
   A failed check leaves the draft private. Recheck the asset digests
   before manual publication in case the draft changed.
7. **Publishing** needs no key, and comes once the signed draft is
   checked, as the daemon's release's doc says. A published release
   never changes.

A failed run publishes nothing: fix it, delete the draft and the tag, and
tag again.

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
and checksums among those inputs skip the duplicate main build. Tags
always build and `workflow_dispatch` does it by hand (`gh workflow run
release.yml --ref main`). This repository's own crates are kept too: each
run records every tracked file's SHA-256 and time beside its build
(`scripts/ci-mtimes.py record`), and the next puts back the time of each
file whose content is the same (`restore`), so only crates whose sources
changed are rebuilt.

## Once: the environment

The environment `release`, deployable from `v*` tags only and needing
the owner's approval, holds:

- **Release list signing:** `SIGNING_KEY` (the minisign secret key
  file's text) and `SIGNING_PASSWORD` (its password).
- **Apple Developer ID signing & notarization (optional until set;
  all six together):**
  - `APPLE_CERTIFICATE_P12` — base64-encoded Developer ID Application `.p12`
  - `APPLE_CERTIFICATE_PASSWORD` — password protecting the `.p12`
  - `APPLE_SIGNING_IDENTITY` — certificate common name, e.g. `Developer ID Application: Name (TEAMID)`
  - `APPLE_ID` — Apple account email used with `xcrun notarytool`
  - `APPLE_APP_PASSWORD` — app-specific password from `appleid.apple.com`
  - `APPLE_TEAM_ID` — 10-character Apple Developer Team ID

Turn on immutable releases.

## Rehearsing verification

On a branch whose workspace version has already shipped, use
`gh workflow run release.yml --ref BRANCH -f verify_public=true`.
This reads that public release and runs the Mac checks alongside the
branch builds. It cannot sign, edit a draft or publish.

## Preparing the desktop version

Use a clean release checkout with the desktop changes already committed.
Once the new crates are published, run `just prepare-release 0.2.0`
with the new version. To start it as soon as publication succeeds, run
this in the desktop checkout while the daemon builds.

```sh
gh run watch "$DAEMON_RUN_ID" --repo yori-project/yori-daemon --exit-status &&
  just prepare-release "$VERSION"
```

Review `git diff -- Cargo.toml Cargo.lock`, run the checks, commit and
push the desktop version, then tag that commit. A version-only push needs
no wait for cache warming. The command updates only versions of joint
packages and their registry checksums. Cargo resolves the proposed change
in a temporary checkout and checks the resulting lock with `cargo fetch
--locked`. If any required package is unavailable or dependencies have
changed, resolve and review that change separately. No commits, tags,
publication or changes to running installations are automatic.
