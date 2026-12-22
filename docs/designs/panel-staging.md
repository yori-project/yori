# T10f.7 · Stage a Mac release candidate

[M10f](../gates/M10f.md) · Reviewed by the coordinator · 21 December 2026

## Promises

1. Staging has no publication permissions, deployment, default activation
   or app installation. No desktop release or daemon changes.
2. The signing runner never executes Notebook code. The trusted app
   source supplies its own probe and offline publisher. A protected
   reviewer approves the exact unsigned files before any signatures.
3. A publisher key belongs to Notebook. The registry authority contributes
   only its separate public key. Approval and grants remain independent.

## State and messages

A manual dispatch on reviewed Yori main identifies a successful manual
Notebook main build by run ID, commit SHA and immutable archive SHA-256.
Require a first attempt on each side. A dedicated, read-only Actions token
for the public Notebook repository can retrieve the cross-repository
artifact. Do not expose it to publication tooling or to submitted code.
Use only the fixed repository and workflow. No checkout, build dependency
or direct path into the other repository. Exchange only the five flat,
size-limited files in the unsigned artifact.

## Transitions

1. An unprivileged macOS job verifies build provenance, the immutable
   archive and its exact contents. Stream the named regular files to
   private scratch paths with bounds. Fail on extras, links, duplicates,
   unexpected metadata, invalid material or an incompatible executable.
   Build the probe from this app revision with locked inputs. Stage
   only these files, record their checksums and the two source commits
   for independent comparison and approval.
2. A fresh runner under the existing protected release environment
   rechecks job identity and approved hashes, accepts only the expected
   inputs and never runs them. Use runner tools only for signing, with
   no checkout, build, publisher or seed. Sign both executables under
   Developer ID with the hardened runtime and timestamp. Reject either
   signed binary above 2 MiB before submitting. Submit a
   zip for notarisation, require explicit acceptance and verify the team,
   requirements and final bytes. Record the accepted submission ID before
   checking the binaries so a subsequent failure can be reconciled.
   Remove the temporary signing keychain.
3. Bind the signed files and original checksums to a second review by
   artifact ID and digest. A separate protected publisher runner gets
   no Apple secrets. It checks both signatures and notarisation against
   its own public team pin, checks the publisher tool against a separately
   provisioned digest and verifies the approved version.
   Sign the API 4 manifest over the final Notebook digest using the
   publisher seed on stdin. Check against the pinned publisher key.
   Stage the executable, signed envelope, README and screenshot for
   review, the exact notes as separate release body, and app trust
   inputs with probe bytes, digest, team and approval public key.
   Operator review must precede any subsequent use.

Both Mac runners start with an empty ticket cache. Bare executables
have no attached ticket. Use `codesign --check-notarization` to request
the ticket from Apple and require the explicit `notarized` condition
alongside the pinned team. Bound retries for ticket availability. A
successful submission or a valid signature alone cannot authorise sealing.

## Failures and limits

Reject missing or malformed inputs and key mismatches. Serialize jobs.
A failed or cancelled run emits no usable approval. Never reuse a partial
submission or failed attempt. Reconcile any Apple submission before
starting again. No local test uses credentials or contacts Apple. Test
disposable publisher keys, swapped inputs, wrong hashes, malformed
packages, workflow lint and file bounds. Both protected environments must
restrict branches and require independent approval. This work neither
enables those settings nor demonstrates successful Apple notarisation.

## Independent publisher pin

Before any live run, independently review the app commit that supplies
the publisher, including the shared manifest, signature and image
validators, lockfile, build scripts and toolchain. Use a clean Apple
silicon checkout of that revision and a disposable build account with
no credentials. With the reviewed dependencies cached run

```sh
git rev-parse HEAD
export MACOSX_DEPLOYMENT_TARGET=13.0
cargo test --locked --offline -p yori-app --example panel-catalog
cargo build --locked --offline -p yori-app --example panel-catalog
cp target/debug/examples/panel-catalog panel-catalog-aarch64-apple-darwin
shasum -a 256 panel-catalog-aarch64-apple-darwin
```

