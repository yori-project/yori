# Design T5q.4: Closing a watched pane asks

Gate: [M5q](../gates/M5q.md) (Q1 to Q13; Open during build T5q.4-1 to
T5q.4-10) · Status: **Reviewed** (2026-12-11)

Written before the task's first line of code, reviewed by someone who didn't
write it, and kept true as the task is built: a fix that needs a new
mechanism changes this file first (`docs/stage-gates.md`, step 4).
When the task is built, what users and other agents need moves into the
docs it describes, and this file stays as the record of why.

The daemon's part, the checked end and who ended a terminal, is gate M5q
of the daemon's repository (its T5q.1), designed at the same time and
amended for this task's questions. This design uses the client crate API
that design gives ("What this uses from the client crate").

## Promises

1. **Asked before ending under someone.** ⌘W (`pane.close`, the pane
   bar's cross), a tab's close and End terminal never end a terminal that
   anyone other than this app's own connection watches or drives, as the
   daemon lists it, without asking first, naming them (Q1, Q2, Q3, Q13).
   People are named in the order the client crate gives them (by member
   id, the same in the listing and in a refusal), one
   name per person; the driver is one of the watchers, with no words of
   their own.
2. **Exact words** (Q2, Q3, Q9, Q13, T5q.4-4, T5q.4-10):
   - other people: "kai is watching: end it for everyone?", "kai and sam
     are watching: end it for everyone?", "kai and 2 others are watching:
     end it for everyone?"; [End for everyone] [Cancel];
   - only your own other connections: "your laptop is watching: end it
     there too?", "your laptop and your desktop are watching: end it there
     too?"; [End there too] [Cancel]. A connection on this same device (a
     `yori attach` window here) is "another window here": "another window
     here is watching: end it there too?";
   - people and your own connections together: "kai and your laptop are
     watching: end it for everyone?"; [End for everyone];
   - a tab: "kai is watching 2 of this tab's terminals: end them for
     everyone?" ("1 of this tab's terminals" for one);
   - everyone gone while it is open: "Nobody else is watching now: end
     it?", for a tab "Nobody else is watching this tab's terminals now: end
     them?"; [End] [Cancel];
   - End terminal: "End `cargo run` in api? kai is watching: it ends for
     everyone." (two and more as above), [End] [Cancel]; with nobody on it,
     today's "End `cargo run` in api? Its program is stopped.";
   - someone the daemon can't name a person for (a watcher with no id):
     with the client crate's final API every watcher has an id (a daemon
     without `checked-end` gives none, and is sent a plain end), so these
     words are not built; they come back if a no-id watcher ever can;
   - newcomers marked after an Enter (Promise 10): each named first,
     "(new)" after their name: "sam (new) and kai are watching: end it for
     everyone?".
   Enter and Escape answer it, as every question does (but Promises 9
   and 10).
3. **Cancel changes nothing.** The pane, the tab, the terminal and every
   watcher's view stay as they were (Q4, Q9).
4. **Confirming ends it for everyone, checked by the daemon.** Confirm
   sends a checked end naming exactly the people the question names at
   that moment; a plain close with nobody else seen sends one naming
   nobody (Q5). The daemon ends the terminal only if nobody else is on it;
   otherwise nothing ends.
5. **End first, then the pane edit.** The pane goes from the screen at
   once, but the structure's close (shared) or the local close (solo) is
   sent or kept only once the end is answered done, which the client
   crate answers only once its list shows the terminal ended (the daemon
   answers once the end is sent, before the program exits, and refuses
   to remove a running terminal); the terminal is removed only after
   that close is answered done (Q6). This path never
   leaves a running terminal with no pane, except where the gate keeps
   one on purpose: a window's close of a watched terminal (Q10), an
   Editor's close of a terminal they may not end (Q11, T5q.4-7), a close
   while its holder or its machine isn't answering (nobody can end it then,
   as today), and an app killed between the end and its answer (How it
   fails).
