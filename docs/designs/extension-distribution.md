# T10f.16 · Distribute Extensions

[Desktop gate](../gates/M10f-desktop.md) · Built · 23 December 2026

## Promises

1. Only the standalone release builds on Apple silicon and x86-64 Linux
   include Extensions. No harness, test authority, automatic installation
   or permission grant. Plain Cargo builds retain their current defaults.
2. Build failures stop packaging. Both supported builds pin the exact
   runtime and public catalogue key. The Mac also pins the isolation probe
   and app team. Keep every launch check, including the Apple ticket check.
3. No signing credentials or mutable helper downloads in a desktop build.

## State and messages

A distribution feature includes panels. Its build script rejects harness
features, unsupported targets and developer overrides. Keep the public
authority as a pinned 32-byte JSON array. Keep the two signed Mac files from
the reviewed signing run in the source tree as non-executable inputs.
Rebuild the Linux runner from locked source for musl with remapped Cargo
paths before joint inputs switch Cargo offline. No new client, guest or
daemon messages, files on a user's machine or signing roles.

## Transitions and failure

On each supported release build, check the required files against reviewed
SHA-256 constants before embedding the checked bytes. Recheck when inputs
change. The build script writes only under Cargo's private output directory.
A missing, interrupted, corrupted or stale input fails the build. A retry
revalidates it. A changed runner needs a new reviewed digest and a new Mac
pair needs signing and notarisation. Never fall back to a fixture or empty
configuration. The app keeps the existing offline, block, permission,
crash recovery and machine switch behaviour.

Compare the Git trees of the runner and probe sources, manifests, locks,
toolchain and Cargo settings with the signed build before packaging.
Check the final standalone app for the public key and exact required
helper bytes, including their absence on unsupported platforms. Check
the runner licences independently. Include notices via the app binary.
The x86-64 Debian and RPM packages require Bubblewrap. Explain a missing
or blocked sandbox without recommending a weaker system policy.

## Acceptance

Exercise refusal of corrupt and missing inputs and a harness build.
Build the standalone app on both targets, check the actual embedded
bytes, exercise a live Notebook install in scratch homes and run S-090.
Rehearse the read-only release workflow including Windows and ARM Linux.

## Review

Independent review on 23 December flagged stale Mac binaries, missing
Linux sandbox dependencies and licence notices. The revised design
addresses all three. Compare a pinned Git digest even in shallow
checkouts. Verify architecture-specific metadata, upgrades, builds on
two Linux hosts and rejection of stale sources and blocked isolation.

## Disk image capacity

All three attempts at packing the candidate ran out of space inside
the image. The same staged files fit with explicit capacity. Measure
the staged folder's apparent size in KiB after signing, without following
the Applications link. Add 32 MiB for filesystem metadata and allocation
rounding. Pass that capacity to the existing compressed image command.
Measurement, creation and verification failures still stop the build.
No change to signing, privileges, contents, approvals or publication.
Test the actual candidate and check the mounted image read-only.

Independent review accepted the sizing rule with explicit KiB units,
validation and a read-only mount check outside the protected job.

## Verification

The independent implementation review found no code blockers. Include
the standalone distribution feature in the Apple silicon lint pass.
The [branch rehearsal](https://github.com/yori-project/yori/actions/runs/51260037641)
verified all four desktop targets and the previous public release.
The Linux runner reproduced the pinned digest on both builders.
With the staged 0.1.28 crates the Mac and Linux standalone apps installed
Notebook from the live catalogue in scratch homes. The Mac launch
started with no grants. Linux saved a synthetic note with only storage
enabled. The Mac image mounted read-only and passed signature, bundle,
version and embedded file checks after sizing. Test upgrades from 0.1.27
installed Bubblewrap on Ubuntu 26.04 and Fedora 44. These local builds
used no production signing credentials.
