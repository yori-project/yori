# Design T10a.4 — Fewer Macs for a release

[M10a Q5](../gates/M10a.md) · Draft 2026-12-24

## Promises

A tag queues for a Mac three times instead of seven: once for everything
before signing, once to sign, once to check the signed draft. No check,
approval, artifact or signing boundary changes. A push to `main` that
releases a version doesn't build beside its own tag.

## What moves

- The macOS build, both final check groups and the bundle become the one
  job of `macos.yml`, in that order. This undoes the split of the final
  checks in [T10a.2](release-final-check.md): it saved about four minutes
  of work and cost another wait for a Mac.
- The publication check moves to Linux. It compares a resolution that
  doesn't depend on the platform, and runs the dependency policy.
- Warming `main`'s caches after a release moves to the end of the tag's
  run, which starts it with `workflow_dispatch`.

## State

The tests run Yori, so the address usage reports go to and the release's
name are set for the build step alone. The build is uploaded before any
check runs. The bundle is made after them from the same files, and
signing refuses a bundle whose app isn't the uploaded one, as before.

## How it fails

- **No Mac comes:** one job to restart instead of up to five.
- **A check fails:** the other group still runs and reports, there is no
  bundle, and signing is blocked. A restart repeats the whole job.
- **The daemon's files never come:** the bundle step gives up after half
  an hour.
- **The warming can't be started:** the release is unaffected. The next
  one builds from older caches, only slower.

## Evidence

The decision to build or warm is run against the project's own releases.
A branch run exercises the macOS job, with its time and free space. The
next release's waits are compared with 0.1.31's.
