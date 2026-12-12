# Design T5q.8: A pin's click shows its files

Gate: [M5q](../gates/M5q.md) (Q41 to Q53; Open during build T5q.8-1 to
T5q.8-5) · Status: **Reviewed** (2026-12-11)

Written before the task's first line of code, reviewed by someone who didn't
write it, and kept true as the task is built: a fix that needs a new
mechanism changes this file first (`docs/stage-gates.md`, step 4).
When the task is built, what users and other agents need moves into the
docs it describes, and this file stays as the record of why.

No protocol change for the click: `ListFolder` already lists any folder,
absolute or from home, for an Owner of the machine, and an older daemon of
the same major does the same (Q42). Two facts come from the daemon's part of
M5q, through its published client crate: a listing's refusal saying the
path isn't there (`yori_client::Error::NotThere(path)`), and this machine's
own client saying its connection was lost and made again. The app marks a
pin "missing" from the first only, and the word match it uses today goes
(Q50).

## Decided

The design's questions, decided by the coordinator on the owner's "we
discussed enough" (2026-12-11), recorded as the gate's Open during build
rows T5q.8-1 to T5q.8-5:

1. **Jump anywhere's words for a pin**: the title "ci · build" (the
   machine's name, this machine's too), and after it "pin · ~/code/ci": the
   folder from home, or absolute outside home.
2. **Reached again**: every open tree of that machine is read again, the
   home tree's too, by the same event.
3. **A folder reached through a symlink** is one listing for each path
   asked; a file opened from each path is a viewer for each.
4. **`folder.toggle <machine> <path> <pin>`**: the third argument names the
   tree (a pin, by its folder or name, as the pin commands take it).
5. **The eye** for hidden entries is drawn on the machine's row while its
   folders are shown or any of its pins is open.

## Promises

1. **A click shows the files, never a tab.** A click on a pin's row (press
   and let go within the drag threshold) opens that pin's files under it
   and opens no tab and no session; a click on an open pin closes it (Q41,
   Q45). `pin.files <machine> <pin>` does the same, "Show or hide a pin's
   files". The new terminal tab stays the hover's quick action, "New
   terminal in ci on build", unchanged, and `pin.open` keeps its id, titled
   "New terminal tab in a pin" (Q42, Q52).
2. **Drawn as the folder tree, in place.** Under an open pin, after the
   sessions drawn under it, its folder's entries are drawn exactly as the
   machine's folder tree draws home's: the same rows, chevrons, marks, hover
   buttons (Copy path, New terminal tab here, Pin or Unpin), a file's click
   opening a viewer, 500 rows then "N more", a cut listing said so,
   "reading…", "empty" and why a folder couldn't be listed, and hidden
   entries only after the machine's eye. It works the same for a pin under
   home, outside home, or one whose folder home reaches through a symlink
   (Q43, Q44).
3. **Each opening reads again.** Opening a pin asks its machine's daemon
   for the pin's folder's listing every time, as expanding a folder does;
   what was listed before is drawn until the answer comes (Q45).
