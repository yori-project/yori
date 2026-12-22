# T10f.10 · A portable Rust panel from reviewed source

[M10f](../gates/M10f.md) · Reviewed · 22 December 2026

## Promises

1. Exercise the same API 4 events, views, validation and private grants
   with a portable package on Mac and Linux. No daemon or default change.
2. Accept only reviewed test inputs in the explicit harness. A module is
   data. Only a separately pinned app-owned runner enters the OS sandbox.
   Preserve all native distribution checks and test both engine choices.
3. Keep the application ignorant of guest-specific UI and data. An
   ordinary guest gets only its bounded standard input and output.
4. Keep source listing, signature verification, approval and grants
   independent. Refuse mismatched pins, versions, bytes and permissions.

## State and messages

The local catalogue experiment binds a repository, version and source
commit to a reviewed Git submodule. Use the committed tree and recorded
version. Build a clean export of the reviewed source with locked offline
inputs outside the signing step. Never execute PR code at install, with
secrets or in the validator. Use separate disposable publisher and policy
keys. No live endpoints, new installation authority or key migration.

Use the existing signed release domain and envelope with a distinct
target wasm32-wasip1, asset panel-v4.wasm and a source field containing
the full lowercase commit SHA. Omit team for portable packages. Include
the existing repository, version, scopes, name, digest, id and API.
Publish only to a fresh local directory. Use existing signed policy,
catalogue and independent image checks. The test build pins its fixture
root and the set of signed manifests by SHA-256 independently of the
fixture directory. Never accept a portable target from the network.
Separate portable storage from native storage by hashing a distinct
domain, publisher key, canonical repository and id with unambiguous
boundaries. Deny silently changing identity on update.

## Transitions

Review local catalogue or simulated GitHub URL, obtain consent, and
verify signed policy and bytes using the existing machinery. Store the
module as private data in the package cache. Prepare the app-owned
runner from an independently pinned build, bounded and specific to the
platform. Keep the probe, sandbox and supervisor. Never substitute
another executable after failure. Send the module in the first exchange
as a little-endian u32 byte count and exactly that many bytes, at most
2 MiB minus four. The runner replies ready followed by LF after linking.
Subsequent exchanges use unchanged API 4. Check the same boundaries on
reopen. Use existing activation, save and cleanup rules.

Run one module per process. Restrict WASI imports to validated bounded
standard stream operations and termination required by the Rust guest.
Expose no preopened directories, ambient environment, daemon, network,
shell, clocks, inherited descriptors or opaque system services. Deny
unknown imports, start sections that do work before limits, and invalid
memory or function shapes. Bound memory growth, tables and execution.
Use per-request metering with existing process supervision for wall time,
idle use and emergency cleanup. A limit violation stops the guest.

## Failure and acceptance

Tests cover mismatched source/version/signature, changed bytes, malformed
or oversize modules, refused imports, loops and memory growth. A failed
install cannot activate a release. Existing draft, lease, rollback,
revocation and offline tests still apply. Use separate scratch homes.
Kill or failed writes leave no trusted partial package. A missing runner,
older host or unavailable sandbox must refuse launch. Exercise S-090,
synthetic edits and ten concurrent guests. Record time, memory, size and
platform failures. No change to production activation or scope.

## Review

Independent design reviewer, 22 December 2026. Keep team and source
mutually exclusive. Recheck test pins at preflight. Store module 0600
and runner 0500 separately, cap runner reads at 32 MiB and remove both.
Acknowledge only after validation, before any guest code. Refill fuel
only with fresh host input. Keep the 64 MiB OS limits, no parallel
compilers or external caches. Use distinct test homes for concurrency.
The owner allowed the compiler licence exception for the standalone
comparison only. See [the recorded decision](../gates/M10f.md).

Independent implementation review identified fixture paths, source
object types and publisher continuity as trust boundaries. Module
reads now refuse symlinks and nonregular files. The catalogue checks
the object type of the pinned commit. Tests cover identity changes
and separation from native storage. See the [local results](../portable-panel.md).
