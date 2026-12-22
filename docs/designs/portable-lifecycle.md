# T10f.12 · Portable hardening and lifecycle

[M10f](../gates/M10f.md) · 22 December 2026

Extends [portable releases](portable-release.md). The daemon, isolation,
signing and approval are unchanged.

## Promises

1. Nobody can approve a portable release on a fingerprint alone.
2. Submitted build code cannot fill the reviewer's disk, memory, process
   table or log, and leaves no module that differs from its pin.
3. Moving from a native to a portable release needs one explicit
   confirmation, never happens across publisher keys and never changes
   the original notes.
4. New plugin data goes to an ordinary file on both platforms. Encrypted
   notes stay encrypted unless the person chooses to copy them out.

## Reproduction evidence

| Step | Where | Holds |
|---|---|---|
| `reproduce` | Building machine | No key. Writes the module and `reproduction.json`: repository, version, source, digest, time. Prints the hash of that record |
| `attest` | Reviewer's machine | Reviewer key on standard input, and the record hash read from the building machine. Checks the signed release against the record and module, then signs both with the release fingerprint |
| `stage … approve` | Signing machine | Policy key. Needs the attestation and the reviewer's public key |

- The attestation uses the existing envelope with its own domain,
  `yori-panel-reproduction-v1`, so no other signature can stand in.
- The reviewer's public key comes from the protected signing
  configuration, never from the attestation or a pull request. It must
  differ from the policy key and the publisher key.
- Anyone can write a record, so it proves nothing. The attestation is the
  reviewer's word that they ran the build and read its hash themselves.
- Refused: no attestation, another key, another fingerprint, source or
  digest, a time in the future, or older than seven days.
- Withdrawing and blocking never ask for evidence. Native approvals are
  unchanged.
- A release without a listing is reproduced from its signed manifest.

## Bounded builder

All of a step runs in one control group with a memory and task limit,
under one time limit. The limits are read back inside the group first. If
the machine did not set them, nothing runs. Everything the build can write is memory-backed and size-limited:
the target folder, Cargo's folder and `/tmp`. The host reads two pipes,
one for the result and one for the log, and stops the build when either
passes its limit. The host never opens a folder that submitted code
could write, so there is no link to follow.

| Limit | Value |
|---|---|
| Time, each step | 15 minutes |
| Memory, including written files, with no swap | 4 GiB |
| Processes and threads | 1024 |
| Target folder, `/tmp`, Cargo folder | 2 GiB, 2 GiB, 1 GiB |
| Downloaded dependencies | 512 MiB |
| Log | 4 MiB, of which the last 8 KiB is shown |

The output folder appears by one rename, after both builds match each
other and the pin. A refused build leaves nothing, so it can be retried.

## Native to portable

**Which release.** An installed native release prefers a native update.
If the new release or the chosen listing is only portable, it is a move.
Portable to native stays refused.

**What must match.** Publisher key, repository and id, with a higher
version. Anything else is refused as today.

**Consent.** The review page says what changes and holds **Install** back
until the person confirms the move by choosing what happens to their
notes. The runtime checks the choice again before opening and before
activation, so a UI mistake cannot skip it. Permissions start off as
always.

**Notes.** Each kind keeps its own private store, and the native one is
only ever read. A store *has notes* when its saved file exists, even if
the person emptied it.

| Native notes | Earlier portable notes | Choices on the review page |
|---|---|---|
| No | Either | Confirm the move |
| Yes | No | Bring my notes, or start without them |
| Yes | Yes | Bring my notes, or keep the earlier portable notes |

*Bring* opens the portable panel with the native store's last snapshot,
as soon as saving is allowed. The first save goes to the portable store,
which is used from then on. Earlier portable notes are first set aside as
a copy in the same folder. Nothing is written before the new panel has
opened. If the switch then fails, the copy is put back at once, or by the
next review if the app stopped, so a failed move has changed nothing.

