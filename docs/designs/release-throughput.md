# Design T10a.1 — Release throughput

[M10a](../gates/M10a.md) · Reviewed, 2026-12-19

## Promises

Preserve all four release builds and seven desktop artifacts. Reuse native
libraries across crate version bumps on the same platform.
The pinned library build validates its own target, options and inputs.
Keep the same compiler profile and locked crates.

## State, messages and transitions

Restore the nearest compatible native cache by platform and architecture
when an exact version misses. Keep Cargo caches separate by platform.
Avoid duplicate main builds for version-only lockfile changes while
retaining dependency warming and manual dispatch. Only version tags
continue beyond building. After add, run both Linux package architectures
independently alongside the environment-approved disk image. Collect the
complete draft in a separate job after both finish. Its write token is
necessary to see drafts. It never runs their contents. Keep the read-only
check and the separately approved signing job unchanged.

## How it fails

A failed build, missing package or changed draft blocks signing. Keep
ref-specific concurrency, verification of the exact ten files, digests,
trusted commit and signature. Cache misses build normally. No new
messages, persistent user state, peer requirements or retry behaviour.

## Questions and review

Independent reviewer, 2026-12-19. Preserve architecture-specific checks,
keep publishing jobs behind all prerequisites and run branch tests without
release credentials. No open questions.

## Smaller native restores

Restore the built native library with its stamp and headers. The locked
crate already validates its inputs and locates and validates the pinned
Zig on a library miss. Do not transfer Zig or the downloaded source tree
on every warm desktop build. Keep platform boundaries and fallback on
a crate version bump. Test a cold native build and a warm repeat on
each platform. No change to build options or release gates.

Independent review approved this change with a separate cache namespace
per OS and architecture. A stamp identifies inputs, so trusted cache
provenance is still required.
