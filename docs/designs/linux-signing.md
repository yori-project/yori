# Design T10a.5: Mac signing on Linux

Gate: [M10a Q6](../gates/M10a.md) · Status: **Reviewed** (2026-12-26)

## Promises

1. `sign` runs on a hosted `ubuntu-24.04` machine and never waits for a Mac.
2. The signing keys stay in the `release` environment, behind the same one
   approval, on a machine that lives for one job and runs no build, no
   installer and no program from the draft. The signing tools do run there.
3. People get the same thing: `Yori.app` signed with the same Developer ID,
   identifiers and hardened runtime, in a signed, notarized and stapled
   disk image with a link to `/Applications`.
4. A tag's image is signed and notarized or the run fails. Apple's own tools
   (`codesign`, `stapler`, Gatekeeper's `spctl`) check the finished image on
   a Mac that holds no keys, against this project's team and identifiers.
5. A missing Apple credential fails the job, before anything is signed.

## Tools

`hfsplus` and `dmg` are built from source in a read-only job of their own
(`image-tools.yml`), which returns them with their SHA-256. A composite
action, `mac-image-tools`, checks that digest and puts every tool on `PATH`
before any step that has a secret:

| Tool | For | Pinned by |
|---|---|---|
| `rcodesign` 0.29.0 (MPL-2.0) | signing, notarizing, stapling | SHA-256 of the release archive |
| `hfsplus`, `dmg` from `mozilla/libdmg-hfsplus` (GPL-3.0) | filling the volume, compressing it into a disk image | Git commit, then the SHA-256 the build job returned |
| `mkfs.hfsplus` (`hfsprogs`) | the empty volume | Ubuntu's signed packages |
| `minisign` | the signed list | Ubuntu's signed packages |

D11 is about what Yori links or ships. These run on the release machine
and nothing of theirs is in the result, like `rpmbuild` and `dpkg-deb` in
the Linux packaging.

## State

- **Certificate:** `APPLE_CERTIFICATE_P12` is turned into a PEM file only
  its owner can read, in the script's own temporary folder, deleted when the
  script ends. It holds the key and the leaf certificate alone, as
  `rcodesign` signs with the first certificate it finds. OpenSSL, with
  `-legacy`, reads both the old and the new `.p12` encryption; `rcodesign`
  reads only the old one.
- **Notary key:** `APPLE_NOTARY_KEY`, new, is an App Store Connect API key
  in the one-file form `rcodesign encode-app-store-connect-api-key` writes.
  `rcodesign` can't use an Apple ID and app password. It gets the same
  file treatment. `APPLE_ID` and `APPLE_APP_PASSWORD` stay for the notebook
  staging workflow and no longer reach `sign`.
- **Environment:** the script stops exporting the Apple secrets at once, so
  the disk image tools never receive them.
- **How an image must be signed** follows from the ref, never from the job
  being checked: `developer-id` for a tag, `ad-hoc` for a rehearsal's own.
- **The team identifier** is in every release already, so the check has it in
  the repository.

## Transitions

1. Install the tools. Fetch and check the nine inputs and the bundle, as now.
2. Refuse to go on without all five Apple credentials. Refuse a certificate
   whose common name isn't `APPLE_SIGNING_IDENTITY` or whose organizational
   unit isn't `APPLE_TEAM_ID`.
3. Sign `yori`, then `yori-app` and the bundle, with the hardened runtime
   and Apple's timestamp.
4. Make the HFS+ volume from the bundle and the link, compress it, sign the
   image, submit it, wait up to 20 minutes for
   Apple's answer and staple the ticket.
5. Record the digest, upload, sign the list: unchanged.
6. The check on the Mac (`scripts/check-dmg.sh`) also verifies the image: its
   checksum, and that it holds only the app and the link. For
   `developer-id`, `yori` and the app must each have their identifier, this
   team's Developer ID, the hardened runtime, a timestamp and the designated
   requirement macOS remembers permissions by. The image must be signed by
   the same team, carry its ticket and pass Gatekeeper, as must the app.

A branch rehearsal has no keys. It runs the `developer-id` check on the
published image. It then stages a bundle from the public release on the
Mac, makes an ad-hoc image from it on Linux and checks that one on a Mac.

## How it fails

- **Apple refuses or doesn't answer in 20 minutes:** `sign` fails before
  the image is uploaded or the list signed. The draft has nine files, and a
  re-run starts over.
- **The tools can't be fetched, or a pin doesn't match:** fails before any
  step has a secret.
- **The Mac check fails or gets no Mac:** the draft is complete and signed
  but private, as for every other failure of that check. This is later than
  before for `spctl` and `stapler`, which used to run before the list was
  signed. Publication is manual and waits for this check.
- **A credential is missing or was never migrated:** `sign` fails. It never
  falls back to an ad-hoc image.

## Not covered

- `rcodesign` leaves the team identifier and designated requirement out of
  a disk image's own signature (its issue 370). The app's signature has
  both. Whether Gatekeeper accepts such an image once notarized is what the
  trial below must show before this is merged. If it doesn't, use a build of
  `rcodesign` with that issue's patch, pinned the same way.
- The tools are third-party programs beside the keys, as Homebrew's
  `minisign` was. Pins say which ones, not that they are harmless.
- The volume is HFS+ where macOS made APFS. Yori.app needs nothing only
  APFS has.
- `verify` still waits for a Mac.

## Evidence

The script runs in an Ubuntu 24.04 container on a public release's files
with a throwaway certificate, and Apple's tools check the image on a Mac.
Changed inputs, partial credentials and a wrong identity must fail.

**Before merging:** the owner runs the same script in that container with
the real certificate and notary key on a public release's files, then
`scripts/check-dmg.sh` on the result on a Mac. Otherwise the first real
notarization would be a release whose crates are already published.

## Review

Independent review, 2026-12-26: not ready as first written. Changed since:
a tag can no longer make or pass an ad-hoc image; the check names the team,
identifiers and designated requirement instead of accepting any valid
signer; the disk image tools are built away from the keys; the real
credentials are tried before merging; the rehearsal exercises the
`developer-id` check; and the leaf certificate, `-legacy` and the wait are
stated.
