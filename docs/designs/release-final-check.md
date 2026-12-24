# Design T10a.2 — Final desktop checks in parallel

[M10a Q3](../gates/M10a.md) · Reviewed 2026-12-19 · The checks share one
macOS job since [T10a.4](fewer-macs.md)

## Promises

Keep full checks before merging product changes and the manual review of
the version-only diff. The owner tags only after Cargo validates the lock.
The tag starts two read-only macOS jobs running all parts of the
repository's `just check`. Signing depends on both jobs, the checked
draft and the bundle. Targeted scenarios remain local requirements before
approving signing. No automatic push, approval or publication.

## State and transitions

Use the same checkout SHA, pinned Rust, scratch homes and the existing
signed release as the test daemon. Install test tools in each job. Cache
debug dependencies separately from release products, excluding Yori
outputs, with toolchain, platform and lock keys. Warm on branches and
main with builds, never run the job on a skipped version-only main push.
Run both groups again on tags. Never cache test results.

## How it fails

Cancellation, a failing check, missing test daemon, or checkout or tool
failure blocks signing. Unsigned files can remain in the draft. Keep the
existing manual failure policy. A cache miss compiles normally. No draft
access, signing credentials, production state or new product messages.

## Evidence and review

Check that either failed job blocks signing. Exercise both jobs on an
unpublished branch, including warm reuse. Independent release review
requires signing to depend on a successful check of exactly the tagged
commit. A skip or cancellation blocks it.

## Split the final checks

The first warm check still took 6m 12s. Run the same check in two
read-only macOS jobs on the exact SHA. One runs the app rules, formatting,
both Clippy invocations, doctests and dependency policy. The other runs
the same nextest suite with the test daemon. Make the three groups named
Just recipes used by the local check in its original order. Keep every
flag and dependency. Compare the expanded commands before and after.
Both jobs must succeed for the protected job to run. Disable fail-fast
so a failing group still gives the other group's report.

Give each group its own dependency cache key. Allow restore of the
earlier whole-check cache, which includes both sets of dependencies.
Test with a branch build before tagging. No extra approval or release
permissions. The tradeoff is one additional macOS worker.

Independent release review, 2026-12-19. Compare all expanded commands
including flags and shared setup. The local expansion stayed identical,
and both groups together matched the same commands.
