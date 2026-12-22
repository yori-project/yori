# T10f.4–6 — installing panels and using private notes

[Gate M10f](../gates/M10f.md) · Reviewed, 2026-12-20.
The gate records owner decisions. The mechanics here are proposals.

## Baseline

API 3 passed 25 app and seven guest checks. One daemonless Linux app
(PID 3531462, SHA-256 15aa66423c5d1432d774c2fa7b723ecf8294b2f2a6a12a4dd8fb32fc14e014d9)
ran Notebook and the offline viewer. A typed URL had to equal a compiled
entry. No discovery, runtime approval or refusal of individual permissions.
The package descriptor also selected the sandbox probe. Storage used a
trusted short ID and repository. Neither is safe on its own for arbitrary
publishers. Controls only submit fields and actions. Columns have no
drop contract. Notebook had 32 slots, two boolean lanes, manual actions
and no search or trash. The shared selection helper includes file viewers.

## Promises

1. Inspect a public GitHub release without executing it. Only explicit
   install of the reviewed release can start a confined guest. An approval
   is a signed statement about one release, independent of permissions.
2. Grants start empty and belong to one opening of an exact package.
   Refusing storage leaves a memory-only session. Revocation stops future
   disclosure. Never redirect captured data across windows or machines.
3. One record backs a search result, card, editor and trash item. Persist
   drafts without a Save click when permitted. Keep guest semantics out
   of the app. No changes to session, client, wire, relay, CLI or daemon.

## T10f.4 — state, messages and transitions

The app accepts only a canonical GitHub repository URL. Resolve a stable
release tag via GitHub latest metadata and fetch a fixed target-specific
manifest under that tag. Accept a bounded strict object carrying repository,
name, API, exact tag, target, asset basename, SHA-256, Apple Team ID and
requested scopes. Verify an Ed25519 signature over the exact manifest
bytes with a publisher public key. This proves possession only. Tie
publisher identity to the Developer ID Team ID verified by the system
against the executable, with notarisation. Show repository, release,
publisher, status and scopes in host UI. Bind identity to repository,
publisher key and team, never a guest path. Hash identities for directories.
A changed publisher has no access to another publisher's notes.
Use HTTPS only, fixed GitHub endpoints, bounded metadata, existing 2 MiB
asset limit, redirect allowlist and timeout. Treat all responses as hostile.

A separate app-owned Ed25519 public root verifies a versioned approval
list fetched at review from a fixed public HTTPS location. Each entry
matches the entire signed release including digest, scopes and publisher.
Operator tooling takes a verified manifest and previous signed list,
adds or removes that exact fingerprint, advances generation and signs.
Use dedicated domain prefixes. Verify before replacement. Highest accepted
signed generation persists atomically for replay and fork detection.
The [registry extension](registry.md) supersedes the initial policy.
Missing, invalid or stale policy prevents execution. Withdrawal returns that release to unlisted at next review.
No signing keys in the app. Test roots only in the harness. No real
distribution root or signed probe supplied to this build.

Inspect asynchronously. Review never executes code. Only a distinct
host button may accept unlisted code. Revalidate the catalog at launch,
refuse changed decisions and bind download, cache and launch to the
reviewed digest. Keep verified release metadata for offline reopening.
Refuse bad cached bytes without fallback. Remove only after confirmation,
preserving encrypted notes. Require app-owned, independently pinned and
verified probe with its own signer on Mac. No package can provide it.
Linux test mode admits only pinned synthetic releases with test signer,
real Bubblewrap and seccomp. No live Linux install. Never accept a test
identity in distribution.

## T10f.5 — input and revocation

Review displays each requested grant separately, initially off. Unknown
or repeated scopes invalidate the manifest. No persisted consent.
Storage controls whether the app opens its per-identity encrypted vault,
loads drafts and writes updates. No grant means no key or snapshot access.
Use a synthetic key in private fixture homes only. Preserve atomic writes,
bounded coalescing, single writer, re-verification and authenticated
identity. Revoke in place. Freeze accepted drafts before an ordered revoke barrier,
then release the key. Retain edits in memory. No later edit may replace a
queued save or reach disk. No in-place regrant or recall of prior data.

