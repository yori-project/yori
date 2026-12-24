# Design T5q.6: The chat from the first join

Gate: [M5q](../gates/M5q.md) (Q22 to Q27; Open during build T5q.6-1 and
T5q.6-2) · Status: **Reviewed** (2026-12-11)

Written before the task's first line of code, reviewed by someone who didn't
write it, and kept true as the task is built: a fix that needs a new
mechanism changes this file first (`docs/stage-gates.md`, step 4).
When the task is built, what users and other agents need moves into the
docs it describes, and this file stays as the record of why.

No protocol change and no change to the client crate: the app watches more
chats, by a rule read from the listing, within a bound of its own, and
shows the chat button in more places. Every step of the chat itself
(opening it, giving key packages, letting a member in) is the client
crate's runner, as built.

## Promises

1. **An owner app opens the chat by itself.** For every session listed to
   the app with the role Owner and `shared`, on every machine the app keeps
   a client of, the app watches its chat from the first listing that says
   so, with no click and whether or not a pane of it is open, within the
   bound of promise 11; the client crate's runner then opens the chat if it
   has none. Whatever confirmed the join (this app's Share dialog, `yori
   invite`, another owner's device) makes no difference: the trigger is the
   machine's `shared`, never the app's own Let in (Q23). Panels stay closed.
2. **A member app watches at once.** For every session listed to the app
   with the role Viewer or Editor, on every machine it keeps a client of,
   the app watches its chat from the first listing that has it, within the
   bound of promise 11 (Q24).
3. **The member's button at once.** Every pane of a session listed to the
   app with a role, on a machine reached since the app opened, has the chat
   button, in every standing, "no chat yet" (`Unopened`) included, and
   before the watch has told anything, watched or not (Q24). A pane of a
   session whose chat told a standing keeps the button, as today. Nothing
   changes for an owner, who already has it on every pane of their
   machines.
4. **Before the chat opens** the member's panel says the existing banner,
   "api has no chat yet: an owner of studio opens it, then lets you in.",
   and the composer "Waits for the chat to open…" (Q24).
5. **Let in as built.** Once an owner's client opens the chat, the member's
   runner gives key packages and waits; the client of the home that
   confirmed the member's invite adds them by itself while it watches the
   chat, and an owner's device in the chat is offered "Add to chat"
   otherwise. Nothing new.
6. **Watched again when it becomes watchable again.** A session that leaves
   the rule (unlisted, its role gone, no longer shared) and later meets it
   again is watched again from that listing, a watch that was over opened
   anew. A listing that changes nothing about which sessions meet the rule
   opens nothing the app watched before, so a watch that failed is never
   asked again in a loop.
7. **Only owners start chats** (Q22): unchanged, the machine refuses anyone
   else (`OwnersOnly`). The app adds no timer, no poll and no guess: its
   triggers are the listing's role and `shared`, which the machine keeps
   current, the machine being reached, and the answer saying which chats
   this home holds there.
8. **The drop card** says "It has waited 3h 0m. Dropping it starts a new
   chat at once; what each home kept stays." (Q26). True because the owner who
   sees the card watches the chat, and its runner opens the next chat as
   soon as the machine's status has none: the existing restart.
9. **`yori invite` and `yori chat` don't change** (Q25).
10. **Older peers** (Q27): nothing breaks, nothing new is sent; what each
    sees is in "How it fails".
11. **At most 64 of the app's own watches on one machine** (T5q.6-1). The
    app's own watches are the chats it watches without a person asking:
    those this home holds there (`Client::chats_held`) and those of
    sessions that meet the rule. Every watch the app opened by itself
    that is opening or open counts, its session still meeting the rule or
    not (an ended watch holds no channel); a chat is counted once,
    whether held, listed or both. They are taken in one order (T5q.6-2):
    the held chats in the order the answer gives them, then the listed
    sessions in the order the machine lists them, so which 64 are watched
    never depends on whether the held answer or a listing came first. Past
    64, a session's chat is watched once a person opens it (its button
    shows all the same), or once a slot frees and the next listing or reach
    of that machine comes; the app's log says so once per machine
    ("yori-app: studio has more chats than the app watches by itself (64):
    the rest are watched once opened").
12. **A chat a person opens is always watched** (the chat button, ⌘⇧C, an
    unread count, a notification), and never counted in the 64.
13. **The app's attach limit counts every channel it holds there.** A
    connection has 256 channels (the protocol's), shared by attached
    terminals, file transfers, commands run on the machine, chat watches,
    invites waited on and pairing. One rule in one place counts what this
    app holds open on a machine for longer than a request: its attached
    panes and the terminals it asked to start, its chat watches opening or
    open (a person's and its own), the invites its Share dialog waits on
    (and one being made), and on this machine the nearby watch and a
    pairing under way. A new terminal (a new session, tab or split) that
    would take it past 256 isn't started, and a listed terminal past it
    isn't attached; each is refused in the app's words: "close some
    panes first: at most 256 channels are open to one machine (its
    terminals, chats, invites and pairing), and 512 terminals in all".

## State

All in the app's memory, in `model::chat::Chats`; nothing on disk is the
app's.

- **The rule**, one function of a listed session (`SessionView`): role
  Viewer or Editor; or role Owner and `shared`. A session the launch cache
  kept has no role (`listed_role` is `None`) and never meets it.
- **New: `Chats::held: BTreeMap<MachineId, Vec<SessionId>>`**, the answer
  to which chats this home holds on each machine, in its order, once it
  came (an answer that failed is kept as none, and the footer says why, as
  today). Until it comes for a machine, the app starts none of its own
  watches there. At most one per machine, asked once per app run (as
  `held_asked`); its sessions are bounded by what that machine's chats
  this home keeps.
- **New: `Chats::own: BTreeSet<ChatKey>`**, the chats the app took on by
  itself and watched: a held chat once watched, and a listed session once
  watched and while it meets the rule (dropped as it stops meeting it,
  unless held; its watch goes on and still counts while opening or open,
  and if its session meets the rule again meanwhile it is back in `own`
  with no slot taken). Only a chat watched is in it, so a session past the cap
  isn't, and the next listing or reach that finds a slot watches it. A
  chat in it is never opened again by a listing; a reach opens it again,
  within the cap. Bounded by the held chats and the listed sessions.
- **New: `Chats::by_person: BTreeSet<ChatKey>`**, the chats a person
  opened: always watched, never counted. Bounded by the sessions a person
  opened a chat of.
- **New: `Chats::capped: BTreeSet<MachineId>`**, the machines whose cap
  the log has named, so it says so once per machine per app run. Cleared
  with the machine's other chats when this home forgets it.
- Kept: `Chats::by_key` (one `Chat` per chat watched, each at most 1,000
  entries), `held_asked`, `relaying` (the machines reached since the app
  opened). `Chats::forget_machine` clears every one of these for the
  machine.

The client crate's, unchanged, for each watch: a runner task, and a
channel on the connection to the session's machine. The home's chat folder
(`YORI_HOME/chat/`) is written only by the client crate, under its lock.
Two consequences of watching earlier, both the crate's as built:

- A member home that never chatted gets its chat key and chat folder when
  its app first watches a chat, at the join, instead of at its first ⌘⇧C.
- A member's runner that finds no chat makes an MLS group, asks to open
  it, is refused `OwnersOnly` and throws it away (stillborn), then stands
  `Unopened` and asks no more until the status shows a chat. Once per
  watch: once per session for each app run, and again only when a watch
  that was over is opened anew.

The machine's, unchanged: who has a role in each session, `shared`, the
chat and its `next`, the channels of each connection.

## Messages

None added or changed. What the app reads:

- The listing: each session's `role` and `shared` (kept current by the
  machine, `shared` changing with `Change::Shared`).
- `Client::chat` for each chat watched (the watch, and the runner's opening,
  key packages and the rest), and `Client::chats_held` as today.

What changes on the wire is only how many: one chat watch for each session
that meets the rule, at most 64 of them on a machine from each app; and one
opening by an owner's client for each shared session without a chat.

Chat watches keeping terminal channels is the protocol's: a watch takes a
channel of its own out of the 256. Taking watches off that budget (one
channel for every chat of the connection's device, or a budget of their
own) is a change to the channel space on the wire, not in this gate; it is
raised in words for the daemon repository's next gate.

## Transitions

The app's own watches on a machine are started by one step,
`Workspace::chat_listed(machine)`, run when that machine's listing comes,
when its held answer comes, and when it is reached:

1. Until the held answer for the machine has come, nothing.
2. The rule's sessions, in listing order; `own` drops the listed sessions
   no longer among them (but not held chats).
3. Room: 64 less the chats on the machine not in `by_person` whose watch
   is opening or open, in `own` or not: only a person (`show_chat`) and
   this step open chats, so each of those is one the app opened by
   itself, its session in the rule or not.
4. In order, the held chats then the rule's sessions, each chat once: one
   in `by_person` is passed over; one still opening or open is back in
   `own` with no slot taken; one in `own` is passed over; while there is room,
   `open_chat` and into `own`; past it, the log line, if not yet said for
   the machine (`capped`).

| What happens | What the app does |
|---|---|
| A machine's listing comes (`on_machine_sessions`, this machine's too) | `chat_listed(machine)`. |
| The held answer comes (`ChatNotice::Held`) | Kept in `held`, then `chat_listed(machine)`: held chats first. |
| A session becomes shared | Its listing says so: the owner app watches it (room permitting); the runner finds no chat and opens one (`ChatOpen`). Another owner's device opening first: `AlreadyOpen`, this home's attempt is stillborn, and the next status shows the chat that won. |
| A member joins | The member app's listing of that machine has the session: it watches, the runner is refused `OwnersOnly` and stands `Unopened`; the button shows, and the panel says "no chat yet". |
| An owner's client opens the chat | The member's runner sees the chat in the status, gives key packages and waits; the client of the home that let them in adds them; the member stands Joining, then Inside. |
| The owner app starts after the join (or the session was shared before this release) | Its first listing and held answer for the machine: the same as a session becoming shared. |
| The chat starts over, or a stuck chat is dropped | The machine's status has no chat: an owner's runner watching it opens the next at once ("The chat started over"); members wait and are let in again as built. |
| A session stops being shared (its last member gone) | It leaves `own` unless held; its watch goes on (closing it would last only until the next start, which opens the chats this home holds) and counts in the 64 while opening or open, so 64 shared sessions turned solo and 64 new shared ones still make 64 watches. Shared again while watched: back in `own`, no slot taken. |
| A member's role is taken away, or the session ends | The machine ends the watch (`NoRole`, `SessionEnded`): over, no longer counted; the session leaves the listing and `own`. |
| An own watch ends while the session still meets the rule | Over and no longer counted: its slot is free, and the next listing or reach watches the next session past the cap. The ended one stays in `own`, so no listing opens it again. |
| The member is invited again | The session is listed again, not in `own`: watched anew, room permitting. |
| The machine is reached again (`chat_reached`) | Held asked for once per app run, as today. Over watches of listed sessions open again: a person's always; the app's own in the step's order while there is room. Then `chat_listed(machine)`. |
| A person opens a chat (button, ⌘⇧C, an unread count, a notification) | Into `by_person`; `open_chat` (nothing if already opening or open). It no longer counts in the 64. |
| This home forgets the machine | `held`, `own`, `by_person`, `capped` and its chats go. |

A listing handled before the bridge counts its machine as connected gets
"that machine isn't connected: the chat opens once it is" and an over
watch, which the reach that follows opens again.

The button (`Workspace::chat_button`): shown when the chat told any
standing, or when the pane's session is listed with a role and its machine
is in `relaying`. Today's owner-only condition becomes "with a role", and
`Unopened` stops hiding it.

The attach limit (`Workspace::attach_refused(machine)`, over
`channels_held`, in `model::workspace::channels`) refuses when what it
counts is already 256 (`yori_proto::MAX_CHANNELS`), or 512 terminals are
held in all. A terminal is counted from the Start the app sends (its
edit waiting for it) until its pane detaches, so a new terminal is
asked of it before its Start (`room_for_a_terminal`, beside `reachable`
in a new session, a new tab and a split, the split's check dimming the
pane menu's split too) and attaches at once when started, never left
refused on a terminal that runs; a pane whose terminal is listed asks it
before attaching (`attach_if_ready`). It replaces the count of attached
panes alone.

## How it fails

- **The app is killed and starts again.** Nothing of this is on disk:
  held chats and each machine's first listing watch again. The chat
  folder's writes are the client crate's, under its lock, as built.
- **The network drops, delays or cuts.** The client crate's watch outlives
  its connection: it says the machine is away (the banner) and is asked
  again on the next connection. A watch over when the machine is reached
  again opens again, as above.
- **Two owner devices at once** (two homes, both apps running): both open;
  the machine keeps one (`AlreadyOpen`), the other's is stillborn, and that
  home is let in as built (paired, its own client adds it; else "Add to
  chat").
- **The app and `yori invite` or `yori chat` of one home at once:** one
  step at a time under the folder's lock. `yori invite` looks after the
  join and lets the joiner in only if this home is already in the chat
  (else it ends, leaving it to this home's next client); either way the
  member is added once, by whichever client first finds them waiting.
- **Several windows:** one workspace, one watch per chat.
- **A hostile member** can't open a chat (the machine refuses) and can't
  make another app watch anything: the rule reads only what the machine
  lists to that app.
- **A hostile machine** can list any number of sessions with a role for
  this home, say 10,000. The app watches 64 of them: 64 runners, 64
  channels on that connection, at most 64 stillborn MLS groups at once.
  Moving them out of the rule doesn't free those slots: their watches go
  on and still count, so listing those 64 solo and 64 others shared
  watches no more than 64.
  Ending those watches frees their slots; the next listing then watches
  the next 64 in listing order, never one already in `own`, so across a
  run each listed session is watched at most once for each time it enters
  the rule, plus once per reach within the cap: what that costs is paced
  by the machine's own listings, at most 64 at a time, and the log says
  the cap once. A session that leaves and enters the rule over and over is
  watched again each time, one at a time within the 64. It gains nothing
  to read: an owner's client opens the chat with this home alone, and the
  machine, as the chat relay, holds ciphertext as for any chat.
- **A disk that fails** under the chat folder: the runner says so and its
  watch is over; it is opened again only by a person, a reach (within the
  cap), or the session entering the rule again (promise 6), never in a
  loop.
- **The channels.** The app's own watches take at most 64 channels of a
  machine's 256; with attached panes, chats a person opened, invites
  waited on and pairing they are counted before an attach, so an attach
  past 256 is refused in the app's words and never sent. Not counted:
  requests that hold a channel only while they run (a file read or saved,
  a command run there such as a git read, a file put into a terminal).
  Near 256, as many of those as are running at once can meet the
  machine's own refusal, each said in the machine's words where it was
  asked. A chat a person opens is
  watched even at 256: the machine refuses it, and its panel says why.
- **An older owner app** opens nothing by itself: a newer member stands
  "no chat yet", button and banner, until an owner opens the chat (that
  app's chat button or ⌘⇧C, `yori chat`), then is let in. The banner's
  words stay true.
- **An older member app** shows no button until ⌘⇧C, as today; once it
  watches, a chat a newer owner app opened lets it in as built.
- **An older daemon:** every daemon that can connect relays chat
  (`docs/client.md`), so there is no path for one that doesn't.
- **A new daemon takes over, or the machine's key changes:** the runner
  watches again (`NewKey`) and asks again what was refused `Restarting`,
  as built.
- **Unread counts and notifications** now come for every chat watched,
  under the `notify` setting, as they do for held chats: a member let in
  is notified of messages without having opened the panel.

Not covered: a watch is never closed while the app runs because its
session stopped meeting the rule (above, why); requests that hold a
channel only while they run aren't counted before an attach (above).

## Tests

Model tests, `model::workspace::chat` and `model::workspace::channels`
(each seen to fail with its rule broken once):

- An owner's shared session listed: one `Open`; a solo one: none; the same
  listing again: nothing more. A Viewer's and an Editor's sessions: `Open`.
- A session listed solo, then shared: `Open` at that listing.
- Nothing opens by itself before the held answer; then held chats first,
  then the listing's order.
- 65 sessions meeting the rule: 64 `Open`s and one log line, and no second
  line at the next listing.
- Held and listed counted together, each chat once: 10 held of which 5
  are listed, and 70 listed: 64 in all, and a reach after opens nothing.
- 64 shared sessions, then those 64 solo and 64 new shared: still 64
  watches opening or open; shared again, they are the app's own once
  more with nothing opened.
- The channels: one pane, an invite waited on, one being made, the
  nearby watch and chats for all but one channel: a split starts and its
  terminal attaches; the next split and a new tab are refused before any
  Start; with every channel held, opening a listed terminal attaches
  nothing and its pane says why.
- A click on the chat button of a session past the cap opens it, and it
  doesn't count.
- A freed slot (an own watch over) is filled by the next listing with the
  first session past the cap; the over one isn't opened again.
- A member's pane has the button with no status told and with `Unopened`;
  a Viewer's and an owner's too; a pane of a session the launch cache
  kept has none.
- An over watch, listing unchanged: no `Open`; the session unlisted and
  listed again: `Open`.
- A forgotten machine's records go.
- The attach limit: with 255 channels held (attached panes, chats, an
  invite), the next attach goes; at 256 it is refused in the app's words,
  and no `Attach` is sent.
- `words::drop_offer` says "starts a new chat at once".

Scenario **S-146** (app, cli; studio is Alice's, kai-box Kai's):

1. Alice starts `api` at her command line and invites Kai with `yori
   invite`; he joins at his. No app of Alice's runs: a session shared with
   no chat, as one shared before this release.
2. Kai's app opens `api`: its pane has the chat button, the chat stands
   `unopened`, and the panel says the "no chat yet" banner and "Waits for
   the chat to open…".
3. Alice's app starts on studio, and she clicks nothing and opens no tab
   of `api`: its chat stands `inside` there with no panel shown. Her home
   is studio's own, so studio offers Kai the chat (his chat stands
   `offered_by_the_machine`); he accepts at his command line and his
   chat becomes `inside`. Kai says something at his command line;
   Alice's app counts it unread.
4. With her app running, Alice starts `web` and invites Sam (sam-box)
   with `yori invite`; he joins at his command line. Her app's chat of
   `web` stands `inside` with no click, and Sam, following the chat at his
   command line, is offered it by studio, accepts, and reads what she
   says in it. (A second member: the
   scenario's people join once each.)

New steps in `crates/app-scenarios` (`person::at_app::chat`): the chat
button on a session's pane, a chat's standing, and the panel's banner and
composer hint, all read from `state`'s `chat` as it is.

Docs: `docs/client.md` "Chat in the app" (where chats open, the 64, the
button, the drop card's words, older peers) and the attach limit;
`docs/product.md` (*Unopened*, *Chat button*: the 64);
`docs/engineering/scenarios.md` (S-146's notes).

## Review

2026-12-11, the coordinator's independent review of the draft, with the
owner's decisions on its question (gate rows T5q.6-1, T5q.6-2):

- The channel budget: B, at most 64 of the app's own watches per machine;
  C (watches off terminal channels) raised in words for the daemon's next
  gate. Taken into promises 1, 2 and 11, the state, the transitions, the
  tests and the hostile machine; the question section went.
- The counting: only own watches opening or open count; a person's chats
  are a record of their own and never count; held and listed count once
  by key; `own` keeps only chats watched, so a freed slot is filled at the
  next listing or reach with no loop; a reach reopens own watches only
  within the cap; `capped` records the log line and goes with the machine.
- The order: held chats first, then listing order, the step waiting for the
  held answer, so no race decides which 64.
- The 256 channels are shared by every channel the protocol opens on a
  connection: the attach limit became one rule counting what the app holds
  (promise 13), with the client.md line made true and a test.
- Tests named for the cap, the order, a click past it, a freed slot, and
  Viewer as well as Editor.
- product.md and client.md carry the limit; `Watch::Over`'s comment
  follows the new reopening.
- The rule goes in the chat module (`chat_listed`), and the over-long
  `on_machine_sessions` is split as a change of its own.

2026-12-11, the coordinator's branch review:

- The cap counts every watch the app opened by itself, its session in
  the rule or not, so sessions moved out of the rule can't raise it; one
  coming back while watched rejoins `own` with no slot (transition table,
  hostile machine, a rotation test).
- A new terminal is counted from its Start and refused before it, so a
  terminal that started always attaches; the channel tests count an
  invite, one being made and the nearby watch, and a listed terminal's
  attach.
- How it fails says that as many running requests as there are can meet
  the machine's refusal near 256.
