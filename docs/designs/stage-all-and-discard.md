# Design T5q.7: Stage all, Unstage all and Discard

Gate: [M5q](../gates/M5q.md) (Q28 to Q40, its "Changes to locked answers" for Q37, and its
"Open during build" rows T5q.7-1 to T5q.7-8) · Status: **Reviewed** (2026-12-11)

The changes view stages or unstages every file a list shows with one click, and throws away
a not-staged file's or hunk's changes after asking. Everything here is git run through Exec on
the repository's machine, as staging is today: no protocol change, no daemon change. The git
writes themselves (the scripts, their checks, their words, and whether a file or hunk can be
discarded at all) are the client crate's, built by the daemon repository's task for its own M5q
gate ("the client crate's git writes"); this task is the app's side: the buttons, the menu rows,
the commands, the question, what is said, and `state`.

## Promises

Each is proven by the test named after it (S-147, S-148 in `docs/engineering/scenarios.md`;
"model" is a unit test of `model::changes` or the window).

1. **Stage all stages exactly the Not staged list as last read** (Q29), each file as its own
   checkbox would stage it (one rule, shared with the checkbox): changed, deleted and new files,
   new files past the first 200 included, a partially staged file whole, a listed submodule as
   its checkbox would. Never a conflict (they are in Conflicts, not Not staged), never a file
   that appeared after the read, never `-A`. *S-147: a modified, a partially staged, a deleted
   and a new file, a conflict, and a file made after the read: exactly the four are staged.*
2. **Unstage all unstages exactly the Staged list as last read** (Q32), each file as its
   checkbox would (a staged rename's old name too; a copy's source is left), so a partially staged file is wholly not staged; the
   work tree is never touched; no question; it is offered before the first commit too. *S-147:
   Staged empties and every file's bytes hash as before; model: a read with no commit offers it
   and builds its write.*