The runtime works the choices out again before the panel starts, while no
other window can hold either release. If notes were saved since the
review, it asks for a new one.

**Encrypted notes.** When the native notes are in a vault and the portable
panel saves to an ordinary file, bringing them makes a readable copy. The
page says so and the button reads **Move and copy my notes unencrypted**.
If the notes are still waiting on a later open, that is asked again.
Allowing storage alone never copies them.

**Record.** Activation keeps the replaced native manifest beside the
installed one, sets the earlier portable notes aside, then switches. The
record lets someone who moved without allowing storage do so later and
still find their notes. It counts only while a portable release is
installed, the portable store has no notes, and it verifies with the same
key, repository and id. Removing a panel, forgetting a damaged entry or a
fresh install deletes it first, so notes are never taken over without a
confirmed move. Later updates leave it alone. A record that cannot be
verified is reported, since ignoring it would hide the native notes.

**Unreadable native notes.** The panel does not open, and the page says
the earlier notes cannot be read. The review page offers to start without
them. The native file stays as it is.

## Saved data

| Saved so far | Where the panel saves |
|---|---|
| Nothing | `panel-data-<account>/notes.json` |
| An ordinary file | The same file |
| An encrypted vault, in use or set aside | The vault, still encrypted |
| Both | Refused, and neither is changed |

- The account of an ordinary file is a hash of the publisher key,
  repository and id. A native vault keeps its earlier account, which
  leaves out the id, because its key and seal depend on it. The file names its account and format, so a file copied from
  another panel is refused.
- Folder 0700, file 0600, one writer at a time, replaced by one rename
  after a sync. Reads refuse links, pipes, files open to other accounts,
  more than 2 MiB and anything that is not a valid snapshot. A refused file
  stays as it was.
- Only *not found* means that nothing is there. Any other answer stops the
  review or the open, since a hidden vault must not be taken for a new
  panel.
- A vault that was set aside still counts, even if the panel closed before
  its first save. That panel never falls back to an ordinary file.
- The review page says which of the two applies. The runtime checks it
  again before anything is written, and asks for a new review if it changed.
- A vault's missing key is never replaced. Encrypted data opens only on
  the Mac that saved it.
- The guest is given its snapshot and nothing else. Any program that runs
  as the user can read an ordinary file, and backups include it.

## Permissions and recovery

- The review page names the installed version an update replaces and
  marks permissions the installed release did not ask for.
- The storage permission reads **saving on this device** and says who can
  read the data.
- An installed release offers **Open**, not **Install**.
- When an update fails, the page says the installed release was kept and
  offers to reopen it.
- Removal says that saved data is kept.

## Second plugin

A project checklist in its own repository, written from the public guide.
The catalogue gains two local commands so that everything except GitHub
is the real path: validating against a folder of releases, and packing
the signed results for the app's test harness. Yori knows nothing about
the plugin.

## Review

Independent design review, 22 December 2026. Six findings, all accepted:
the attestation names a record hash the reviewer read on the building
machine, a second move asks which notes to open, the kept manifest never
outlives an installation, swap is limited and the limits are read back,
an emptied notebook stays empty, and unreadable native notes cannot block
a new store.

A review of the storage code the same day found two more, both fixed: an
unreadable folder was taken for an absent vault, and a vault set aside
without a later save was forgotten.

Independent implementation review, 22 December 2026. It found no way to
approve without evidence, cross publishers or decrypt without the choice.
Seven findings, all fixed: a failed move left earlier portable notes set
aside, a stale review could leave new native notes behind, two native
panels of one repository shared a file, a stopped update could claim the
old release was kept, removal after a failed update could not work, a
damaged record was ignored, and an interrupted build went on. A source is
also refused before any download if a manifest names a place other than
crates.io. Testing found one more: removing or opening a panel straight
after closing it failed while the closing one still held its files. The
new worker now waits for it.
