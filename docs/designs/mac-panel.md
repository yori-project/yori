# T10f.2 — Native panels on Apple silicon

Historical design. [T10f.3](reusable-panels.md) supersedes the package,
view and snapshot contract. Retain earlier isolation and trust requirements.

[Gate M10f](../gates/M10f.md) · Implemented on dev, pending native Mac acceptance, 2026-12-20.

## Promises

1. The ordinary Apple silicon app owns the optional side panel and its
   lifetime. It renders native controls. No daemon or terminal-host work.
   Switching machines never changes the input destination of a pending
   action or the storage identity. One writer per app user and package.
2. Only the official prebuilt Mac asset, pinned independently and verified
   against Apple distribution requirements, can be installed. An unavailable
   pin, platform check, sandbox or key is a refusal. No script or build.
3. App-owned encrypted local state survives offline reopening. No private
   contents in layout, terminal, logs or normal automation. No sync,
   clipboard access for the guest, selection capture or new guest authority.

## Contract and state

Replace unreleased v1 with API 2, package v0.2.0. Keep the origin token,
strict turn sequence and UTF-8 LF JSON. Bound each line to 2 MiB. Input
{api,turn,action,title,text,state}, opening with action 0 restores a private
opaque state plus current host draft, empty strings for first use. Later
actions submit fields with empty state. Response {api,turn,heading,title,
text,buttons,lanes,state}. Up to four actions and two named board lanes,
each with up to 64 cards. Each card and action is {id,label}. IDs are
unique nonzero u16. Labels, headings and title ≤256 bytes, body ≤8 KiB
with LF, opaque state ≤640 KiB. Cap total state at source. Reject unknown
fields, versions, invalid text, unlisted and stale actions. State belongs
only to this extension. The host never parses the opaque contents.

## Transitions and failure

On explicit open show a right-hand panel. Reserve space beside terminals
where possible. A narrow window uses the available width. Clicking outside
releases keyboard focus. Escape hides. Preserve the composition boundary.
Field selection, cursor movement, newline, deletion, Save, action buttons,
lane selection and paged cards stay within native controls. Do not route
clicks in the panel to the terminal. On close discard process and keys.
A fresh instance restores a draft. Reject a second writer instead of racing.

Use a private directory in the app home. Store a single encrypted snapshot
of state and the two drafts atomically with a random nonce and authenticated
package/API context using ring AEAD. The key is random, in the local Mac
Keychain. Do not replace a missing key for existing ciphertext. Serialize
writes, including drafts, flush and rename a private temporary file.
An interrupted write keeps either whole snapshot. Refuse failed saves
visibly, preserving the last durable snapshot. No credentials in argv.
Removal explicitly stops the process and removes cached executable only,
preserving private data for reinstall. Fixture builds never use real keys.

## Installation and confinement

