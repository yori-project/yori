# Panel review corrections

[M10f](../gates/M10f.md) · Reviewed · 2026-12-20

These are implementation proposals within T10f.1–9. Neither acceptance
on Mac nor new release trust follows from a successful dev run.

## Promises and transitions

1. Both supported architectures require the explicit panels feature. The
   harness enables it for tests. Default command lookup, bindings, sidebar
   and outbound requests stay disabled. Enable by default only after
   provisioning and separate native acceptance.
2. Pin reproducible inputs and compare actual bytes for both examples,
   the alternate optimisation update and independent app probe. A Rust
   verifier reads exported local builds, sources, locks, build recipes,
   toolchain and cross-link inputs. It never builds a downloaded package.
   Move the canary into a standalone app-owned build. Keep test pins
   separate from null production inputs. No profile or permission change.
3. Ignore empty edits. Bind composition to the edit revision including
   selection and cursor changes. Reject the ambiguous outstanding commit
   unless a new composition or input-method boundary intervenes. The
   platform does not identify arbitrary delayed commits. Never infer
   identity from text length. Show a persistent rejection if typing
   while busy cannot be applied safely. Do not replay onto a new reply.
4. Close the work queue immediately and drain accepted drafts on the
   worker under its existing exclusive lease. Keep shutdown waiting off
   interactive close, bound waiting on final exit. Reap every child.
   Reproduce cumulative exhaustion on real valid turns. The subsequent
   [CPU policy](../panel-cpu.md) replaces the lifetime limit. Process recycling remains
   a proposal. API 4 cannot prove the identity of a restored control or
   renewed consent across an in-flight change. No transparent restart,
   replay of a transfer, migration of memory-only data or grant renewal.
5. Surface capacity rejection prominently even after focus restoration.
   Retain drafts and trash. Offer manual editing of an existing note,
   with fresh consent for any future capture. Verify card identity and
   column after moves and recovery.
6. Distinguish policy contention, unavailable storage or network, damaged
   cache and rejected signatures. Never discard a damaged durable
   candidate. Keep an independent durable identity for exact signed
   recovery, including interrupted updates. No automatic trust reset.
7. Follow private edits with an observed terminal marker and verify the
   exact controlled project name. Check the actual catalog against local
   locks and all published checks. Investigate retained Wayland failures
   separately from subsequent runs.

## State, messages and failure

App-only local state. No shared messages, new capabilities, daemon state
or sync. Existing API bounds and encrypted draft rules apply. Session
identity and edit revisions are in memory only. Only the app owns policy
files under its existing private lock. Validate before staging. Persist
the exact identity before replacing accepted bytes, keep the candidate
through commit. On interrupted writes reverify every copy. Refuse
ambiguous damage, lower generations, changed equal generations, dropped
blocks and unverified replacements. No fallback to approval on failure.
Keep old snapshots readable. An incompatible restore stops before any
action, and stale deliveries have no destination. A forced exit can lose
undurable edits. No claim of native Keychain, signing, notarisation,
sandbox or distribution acceptance from cross builds or fixtures.

## Questions for the owner

Permanent reclamation needs a separate decision. Recommend explicit
confirmed deletion from trash with no automatic purge. No new shipping
dependency or activation proposed here.

## Review

Three independent reviewers checked the design on 2026-12-20. Use an
isolated default package build since tests enable the harness. Compare
signed digests and actual bytes. Preserve busy warnings through focus
restoration. Require exact authenticated recovery evidence. Check the
observer after the last edit. Renewal remains conditional on evidence
for grants, current identity and blocks, no storage after revocation,
exact guest checkpoints separate from drafts, unchanged focus and no
duplicate edits or repeated transfers. Otherwise keep it a proposal.

## Implementation review

The reviewers requested proof of real binding rejection, exact update
identity, empty IME commits, continued typing after a busy reply, an
action-only response, pending worker cancellation and offline recovery.
Use the app-owned worker list from spawn through exit, check for a closed
request queue before starting and activating the guest, and require fresh
review after repairing a cache. The sandbox probe has its own source
and lock. Its descriptor canary inspects descriptors 3 through 255.
Native launcher enforcement still needs verification.

The host only accepts a delayed composition on its original edit revision.
Empty commits do not consume cancellation. With no IME origin token, a
direct commit can be indistinguishable from the canceled one. The app
rejects ambiguous input. The 21 December review supersedes the
earlier lifecycle assumption. Permission callbacks alone never prove
origin. Observe an end, then a fresh composition from the same source
and its confirmation before resuming direct commits.
Text typed during an action is
rejected with a refocus prompt instead of being replayed across views.

## Linux child lifetime review

The launcher can exit while a stalled namespace PID 1 remains alive.
Keep the sandbox profile, session separation and limits. Use the
trusted Bubblewrap status channel to identify its direct guest, open a
Linux pidfd and verify parentage while the handle is pinned. Fail closed
without this evidence. On shutdown signal only that pidfd and let the
wrapper reap it before reaping the wrapper. Test both process identities,
including a stalled guest. No plugin receives these descriptors.

Withhold executable bytes until parentage and permission to signal the
pinned guest are established. Require pidfd support and readable procfs
in the Linux harness. Observe guest exit through a duplicate descriptor
in tests. Allow 250 ms for guest exit and wrapper reaping together, then
up to 250 ms to kill and reap a stalled wrapper. A timeout is reported
and never treated as proof of cleanup. Keep the final app wait bounded.
An independent review required the stopped-wrapper case and confirmed
the bounded fix. Test on Mac separately.
