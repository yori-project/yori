# Design T10a.3 — Concurrent joint builds

[M10a Q4](../gates/M10a.md) · Reviewed 2026-12-19

## Promises

1. Allow two manual tags together after reviewing a version-only desktop
   change. Keep the ordinary crates.io lock, the same compilers, complete
   checks, packages, two approvals and manual publication.
2. Read-only jobs may compile staged registry packages. Signing requires
   the tagged daemon release workflow to succeed, the draft to name the
   same commit and a fresh Cargo resolution of the exact lock from the
   public registry. No staged files in the signing or publication jobs.

## Inputs and transitions

The daemon's clean release commit produces a disposable registry using
Cargo's locked workspace publish dry run without the verification build.
The normal release workflow still runs the full dry run. An operator
passes just that package directory to desktop release preparation. The
desktop copies only the matching Yori versions and checksums into the
proposed lock. Prepare the previous locked graph first, then validate
the proposed one with Cargo offline before either file is installed.
Fall back to sequential preparation for dependency changes.

On the desktop tag a read-only Linux job repeats the packaging step at
the matching public daemon tag in a separate checkout. There is no path
dependency. Compare archives to the reviewed lock. Use Cargo's generated
index records for these packages only. Export just the pinned archives
and offline index records to a same-run artifact. Reject unexpected
names and versions, missing or duplicate packages and checksum changes.
No external registry writes. No package scripts run during preparation.

Build and check runners fetch their preceding published lock first (the
parent of the version-only change), then overlay only the staged entries
in a disposable Cargo home on the hosted runner. Use the pinned Cargo
sparse cache format and offline mode. Never save that cache, read
credentials, patch dependencies or change the source identity. Local
preparation uses a new temporary Cargo home. Keep the ordinary branch
warming path. A read-only manual rehearsal uses the current public
version as its source, with the same staging steps and no draft access.

A separate fresh runner waits for the daemon workflow for that tag and
commit, requires success, then fetches the reviewed lock from crates.io
and runs the dependency policy check online. Compare the normalized
resolved packages and features of the staged and published graphs. Pass
only the confirmed commit to the signing gate. The tagged source and
test jobs must both succeed. The original signing job still obtains the
public key from the published crate and independently verifies its input.

## Failures and evidence

Bound all waits and fail closed on changes, cancellation, unavailable
inputs, stale locks, a changed Cargo format, an unpublished dependency,
or a failed job. A retry starts with new scratch state. Only the old
unsigned draft and tags may need cleanup. Existing releases and users'
installations never change. No product protocol changes.

Exercise the preparation against a released pair, compare published
checksums and resolution, corrupt an archive and a lock, check the job
graph and run unpublished branch builds. Estimate the complete path
using measured overlaps and separate actual signing and publication
timings. Only a public release measures the entire interval.

## Independent review

2026-12-19. Require the SHA of a successful tag push for the daemon
release workflow, equality with the checked draft commit and a fresh,
uncached registry check including resolved edges and features. Only use
the packaged files named by the lock. Disable cache saves for staged
rehearsals too. The sequential path uses published packages directly
when the daemon workflow is already successful at preparation time.
