# Design T10a.2 — One desktop approval

[M10a](../gates/M10a.md) · Reviewed 2026-12-19

## Promises

One desktop environment review per successful tag run. Keep the owner,
review rule and version tag restriction. Never run a build, installer
or draft executable on the signing runner. Keep the daemon approval
separate and do not publish automatically.

## State and transitions

1. After adding zips and downloading the daemon files, run two Linux
   packaging jobs alongside a read-only macOS job that stages the app
   with the installer from the build. Return the four regular files in
   the bundle as a single run artifact. Never pass a symlink to signing.
2. Collect the nine unsigned inputs and the notes. Check the exact names,
   daemon commit and Linux version in the read-only Linux job. Produce
   a digest for each input before the version probe.
3. The protected macOS job alone asks for approval. Fetch those nine
   files again and require their names and hashes to match. Reconstruct
   the bundle from only expected regular files. Verify both embedded
   executables against the checked zip and daemon before signing.
   Use a fresh temporary keychain for Apple signing, notarize and staple
   where configured, clean up, and verify the image. Record its digest
   locally before upload. No environment secret goes to another job.
4. Fetch the ten files and compare with the nine checked digests and the
   local image digest. Require draft state, exact names and unchanged
   commit. Verify the signing key against the locked release crate.
   Use minisign only in its own step. Upload the manifest and signature,
   compare the complete uploaded set and pass the image as a run artifact
   alongside the original inputs for independent signed verification.
5. The read-only verifier checks the signed ten as in release-check.md.
   The draft remains private until manually published.

## Failure and evidence

Any missing input, mismatched bytes, invalid tag, signing error, partial
upload or interruption stops progress. A signed draft is never overwritten.
An unsigned draft containing an earlier image needs deliberate cleanup
before a fresh run. Existing tag concurrency and failure policy apply.
Test the unsigned path locally with published binaries, with a changed
bundle, and check the single protected job statically. A full Apple and
manifest ceremony needs a real tag. No client, disk or peer changes.

## Review

Independent review, 2026-12-19. Owner approved Q2 on the same date.
Restore the executable modes after transport, check the plist executable,
identifier and version, and compare the app with streamed ZIP contents.
A local rehearsal with v0.1.24 confirmed the four regular files and both
executable comparisons. No protected deployment was requested.