Production selects the app target, never the terminal. Reuse the host HTTPS
policy. No production pin exists until independently reviewed signed bytes
and Team ID are supplied. Refuse before download then. Verify digest on
every launch, enforce Developer ID Application chain, Team ID and notarized
requirement through system codesign, strict checks and timeout. Stage
privately, publish cache by atomic rename only after verification. Recheck
cached executable before launch. Native signature checks stay local. The only
exception is [ticket retrieval for portable helpers](portable-install.md#mac-tickets).
Trust the local OS, app, signing configuration and protected user account.
Hostile release replies, guest output, corrupted storage and missing OS
facilities are in scope. A compromised OS or same-account attacker
controlling the app itself is outside the boundary.

Use mandatory macOS system sandbox-exec with a fixed deny-default profile,
literal executable and minimal system loader paths only, cleared environment,
no extra fds, detached session, CPU and core limits, bounded exchanges and
a resident memory watchdog. Require a separate trusted local denial probe
through the same mandatory launcher before executing downloaded code.
It must attest that host file reads, networking and fork are denied. No
weaker fallback. This system tool is deprecated. Never ship on a Mac
where isolation cannot be demonstrated. Native Mac validation is a hard
release gate. Keep Linux namespaces and seccomp, with nonblocking pipe
I/O under one absolute deadline. Reap on failure and shutdown. A separate
harness-only fixture may use an independently pinned ad hoc linked local
build, never a production trust anchor.

## Review

Independent reviews on 2026-12-20 cleared implementation with these
clarifications. Require a matching turn, unique fields, one to four
buttons, at most two lanes with up to 64 cards each, unique IDs across
all controls. Assets panel-v2-aarch64-apple-darwin and
panel-v2-x86_64-unknown-linux-musl. Limit lines before LF. The opaque
state is a UTF-8 string measured before outer encoding. Bound the board
to 32 records with 8 KiB bodies so even all quotes and newlines fit
640 KiB after inner JSON escaping and 2 MiB on the wire. Reject bad
selection, fields or record counts. An intentionally empty draft wins
over saved text. Action zero opens only. The ad hoc build is fixture
only. No release without native evidence.

Hold a user/package lock from before read through removal or close. Save
the matching draft before dispatch. Persist the validated reply before
accepting the next action. Stop on failure, never reset corrupted state.
Sync the parent directory after rename. Keep Keychain material local and
distinguish missing from locked or denied. Separate fixtures from real
storage. Switching fields or leaving the panel cancels composition too.

Embed the separately built denial probe in the trusted app. Use the same
profile and launcher with fixed parameters. Require explicit denial of a
known readable canary, networking and fork. Check resident memory even
while idle. Refuse missing or ambiguous evidence, symlinks, stale pins,
and missing notarisation evidence even offline. Require native tests
for cache tampering, Keychain failure and recovery, removal and reinstall.

## Implementation review on dev

Independent code review found that concurrent first use in separate app
homes could replace a Keychain key. Creation is now add-only. A duplicate
reads the existing item. Missing keys for existing state and other access
failures stop the operation. The app embeds the signed probe in the
reviewed local policy. The deadlines include spawn. Offline cache checks
use temporary private files and keys. A native test runs the same launcher,
probe and guest against a restored draft without using a real Keychain.

Review also identified positional JSON arrays, queued work at exit,
a double-click on Remove, wheel events falling through a narrow panel,
and an error hidden by reopening. Require objects, drain established
workers on close and retain the error until explicit retry. Confirmation
owns its own button and suppresses editing. Respect the top hit on wheel
and pointer events. Reject automation shots while a real panel is visible.
Private IME text, drafts and card labels stay out of ordinary state replies.

The Linux builder cross-checked the Apple silicon app with and without
harness features. This is compile evidence only. The isolation profile,
real Keychain recovery and signed offline verification still require
Apple silicon acceptance. The current release policy rejects before
network access. No distribution trust was inferred from local test bytes.

### Verification on 2026-12-20

- Desktop `just check` passed on Linux with 1,253 tests passed and 66
  skipped. Dependency policy passed with 29 duplicate-version warnings.
- After retaining a hidden failure until explicit retry, the focused
  panel suite passed all 17 tests. Shipped-app and workspace lint passed
  on Linux and for the cross-compiled aarch64-apple-darwin target.
- S-090 passed in 4.70 seconds using a controlled release response.
  The separate input and window smoke selection passed 10 checks on
  each of X11 and Wayland. The independent Notebook suite passed 3 of 3.

### Native acceptance · 21 December

The owner allowed an isolated Apple silicon checkout with test assets
and temporary storage. No production authority or installed app changes.
Keep the production key source fixed to the default Keychain. Test the
same add-only lookup with an explicitly opened, disposable Keychain,
in a separate opt-in test. Never fall back to a default Keychain in the
test. The operator creates and deletes only the temporary keychain,
checks the default and search list are unchanged and keeps all test
directories private. Only invented account names and text are used.
Never print keys. Reopen a saved vault, verify the draft, delete the
test item and verify that a missing key cannot overwrite existing state.

Use the real launcher with the pinned test probe and both controlled
packages. Verify refusal of an ad hoc executable on the distribution
verification path, cancellation, child teardown and offline restoration.
A failure must not widen the sandbox, disable a denial assertion or
bypass distribution checks. Tests do not establish acceptance of live
signed releases. No new dependencies or changes to the guest protocol.

#### Loader and descriptor verification

A native run stopped in the OS loader, then Rust needed its page size.
Subject to owner approval, limit loader access to file-read-data on
the literal root directory and read-only hw.pagesize_compat. No subpath
grants, generic imports, writes, new executable mappings or network.
Top-level names may be visible. Keep the existing denial tests and
refuse startup if the mandatory probe fails. Both macOS programs use
the same profile. For the descriptor check, Darwin poll returned zero
for 253 entries with no requested events. Require F_GETFD to reject
each descriptor from 3 through 255 with EBADF on Darwin. Retain Linux
poll and the all-descriptor close-on-exec launch rule. Confirm the
probe rejects a deliberately open scratch descriptor. Rebuild from
the pinned sources on dev and verify the host fixture hashes.

#### Independent supervision

The ordinary Mac binary can start a copy of itself in a dedicated
non-UI role. It accepts no PID, command or policy from a guest.
Use an anonymous connected Unix socket on standard input with the
verified, canonical executable path supplied by the app. No listener,
shell, control socket on disk, credentials or inherited environment.
The role launches exactly one direct child using the same deny-default
profile. Only the host performs package verification and consent. The
helper exchanges bounded length-prefixed frames, never logs text, and
never interprets plugin actions or persists data. Nothing changes on
the guest protocol. No capability flows back to a guest. For tests use
the same role via an exact ignored test in the current test executable.

The supervisor owns the guest from launch through reaping. Its CPU and
memory checks run independently of the UI and terminate the guest on
idle spin, stalled response, invalid accounting, cumulative exhaustion
or host disconnect. Idle sleep costs no budget. The two peers each
enforce deadlines on complete messages. The app closes its channel
before waiting for the supervisor. The supervisor joins the monitors
before reaping. On unusually slow shutdown a separate waiter owns the
helper until exit so the worker releases its approval and package locks.
Before activation and delivery the desktop requests a bounded liveness
check from the supervisor. This never reaches the guest or resets its
idle budget. The supervisor never accepts a process ID over the wire. A frozen
or dead app cannot grant new CPU allowances. If the supervisor itself
is forcibly killed, independent enforcement cannot be guaranteed.
Keep the single-use app probe separate, under its original cap.

Reproduce the ignored-signal failure with a bounded synthetic process.
Exercise idle spin with the app side blocked, disconnected owner,
active and stalled work, both pinned examples and exact child cleanup.
Check the real app in S-090. Keep the old denial and scope tests.