6. **A refusal brings the pane back and asks.** When the daemon refuses
   because someone is on it, the pane comes back as it was (its screen
   and attachment kept) and the question is asked naming whom the daemon
   said (Q6). Refusals of one tab's close form one tab question over the
   refused terminals (T5q.4-5). A refusal arriving while another question
   is open in that window brings its pane back with "kai is watching" in
   its bar and asks nothing. Any other failure of the end brings the pane
   back with the reason in its bar. An end done whose close is then
   refused sends no `Remove`: the pane comes back showing its terminal
   exited, the reason in its bar.
7. **The open question follows the daemon.** While it is open its words
   follow the listing (people arriving or leaving); with nobody else left
   it reads the "Nobody else" words and does nothing by itself; it goes
   when the terminal exits or is removed or its pane (or tab) closes
   elsewhere; its confirm is dimmed, saying "studio isn't answering",
   while the machine isn't answering (Q7). A question raised by a refusal
   keeps the refusal's names until the next listing taken in.
8. **An older daemon gets the same question and a plain end** (Q8): with
   no `checked-end`, the app asks from its listing and then ends as
   today, saying nothing about the missing check.
9. **A question raised by an answer waits for the person** (T5q.4-9): one
   the app raised from a refusal, not from the person's own key, isn't
   confirmed by Enter until its pane is focused and the question is drawn
   there; a click on its button always works.
10. **More people take a second Enter** (T5q.4-10): when the people a
    question names grow while it is open, the next Enter only marks the
    newcomers in the words (Promise 2); a further Enter confirms. A click
    on the button confirms at once, naming whom the words name.
11. **A tab asks once** (Q9): one question for the tab, people across its
    watched terminals; confirm ends those and the tab's unwatched ones and
    closes the tab; Cancel closes nothing. A tab not shown is shown first,
    and asked over its panes (T5q.4-6).
12. **A window's close is as today** (Q10): a window that isn't the last
    asks "Close 4 tabs? 3 terminals end." for terminals nobody else is on,
    never ends a watched one (each end a checked end naming nobody; every
    answer but *ended* releases its close and leaves the terminal running)
    and never asks Q1's question. Its pane stays closed, now and at the next
    launch, also when it was a shared session's last: this device gives that
    session no layout back, and its terminal is opened again from the
    sidebar. Quitting and closing the last window end nothing.
13. **Members** (Q11, T5q.4-7): an Editor closing a terminal they started
    gets the same question; an Editor closing any other pane closes it (for
    everyone, in a shared session), the terminal keeps running and no end
    is sent; a Viewer only hides it, as today. The daemon decides every end.
14. **Watchers are told who ended it** (Q12, T5q.4-3): a pane that goes
    because another person ended its terminal says in the footer "kai
    ended `cargo run` in api", from who ended it as the daemon tells it
    ("your desktop ended …" for another device of your own); from a daemon
    that doesn't say (no `checked-end`), "`cargo run` in api ended". Several
    at once: one line each, the footer showing the last.

## What this uses from the client crate

The app talks to the daemon only through the client crate (`yori-client`),
with the names its T5q.1 build gives (the coordinator's final names,
2026-12-11):

- **`Client::end_checked(&terminal, &[PersonId]) -> Result<CheckedEnd,
  Error>`**: `Ended` once the crate's list shows the terminal ended,
  through the wait `end` uses (a wait that times out is an `Error`);
  `Watched(Vec<Watcher>)` naming everyone on it but this connection,
  nothing ended, returned only once the crate's list has the listing the
  refusal was decided on; `AlreadyEnded` and `NotFound` (nothing left to
  end: the close goes on); `NotAllowed` and `Unreachable` (nothing ended:
  the pane comes back saying why); `NotChecked` when the daemon doesn't
  offer `checked-end`, nothing sent (the app then sends a plain `end`,
  Q8). `Error` for non-answers (disconnected, closed) and an end not
  listed in time: the pane comes back saying why.
