# API 4 verification on dev

2026-12-20 · [Locked gate](gates/M10f.md) · [Design and review](designs/panel-approval.md) · [App guide](private-panel.md)

For the subsequent block-aware operator and app evidence, see
[registry verification](registry-verification.md). Results below describe
the earlier API 4 baseline.

## Baseline and failures

The API 3 baseline passed 25 panel and seven guest checks. The new
scratch scenario stopped at the missing **Review release** button.
Four API 4 requests failed against the old guest. Independent review
also exposed a cleared note overwritten by a transfer, a permissive open
message and a confirmation surviving a simulated window blur. Focused
regressions reproduced all three before the fixes.

## Usability regression evidence

The pre-change app kept the results repository after the mapped paste
shortcut. Review still showed that guest’s empty permission list. Enter
in Search left the board visible after saving. New guest and host tests
also failed on the missing binding and legacy four-field return path.
A compact run later jumped back to Title after Columns. A first pass
at keeping the page broke S-090’s typing after a transfer. Keeping the
source page for navigation and returning focus to the first editor for
a confirmed transfer resolved both in the unchanged scenario.

- The proof uses an actual private X11 clipboard and sends `cmd-v`
  through Yori’s automation key path and configured keymap. It starts
  with a different repository, discards a pending paste on blur and
  refocus, then accepts mixed case and a trailing slash. It rejects
  multiple lines as a whole and can review the prior URL without editing.
  The same shortcut in a guest field leaves it empty. Tests cover
  duplicate and stale replies, changes reversed before delivery, invalid
  destinations, URLs and signed identities. Background window routing
  was reviewed by inspection. No physical Mac keystroke was tested.
- A separate Xvfb run used X11 key events via xdotool on the same host
  image. Ctrl+Shift+V changed the prefilled Notebook URL to the canonical
  results URL from a mixed-case clipboard value with a trailing slash.
  Typing a mixed-case Notebook URL with a trailing slash and pressing
  Return then brought up Notebook’s review. See `x11-shortcut.png`.
  An initial auxiliary run hung on clipboard helper teardown after the
  paste assertion. The helper held its own pipe open for writing. Using
  a read-only input pipe let the complete check and shutdown pass.
- Search Enter finds a body match. Compact navigation checks an empty
  result and recovery, Back, List, Board and duplicate column feedback
  at 640×400. Section actions are excluded from implicit submission.
  Older four-field board and list snapshots preserve deliberate blanks,
  trash and unfinished column names. Undo removes a temporary blank
  after trashing the only record and retains explicit saves and edits.
  A rejected oversized edit stays out of the draft. Refocusing an input
  acknowledges that edit warning while retaining storage failures.
- Independent design and implementation reviews covered app input and
  trust, rendering and pagination, and the guest and adapter. Inspect
  `paste.png`, `search-enter.png`, `list.png`, `columns.png`, `trash.png`,
  `compact-list.png` and `compact-columns.png` in `target/panel-proof`.

## Real native UI with controlled release responses

One remote-only Linux app on Xvfb ran Notebook and the unrelated offline
results example in PID 3899289. The running image before and after
both plugins and after restart in PID 3899714 had SHA-256
`bbd1db5e428e669371650458d69e7caa1c271b7965421a504bf744e099ceef22`.

- The scratch home contained no daemon socket. The configured daemon
  executables were absent. The app process tree contained no daemon,
  only Bubblewrap and the active guest after launch. No remote machines
  or panes. The synthetic local entry was allowed. No assertion used
  the daemon status string.
- The same app reviewed an unlisted signed release, required **Install
  anyway**, then saw that exact release approved, approved offline and
  withdrawn. During one approved install the endpoint was removed after
  review. The app revalidated the signed local decision without another
  fetch. Approval enabled no grants. The release and approval transports,
  clock, keys and Apple team claim were synthetic. Ed25519 verification,
  hashing, encrypted snapshots, sandbox, pipes and input were real.
- A multiline note moved by button, drag to a custom column and Ctrl+Left.
  Search matched body text. The board, list, trash and undo operated on
  the same record. The title edit before revocation survived restart.
  Later edits remained through Hide, reopen and cancelled removal and
  disappeared only after confirmed discard. Refusing storage opened a
  blank editor with no transfer controls. Regranting restored the earlier
  authorised draft. A 640×400 review reached all grants and installed
  with none enabled.
