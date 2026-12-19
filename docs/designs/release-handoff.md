# Design T10a.2 — Prepare desktop releases

[M10a](../gates/M10a.md) · Reviewed 2026-12-19

## Promises

One local command prepares a new version after crate publication.
It makes no remote writes or commits. A version-only release cannot
change unrelated dependencies. Existing build, check and manual tag
steps still apply. No user data or changes to the shipped app.

## State, messages and transitions

A private workspace Rust tool takes a newer stable numeric version.
It requires a clean tracked checkout and works on a disposable copy of
the index. Read workspace and locked packages as TOML. Select the
workspace packages and the published Yori packages at the current joint
version, leaving the separately versioned relay protocol alone.
Ask Cargo for current versions of those registry packages in the copy.
Use only the requested version and corresponding checksums in the original
lock, preserving all other entries, edges and pins. Require Cargo to accept
the result with --locked before touching the originals. Check again for
local edits, then replace only Cargo.toml and Cargo.lock. Review the diff
and run normal checks. The author can start the command with the existing
gh run watch --exit-status command so it runs as soon as publication succeeds.

## Failure

Missing publication, a newer registry release, a newly required dependency,
an edit during preparation, interrupted network or invalid input stops
preparation. If the dependency graph really changed, review that separately.
A crash between the two local file replacements leaves an uncommitted diff.
Git retains the originals. Do not tag a failed preparation. No secrets
or persistent background services. Test a real previous release, invalid
versions, incomplete updates and preservation of unrelated edges.

Independent review requires an explicit relay exclusion even at a matching
version, exact registry source and unique version checks, full Cargo
resolution, and a fresh checkout comparison before writing.