Only host controls can offer data from a currently focused terminal.
Require an explicit user gesture per transfer even after grant. Project
is a read-only folder basename from the app's pane model, no lookup or
full path. Selection reads only that terminal's active selection. Exclude
file viewers, history and hidden sources. Stage a confirmation naming the
source and destination. Bind to the current window, live instance,
generation, machine, pane, terminal, payload and grant. Recheck at
confirmation, cancel on mismatch or loss of focus, hide or transition.
Limit text to 8192 bytes, project to 256. No clipboard or guest-initiated
pull. Never include private text in ordinary automation, logs or sessions.

## T10f.6 — protocol and Notebook

Version the Rust adapter and host together. Retain strict LF JSON, turn
checks, ordered fields, exact restore and existing component, size and
time budgets. Extend submit with typed move (displayed item and destination
column) and one-shot host text or project delivery. Validate against the
last view and granted scopes. A generic board has labelled droppable
columns, bounded item IDs and a selected item. Click selects, drag and
release moves, modified horizontal arrows move the selection. Cancel
stale drags by generation. Host owns all pointer and keyboard interaction.

Notebook owns selection, stable IDs, title, multiline body, search,
named columns, active list or board, trash and undo. Save the current
draft before changing record or view. Autosave field snapshots including
deliberate blanks. Reopen overlays draft fields over saved state. Use
bounded capacities with visible errors, no silent eviction. Validate
record IDs, column references and string budgets. Treat unsupported
encrypted versions as incompatible without writing. Keep the offline
results guest on the same Rust API as a regression.

## Failure and proof plan

Use one writer per private directory. Stage privately, flush, verify
and rename. An interrupted write leaves an old or new complete file.
A missing artifact, corrupt metadata, stale approval, failed signature,
missing sandbox, interrupted download, key loss or disk error cannot
silently create authority or replace a draft. A late worker result must
match window and instance. No sync and no action on daemon handover.
No protection against compromise of the OS or app account.

Before code, fail a scratch UI test at discovery and a guest pipe test at
the new contract. Exercise consent and refusal, stale events across real
machine switches, revocation, reload, drag, keyboard, search, custom
columns, trash, restore and screenshots. Keep S-090 and the two-guest
daemonless test. Sign only controlled offline test inputs. Hash one
running host before and after independent approval and withdrawal.
Separate native Mac acceptance from Linux tests and cross-checks.

## Review

Notebook and privacy reviewers cleared with these refinements on
2026-12-20. Add a typed board with unique stable lane IDs, optional
selection, at most three lanes, editable names and visible errors for
duplicates, blank names or full capacity. Persist up to 32 notes including
trash. Undo by ID keeps the same lane. Keep one editable slot when empty.
Move the actual dragged item even if unselected. Use Ctrl+Left/Right
for the selected card. Cancel on stale generations, focus or page changes.
Store search, column and editor drafts together. A transfer creates a new
record or reports capacity without overwriting another. Keep API 3 files
untouched and warn of separate legacy storage. No import by repo alone.

Scope toggles, confirmation, cancellation and revocation are host-only.
Revoke in place, disable storage writes after draining accepted drafts
and keep the current in-memory view. Show memory-only status prominently.
Explicitly confirm discard before removal or returning to release review.
Cancel pending transfers on outside input, window blur and source change.
Check the exact active terminal and current visible selection at confirmation.
No transfer on Enter, automated guest actions or pane switch.

Distribution recommendation. Use one GET without package parameters
to https://yori-project.github.io/panels/approvals.json at inspection.
No redirects, proxy, cookies or credentials. Cache signed generation
and validity interval atomically. Never grant a fresh badge on stale,
invalid or unavailable evidence. Distinguish verified offline cache,
expired evidence and no evidence from invalid publisher verification.
Provide a signed ready-to-publish file only. No hosting changes here.
Parse only needed fields of GitHub's real latest-release object including
extra keys, reject draft or prerelease and report 404 explicitly.

