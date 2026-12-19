# Design T10a.1 — Overlap desktop release work

[M10a](../gates/M10a.md) · Reviewed 2026-12-19

## Promises

1. Keep the same locked, optimized builds, checks, file set, tag-only
   draft access and approvals. No product changes or automatic publication.
2. Linux packaging waits only for Linux and the daemon files. Staging the
   Mac bundle waits only for macOS and its daemon. Windows can compile
   throughout. Never run the installer with a draft token.
3. Overlap Windows dependency preparation with build cache restore. Keep
   Cargo responsible for dependency checks and freshness.

## State, messages and transitions

The caller plans once and calls the read-only build workflow separately
for each platform. Pass the platform as a literal. A separate tag-only
job waits for the unsigned draft and stages the three daemon binaries
as same-run artifacts. The two Linux packagers return one pair of files
each to this run, without draft access. After all desktop builds and both
Linux packages succeed, recheck draft state, upload the six desktop files
and collect the draft. The independent check, bundle, protected sign and
verification jobs keep their existing prerequisites. No other draft writes.

On Windows install the pinned Rust toolchain while restoring the native
library and Cargo outputs. Retain the existing cache paths and keys.
Wait for successful installation before using Cargo. The first split
registry experiment lost all compiled cache hits and the child process
lost its output stream when the parent ended. Have the child write its
own log, and report failures before building.

## Failure and evidence

A missing or changed draft, failed build, transfer or check blocks signing.
A cache miss builds normally. A cancelled worker loses its temporary
files. A failed installation must be visible and bounded by the job timeout.
No signing inputs or secrets on branches. Check the workflow graph against
the previous tag and run read-only branch builds plus public verification.
A real tag is required to measure draft operations and protected jobs.

## Questions for the owner

The [final checks](release-final-check.md) follow Q3.

## Review

Independent release review, 2026-12-19. Record the SHA-256 digests of
the three staged daemons and compare them against the collected draft
before signing so the packages cannot silently use earlier binaries.
The Windows follow-up requires a fresh result file with the exit code,
a log owned by the child and a bounded wait.

## Reduce packaging waits

On v0.1.26 the package job refreshed the Ubuntu indexes and requested
an already-installed RPM toolchain. Test for both rpm and rpmbuild first.
Keep the installation when either is absent and the existing package
script's tool checks. Do not change the package formats or their checks.
Poll for the complete unsigned draft every five seconds for ten minutes, then every 30 seconds until the
one-hour deadline. A lookup error still fails the job. Use this interval
only for a version tag. No new branch permissions.

Verify the pinned runner has both programs. Test that either missing
tool still leads to installation. Compare release jobs with the tag and
run a branch build without signing credentials.

Independent review, 2026-12-19. Limit faster polling to ten minutes
to avoid excessive API requests during an extended wait.
