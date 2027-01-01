# Design T5x.2a: The saved state moves to `window-state.json`

Gate: [M5x](../gates/M5x.md) · Status: **Built** (2026-12-28; what
building it settled is at the end)

Part of [layout-files.md](layout-files.md), and the first part to be built and
merged. A person sees no change. Paths are in `crates/app/src`.

## Promises

1. **No window, tab, split or pin is lost** by the move, by a crash or a full
   disk in it, or by going back a version and forward again.
2. **No file this version can't read is ever written over**, as now.
3. **What had to be guessed is said**, and what was replaced is kept.
4. **One app writes the folder at a time**, on every system.

## State

Today `layout.json` in the app's state folder holds the windows and each solo
session's tabs (`model/persist/`). An older version reads only that. Without
it, it starts as on a first launch.

*Options.* A) Rename it (going back loses every window and tab). B) Copy it once
and leave the old one (going back gives the tabs of the day of the move). C)
Write `window-state.json`, then `layout.json` with the same content, as a copy
for older versions. **Recommended: C**: only it keeps promise 1. It costs a
second small write, at most once a second.

| File | Holds |
|---|---|
| `window-state.json` | Format 3, the new fields on each window, `closing`, `save` and `copies` |
| `layout.json` | The same, with `save` and neither `copies` nor `closing` |
| `window-state.lock` | Nothing. Locked while the app runs |
| `window-state.<save>.json` | State replaced by a merge that had to guess. The newest three are kept |

- **`save`** is a new random id for each save, the same in both files.
- **`closing`** has the closes asked for and not done yet, for the next launch
  to finish ([closing-a-watched-pane.md](closing-a-watched-pane.md)). One of a
  window's close says `keeps_running`: its panes close even if the terminal
  can't be ended. An older
  version can't finish one and must not think it did, so its copy shows those
  panes, as it always has.
- **`copies`** has up to two entries, each the `save` and SHA-256 of a
  `layout.json`: the last known to be on the disk, and the one about to be
  written.

**Why an id and a hash.** An older version writes back keys it doesn't know,
at the top too (`carried`, `persist/carry.rs`: `new.other = last.other`). So a
file it wrote keeps our id: the id says which copy it *started from*, and
the hash whether it changed it. The id makes every copy's bytes different, so a
file restored to what it once said can't pass for an earlier copy.

## Messages

None between programs.

## Transitions

**The lock** comes first, before either file is read. Today the state is opened
before the socket, whose answer is all that stops a second app
(`ui/event_loop.rs`, `automation.rs`); two started together can both pass, and
on Windows `serve` does nothing. The app takes the file lock the extensions'
store uses (`File::try_lock`, `panel/runtime/storage.rs`) and holds it to its
end. The system lets go of it in a crash.

- **An app that is running** is asked to bring its front window forward, and
  the start ends (`ui/second_start.rs`). It is asked, rather than taken for
  running because the lock is held, since a closing app holds it too. On Linux
  and macOS it is asked over the automation socket. Windows has none, and a
  start there finds the app by a property on its windows and raises one itself:
  Windows gives that right to the program the person just started, not to the
  one running. *Options were* a named pipe or an event with a listener thread:
  more to hold open, and the running app would then need that right passed to
  it. One that doesn't answer in 5 s is said in a window of the start's own.

- **An app that is closing** still holds it, until everything of its own has
  ended, and says it is closing. So a start waits for it, as long as each wait
  on the way takes at most, added up (`CLOSES_WITHIN`, `ui/shutdown.rs`): the closes
  under way 2 s, its places at relays 3 s, its browser's helpers 0.4 s, its
  extensions 6 s, and 1 s for the rest, 12.4 s in all.
- **"Reopen Yori"** starts the new app from the old one, after its window has
  closed (`reopen.start_if_asked`, `ui/event_loop.rs`). The last save must be
  on the disk and the lock let go before that call, or an update would end with
  no Yori open.
- **A folder that can't be locked** (some network drives) is no reason not to
  start: the app goes on without the lock, as today, and logs it. Only a lock
  that another app holds stops it.

**Saving:** write `window-state.json` with both entries in `copies`; then
`layout.json`. Each is whole or not at all, as `store::write` is.
**If the first fails, the second isn't written**, so the copy never runs ahead.

**At launch:**

| `window-state.json` | `layout.json` | Then |
|---|---|---|
| none | none | First launch |
| none | there | Read it. That is the whole migration: the next save writes both |
| there | gone, or its hash is in `copies` | Read `window-state.json` |
| there | changed, its `save` is `window-state.json`'s own | An older version was used on the latest copy: **merge** |
| there | changed, any other `save` or none | An older version was used on a stale copy: **merge, guessing** |
| there | can't be read | Read `window-state.json`, leave the copy alone, say so |
| can't be read | can be read | Read `layout.json`, **write neither** in this run, say so |
| can't be read | can't, or gone | As now: a fresh window, nothing saved, said |

### Merging

By window id, then by session.