- The results example filtered three checks to one and expanded and
  collapsed the failure. It received no notebook text. The same
  documented Rust adapter and unchanged host served both guests.
- The independent probe verified denial of file, socket and child creation
  in the Linux sandbox. Missing isolation, timeout, partial output, early
  exit and oversized responses failed closed.

## Shared viewer regression

S-090 passed in 7.768 seconds with three scratch machines, two apps,
and released Yori 0.1.27 at SHA-256
`f0090518987e7ae19e1fbb1bea340b98b71918b59e930f9a796e93be7fa5fa7a`.
A pending transfer was cancelled on blur and again on switching machines.
Clicking its old position did not send it. The user explicitly selected a
terminal word, reviewed and sent it, typed a private marker, then revoked
selection access. A confirmed project transfer delivered only the folder
basename. The viewer received the intended terminal markers without panel
state, draft text or delayed composition. No changes to the daemon, CLI,
relay, client or shared protocol. No panel installation on terminal hosts.

## Reproducible inputs and checks

| Local executable | SHA-256 |
| --- | --- |
| Notebook v0.4.0 Linux | 3cd76f0906b3dca2c1c2e63a568bf06c98dd635fb7cf9fb98250846472235171 |
| Test results v1.5.0 Linux | c76be961886db3cec4e07f88459b252d9b40d4e5b4e20b6061c39624f89e90b8 |
| Notebook v0.4.0 Apple silicon | c77fe39ac6349cbf812e267df4b6db6acf189dbb3b938a2bf4786619ed0f9a30 |
| Test results v1.5.0 Apple silicon | ddc1269e7361f571d00377f515cb5127d700de46b05e1ece6364eed184047859 |

The standalone guest ran `just check reproduce` with 18 passing tests,
including the full 32-record capacity. Both documented pipe examples ran
with native build flags, separately from cross-compilation.
The normal dependency tree includes the Rust adapter and serde/serde_json
trees only. The six executable and probe files matched the original
and second builds. Apple silicon builds used Rust 1.99.1, rust-lld,
macOS 13 import stubs, path remapping, no UUID and automatic local ad hoc
linking. The host passed Apple silicon cross-target Clippy including tests.

Run `just check`, `just panel-proof` and `just panel-demo` with four
test threads and the unchanged released daemon available for S-090.
Inspect `target/panel-proof/proof.json`, the accompanying PNGs, and
`target/panel-demo`. The [operator workflow](../crates/app/panels/README.md)
produced signed empty, approved, withdrawn and renewed lists offline.
Repeated init, mismatched fingerprint, duplicate approval, malformed
manifest and wrong signing key failed. The previous artifact survived.
Cache tests cover rollback, same-generation forks, expiry, corruption and
offline withdrawal. The [GitHub release response](https://docs.github.com/en/rest/releases/releases#get-the-latest-release)
was modelled with unrelated and nullable fields. Synthetic 404 is
distinct from failed publisher verification. No GitHub call was made.

## Final checks

The app workspace passed `just check` with 1,273 tests passed and
66 skipped, plus doc tests, formatting, Clippy and dependency checks.
All 36 focused panel tests passed. Eleven input smoke tests, including
large terminal paste, passed on both X11 and Wayland. Both matrices
recorded 19 passes, three Mac-only cases and three unavailable engines
(Pinyin, Korean and Vietnamese).

**Unresolved Wayland intermittency.** In an earlier run, case 13 waited
ten seconds for Japanese composition of にほん after typing nihonn.
The last marked text was ｎ in a focused, driving terminal. The failure
preceded conversion or commit. Five additional Wayland runs of the ten
original checks passed during this pass, as did the combined backend
runs. The cause remains unknown. No timeout or IME test was changed.

## Limits and remaining acceptance

No real keys, publication, live downloads, device installation or sync.
Production needs a provisioned public root, a controlled HTTPS endpoint,
a signed independent probe and an actual release. Native execution,
system denial probe, Apple Developer ID and notarisation verification,
Keychain, offline reinstall and Mac input remain unverified on Apple
silicon. Cross-target checks do not exercise those facilities. Owner
acceptance remains open.
