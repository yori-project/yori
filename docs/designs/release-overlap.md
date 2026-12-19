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

On Windows restore the registry cache apart from compiled outputs. Start
a locked Cargo fetch for the Windows target while restoring the native
library and compiled outputs. Keep those paths disjoint. Require successful
completion before compiling. Keep separate keys for the new cache layout,
with the same platform, toolchain, lock and native compatibility rules.
Measure on the same source with a previous-version cache and on a warm hit.

## Failure and evidence

A missing or changed draft, failed build, transfer or check blocks signing.
A cache miss builds normally. A cancelled worker loses its temporary
files. A failed fetch must be visible and bounded by the job timeout.
No signing inputs or secrets on branches. Check the workflow graph against
the previous tag and run read-only branch builds plus public verification.
A real tag is required to measure draft operations and protected jobs.

## Questions for the owner

None for build scheduling and caches under Q1. A change to the order
of local version checks will be reviewed separately if approved.

## Review

Independent release review, 2026-12-19. Record the SHA-256 digests of
the three staged daemons and compare them against the collected draft
before signing so the packages cannot silently use earlier binaries.
