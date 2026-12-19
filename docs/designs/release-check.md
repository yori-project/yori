# Design T10a.2 — Signed release check

[M10a](../gates/M10a.md) · Draft

## Promises

Keep publication manual. Only a protected tag run signs. After signing,
a job without signing secrets or a write token independently checks
the same complete release people install. A branch rehearsal checks
an existing public release for the workspace version without writing.

## State and messages

After upload, the signing job downloads the draft again, compares its
entire contents with the signed files and passes the bytes as a short-lived
run artifact. The isolated macOS job checks the signature using the
release.pub in the registry crate verified against the checked-out
lockfile. Require the exact expected trusted version and daemon commit,
all ten filenames and hashes, the macOS disk image and zip archives,
and both Mac version strings in scratch homes. Only a verified binary
runs there. The Linux job separately verifies the daemon version.
No post-check step executes with any environment or draft credentials.
A public rehearsal uses the published tag's pinned commits and public
assets only. No changes to clients or installation state.

## Failure and tests

A partial upload, wrong version, changed draft, bad signature or failed
version check fails the workflow. Leave the draft private. Recheck public
asset metadata against the signed bytes immediately before publication
as drafts can change later. Exercise v0.1.24 and corrupt copies locally
and use a branch build. No secrets, tags or publication in those tests.