4. **Independent places, shared listings, shared bounds.** Any number of a
   machine's pins may be open, with or without its folder tree shown, each
   expanding its folders on its own. A folder is listed once per machine
   for each path asked, however many places draw it, and each place draws
   that one listing. All of a machine's places share its bounds: at most 64
   expansions (a pin's opening counts as one; the 65th closes the oldest),
   at most 4 listings in flight and 64 waiting; a listing a place draws is
   never dropped from the queue to make room for a pin's "missing" check
   (Q46).
5. **This app's, in memory.** Which pins are open is the same in every
   window of this app, never sent to anyone, and not kept across launches:
   every pin starts closed (Q47).
6. **No guess where nothing can be listed.** A click on a closed pin whose
   machine can't be listed now says why in the usual notice ("build is
   offline", the same words a folder gets; for this machine, from its
   client's connection state) and opens nothing; a pin still being pinned
   says "ci is still being pinned" and opens nothing. Closing needs no
   listing and always works (Q48).
7. **An open pin keeps its rows while its machine is away** and its
   machine's open trees, home's too, read again when the machine answers
   again: another machine's reach going from not answering to answering,
   this machine's client saying its connection was made again. Never a
   timer, a poll, or a guess from other answers. A pin unpinned while open,
   from this app or any other device, closes, and whatever it had expanded
   is forgotten; pins not known (no snapshot) close nothing (Q48).
8. **A missing pin opens and says why.** A click on a pin whose folder
   isn't there opens it, and the note row under it carries the daemon's own
   words; each opening asks again, so a folder made again lists normally
   (Q49).
9. **"Missing" only from the daemon.** A pin is marked "missing" only when
   its folder's listing was refused with `NotThere`, and unmarked when its
   folder lists. A daemon that gives no reason (an older one of the same
   major), and any other refusal (a file where the folder was, say), gets
   its words shown and no mark. No client-side reading of the daemon's words
   remains, for pins or for any folder of the tree (Q50).
10. **Pins in Jump anywhere.** Jump anywhere lists each pin of every machine
    this home owns, "ci · build" with "pin · ~/code/ci" after it (Decided,
    1). Picking one opens its files (never closes them); only once it is
    open (or was) does the pick show the full sidebar, unfold its machine
    and its group, and keep the pin's row at the top of the rows until the
    person scrolls. A pick that can't open changes nothing and says why in
    Jump anywhere, as a refused pick does today (Q51).
11. **Words and marks.** A chevron after the pushpin, pointing right when
    closed and down when open, always drawn. The row's tooltip "Pin ci on
    build: show its files", "Pin ci on build: hide its files" when open. In
    `state`: `sidebar.pins[].open`; `sidebar.files[].pin` (the pin's id, or
    null for the home tree), with a pin tree's `path` absolute (Q52).
12. **One file, one viewer.** A file opened from a pin's tree and the same
    path opened from the home tree (or from another pin) is one viewer tab,
    lit in every place that draws it. The same file reached by two paths
    through a symlink is a viewer for each (Decided, 3).
13. **The eye on screen.** The machine's eye for hidden entries is drawn
    while its folders are shown or any of its pins is open (Decided, 5).

## State

All of it is the app's, in memory, in the workspace's `Files` (one for the
app, so every window draws the same) unless said; none is written to disk,
sent, or kept across launches. `layout.json` is untouched.

Per machine, in its `Tree` (`model/files.rs`, which this task splits so the
tree has a module of its own):

- **`home`**, as today: the daemon's resolved home, from listing `~`.
- **`open`**, as today: the home tree is shown (the folders button).
- **`expanded`**, changed: a list, oldest first, of at most 64
  **expansions**, each one of
  - `Pin(PinId)`: that pin is open;
  - `Folder { top, path }`: a folder expanded in the tree whose top is
    `top`, either `Home` (the machine's folder tree; `path` from home, as
    today) or `Pin(PinId)` (that pin's tree; `path` absolute, as drawn: the
    pin's folder joined with the names below it).

  A pin is open exactly while its `Pin` expansion is in the list. The 65th
  expansion removes the oldest; when that is a `Pin`, every `Folder` of
  that pin's tree goes with it (a closed pin holds nothing). Today's
  eviction of a `Folder` alone is unchanged. Bound: 64 entries.
- **`listings`**, changed in key only: one `Listed` per **folder key**, the
  folder's path as reached, written from home when it is home or under it
  by path components (`Path::starts_with`: `""`, `code/ci`), else absolute
  (`/srv/out`, and `/home/u2` beside a home `/home/u`). The home tree's
  keys are today's; a pin tree's absolute paths become keys through the
  same rule, so a folder drawn by the home tree and by a pin, or by two
  pins, is one listing and one request. `Listed::Failed` carries a
  **refusal**: the words to show, and whether the daemon said the path
  isn't there.
- **`all_rows`** ("N more" clicked), keyed by folder key, so a folder shows
  all its rows in every place once clicked in one.
- **`in_flight`**, as today; **`queue`**, by folder key, each waiting
  listing marked **drawn** (a place asked for it: an opening, an
  expansion, a read again) or **check** (a pin's "missing" check). A key
  waits once; asked again as drawn, a check becomes drawn.

Machine-wide, in `Files`:

- **`missing`**, as today a set of (machine, pin folder), now written only
  from the refusal's reason (Transitions, "A listing came").

Per window, in its view: **`sidebar_anchor`**: the pin a Jump pick
revealed, `None` otherwise. While set, the sidebar's scroll is the pin's
row's top (within the rows' height) whenever the rows are laid out; the
person's own scroll, or the pin no longer drawn, clears it.

The sidebar rows (`model/sidebar.rs`) are built from these on each frame:
`Row::Pin` gains `open`; `Row::Entry`, `Row::EntryMore` and
`Row::EntryNote` gain `pin: Option<PinId>`, and their path is as drawn
(from home in the home tree, absolute in a pin's). The click targets that
name an entry (`Target::Entry` and its buttons, "N more") carry where it
is as one value, `InTree { machine, pin, path }`, so a click acts in the
tree it was made in.

Jump anywhere's list gains `Target::Pin { machine, pin }` (kind `pin`, id
the pin's id), built with the rest of the list, bounded with them by
`MAX_CANDIDATES`; a machine keeps at most 256 pins (the daemon's bound).

## Messages

No message is added or changed on the wire. Inside the app:

- **`Effect::ListFolder { machine, path, asker }`** and **`Notice::Listed
  { machine, path, asker, result }`**: `asker` is who asked, the sidebar or
  a worktrees tab (its pane), and the answer goes back to that asker only.
  `path` is a folder key (from home, or absolute) for the sidebar, absolute
  for a worktrees tab; the daemon takes either.
- `Notice::Listed`'s error becomes the app's **refusal** (words, and "not
  there" or not) instead of a string. The bridge makes it from the client
  crate's error: `Error::NotThere(path)` gives "not there", its words its
  `Display`; every other error (`Refused`, `NotAnswered`, the machine not
  connected, the connection ending before the answer) is its words with no
  reason.
- **This machine's connection state** (lost, made again), a fact the
  client crate gains with the daemon's not-there task:
  `Client::connection()`, whose `now()` and `next()` give
  `Connection::Lost` or `Connection::Serving { nth }`, told on the crate's
  own reconnects. The bridge watches this machine's client only and tells
  the window `Notice::LocalConnection`; the workspace keeps the last
  (`local_connection`, none until told). While it is `Lost` this machine
  is refused as it is while not connected (Promise 6); `Serving` after
  `Lost`, or with a higher `nth` than the last told, is "made again"
  (Transitions). Other machines' clients aren't watched for it: their
  reach says the same.

An older daemon of the same major lists absolute paths as today and sends
no reason: the bridge's refusal then has none, the app shows the words and
marks nothing missing (Promise 9). An older app is unaffected: nothing is
stored or sent.

## Transitions

Every step below is in memory; nothing reaches the disk.

**A pin's click, or `pin.files` (toggle).**
1. The pin isn't among the machine's pins as drawn: "that pin was
   unpinned".
2. Open: remove its `Pin` expansion and every `Folder` of its tree. Done
   (no listing; works while the machine is away).
3. Closed, and the machine can't be listed (`refused_on`: not connected,
   offline, not answering, not trusting this machine, removed): that
   refusal's words, nothing opened.
4. Closed, and the pin is still being pinned (sent as typed and not kept
   yet, or relative): "ci is still being pinned", nothing opened.
5. Otherwise push `Pin(id)` (evicting the oldest past 64) and list its
   folder's key as drawn. Its "missing" mark is not consulted: the
   listing's answer decides what it shows (Promise 8).

**Jump anywhere's pick of a pin.** If the pin is closed, steps 1 and 3 to 5
above; a refusal changes nothing (no sidebar shown, nothing unfolded or
scrolled) and keeps Jump anywhere open with the words. Once it is open (or
was): show the full sidebar from the rail, unfold its machine and, if it is
in a collapsed group, the group (each as their own clicks would, this
device's own choices), and set the window's `sidebar_anchor` to the pin.

**The person scrolls the sidebar** (wheel, drag, a machine revealed from
the rail): the anchor is cleared.

**A folder's chevron in a pin's tree, or `folder.toggle <machine> <path>
<pin>`.** The path is absolute, or from home (joined to the machine's home;
refused while home isn't known: "where that folder is isn't known yet: its
machine's folders aren't listed"). The pin must be open ("ci's files
aren't shown") and the path inside its folder by path components ("src
isn't in ci"). As a folder's today, in that pin's tree: expanded, it
collapses with every `Folder` of the same tree under it; else push
`Folder { Pin(id), path }` (evicting past 64) and list its key as drawn.
Without the pin argument the command is today's, in the home tree.

**Walking a pin's rows** (the sidebar's rows, each frame). After the pin's
row and its sessions' rows, if the pin is open, the tree is walked from the
pin's folder, as the home tree is walked from `""`: each folder's listing
looked up by its key, each child's path the folder's path joined with its
name, a folder drawn open when its `Folder` expansion for this pin exists.
The first level is depth 0, set in as the pin's sessions are (one `CHILD`
under a pin, two in a group). A collapsed group or machine hides it with
the pin.

**Asking for a listing** (`Files::list`, by key and purpose). Not waiting
and fewer than 4 in flight: asked now. Else it waits once (a check asked
again as drawn becomes drawn). The queue full (64): a drawn one drops the
oldest check, else the oldest drawn (today's rule); a check drops the oldest
check, else is not queued. A dropped one that was only `Reading` is
forgotten, as today.

**A pin's "missing" check** (`check_pins`: the folders shown, the window's
focus, Refresh): each pin's folder key not drawn by an open pin is asked as
a check, at most 64. The key is the same rule's, so a check shares the
listing of the home tree's row for the same folder.

**A listing came** (`on_listed`, for the sidebar's asker; a worktrees
tab's goes to that tab).
1. Take the key as asked; one slot in flight is freed and the next waiting
   one asked, as today.
2. Done: kept under the key (sorted, as today); a listing of `""` sets
   `home` (step 4). Refused with "not there": the listing becomes that
   refusal (what was listed before goes), and every `Folder` expansion, of
   any tree, whose key is that folder or under it is removed; a `Pin`
   expansion is never removed by it, so a missing pin stays open saying why.
   Refused without it: the refusal is kept only when nothing was listed
   before (as today, so rows stay while a machine is away).
3. If the key is the key of one of the machine's pins' folders: Done
   removes (machine, folder) from `missing`; "not there" adds it; any other
   refusal leaves it as it was.
4. When `home` is first learned (or changes), every key that is absolute
   and under it is written again from home in `listings`, `all_rows` and the
   queue. Where both keys exist: a `Done` listing beats `Reading` or
   `Failed`, and of two of the same kind the one already from home stays;
   `all_rows` is a union; the queue keeps one entry for each key (drawn if
   either was). An answer in flight is keyed when it comes, by the rule as
   it is then. Viewers keep the path they were opened with and are compared
   by key at each lookup, so one opened before home was known is still
   found and lit.

**The machine answers again** (another machine's reach from not answering
to answering; this machine's client's connection made again). The home
tree, if open, and each open pin's folder, with every folder expanded in
either, is listed again as drawn, within the bounds, as `folder.refresh`
would.

**The machine stops answering** (reach to not answering, offline or not
trusting; this machine's client's connection lost): nothing is cleared.
Listings in flight are answered by the bridge with refusals without the
reason.

**The window gains focus, or `folder.refresh`.** As today for the home
tree, and for each open pin the same: its folder and its expanded folders
on screen (on focus) or all of them (refresh). On screen includes an open
pin's row and the folder of a note row, so a missing pin on screen asks
again. A machine with open pins is read even while its folder tree is
hidden.

**The machine's pins change** (its daemon's pins heard, this app's pin
edit drawn, a refused edit undone): one step, run from each, closes every
open pin missing from the pins drawn, only when the daemon's snapshot is
known (`Some`); `None` (not known yet, or a member) closes nothing.

**The machine is removed** (forgotten): its tree goes, open pins with it,
as today.

**A viewer opened from a tree.** `open_file` finds an existing viewer of
the same machine by key (the viewer's path and the asked path each written
by the rule), so the same path from any tree is one viewer; a file row is
lit when its key is the shown viewer's.

## How it fails

- **The app quits or crashes** at any step: nothing was written; it starts
  with every pin closed (Promise 5). A daemon's answer to a listing asked
  before is dropped with the connection.
- **The machine stops answering** while a pin is open: listings in flight
  come back as refusals without the reason (the bridge answers every one),
  freeing their slots; the rows already listed stay. A click on a closed
  pin says why; a click on an open one closes it. When it answers again the
  open trees read again (Promise 7). Between those, nothing is polled. The
  client's own redials are seen through the reach going back to answering,
  never through a one-off "connected" event, which fires once per dial.
- **This machine's daemon restarts** with a pin open: its client's
  connection is lost (the rows stay) and made again (the open trees read
  again), from the client crate's fact, never inferred from other answers.
- **Slow or reordered answers**: each answer is keyed by what was asked
  and by who asked, so two answers for one key in any order leave the later
  one drawn, and a worktrees tab and the sidebar asking for one folder each
  get their own answer; the bounds count slots, not keys, so nothing leaks.
  A pin closed while its listing is in flight keeps the listing when it
  comes (it is shared), drawn by nobody until a place opens it.
- **A second window**: the same `Files`, so it draws the same open pins;
  each window keeps its own scroll and anchor. **A second device** of the
  same person: its pins are the daemon's, its open pins its own; an unpin
  from it reaches this app as the machine's pins changing, which closes the
  pin here.
- **A hostile or broken daemon** can only send listings for what was asked
  (answers are paired by the client crate), at most the client crate's
  10 000 entries a listing, drawn 500 at a time. It may refuse with or
  without the reason as it likes; the effect is a mark on a pin of its own
  machine. Only an Owner's machine has pins and folder trees; a member has
  no pins in its snapshot, and the daemon refuses its listings anyway.
- **The disk**: nothing is written.
- **An older daemon of the same major**: lists absolute folders the same;
  gives no reason, so no pin is marked missing and a removed folder's words
  show only where nothing was listed before (Promise 9).
- **A pin's folder under home, home not yet known**: its key is absolute
  until home is learned, then rewritten (Transitions, step 4). Its rows
  meanwhile are listed and drawn under the absolute key.
- **Home changes** (a daemon restarted with another `HOME`): keys from home
  then name other folders until read again. This is today's tree as built
  and isn't changed here.
- **The same folder through a symlink** (Decided, 3): a pin is kept
  resolved, a path in the home tree is as reached; the two are different
  keys, so that folder is listed once for each (both within the bounds),
  draws the same entries in both, and a file opened from each is two
  viewers.
- **Two places expand the same sub-folder**: each place has its own
  expansion entry, each counted in the 64; the listing is one.
- **Many pins checked at once**: checks wait behind drawn listings and are
  the first dropped, so a person's expansions are never starved by them.

Not covered: a `ReadFile` refusal's reason (the viewer's words stay as
today; only pins are marked missing, as the gate asks).

## What changes, by area

- `model/files.rs` (split: the tree into `model/files/tree.rs`): folder
  keys, expansions with tops, the queue's purposes, the refusal type,
  `missing` from the reason; `is_missing` deleted.
- `model/folder_rows.rs`: walking from a given top (`""` or a pin's
  folder), lookups by key.
- `model/workspace/files.rs`: the pin-files actions in a new
  `model/workspace/files/pin_files.rs` (toggle, open for Jump, closing on
  pins changed, reading again when reached); `files_command`, over 60 lines
  today, split first into folder, pin and viewer commands as its own
  change, with every command's group said in its row in
  `model/commands/names.rs` (`Command::group`, a match with no catch-all)
  and routed by it, and the window's notices likewise (`Notice::group`).
- `model/workspace/reach.rs`: reached again from the reach change.
- `model/sidebar.rs`: an open pin's tree after its sessions; `Row` fields.
- `model/workspace/jump_anywhere.rs`: pins listed; `jump_items`, over 60
  lines today, split first by kind of item as its own change.
- `model/state/sidebar_rows.rs`: `pins[].open`, `pins[].kept`, `files[].pin`.
- `model/commands`: `pin.files` ("Show or hide a pin's files", needs
  arguments, so not in Jump's commands); `folder.toggle`'s pin argument.
- `bridge`: the asker on listings; the refusal made from the client
  crate's error, with a unit test.
- `ui/files.rs`: the chevron and tooltips; its `row`, over 60 lines today,
  split first, one function per kind of row, as its own change.
- `ui/sidebar/machine_row.rs`: the eye while a pin is open.
- `ui/pointer_up.rs`: a pin's click toggles its files; `pointer_up`, over 60
  lines today, split first as its own change.
- `ui/automation_rects.rs`: an entry's rect found by machine, pin and path;
  `add_rects`, over 60 lines today, split first as its own change.
- `ui/jump.rs`, `ui/menu_keys.rs`: a pin's mark and pick in Jump anywhere.
- Docs: `docs/client.md` (the sidebar's pins, "Pins and groups", Jump
  anywhere); `docs/engineering/scenarios.md` (S-149, `pins[].open`,
  `files[].pin`, `pin.files`, `folder.toggle`'s pin, the tooltips);
  `docs/product.md` and `docs/app-requirements.md` were changed when the
  gate locked and are checked against what is built.

## Tests

- **S-149** (`crates/app-scenarios/scenarios/app/pin_files.rs`): on build,
  `ci` under home with a session in it from its quick action, and `out`
  outside home. Clicking "Pin ci on build: show its files" adds no tab and
  lists ci's entries (`files[].pin` ci's id, absolute paths), below ci's
  sessions' rows; its tooltip is then "…: hide its files"; a file opens a
  viewer; a second click removes ci's rows and adds no tab. `out` lists the
  same. `pin.files build ci` opens it. ci removed: a click opens it with the
  daemon's words in its note row and `pins[].missing` true; ci made again,
  two clicks list it and the mark goes. Build's daemon stopped: a click on
  closed `out` says build's state and lists nothing, open `ci` keeps its
  rows; started again, a file made while it was stopped shows under ci.
  The app restarted: ci closed.
- **S-056** still passes: "New terminal in ci on build" opens a tab in ci.
- **Model tests**: a tree from a pin outside home; a pin reached through a
  symlink from home (listed by its resolved folder; the home tree's link
  row shows it pinned); a pin and the home tree sharing one listing (one
  request); two pins and the home tree open, the 65th expansion closing the
  oldest, at most 4 in flight; a full queue dropping checks before drawn
  listings; unpin while open, here and from the daemon's pins, and a `None`
  snapshot closing nothing; two windows drawing one open pin; refused while
  offline and while being pinned; "missing" from the reason only, words
  alone marking nothing; keys merged when home is learned; one viewer for a
  path from two trees; Jump listing pins (this machine's and outside home's
  words), its pick opening, unfolding and anchoring, a refused pick
  changing nothing; reached again from the reach change (and not from a
  redial's one-off event); the eye with only a pin open; this machine's
  daemon restarted with a pin open (once the client crate's fact is
  named); answers paired by asker.
- **Bridge unit test**: `NotThere` gives the reason, `Refused("there is
  nothing at /x")` gives none.
- **The `files` smoke check** draws an open pin.

## Review

- **2026-12-11, the coordinator's independent review of the first draft.**
  Found: a one-off "connected" event used for "reached again" misses the
  client's own redials (now the reach change, and this machine's client
  fact); a `None` pins snapshot must close nothing; listings must be paired
  by who asked; checks must not evict drawn listings, and how checks are
  keyed; the Jump pick's anchor and its refusal changing nothing; the merge
  rule when home is learned and viewers compared by key; "inside" by path
  components and the pin form's relative paths; the decided questions
  folded in; the `NotThere` API and its bridge test; the tests above. All
  taken into this version.
