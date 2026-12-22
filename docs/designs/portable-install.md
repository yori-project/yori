# Design T10f.13 · first live portable install

Gate [M10f](../gates/M10f.md) · Reviewed 22 December 2026

## Promises

1. The desktop stays unreleased, panels stay opt-in and the desktop
   release workflow stays unchanged. Use scratch homes throughout.
2. The app team signs the interpreter and isolation probe. A plugin
   publisher signs only a manifest. No plugin runs on a signer.
3. Publishing a listing gives no approval or permission. Approving the
   first portable release requires an independently reproduced module,
   an explicit human decision and a separate reviewer signature.

## State and messages

Keep the current API 4 release, review record and policy formats. Keep
the existing publisher and policy keys in separate protected environments.
Only public keys, signed envelopes, source revisions and exact digests
cross between roles. The runner and probe belong to the app alone.
Credentials never enter artifacts. No daemon messages change.

## Acceptance checks

Before the change the Mac job requires a native plugin and the publisher
cannot stage a portable manifest. Check the runtime-only path accepts
exactly two app files, rejects a changed file and never enters the
native seal step. Check the portable workflow against a disposable
publisher and reject changed source, key or tool pins. Run S-090 with
the reviewed module and verify the signed service separately.

## Transitions

1. Build both Mac executables on protected main without signing secrets.
   Check the architecture and record the hashes of the exact two files.
   After review, bind a fresh signing job to that run's artifact and
   digests. Verify Developer ID and team on each file and require an
   accepted notarisation for the pair. Restore tag-only access after
   success, failure or cancellation. Record signed hashes and submission ID.
2. Build Notebook twice from an exact public revision on isolated Linux.
   Compare with the reviewed digest. Prepare the API 4 payload with its
   version, source, digest and scopes. Use the independently pinned
   publisher tool in a protected job to seal only that reviewed payload.
   Verify the signature, key and fingerprint before publishing the exact
   release files. Review the README and release notes for local storage.
3. Initialise the policy once with no approvals. Before allowing access
   to the seed, permanently reserve the authority, run ID, commit and
   empty catalogue hash in protected configuration. Keep this separate
   from the reservation for subsequent generations. Archive the signed
   pair and its pending hash outside temporary workflow storage.
   Verify the pair with the pinned key, deploy both files together and
   compare the public bytes before recording the protected checkpoint.
4. Validate the listing against the public release and source submodule.
   Merge the listing and rebuild separately from that pin. On a separate
   signing machine compare the record hash with the builder's output,
   then attest that release. Merge both the release and its attestation
   under their fingerprint in `decisions/`. Within seven days of the
   rebuild, dispatch and reserve the waiting approval run. Check the
   record hash independently and use the protected reviewer public key.
   Verify the successor against the current checkpoint before and after
   deploying it. Migrate the first timed policy using the
   [catalogue transition](catalogue-on-change.md).
5. Build the Linux runner for x86_64-unknown-linux-musl from the reviewed
   locked source. Pin each runner's independently checked final digest.
   Embed the public policy key and, on Mac, the verified probe bytes,
   digest and team in a scratch checkout. Build only the standalone app
   with `panels` and no harness. Install
   from Discover in a fresh home, compare the displayed fingerprint,
   check permissions start off, grant storage for synthetic text, close,
   reopen and remove. Check Mac and Linux independently.

## Mac tickets

The system caches notarisation tickets. The app stores no ticket state.
Before checking signatures, verify each embedded helper against its app
pin. Stage it privately and rename that same checked file for launch.
For each helper on a signed portable launch, first require
the full local Developer ID, team and notarisation check. On success,
continue without requesting a ticket. A cached result may not reflect
later revocation. Only a requirement mismatch
(`codesign` exit 3) may lead to a second local check of the same file
with the same identity requirement without the ticket clause. Only if
that passes may macOS look up a ticket once with `--check-notarization`.
Require the full original rule on that call. Use the same canonical
private file, strict verification and all architectures throughout.

All checks for a file share its existing 15-second deadline. Cancel on
close and terminate the checker. macOS may finish an outstanding request.
Refuse other exits, missing tools,
failed identity checks, timeouts and unavailable tickets. A later open
starts from the local check again. Native panels stay local. A plugin
cannot supply a lookup path, hostname or team. Neither the daemon nor
guest gets a new capability. Exercise cached, missing, mismatched,
cancelled and offline paths independently of the system ticket cache.

## How it fails

Refuse changed inputs, missing approvals, repeat attempts, expired
evidence or unexpected signers. Never sign a replacement after an
ambiguous interruption. Recover the existing artifact and reservation
before another operation. If the initial signed pair may exist but
cannot be recovered, retire the key. Never initialise it again.
Keep a verified copy of each generation.
If publishing fails or the two files disagree, retry the same signed
pair and keep the old checkpoint until both match. Stop if another
publisher advanced it. The client rejects a mismatched pair.
Use a signed withdrawal or block for a bad release. Never reset history.

## Operator checks

Dispatch **Stage Mac panel runtime or native Notebook** with
`runtime_only` on and all other fields empty. The signing approval
covers only `panel-runner` and `yori-isolation-probe`. Compare the
commit and both hashes in the summary with the reviewed inputs.
The workflow skips native publisher sealing. Verify the final files
in `notarised-inputs` against the signed hashes and Apple team.
The app-only job has its own queue. Both Notebook workflows share the
publisher queue, so only one can reach the publisher key at a time.
Build and test the runner on Apple silicon. Use the Intel Mac pool for
the runtime signing job to avoid a second wait for an Apple silicon
builder. Both jobs verify that each binary contains only arm64 code.

### One recovery after a builder shortage

The two Apple silicon builds in runs 4 and 5 produced identical files.
Neither signer started. If runs 6 and 7 both lose their builder before
any step starts, only dispatch 8, attempt 1, may explicitly recover the
pair from run 5. Check all four job histories again. Require protected
main and the exact earlier revisions. Compare the source trees locally,
allowing only the reviewed workflow, recovery action and gate documents
to differ from run 5. No operator-supplied run, artifact or digest.
Require first attempts and successful arm64 preparation and tests in
4 and 5. For 6 and 7 require no assigned builder and zero recorded
steps. All four must have zero signing steps. Reject missing evidence.

On a fresh Intel Mac without signing secrets, check the pinned archive
identity, size, digest and contents before extracting the two regular files.
Check both pinned file hashes, arm64 and ad hoc signatures. Both review
and signer identify the original source separately from the recovery
commit. Upload a fresh artifact in this run. The usual signer still
requires manual release approval and checks the digest of both hashes
against a constant in the workflow. Signing, entitlements and notarisation
stay unchanged. If any check fails, the artifact expires or another
dispatch takes the slot, stop. Remove the recovery path after the attempt.

### Portable publication

For **Seal portable Notebook** first follow the independent tool
pinning steps in [panel staging](panel-staging.md). Check that the tool
understands portable manifests. Compare the public commit, Cargo version,
two Linux builds and all three permissions to the approval summary.
The workflow checks their format. The reviewer confirms their origin.
Download the signed envelope and check the signature, fingerprint,
publisher and release files independently before uploading them.

## Review

Independent design review on 22 December identified the need for
permanent bootstrap records, recovery after artifact expiry, explicit
approval ordering, separate runner signing and Linux verification.
All are incorporated above. A second person normally holds the review
key. The gate records the owner's exception for this rehearsal.