Trust review cleared subject to binding the public key into the signed
fingerprint. Serialize operator changes under one authoritative lock,
including initialisation. Allow withdrawal by fingerprint without old
artifact. Serialize cache writes under an app-wide lock and persist
generation and signed payload together before granting a badge. Refuse
rollback, equal-generation forks and corruption. Revalidate on every
launch. Show team as claimed until platform verification completes.
Install anyway cannot waive any verification. No production provisioning.

Re-review cleared HTTPS distribution and revocation with these conditions.
[Catalogue updates on change](catalogue-on-change.md) supersedes weekly
renewal. Revalidate the cached envelope and any original expiry before
launch. No fallback to older
positive evidence after a withdrawal. Freeze drafts at the revoke boundary.

## Implementation review on dev

Reviewers checked the host, trust, storage, input routing, SDK and guest
separately after implementation. Follow-up changes put the signed list
request only on review, moved revalidation next to launch, shared the
manifest validator with the operator, and made the full release identity
and all consent decisions reachable on small screens. Fixture metadata
never populates the production index. A transfer preserves a deliberately
blank card. The host retains the last submitted view for draft recovery.
Dragging binds the press generation, and empty lanes remain targets across
pages. Focus loss, stale clicks and covered terminal cells cannot authorise
a share. The [verification report](../panel-verification.md) distinguishes
real interactions, synthetic evidence and pending Mac acceptance.

## Usability pass

Within the locked scope, use the existing keymap and asynchronous clipboard
reader. Only an explicit Paste press in the focused visible repository
editor can request input. Replace the whole URL with one validated value.
Use a distinct paste destination bound to window and a single-use editor revision.
Invalidate on blur, hiding, transition, focus or editor changes and
recheck at delivery. Never fall back to a pane, field, guest or command.
Do not log clipboard contents. Fold ASCII case and remove one trailing
slash before the existing strict HTTPS owner/repo check. Validate typed
and pasted input alike. Only canonical values reach discovery, cache,
publisher verification and review. Signed claims stay exact.

Extend the unpublished API 4 with a bounded section title and one or two
secondary actions, plus an optional single-line Enter binding to a button
in the immediately following inline group of one or two actions. Validate
IDs at both ends. Keep the primary action as the fallback and preserve
multiline Enter. No interpretation of labels or knowledge of a specific
guest in the app. The note section owns Trash
and a distinct Undo. Separate collection navigation and search below.
Only the board offers Columns. An explicit mode opens the column editor,
preserves a draft and offers a way back. New views use three fields
normally and four while configuring columns. Keep the old four-field
opening intact by recovering into the editor with a return to the
original collection. Maintain exact ordered snapshot checks.

Use private Xvfb clipboard ownership and the mapped shortcut, instrument
only fixture UI, drive Search with Enter, verify the pre-change failures,
then exercise both guests, stale delivery, small windows, restart, drag,
keyboard moves and S-090. Repeat the Japanese composition check on
Wayland and report intermittent failures independently of reruns.

Independent usability design review cleared these changes before
implementation. Review also cleared grouping List and Columns on the
Board header so only Find sits beside Search. Keep all action IDs in
one budget. Section actions cannot become implicit Enter targets.
Preserve a hidden column draft in validated state. A temporary blank
editor created by trashing the last card must not use a record slot
after immediate undo. Preserve any new content.

Implementation review confirmed the editor revision checks, window
routing, scoped approval and publisher boundaries, secondary actions,
adjacent Enter targets and four-field recovery. Follow-up checks cover
invalid paste followed by Review, empty search recovery, keeping the
current page through navigation and restoring input focus after explicit
transfers. Refocusing a guest editor after a rejected over-limit input
acknowledges the warning without dismissing a storage failure.