Record the commit, toolchain and digest of these exact bytes out of
band. Under separate authorisation, provision this one asset at the
Yori GitHub release for `panel-publisher-<full tool commit SHA>`. Use a
dedicated prerelease, never a desktop version tag or latest release.
Check tag triggers before provisioning. The workflow only reads this
URL. It never creates a tag. A second reviewer compares the hosted bytes
with the independent record and pins `PANEL_CATALOG_COMMIT` and
`PANEL_CATALOG_SHA256` in the publisher environment. Never pin a digest
from a staging job or download alone. Review compatibility with the
staging commit before each use. Repeat this process if the tool or its
shared validators change. No bit-for-bit rebuild assumption is needed.

## Operator handoff

Keep staging disabled until the owner authorises live use. Treat all
Actions artifacts as public. Do not stage confidential material.

The [rehearsal decision](../gates/M10f.md#live-staging-rehearsal--locked-21-december-2026)
permits the owner to approve their own dispatch for this run. Limit
access for main to the rehearsal window. Preserve the desktop tag policy.
The public candidate lookup uses the read-only job token unless a
dedicated read token is configured. A refused download stops preparation.

1. Require protected main on Yori and Notebook. Review both workflows,
   lockfiles, source revisions and the exact Notebook candidate. Allow
   protected main in Yori's existing `release` environment only after
   reviewing all consumers of that environment. Keep desktop tag rules,
   require an independent reviewer and disable self-review and bypass.
2. If required, give Yori's `NOTEBOOK_ACTIONS_READ` secret only Actions read access to
   `yori-project/yori-notebook-plugin`. Keep the existing Apple secrets in
   `release`. Protect `notebook-publisher` separately with main only,
   independent review and no bypass. Only there set `NOTEBOOK_SEED_BASE64` to the
   base64 encoding of a dedicated 32-byte publisher seed. Set variables
   `NOTEBOOK_PUBLIC_KEY_HEX` and `REGISTRY_PUBLIC_KEY_HEX` to independently
   verified 64-character lowercase public keys. Pin the public Apple
   team in `NOTEBOOK_TEAM_ID`. The registry private key stays outside Yori.
3. In **Stage Mac panel runtime or native Notebook** leave
   `runtime_only` off and supply the Notebook candidate run ID,
   full commit SHA and archive SHA-256 without a prefix. Compare the
   preparation summary against both reviewed commits, the original
   archive and all six file hashes. Confirm provenance, publisher, team,
   permissions and release materials before approving signing.
4. Before approving the publisher, compare the signed hashes, team,
   submission ID and accepted status against the Apple review and
   check the independent publisher pins. Download the successful run's
   staged artifact within seven days.
   Compare its checksums with the workflow summary and run
   `shasum -a 256 -c SHA256SUMS`. Check `provenance.json`, Apple's
   submission record, the final fingerprint and signed binaries.
   Hand the complete `notebook/` directory to the registry candidate
   tool for separate review. Preserve `RELEASE-NOTES.md` byte for byte as
   the release body. The other four files are assets. Review `app/`
   separately under the [host provisioning rules](../../crates/app/panels/README.md).
   This workflow never publishes a release or modifies host trust.

## Offline evidence and remaining checks

On Apple silicon the native candidate and probe passed local archive,
review, binding and staging steps with disposable keys, a local copy of
the publisher and simulated notary metadata. The registry candidate
check accepted the Notebook files. The separate handoff verified all
ten staged checksums. A link, extra member, changes before either
approval, a mismatched publisher digest and either binary exceeding
2 MiB at the submission boundary each failed. The Rust example tests
cover key separation and the output pins. Live GitHub provenance,
environment enforcement, tool hosting, Developer ID signing,
notarisation and end-to-end host installation still need an authorised
rehearsal before rollout.
