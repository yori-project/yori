# Design T10a.2 — Final desktop checks in parallel

[M10a Q3](../gates/M10a.md) · Reviewed 2026-12-19

## Promises

Keep full checks before merging product changes and the manual review of
the version-only diff. The owner tags only after Cargo validates the lock.
The tag starts an independent read-only macOS job running the repository's
full `just check`. Signing depends on this job as well as the checked
draft and bundle. Targeted scenarios remain local requirements before
approving signing. No automatic push, approval or publication.

## State and transitions

Use the same checkout SHA, pinned Rust, scratch homes and the existing
signed release as the test daemon. Install test tools in the job. Cache
debug dependencies separately from release products, excluding Yori
outputs, with toolchain, platform and lock keys. Warm on branches and
main with builds, never run the job on a skipped version-only main push.
Run the exact recipe again on tags. Never cache test results.

## How it fails

Cancellation, a failing check, missing test daemon, or checkout or tool
failure blocks signing. Unsigned files can remain in the draft. Keep the
existing manual failure policy. A cache miss compiles normally. No draft
access, signing credentials, production state or new product messages.

## Evidence and review

Check that a failed final job blocks signing. Exercise the job on an
unpublished branch, including warm reuse. Independent release review
requires signing to depend on a successful check of exactly the tagged
commit. A skip or cancellation blocks it.
