# Panel release policy and operations

Yori accepts a public GitHub repository. The app verifies the publisher
manifest and matching Apple Developer ID team and notarisation before
running a package. It verifies an independent app-owned isolation probe
under its own team and digest. Signed blocks override approval and user consent.
No approval grants access.

## Activation

Standalone app builds require the explicit `panels` development feature
on supported targets. Workspace builds unify the scenario harness and
must never ship. Verify absence with `just panels-disabled` on Linux.
On Apple silicon build the standalone package both without features and
with `--features panels`, then test both on a real Mac. Default activation
requires a reviewed feature change after provisioning, successful native
sandbox denial, Keychain, signing, notarisation and owner acceptance.

## Provisioning a distribution build

Follow the [Notebook staging guide](../../../docs/designs/panel-staging.md)
to prepare the signed assets and separate public trust inputs for review.

The two JSON inputs remain null for development. The [probe](probe/README.md) has a separate app-owned build. Under a
separately authorised distribution process, provide **only** the public
Ed25519 approval key as 32 JSON byte values in `approval-key.json`.
Provide `probe.json` with `team` (10 uppercase letters or digits),
`probe` (signed, notarised app sandbox probe as an array of bytes)
and `probe_digest` (SHA-256 of those independently reviewed bytes).
Set `YORI_PANEL_RUNNER` and `YORI_PANEL_RUNNER_SHA256` when building to
embed the [portable runner](portable/README.md). On Mac sign it with the
app team's Developer ID and notarise it first, then pin the final bytes.
Missing probe evidence stops execution. Missing approval key leaves
approval unavailable and prevents launch. These are app trust anchors. Adding or withdrawing
a release does not change them. Never ship a test key, probe or harness.

## Prepare a release manifest

Build `cargo build --locked -p yori-app --example panel-catalog`
from the workspace root. Use the resulting `target/debug/examples/panel-catalog`
as `tool` below. All commands are offline. Each signing command reads
exactly 32 raw Ed25519 seed bytes from standard input. For local rehearsal,
use two independent throwaway seeds, e.g. from a random source in a
private scratch directory. Keep credentials out of shell arguments, logs,
repositories, package assets and the app. Never reuse a publisher key as
the Yori approval authority.

Prepare a strict UTF-8 JSON object in `payload.json` using the shared
[schema](../src/panel/manifest.rs). Include exactly these fields.

| Field | Meaning |
| --- | --- |
| id, name | Lowercase identifier and plain ASCII display name |
| repository | Canonical lowercase https://github.com/owner/repo |
| version | Exact stable tag such as v1.0.0 |
| api, target | 4 and aarch64-apple-darwin for distribution |
| asset | Lowercase executable basename ending in -aarch64-apple-darwin |
| digest | Lowercase SHA-256 derived locally from the final executable |
| team | Apple Developer ID team of the executable signer |
| scopes | Array containing any subset of storage, project, selection once |

A portable release has target `wasm32-wasip1`, asset `panel-v4.wasm`, a
`source` field with the full commit instead of `team`, and its signed
envelope is named `yori-panel-wasm32-wasip1.json`.

The publisher prepares two assets for the same stable release, a single
prebuilt executable and this signed envelope. No archives or scripts.

```sh
tool=target/debug/examples/panel-catalog
manifest=yori-panel-aarch64-apple-darwin.json
"$tool" seal payload.json < publisher.seed > "$manifest"
"$tool" fingerprint "$manifest"
```

The signature covers the release domain and exact payload bytes. Compare
the fingerprint with the signed release shown by the app. Verification
proves possession of that key. Review ownership independently, including
the repository and actual Apple team, before trusting the publisher.

## Registry operations

Use the [registry operator](https://github.com/yori-project/plugins/blob/main/docs/operator.md)
for the single authoritative signing sequence. The app tool only seals
and fingerprints releases. Listing and approval are separate. A withdrawal
removes a fingerprint from approvals. A permanent block adds both the
fingerprint and executable digest to the signed denial set.

The proposed public directory is `https://yori-project.github.io/panels/`.
The app checks `approvals.json` on release review or Extensions refresh
and retrieves `catalog.json` for browsing. These fixed HTTPS requests
carry no repository choice. The Ed25519 domain is
`yori-panel-approvals-v1\n` followed by the exact UTF-8 JSON payload.
Require a positive, monotone generation, Unix issue time, an explicit
`expires` field, sorted unique lowercase SHA-256 arrays
`approvals` and `blocked`, and `catalog` binding the exact catalog bytes.
Reject forks, rollback and any block deletion. An interrupted refresh
requires fresh verified recovery. A signed null expiry lasts until
replaced, including offline. Earlier numeric deadlines are enforced
and must follow issuance by at most seven days. A disconnected app
may miss a new block indefinitely. The app learns blocks on refresh or
review and rechecks locally before opening, including cached installs.

Provision this version of the host before rollout. Earlier hosts cannot
enforce blocks. No distribution service is configured in this build.
See the [controlled fixtures](../tests/fixtures/README.md) and
[private panel guide](../../../docs/private-panel.md).

## Local policy recovery

If another refresh is busy, wait for it to finish. An interruption
requires a fresh online check. An invalid response means check the
authority, signature, validity interval, generation and block history.
Do not grant permissions or bypass verification to resolve a failure.

Under the private writer lock the app stages a verified candidate,
records its SHA-256, writes a signed mirror and replaces accepted.json
before removing the candidate. Each replacement is durable. The app
can repair a damaged accepted copy from the exact matching signed
mirror. Refresh again after that repair. A signed conflict, damaged
candidate or inconsistent evidence stops use. Preserve the files and
consult support. Recover only from independently verified evidence for
the same exact durable decision including pending blocks. Never delete
the cache, restore an older generation or use a fresh response as a
trust reset. Local rollback of the entire app home by a privileged actor
is outside this protection.