- **People**: `PersonId { Owners, Member(Fingerprint), Connection(MemberId)
  }` (the last one of your own other connections) and `Watcher { id:
  PersonId, name }`; `Member::counted_as: Option<Watcher>` (none from a
  daemon without `checked-end`: the app then names watchers by name only,
  from the listing by name, and confirm sends a plain end, Q8) and
  `Terminal::others()`: every watcher's `counted_as` but this
  connection's, each once, by member id; `Watched` uses the same order.
- **This connection**: `Member::this_connection`, per snapshot, so the app
  knows its own connection and "another window here" (a connection
  counted as this device's own).
- **`TerminalState::Exited { code, ended_by: Option<Person> }`**: who ended
  it, with a device name on the owners' own subscriptions and
  `Person::is_this_device`; none when its program ended by itself.
  `Happened::TerminalEnded` carries the same `by`.
- **`Client::removals() -> RemovalList`** (`next()`, `try_next()`):
  `Removal::Removed { session, terminal, by, ended_by }` for each removal,
  published before the listing that no longer has the terminal;
  `Removal::Missed` when this reader fell behind. A session whose last
  terminal goes drops from the list at once.
- **`Feature::CheckedEnd`**: also whether the daemon says who ended
  terminals at all: without it, a missing `ended_by` is "not said"; with
  it, the program ended by itself.

## State

All of it in the app's memory, per window or per workspace, except the
remembered closes, which `window-state.json` keeps too; nothing new in
`layout.json`, nothing new at the daemon beyond its part.

- **The open question** (`Prompt`, per window, `win().prompt`): today fixed
  text. It gains a kind that holds what it is about instead of its words,
  `Asked::EndWatched(Watched)`:
  - `machine`, and `scope`: a pane's close (the pane and its terminal), a
    tab's close (the tab, and the terminals to ask about with their
    panes), or End terminal (the pane and its terminal);
  - `named`: the people the question names now, per terminal, in the
    listing's order: what confirm sends;
  - `marked`: newcomers the words mark (Promise 10), and `unseen`:
    newcomers not yet marked;
  - `raised_by_answer`: it came from a refusal (Promise 9);
  - `from_refusal`: `named` came from the refusal, no listing taken in
    since (Promise 7).
  Its text, its confirm label and whether confirm is dimmed (and why) are
  worked out again from these at every listing, rebuild and change of the
  machine's reach, never edited as written words. Bounded: one per window. It goes when answered, on Escape or
  Cancel, or when it no longer applies (Transitions).
- **Ends in flight** (`Strip.ending`, per workspace): each checked end
  sent and not answered yet: an id, the machine, the terminal, the people
  named, the closes it holds (pending edit ids), the panes it hides, the
  window it was asked from, and what a refusal does (`Ask`, or, for a
  window's close, `KeepRunning`). Bounded by the panes open (at most 512
  attached): one per terminal being closed. Forgotten when answered, or
  with its machine.
- **A held close** (`Pending`, today's pending edit): gains `held_by`, the
  end it waits for. A held edit is drawn at once (the pane is gone from
  the screen) but neither sent (shared) nor kept (solo) until its end is
  answered *ended*; it holds up the edits after it in its session, as an
  unanswered edit does today, since they were made on top of it.
- **Removes waiting for a close**: the `Remove` of a terminal whose end is
  done waits on its close's answer (`Strip.removing`, pending edit id to
  machine and terminal). Bounded as ends in flight.