3. **One change each** (Q31): one `ListWrite` (the read's `stage_list` or `unstage_list`), one entry in
   the view's queue, one read after. *Model: the queue holds one entry, the write lists the
   paths.*
4. **When the heading buttons are absent, dimmed or queued** (Q30, Q31, Q39, T5q.7-1 to -3, -8):
   - absent when their list is empty, and whenever the view doesn't compare Uncommitted
     (Branch vs main, and a worktrees tab's diff, which is read-only);
   - dimmed, first reason that applies, in this order:
     1. the machine can't be reached: the machine's own refusal words, the one rule every
        refusal of a machine uses ("studio is offline", "studio isn't answering", "studio isn't
        connected yet", "not connected to the daemon");
     2. the read was cut: "Not every change is listed: stage them in a terminal" (Unstage all:
        "… unstage them in a terminal");
     3. a repository of its own in Not staged (Stage all only): "inner is a repository of its
        own: add it in a terminal";
     4. the list's paths don't fit on one exec's input (1 MiB): "Too many files to stage at
        once: stage them in a terminal" (Unstage all: "Too many files to unstage at once:
        unstage them in a terminal");
   - a click while a change runs joins the view's queue (at most 16, as today).

   *Model: each reason alone; cut and too many at once says the cut's (that read built by hand);
   an empty list has no button; Branch vs main has none.*
5. **What is said** (Q28, Q29): nothing on success, since the lists show it; git's reason in the
   foot's line on failure; when listed files were gone by the time it ran (the write's answer
   says how many), the rest are staged and the foot says "1 listed file was gone: read again"
   ("3 listed files were gone: read again"). *S-147 for success; model for the gone count's
   words.*
6. **Which file gets which Discard button** (Q33, Q35, Q36, the Q37 change, T5q.7-4, -5). The
   client crate's read decides, once: `Changes::discard_file(path)` and
   `Changes::discard_hunk(path, n)` give a `Discard` or why not (`NotOffered`), and why not
   means no button. The
   app never decides it again; the button's label is the `Discard`'s kind:

   | The Not staged file (as the crate classifies it) | File button | Discard hunk |
   |---|---|---|
   | modified: content, mode, binary or symlink | Discard changes | on its hunks, where the crate offers them (a binary or mode-only change has none) |
   | a type change (a file turned link, or back): listed twice for one path, a deletion and a new file | Discard changes, on both of its rows (one path, one `Discard`); never Delete file nor Restore file | none |
   | new (untracked), past the first 200 too | Delete file | none |
   | deleted | Restore file | none |
   | a submodule's entry, a repository of its own (`inner/`), an intent-to-add entry, a rename or copy, a name that isn't UTF-8, a file the cut ended in or past it, one over 64 MiB, one the read couldn't check | none | none |

   Staged, Conflicts, Branch vs main and a worktrees tab's list have no Discard. *Model: one
   test per kind for its button and its hunks' button, from reads built with the crate's
   `Changes`; a repository of its own has none; a type change's two rows both say Discard
   changes; a new file past the first 200 is offered Delete file and its write carries that
   file's work-tree id (the test fails if the id is dropped); S-148.*
7. **A discard asks first, every time** (Q34), with the gate's words, before anything is sent:
   - "Discard the changes to src/main.rs? This can't be undone." [Discard changes] [Cancel]
   - "Delete notes.txt? It was never committed, so this can't be undone." [Delete file] [Cancel]
   - "Discard this hunk of src/main.rs? This can't be undone." [Discard hunk] [Cancel]

   Restore file asks nothing. Cancel (or Escape, or a click outside, as every question) sends
   nothing and changes nothing. Confirming queues exactly the write built when the question was
   asked, carrying the ids of the read the person clicked on. A path is shown in the question
   as git quotes it (`diff::quote`, control characters escaped), and Unicode format characters
   (direction overrides and isolates, zero-width marks) are shown as `\u{202e}`, so a name can't
   reorder the line or pass for another. *S-148: Cancel changes nothing; confirming discards;
   model: the texts, a path with a right-to-left override, and Restore queues with no question.*
8. **A discard never throws away what wasn't read** (Q37 and its change): every file and hunk
   discard is checked by the client crate's script against the index entry and the work-tree
   id the read gave the file, and refused, changing nothing, when either differs. The app says
   it with the path: "src/main.rs changed since it was read: read again" (the crate's typed
   `NotDiscarded`, worded by the app). *S-148: Bob edits the file while Alice's question is open; she confirms;
   the discard is refused with those words and the file is as Bob left it.*
9. **A hunk discard waits for the read after the last change** (Q37): while a change runs or
   the read after it isn't in, Discard hunk is refused in the view, both when clicked and when
   the question is answered: "git is still making the last change: discard the next hunk once
   it shows". *Model: refused while busy and while `read_of != written`, at both points.*
10. **The git menu** (Q28, Q33) gains a group between Fetch and Commit ▸: **Stage all**,
    **Unstage all**, and the selected Not staged file's own row (**Discard changes**, **Delete
    file** or **Restore file**, the kind of its `Discard`), each dimmed with its reason when it
    can't run. A row, a heading or row icon and a command share one rule for whether it can run
    and why not. Picking the Discard row asks as the icon does. *Model: the rows and their
    reasons; S-147 picks Unstage all from the menu.*
11. **The Discard buttons dim with the machine's reach too** (Q39, T5q.7-3): a file's and a
    hunk's icon, the menu's Discard row and both discard commands give the same reach reason
    as the heading buttons. *Model: an unreachable machine dims each of them with it.*
12. **Commands** in Jump anywhere, no plain key (Q28, Q33): `changes.stage-all`,
    `changes.unstage-all`, `changes.discard-file [path]` (else the file shown) and
    `changes.discard-hunk [path n]` (else the file shown's keyed hunk). A discard command asks
    as the click does. *Model: each command, refused with the same words as the row.*
13. **A repository of its own is refused by its checkbox too** (T5q.7-8): ticking `inner/` in
    Not staged says "inner is a repository of its own: add it in a terminal" in the foot and
    sends nothing. *Model.*
14. **Only an Owner of the machine** (Q38): unchanged. The app offers no git to a member (the
    view never opens for a shared machine), and the daemon refuses a member's exec. Nothing is
    added to a session's history; no terminal is warned. *Existing tests of both refusals.*
15. **Any daemon of protocol major 1** (Q39): everything is an exec, so an older daemon runs it
    as it is. A dropped connection ends the exec as any exec; the next read shows what
    happened. *Nothing new on the daemon's side; S-147 and S-148 run against the daemon under
    test.*
16. **Automation** (`docs/engineering/scenarios.md`): `state` and button names below, so S-147
    and S-148 check without pixels.

## State

Nothing new reaches a disk, `layout.json`, a structure, a protocol message or the daemon.

| Party | What | Where, bounds | Written by, when | Forgotten |
|---|---|---|---|---|
| App, per changes view | The last read (`Changes`), with the crate's ids per file (`work_ids`, `File::index`) | `View::read`, memory; today's 1 MiB read bound | each read | the next read; the view's close |
| App, per changes view | The queue (`Queued`: a `Write`, a `ListWrite` or a `Discard`): the change running and those waiting, one entry each | `View::writing`, `View::writes`, memory; at most 16 waiting | a click, row or command; `on_written` | when run; the view's close |
| App, per changes view | `written`, `read_from`, `read_of`: whether the read shown is the one after the last change (the hunk rule) | memory, counters | as today | the view's close |
| App, per changes view | **new** `unreachable: Option<String>`: why its machine can't be reached, as of the last turn | memory | `changes_turn` (each turn), from the machine's reach, as `shown` is | the view's close |
| App, per window | The question open, now also **`Asked::Discard { pane, discard }`**, the crate's `Discard` (its kind, path and ids) | `Window::prompt`, memory, one at a time | a Discard click, row or command | answered, replaced by another question, the window's close, the app's quit |
| App, UI | Which row or hunk the pointer is over | the scene's hover target, memory | each pointer move | the next |
| Repository, on its machine | The index and work tree | git's own files | the client crate's script, in one exec | never by this task otherwise |

`unreachable` is derived, not owned: it mirrors the machine's reach (local: whether the daemon
is connected) once a turn so the git menu's rows, which see only the view, can dim with it. A
click in the same event as a reach change can still send a write; the bridge then fails it with
its own reason in the foot. Nothing is lost by that.

The kind is never stored beside the `Discard`: the label, the question and whether to ask are
read from `Discard::kind()` wherever they are needed.

The question holds the `Discard`, not the file's path: confirming after a read came in sends
the ids the person clicked on, so a file that changed between is refused (promise 8), never
discarded at its new content.

## Messages

**No protocol message is added or changed.** Each change is `Client::git_write(root, &Write)`,
one `Exec` as today, and each read `Client::git_changes`. The daemon allows Exec to an Owner of
the machine only.

What this task takes from the client crate (the daemon repository's "client crate's git writes"
task, its design reviewed 2026-12-11, published in `yori-client` before this is merged):

- **The list writes**: the read's `stage_list(paths)` and `unstage_list(paths)` make a
  `ListWrite` (which keeps back the names the read couldn't hold exactly), sent with
  `Client::git_write_list(root, &ListWrite)`, answering `Listed { gone, unnamed }` (how many
  listed paths were passed over as gone since the read, and how many the read couldn't name, a
  name that isn't UTF-8). `list_fits(&[String])` says whether a list fits the exec's 1 MiB
  input, a sum of lengths, cheap to ask while drawing; the write refuses one that doesn't.
- **The discards**: `Changes::discard_file(path)` and `Changes::discard_hunk(path, n)` give a
  `Discard`, or `NotOffered` with why (`NotUncommitted`, `NotListed`, `Conflict`, `Submodule`,
  `NestedRepository`, `IntentToAdd`, `Renamed`, `NotUtf8`, `NotReadWhole`, `TooBig`,
  `NotChecked`, `NotAFile`, `NotModified`, `NoSuchHunk`, `HunkTooBig`). `Discard::kind()`
  (`Changes`, `Delete`, `Restore`, `Hunk`) and `Discard::path()`. Sent with
  `Client::git_discard(root, &Discard)`, answering `Ok(())`, a `NotDiscarded` (`Changed`
  since the read, `NotRoundTrip` for a hunk whose file's line endings or filter don't give its
  bytes back, `Kept { copy, why }` when the write failed after the file was set aside), or
  git's reason. A read is the crate's alone to build: the app reads it through its accessors
  (`status()`, `unstaged()`, `cut()`, …).
- **The facts it decides from**: `File::index`, `FileDiff::whole` (false for the file the cut
  ended in), `Changes::work_ids()` (each not-staged path's work-tree kind, a folder among them).
  The app reads none of them itself. A repository of its own, which Stage all and its checkbox
  refuse (T5q.7-8), is the entry git lists as a folder, its path ending in `/` (the crate keeps
  a folder in a list only as git listed it). Whether to offer a Discard the app never decides:
  that is `discard_file`'s answer.

The app words every answer: each `NotOffered` (for the menu's dimmed row and a command's
refusal; an icon is simply not drawn), `Listed`'s counts, and each `NotDiscarded`, naming the
path.

**Inside the app** (not on any wire):

- The view's queue holds a `Queued` change: a `Write` (as today), a list's `ListWrite` with the
  list it is of, or a `Discard`, one after another as today. `GitJob` gains `List { root, list,
  write }` and `Discard { root, discard }`, and `GitDone` gains `Listed(Listed)` and
  `Discarded(Result<(), NotDiscarded>)`, run by
  the bridge through `git_write_list` and `git_discard`.
- `Hit` gains `StageAll`, `UnstageAll` (the heading icons), `Discard(String)` (a Not staged
  row's icon, by path), `DiscardHunk(usize)` and `Hunk(usize)` (the area of hunk n, for its
  hover).
- `git_menu::Entry` gains `StageAll`, `UnstageAll`, `Discard`; `commands::Git` gains
  `StageAll`, `UnstageAll`, `DiscardFile`, `DiscardHunk`.
- `Asked` gains `Discard { pane, discard }`.

### Words for what the crate answers

Proposed under T5q.7-6 (the words the gate doesn't give):

| Answer | Said |
|---|---|
| `Listed { gone: n }`, n > 0 | "1 listed file was gone: read again" / "n listed files were gone: read again" |
| `Listed { unnamed: n }`, n > 0 | "1 listed file's name isn't UTF-8: stage it in a terminal" / "n listed files' names aren't UTF-8: stage them in a terminal" (Unstage all: "unstage") |
| `NotDiscarded::Changed` | "src/main.rs changed since it was read: read again" |
| `NotDiscarded::NotRoundTrip` | "its line endings or filter don't give its bytes back: discard the whole file" |
| `NotDiscarded::Kept { copy, why }` | "src/main.rs couldn't be written; your version was kept as src/.yori-discard-…: <why>" |
| git's reason for a discard | "couldn't discard src/main.rs: <git's reason>" |
| `NotUncommitted` | "show Uncommitted to discard" |
| `NotListed` | "src/main.rs isn't listed in Not staged" |
| `Conflict` | "src/main.rs is a conflict: resolve it instead" |
| `Submodule` | "a submodule's changes are discarded inside it" |
| `NestedRepository` | "inner is a repository of its own: discard its changes in a terminal" |
| `IntentToAdd` | "src/main.rs is marked to be added: unstage it first" |
| `Renamed` | "a rename is discarded in a terminal" |
| `NotUtf8` | "its name isn't UTF-8: discard it in a terminal" |
| `NotReadWhole` | "src/main.rs wasn't read whole: discard it in a terminal" |
| `TooBig` | "src/main.rs is too big to check: discard it in a terminal" |
| `NotChecked` | "src/main.rs couldn't be checked: read again" |
| `NotAFile` | "src/main.rs isn't a file" |
| `NotModified` | "only a changed text file's hunks are discarded one by one" |
| `NoSuchHunk` | "src/main.rs has no hunk 3" |
| `HunkTooBig` | "that hunk is too big to discard on its own: discard the file" |

Paths in these are shown as the question shows them (promise 7).

## Transitions

| # | What happens | Steps |
|---|---|---|
| T1 | A read comes in | As today; every button's offer is a function of the read, `busy`, `read_of`/`written` and `unreachable`, worked out when drawn or asked (the fit kept with the read). |
| T2 | Stage all or Unstage all (icon, menu row or command) | 1. The offer's rule: absent or dimmed → the command is refused with its reason (an icon isn't drawn, or does nothing when dimmed; the menu row is dimmed). 2. The write is built from the list as read: each file's checkbox paths. 3. `queue_write`: run now, or wait (full: "git is still doing what you asked: wait a moment"). |
| T3 | A list write ends | `on_written`: success says nothing, or the gone and unnamed counts' words; failure says git's reason; the next change waiting runs; a read; the pane bars of that repository read again (as today). |
| T4 | A Discard icon, the menu's Discard row, or `changes.discard-file` | 1. Reach (promise 11), then the crate's `discard_file` (`NotOffered`: refused with its words). 2. Kind `Restore`: `queue_write` at once. Otherwise the window's question opens holding `Asked::Discard { pane, discard }`; nothing is sent. |
| T5 | Discard hunk icon or `changes.discard-hunk` | 1. Reach. 2. Refused when busy or the read after the last change isn't in (promise 9). 3. The crate's `discard_hunk` (`NotOffered`: refused with its words). 4. The question opens. |
| T6 | The question answered Cancel, Escape or outside | The question is dropped. Nothing else. |
| T7 | The question answered yes | 1. The view must still be open, else "that changes view has closed" in the window's line. 2. A hunk's is checked against promise 9 again. 3. The `Discard` joins the queue. |
| T8 | A discard ends | As T3: nothing said on success; each `NotDiscarded` in its words ("src/main.rs changed since it was read: read again", "… discard the whole file", "… your version was kept as <copy>: <why>"); git's reason as "couldn't discard src/main.rs: <reason>". |
| T9 | Reach changes | The next turn sets `unreachable`; icons and rows dim or undim. |
| T10 | The pointer moves | The row (or hunk) under it shows its icon (by the pointer's place too, so a type change's two rows, which share their targets, show one); while the window asks a question, no row or hunk shows one, so a name is never on screen twice (the question's button and the icon share theirs) and the icon can't be clicked behind the question anyway. |

No write here must reach the app's disk; the repository's writes are git's.

## How it fails

- **The app is killed or quits** while a question is open: nothing was sent; the question is
  gone. While a discard runs: the exec ends with the connection; the script is one git command
  after its check, so the file is as it was or as asked; the next read shows which.
- **A list write is partial**: the crate stages (unstages) in `xargs` batches, each one `git add`
  (`git reset`) that writes the index whole or not at all. A batch that fails (another git holds
  the index lock, a file unreadable), or the exec ended between batches, leaves the other
  batches done; the foot says git's reason, and the read after the write shows exactly what is
  staged now. Nothing claims "all" was staged when it wasn't.
- **The network drops, delays or cuts**: the exec ends with its connection, its outcome an
  error in the foot; the next change waiting runs and fails the same way until the machine is
  back; the reads after say what is there. While the machine can't be reached the icons and
  rows are dimmed (promises 4, 11). A slow exec is the queue's to wait on, bounded by the
  crate's 60 s timeout. A discard stopped midway can leave the crate's set-aside copy
  (`.yori-discard-…`) beside the file, which the next read lists as a new file.
- **A second client, device or person at once**: another of the owner's devices' views see a
  change at their next read (focus, show, or their own change), never told; a discard there of
  the same file makes this one's check refuse it. Two Stage alls at once stage the same paths,
  or one says git's lock reason. An agent writing the file between the read and the discard is
  refused by the check; between the check and the write is a window of one git command, the
  crate's (not covered: git takes no lock on the work tree).
- **A hostile peer**: the repository's machine is the owner's, but its files are anything.
  Paths go on the exec's input NUL-separated and to git as literal pathspecs after `--` (the
  crate's); a path in the question is quoted, its control and format characters escaped
  (promise 7). A hostile daemon could answer anything to an exec; that is today's trust in the
  owner's own machine, unchanged.
- **A disk fails a write**: git fails and says why; the foot shows it; the next read shows the
  state.
- **An older version**: an older daemon of major 1 runs the execs; an older app has none of
  this and is unaffected. An older git on the machine is the crate's (`xargs -0`, not
  `--pathspec-from-file`).
- **A hand-over to a new daemon**: an exec during it is refused as any exec ("the daemon is
  restarting"), said in the foot; nothing changed.
- **A full queue**: past 16 waiting, the click is refused with today's words; nothing is lost.
- **The view closes, the machine is removed or the compare toggles while a question is open**:
  confirming says why it can't (the view closed, the machine removed) in the window's line, or,
  toggled, still sends the held write, whose check keeps it to what was clicked on.
- **The read is cut**: Stage all and Unstage all dimmed; files past the cut and a file the cut
  ends inside have no Discard (the crate's `NotReadWhole`).

Not covered: an undo (out of the gate, Q34) and Discard all (Q40).

## Code

Where each piece goes. Every new file stays under 400 lines and every function under the
limits.

- **`model/changes/queued.rs`** (new): `Queued`, what the view's queue holds; `writes.rs`
  queues and answers it.
- **`model/changes/stage_all.rs`** (new): the heading buttons' rule (`AllButton`: absent,
  dimmed with why, or ready), the `ListWrite` built from a list (`all_write`, which the menu's
  rows and the commands refuse with too), the words of `Listed`, and the repository-of-its-own
  rule, which `writes.rs::file_write` asks too, so the checkbox and Stage all refuse alike.
- **`model/changes/discard.rs`** (new): the label, the question (none for Restore) and the
  confirm button of each `DiscardKind`; the view's file and hunk offers (`Offer`) from the
  crate's `discard_file`/`discard_hunk` with the reach and the hunk rule; the words of each
  `NotOffered` (a table) and of the answer. **`model/changes/shown_path.rs`** (new): the path
  shown safely.
- **`model/workspace/changes/staging.rs`** (new, holding the existing staging commands moved
  out of `git_jobs.rs`) gains the one dispatch of the staging and discarding commands and
  Stage all; **`model/workspace/changes/discard.rs`** (new): the discard commands and clicks,
  the question asked and answered, each queued through `queue_write`. The menu's three rows run
  the same commands.
- **`model/git_menu.rs`** (398 lines): first, as its own change that changes no behaviour,
  `GitMenu`'s navigation moves to `model/git_menu/navigation.rs`; then the new group, its rows'
  reasons taken from the two model files above.
- **`model/changes.rs`** (384 lines): `Hit` moves to `model/changes/hit.rs` first, as its own
  change, then gains the new hits; `View` gains `unreachable`.
- **`model/workspace/changes/git_jobs.rs`**: `git_command` is over 60 lines today. The new
  commands go to the new modules through one arm, and the existing StageHunk/StageFile arms
  move out in a separate behaviour-preserving change, so the function gets shorter.
  `view_input.rs::click` the same: one arm for the new hits.
- **`model/workspace/prompt.rs`**: `Asked::Discard` and its arm in `answer`.
- **`model/state/tab_views.rs`, `model/git_state.rs`**: the `state` fields below.
- **`ui/changes.rs`** (349 lines; its `files` about 190 lines): first, as its own change that
  draws the same pixels, the file list moves to `ui/changes/file_list.rs` with its heading and
  its row as their own functions; then the heading icon and the row icon go in those.
  **`ui/changes/diff.rs`**: `diff` is long today; its hunk header moves to its own function
  first, then gains Discard hunk and the hunk's hover area. **`ui/changes/icons.rs`** (new):
  the icons. **`ui/tooltip.rs`**: the new icon targets have tooltips (a test as the folders'
  "every icon-only button has a tooltip").

### The icons (Yori's own; D12)

Drawn in strokes, 1.5 px at 1×, 12 px, in the label colour, brighter hovered, as every icon;
each added to `docs/client.md`'s Icons table.

| Icon | Where | Meaning | Tooltip (and button name) |
|---|---|---|---|
| Two rounded boxes, one behind the other, the front one ticked | the right end of "NOT STAGED · n" | Stage every file listed | "Stage all"; dimmed: its reason |
| The same two boxes, the front one with a dash | the right end of "STAGED · n" | Unstage every file listed | "Unstage all"; dimmed: its reason |
| An eraser: a slanted block over a line | a hovered Not staged row's right end; a hovered hunk's header, left of Stage hunk | Throw away these not-staged changes | "Discard changes"; on a hunk "Discard hunk"; dimmed: its reason |
| A bin: a lid and a body with two lines | a hovered new file's row | Delete this new file | "Delete file"; dimmed: its reason |
| A page with an arrow rising from its foot | a hovered deleted file's row | Bring the deleted file back from the index | "Restore file"; dimmed: its reason |

The tooltips are the gate's words, without the file's name: the icon sits on that file's row,
and only the hovered row draws one. On a hovered row the counts move left to make the icon's
room. A type change's two rows are one file: whichever is hovered draws Discard changes, and
both send the same `Discard`.

## Automation (`state`, buttons, commands)

- `changes.stage_all`, `changes.unstage_all`: `null` when absent, else `{"reason": null | "…"}`
  (a reason: dimmed).
- `changes.files[]` gains `discard` (`null`, or `{"label": "Discard changes" | "Delete file" |
  "Restore file", "asks": bool, "reason": null | "…"}`) and `discard_hunks` (how many of its
  hunks have Discard hunk), whether or not the row is hovered. A type change's two rows say the
  same.
- The git menu's rows are listed as today (`menu.items[]`), the new ones among them.
- Buttons: `Stage all`, `Unstage all` (a dimmed one by its reason), `Discard changes`,
  `Delete file`, `Restore file`, `Discard hunk` (the hovered row's or hunk's icon, and the
  question's button while it is open), `Cancel`.
- A scenario person's step to point at a button by name (`points_at_button`), so a hovered row's
  icon is drawn before it is clicked.
- Commands as in promise 12. `prompt.text` as today.

## Tests

Scenarios first, seen failing, then model tests, then the code:

- **S-147** (`app-scenarios/scenarios/stage_all.rs`, new; the story's setup in
  `webs_changes.rs`): Bob makes studio's `web`
  with a merge conflict first, then a modified, a partially staged, a deleted and a new file;
  Alice reads; Bob makes a late file; Alice clicks Stage all; Bob's `git status --porcelain`
  shows the four staged, the conflict unmerged and the late file untracked. Bob hashes every
  file; Alice picks Unstage all from the git menu; Staged is empty and every hash is as before.
- **S-148** (`app-scenarios/scenarios/discard.rs`, new): Alice hovers a file with two hunks and discards one after the question
  (the other hunk byte-identical); Cancel on Delete file leaves the new file; confirming deletes
  it; Restore file brings the deleted file back with no question; Discard changes on the
  partially staged file keeps `git diff --cached` as it was; Alice asks to discard a file, Bob
  edits it while the question is open, Alice confirms: refused with "<path> changed since it
  was read: read again" and the file is as Bob left it.
- **Model**: per promise above (each kind's button and hunk button from the crate's offers; a
  repository of its own; a type change's two rows; a new file past the first 200 with its id in
  the write; cut, cut-and-too-many, too-many, nested, empty, Branch vs main, unreachable for the
  headings and for every Discard; no commit; one queue entry; the gone count's words; each
  question's text; a path with control and format characters; Restore not asked; hunk refused
  at click and at answer; the menu's rows and reasons; each command; the checkbox's nested
  refusal; the changed refusal said with its path).

Each is broken once (the rule inverted, the path list off by one, the question skipped, the id
dropped) to see it fail, then restored.

## Docs this task changes

`docs/client.md` (Git in part 2: the buttons, menu group, question, commands, `state`; the Icons
table); `docs/engineering/scenarios.md` (the automation row's new fields, buttons and commands;
S-147 and S-148 built). `docs/product.md` and `docs/app-requirements.md` were updated when the
gate locked; checked against what is built.

## Questions for the owner

None open. The design's questions were answered as recommended (the gate's "Open during build"
rows T5q.7-1 to T5q.7-7), and the review's nested repository refusal is T5q.7-8.

## Review

- **2026-12-11, the coordinator's independent review.** Found: a repository of its own needs
  no Discard and a refusal by Stage all and its checkbox (promises 6, 13; T5q.7-8); every Discard
  dims with reach, not only the headings (promise 11); a type change's two rows need one Discard
  changes (promise 6); a list write can be partial (How it fails); "carried whole" must be the
  crate's fact (Messages); a new file past the first 200 needs a test that its id reaches the
  write; the decisions folded into the promises; the too-many check kept, the cut's reason
  winning; format characters escaped in the question; the kind read from the `Discard`, and the
  window's code split in two modules; the path added to the crate's refusal, Bob editing while
  the question is open, and the conflict made before the partial staging in S-147. The crate's
  reviewed API (`ListWrite`, `git_write_list`, `Listed`, `list_fits`, `discard_file`,
  `discard_hunk`, `NotOffered`, `Discard`, `git_discard`, `NotDiscarded`) replaced this design's
  placeholders, with the app's words for each answer and the queue holding all three kinds of
  change. All changed above.