| | Used on the latest copy | On a stale copy (guessing) |
|---|---|---|
| A window in both | Size, place, tabs and sidebar from `layout.json`; layout, its changes, `block_terminals` and `block_tabs` from `window-state.json` | The same |
| Only in `window-state.json` | Kept if it had no tabs, which an older version can't hold (`close_empty_windows`). With tabs, the person closed it there: gone | Kept |
| Only in `layout.json` | Kept: opened there | Kept |
| A session's tabs | From `layout.json` | `window-state.json`'s, and those only `layout.json` has added |
| Pins, order, folds, the star | From `layout.json` | From `layout.json`, and pins only `window-state.json` has added |
| Closes not finished | Dropped: the panes were there in the older version, and may be in use again | The same |
| One tab in two windows | In `layout.json`'s | The same |

A guess prefers too much to too little: a tab closed in the older version may
come back, and one whose terminal has ended is dropped once its machine
answers, as at any launch. Guessing keeps `window-state.json` as
`window-state.<save>.json` before the next save, and says: "An older Yori was
used with windows saved at 14:02. What you had since is put back, so a tab you
closed may be there again."

**While the copy can't be written**, the problems say so: "`layout.json`
couldn't be written, so an older Yori would show your windows as they were at
14:02." The next save tries again, and the line goes when it works.

### Windows without tabs

Today a window goes when it has no tab, if another is open
(`close_empty_windows`, `workspace/windows.rs`, run at every rebuild). From
now on:

- A window closes **because its last tab went** (closed, or moved away) while
  its layout has `panes`. Having none isn't a reason by itself.
- **At the end of a restore**, a window whose saved tabs all failed to come
  back closes, as now, if its layout has `panes` and it isn't the last. One
  that was saved with no tabs stays.
- **Its layout is missing or wrong at launch**: it shows Yori's, with the empty
  card the panes have with no tab (`ui/scene/pane_card.rs`), and stays.
- **Reset pressed there**, or a switch to a layout with `panes`: the same.

Until T5x.2c no window can be without tabs, so this part only changes the rule.

## How it fails

- **A crash** before the first rename leaves both old; between the two, a new
  file and the earlier copy, whose hash is in `copies`. After both, both new.
- **A crash while merging:** nothing is written until the next save, and the
  replaced state is set aside first.
- **A full disk:** above. If the state can't be set aside, nothing is saved
  until it can, and that is said.
- **An older version running at the same time** doesn't know the lock. The
  socket stops the second app on Linux and macOS. On Windows nothing does, and
  nothing here can; the next launch merges.
- **The end of the copy** is a later decision, for when no supported version
  reads `layout.json`. Until then the name is still on the disk, in another
  folder than any layout. The gate's Q3 wanted no name to mean two files, and
  this is the exception.

## Tests

- Every row of the launch table and of the merge, as pure functions of two
  texts.
- The last release's own binary: it opens the copy, moves a tab, closes a
  window and quits; then this version opens. Again with a window without
  tabs, and with a copy made stale by a write that failed.
- A crash after each write and each rename. Bytes restored by hand.
- `golden/0.1.1/layout.json` still reads, and formats 1 and 2.
- Two apps started together, on each system: one runs.
- A start while the last app is closing waits and opens. "Reopen Yori" opens,
  with the last change saved. A folder that refuses locks still opens.
- By hand on Windows: the lock, and going back to the last release.

**Its scenario** is S-250: windows, tabs and splits survive the last release
that knows only `layout.json` and this one, turn about.

## As built

What the design left open, and what building it found:

- **`copies` has a third key, `at`**: when that `layout.json` was written. The
  two sentences that name a time need it.
- **A copy that can't be read isn't added to `copies`**, or the next launch
  would take it for one of its own and write over it.
- **A window of settings alone** was saved with no tab, and closed at the next
  launch for having none. Now that such a window stays, it would come back
  empty. So a window whose tabs aren't kept across launches, or that only a
  panel holds open, isn't saved, and one an older version lists so is dropped
  as it is read. A person sees what they did before.
- **An app that quits before a machine answers** saves each window with the
  tabs it still waits for from it, or it would be read as one without tabs. A
  window whose only tabs are awaited stays open until their machine has listed
  its sessions.
- **An older version that quit so** lists its windows without the tabs it hadn't
  drawn. One that is still in its layouts and in no window stays in its own.
- **An only window without tabs** isn't one meant to be so: it was given no
  terminal yet, and closes as any other once there is another.
- **A window left out of a save** (settings alone in it) keeps what a newer
  version gave it for as long as the app runs.
- **Giving up a place at a relay** had no bound a start could wait for: with
  the place just being moved to another connection it could take half a minute.
  A quit now waits 3 s, and the relay then keeps the place for its grace, as
  after a crash.
- **What an older version closed or opened by the same id** can't be told: it
  counts window ids by itself, so a window it opened may have the id of one it
  never knew. After a guess the two are one window, with the tabs of both.
- **After a guess a terminal is shown once.** An older version gives a terminal
  it finds in no tab one of its own; where the state has a tab for it already,
  that one stays.
- **At most eight windows and 32 files open**, so a merge that comes to more
  keeps the windows in front and the older version's files. The footer says how
  many didn't fit and names the state set aside, which has them all. The tabs of
  such a window are in the others.
- **Pins** are kept by their machines, not in either file, so the merge has
  none to add.