- **Remembered closes** (`closing` in `window-state.json`): each close
  asked for and not done yet: its machine and session, its terminal's id,
  the panes it closes, and whether a refusal leaves the terminal running
  (`keeps_running`, a window's close; without it the panes come back). A
  window none of whose tabs is drawn but one that may come back is saved
  with that tab, so it is there for it, empty meanwhile, and closes once the
  close is done. It is no list of its own while the app runs: it is what the ends in flight and the removes
  waiting are for, so a close that is refused, fails or is done is
  forgotten with them, and a question's Cancel never was one. It is written
  at once when a close is asked, not up to a second later. Read back at a
  launch, it waits in memory (`Endings.waiting`) for its machine's first
  listing. Bounded as ends in flight.
- **Hidden panes**: a pane whose close is held keeps its `Pane` (screen,
  attachment, presence) while the end is in flight. The rebuild doesn't
  detach it and doesn't leave its session for it, so a refusal draws it
  again as it was. Its tab (recorded with the end) keeps its app id and
  its window even while none of its panes is drawn: a refusal brings a
  tab of one pane back as the same tab, in the same place of the strip
  and in its own window, and that window stays open meanwhile (⌘W on the
  last pane of a window that isn't the last closes the window only once
  the end is answered *ended*). Bounded as ends in flight.
- **Refusals waiting for a tab question**: the refused terminals of one
  tab's close are gathered until every end of that close has answered,
  then asked about together.
- **Held listings** (test hook only, per machine): while a test holds a
  machine's listing, the latest one heard is kept aside and nothing of it
  taken in; released, it is taken in. Only taken when the app was started
  by a test (`YORI_TEST_STARTED`); otherwise the command is refused.

## Messages

No message of the app's own changes, and no protocol of its own. Through
the client crate (T5q.1's):

- **Checked end** (app → its machine's daemon): the terminal and the
  people named. Sent only where the daemon lists `checked-end`.
- **Plain end** (`Kill`, unchanged): sent instead to a daemon without
  `checked-end` (Q8). It ends unconditionally, as today.
- **Remove** (unchanged): sent once the held close is answered done (or
  kept, solo), for a pane's or a tab's close; not for End terminal, which
  leaves the terminal exited and listed, as today.
- **`Arrange` `ClosePane`** (unchanged): sent once the end is done.

Between the model and the bridge (in-process): `Effect::EndChecked`
(ending id, machine, terminal, people) replaces `Effect::EndAndRemove` for
these paths, and `Effect::End` for End terminal; its answer comes back as
`Notice::EndChecked` carrying the ending id and one of *ended*, *watched*
(people), or *failed* (the reason). On `NotChecked` the bridge sends a
plain end (Q8) and answers *ended* when that is done. *failed* words:
`NotAllowed` "only an owner, or the editor who started it, can end it";
`Unreachable` "its program can't be reached now: nothing ended"; an
error, the crate's own words.

Before each listing of a machine reaches the model, the bridge tells it
`Notice::ChecksEnds` (whether that daemon offers `checked-end`, told when
it changes) and a `Notice::Removed` for each removal drained from that
machine's `RemovalList` (`try_next()`), so the model has a removal's
news before the listing without its terminal. The bridge takes the
listing first and drains the removals after: the crate tells a removal
before its list changes, so every removal a listing already lacks is
drained with it. A removal drained with a listing that still has its
terminal (it came between the two) is kept by the model until a listing
without the terminal is taken in.

An older peer:

- **A daemon of this major without `checked-end`**: Q8, above.
- **A daemon that doesn't say who ended a terminal** (no `checked-end`):
  the watcher's footer says "`cargo run` in api ended".
- **Another member's older app**: it sees its pane go as today, with no
  footer line; nothing it sends changes.

## Transitions

"On it" means the terminal's `others()` in its machine's last listing
taken in: other people (one per member key; the machine's owners one
person, named after the machine) and your own other connections, each
named by its device label ("your laptop", or "another window here" for
one on this device), minus this app's own connection, in the listing's
order. The listing alone is the source, never the attachment's presence,
so the words and what confirm sends can't disagree; the daemon's check
covers whatever the listing hasn't caught up with.

**What closing a pane does** (`closing`, the one place for the rule):

| The terminal | Closing |
|---|---|
| exited or lost | remove it (as today) |
| its holder or its machine isn't answering | close the pane; nothing ends (as today) |
| another pane in this app shows it | close the pane; it keeps running (as today) |
| this person may not end it (an Editor, not its starter as listed, or its starter unknown) | close the pane; it keeps running; no end sent |
| nobody on it | end it, checked, naming nobody |
| someone on it | ask |

**⌘W, nobody else on it**

1. The pane's `ClosePane` is pushed as a pending edit held by a new end;
   the pane is hidden at once (attachment kept).
2. `EndChecked` with nobody named goes to the bridge.
3. *Ended* (the crate's list shows the terminal ended by then): the held
   close is released (sent, or kept for a solo session). Everyone else's
   pane goes with a list that says who ended it, and no other Owner
   device gives an emptied structure its own layout back with the
   terminal still running. The app doesn't wait for the list itself: its
   own copy of the list can come after the answer, but the daemon has
   the terminal ended already, so the close and the removal after it are
   taken, and waiting again would only repeat the crate's wait. What it
   keeps is the record that it ended the terminal (`Strip.removing`),
   until its machine lists it no more: until its copy of the list shows
   the end, that record is what makes the layout offer leave the
   terminal out, and the removal after the close needs it anyway. Once
   the close is answered done (or kept), `Remove` is sent and the
   hidden pane is detached, its session left if no pane shows it, as
   today. Refused: no `Remove`; the pane comes back showing the terminal
   exited, the reason in its bar.
4. *Watched*: the held close is dropped (the pane drawn again, in its
   own tab and window), and the question is asked in the pane's window,
   its tab shown and the window brought forward, so the question is
   always seen where it is asked; `named` from the refusal,
   `from_refusal` and `raised_by_answer` set. The tab's focus stays as it
   was, so Enter still waits for the pane to be focused (Promise 9). If a
   question is already open in that window, none is asked: the pane's
   bar says "kai is watching" (as a refused edit's reason is said).
5. *Failed* (refused for any other reason, the machine stopped answering,
   the end timed out): the held close is dropped, the pane drawn again,
   the reason in its bar.

**⌘W, someone on it**: the question is asked in the pane; nothing is sent
and nothing is hidden. Escape or Cancel: the question goes; nothing else.
Confirm: as "nobody else on it", step 1, but naming the people the
question names now.

**A tab's close**: a tab not shown is shown first, and the question is
asked in the tab's own window, brought forward (a tab closed from another
window's strip). The tab's terminals are grouped (one shown in several of
the tab's panes counts once: it is ended once, and every one of those
panes is hidden with its close held on that end, so a refusal brings them
all back as they were (Promise 6); those another pane outside the tab
shows are left running, as today; those this person may not end close and
keep running). With none on anybody, each is ended as above, every pane of
the tab held. With one
terminal on someone and no other terminal in the tab, the pane question
is asked; otherwise the tab question, people across its watched
terminals in tab reading order, each terminal's in the listing's order.
Confirm: one checked end per terminal, each naming who is on that
terminal now; every pane held. Each answer settles its own terminal:
ended ones close; once every end of the close has answered, the refused
ones' panes come back and are asked about together (the tab question over
them, or the pane question for one).

**End terminal**: the question names who is on it (Q13 words), and keeps
today's words with nobody; confirm sends a checked end with the people it
names; *ended* leaves the terminal exited and listed, as today; *watched*
asks again with the daemon's names (Promise 9); *failed* says the reason
in the footer, as today.

**A window's close** (Q10): the count of terminals that end is today's,
with "on it" as above. Closing it sends a checked end naming nobody for
each; every answer but *ended* releases the close without ending (the
terminal keeps running, as for a watched one), never asking.

**A close the last run didn't finish** (a quit that couldn't wait longer, a
crash) is finished at the next launch. Until its machine lists its sessions
its panes stay hidden, drawn over the layout like an edit, and nothing is
sent; its session's other tabs can be changed meanwhile. At each listing of
the machine, by the terminal's id and the panes' ids, never by a name or a
place:

| The listing says of the terminal | Then |
|---|---|
| not there | forgotten; its pane goes with it, as any does |
| exited, or lost | its panes close and it is removed |
| running or its holder not answering, and in none of those panes any more; or in another session | forgotten; nothing ends |
| its holder isn't answering | it waits for a later listing, for those of the panes that still show it |
| running, and in another pane too | its panes close; it keeps running |
| running, in a shared session, or on a daemon that can't check an end | nothing ends: somebody may have worked in it since and left, or a plain end could end it under someone. A window's close closes its panes, any other is forgotten, the panes back |
| running in those panes, its session solo | a checked end naming nobody, the panes' closes held on it |

*Ended*: the closes go on and the terminal is removed, as after any end.
*Watched* or *failed*, for **a window's close**: the panes close and the
terminal keeps running, as when the app gets to finish it (Q10). For a pane's
or a tab's, *watched*: the panes are back, in the window they were in, and **nothing is asked**: the person didn't just press
a key. *Failed*: the same, the reason in the pane's bar. *Not answered* (the
connection dropped, so whether it ended isn't known): it waits for the next
listing. A quit before the machine has answered writes it again.

A launch with no tab opens one, but not while an end sent for a pane's or a
tab's close is unanswered: the only tab may be back. The window is empty until
then, or until that machine is let go.

**Answering the question**:

- *Escape*, *Cancel*: it goes.
- *Enter*: does nothing while `raised_by_answer` is set and its pane isn't
  the focused pane of the window's tab shown (or, for a tab question, the
  tab isn't shown); else, while `unseen` isn't empty, moves `unseen` into
  `marked` and confirms nothing; else confirms.
- *A click on its confirm*: confirms, unless dimmed.
- *Confirm while dimmed* (machine not answering): nothing.

**While the question is open**, on each listing of its machine taken in,
on its machine's reach changing, and on each rebuild:

1. Its terminal is gone, exited or lost, or its pane (or tab) is gone:
   the question goes.
2. Else, unless `from_refusal` is set and no listing has been taken in
   since the refusal, `named` becomes who is on it now and `from_refusal`
   is cleared; anyone in it not in the old `named` joins `unseen`; anyone
   gone leaves `unseen` and `marked`.
3. Dimmed: the machine isn't answering ("studio isn't answering"; "not
   connected to the daemon" for this machine's own).

**A watcher's pane goes**: when a pane here goes because of its machine
(its structure, or the terminal's removal), not this app's own close, the
footer says, for its terminal:

1. the exited state in the snapshot in which its pane goes, if it says who
   ended it: "kai ended `cargo run` in api" (another device of your own:
   "your desktop ended …"; this device: nothing new, the person did it);
2. else the `Removed` news drained before that snapshot, if it carries who
   ended it: the same words;
3. else, gone with no removal told (the list read afresh), the exited
   state of the snapshot before, if it had the terminal exited: the same
   words, from who that snapshot said ended it;
4. else, from a daemon without `checked-end`: "`cargo run` in api ended";
5. else nothing new: its program ended by itself, and its pane showed it.

A pane that goes while its terminal is still listed running (a closer
that doesn't wait for the end to be listed: another member's older app),
on a machine with `checked-end`, is remembered by its terminal, with its
program's and session's names; the list or removal that later says who
ended it says the same words then (nothing when it says nobody did). It
is forgotten once a pane here shows the terminal again, the list drops it
untold, or its machine is forgotten. On a machine without `checked-end`
it isn't remembered: a close there that ended nothing (an Editor's of
another's terminal) can be followed much later by the program exiting by
itself, which that daemon doesn't tell apart from an end; only a pane
that goes in the same list as its terminal's end gets the footer there.

The program is named as the pane bar names it (title, else command, else
name), the session by its name, both as the app knew them before the
snapshot.

**No layout for an ended terminal**: an Owner's device that has a layout
of its own for a session offers it when the session's structure is empty;
a terminal listed exited or lost, or one this app ended for its close
(until the listing no longer has it), is left out of that offer. Without
this, another device's close, which ends the terminal before its removal,
would give the ended terminal a pane again on every device.

**The test hook** (automation requests `{"cmd": "hold-listing",
"machine": …}` and `{"cmd": "take-listing", "machine": …}`): hold keeps
the machine's listings aside as above; take takes in the latest. Refused,
saying it is for tests, when the app wasn't started by a test.

## How it fails

- **The app is killed with an end in flight.** The end may or may not
  have been taken. `window-state.json` has the close, so the next launch
  finishes it. An app killed in the few milliseconds before that write
  shows the pane again, as `layout.json`, which never has a close, shows it
  to an older version.
- **The app is quit with an end in flight.** The quit waits until every
  end and removal is answered, 2 s at most and for no machine that isn't
  answering. A refusal meanwhile brings its pane back into the layout, and
  the app quits without asking. What is still unanswered then, the next
  launch finishes.
- **A solo session's terminal is used from the person's own other device
  after the close was asked**, and left before the next launch: it is still
  ended then, however long after. The check only says who is on it now.
  Telling this needs the daemon to say who has been on a terminal since.
- **An older version is used in between.** It shows the pane, which its
  person may use again, so the remembered closes are dropped with the merge
  ([layout-state.md](layout-state.md)).
- **The app is killed with the question open.** Nothing was sent;
  everything is as before ⌘W.
- **The daemon restarts or the connection drops with an end in flight.**
  The crate answers with an error: the pane comes back with the reason
  (Promise 6). If the end had happened, the next listing shows the terminal
  exited and the pane says so; closing it removes it.
- **The answer is slow.** The pane stays hidden and the session's later
  edits wait behind the held close, drawn at once as any edit is. The
  crate's end has its own bound (10 s for the listing to show it ended):
  past it, *failed*, the pane back.
- **A second client at once.** Two owners' apps closing the same watched
  pane: both ask; the first to confirm ends it; the other's question goes
  when its listing shows the terminal exited (Promise 7). A newcomer who
  attaches between the question and confirm: the daemon refuses, the
  question asks again naming them, and Enter waits for the person
  (Promises 4, 6, 9). The crate answers `Watched` only once its list has
  caught up, so the next listing after a refusal has the newcomer.
- **The pane is closed elsewhere while its close is held** (another
  device of a shared session): the end still settles the terminal; the
  held close is then refused as its pane is gone; no `Remove` is sent and
  nothing is said for it (the pane is gone either way).
- **A hostile member** can't end anything this way that the daemon
  wouldn't let them; names shown come from the owner's trust store or the
  daemon's listing and are drawn as text, cut to the card's width. A
  member that attaches and detaches as fast as it can rewords an open
  question at most once per listing taken in, and each arrival costs the
  person a second Enter (Promise 10), never an end under them.
- **The disk**: only the remembered closes are written. While the state
  can't be saved, a close the app doesn't finish is back at the next launch.
- **An older daemon** (Promise 8): the race between the app's listing and
  the end stays open on that machine until it is updated.
- **A machine forgotten** with an end in flight: the end's answer is
  dropped with the machine; its panes go as a forgotten machine's do.

## Tests

Model tests (`crates/app`, against the fake client):

- the words: 1, 2 and 3+ people, with and without a driver among them;
  only your own devices (one, two); "another window here"; people and your
  devices together; a tab of three panes, two watched; a tab with one
  watched; "Nobody else" for a pane and a tab; End terminal with a watcher,
  two, three, and nobody; newcomers marked (Q3, Q9,
  Q13, T5q.4-4, T5q.4-10);
- the order: `EndChecked` first, the close held, released on *ended*,
  `Remove` only after the close's answer; dropped on *watched* (the
  question asked from the refusal) and on *failed* (the reason in the
  bar); an end done with its close refused: no `Remove`, the pane back
  showing exited (Q6);
- a refusal while another question is open: the pane back, "kai is
  watching" in its bar, no question;
- the question under listing changes: someone arrives, leaves, everyone
  leaves, the terminal exits, the pane closes elsewhere, the machine stops
  answering and answers again; a refusal's names kept until the next
  listing (Q7);
- Enter on a question raised by a refusal whose pane isn't focused, then
  focused; a click while unfocused (T5q.4-9);
- Enter after the people grew: marks, then confirms; a click confirms at
  once (T5q.4-10);
- an Editor's own terminal asks, another's closes, keeps running and sends
  no end; a Viewer's close hides (Q11, T5q.4-7);
- a tab's close: one question; confirm ends all; two refused form one tab
  question over them; one refused, the pane question; a tab not shown is
  shown first (Q9, T5q.4-5, T5q.4-6);
- a window's close with a watched terminal that keeps running, and every
  answer but *ended* releasing its close without asking (Q10);
- the watcher's footer: from the exited state, from `Removed` drained
  before, unnamed from a daemon without `checked-end`, nothing for a
  program that ended by itself, "your desktop ended …" (Q12);
- the test hook: held listings kept aside and taken in; refused when not
  started by a test.

- a close remembered: written when it is asked and gone once done, refused
  or failed; never for a question cancelled; every row of the table of
  closes finished at a launch, and each answer to its end, for a pane's close
  and a window's; a shared session's terminal never ended; the only tab's,
  back alone or a new one opened; a window kept for its only tab; a machine that
  doesn't answer, over two launches; the copy for older versions without it.

A bridge test against the played daemon without `checked-end`: a plain
`Kill` is sent, never the checked end (Q8).

Scenarios (`docs/engineering/scenarios.md`):

- **S-142**: alice (studio's owner) and kai share api, kai watching api/2.
  Alice's ⌘W asks "kai is watching: end it for everyone?" and nothing has
  ended; Cancel leaves her pane, the terminal and kai's pane as they were;
  ⌘W and End for everyone end and remove api/2, kai's pane goes and his
  footer says "studio ended `…` in api" (from `state`). A tab of three
  panes, two kai watches, asks once and closes whole.
- **S-143**: alice's app holds studio's listing (the test hook); kai
  attaches api/2; alice's ⌘W brings the pane back asking "kai is watching:
  end it for everyone?", and api/2 still runs. The listing taken in, kai
  detaches while it is open: "Nobody else is watching now: end it?".
- **S-144**: kai, an Editor, closes his own api/3 that alice watches and is
  asked "studio is watching: end it for everyone?"; confirm ends it and
  alice's footer says "kai ended `…` in api". Alice's laptop and desktop
  show a solo session's terminal: ⌘W on the desktop asks "your laptop is
  watching: end it there too?". End terminal on a terminal kai watches
  says "End `…` in api? kai is watching: it ends for everyone."

`state`'s `prompt` gains `kind` (`end-watched` for these questions) and
`dimmed` (the reason, or null), documented with the scenarios.

## Questions for the owner

None open. Asked in review and decided (the gate's Open during build,
T5q.4-1 to T5q.4-10): this connection marked in the listing (1); the
daemon's check covers your own other connections (2); who ended a removed
terminal carried on its removal (3); the words above (4); a tab's refused
terminals asked about again (5); a tab not shown is shown first (6); an
Editor's close of a terminal they may not end sends no end (7); the
listing's order everywhere (8); a question raised by an answer waits for
the person (9); more people take a second Enter, and "another window here"
(10).

## Review

2026-12-11, an independent reviewer for the coordinator. Found, and
changed here: the footer's source when the listing skips the exited state
(now the exited state in the pane's last snapshot, else the `Removed`
drained before it, else unnamed words); refusals of one tab close asked
together, and a refusal under another open question said in the pane's
bar; a window's close releasing its close on every answer but *ended*;
"not said" decided by `checked-end`; a watcher with no id; an end done
whose close is refused; Promise 5's exceptions stated; End terminal with
nobody keeping today's words; every test named; the owner's decisions on
the eight questions and two new ones (Promises 9 and 10) folded in.
