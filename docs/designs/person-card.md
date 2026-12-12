# Design T5q.5: The person card

Gate: [M5q](../gates/M5q.md) (Q14 to Q21, and T5q.5-1 to T5q.5-5 in its
"Open during build") · Status: **Reviewed** (2026-12-11)

Written before the task's first line of code, reviewed by someone who didn't
write it, and kept true as the task is built: a fix that needs a new
mechanism changes this file first (`docs/stage-gates.md`, step 4).
When the task is built, what users and other agents need moves into the
docs it describes, and this file stays as the record of why.

No protocol change: everything here is read from what the published
`yori-client` 0.1.3 already gives the app (a session's listing, `Trust`,
`Invites`, `AccessChanged`, a chat's status and names, the history's
entries) and asked through calls it already has (`set_role`,
`untrust_preview`, `untrust`). The daemon decides every change (D3, D27).

## Promises

1. **A click on an avatar opens that person's card** (Q14), in every place
   Q15 lists: the pane bar (also focusing its pane, as today), the
   sidebar's session rows and terminal rows (T5q.5-4), the "Shared with
   you" owner, the driver's ask card, the chat's sender groups and its
   people view, and the history tab's entries. The chat's people strip
   stays the button to the people view (T5q.5-4). The card is for the key
   the avatar stands for, never for whatever is drawn in that place a frame
   later (a model test per place).
2. **"+N" opens a short list** of the people past the three drawn (avatar
   and name), in the pane bar and the sidebar's rows; a name opens that
   person's card in the list's place. The footer's own avatar and the
   Share dialog's rows open nothing new (Q15).
3. **The card says who, what and whether here** (Q16, Q17, T5q.5-1): the
   avatar (28 px, in the colour and initials the place draws it with) and
   name; one line; then `key 4f2c…a91e`. The line, exactly:
   - a member: `editor · here · watching`;
   - one of the owners' keys, drawn as itself (a paired device "laptop",
     or a connection on the machine's own socket, which presence draws
     with the machine's key): `studio · owner · here · driving api/1`;
   - the owners drawn as one person, the machine ("studio": the chat's
     owners and "Shared with you"): `owner · here · watching`, here from
     any connection the listing gives the Owner role;
   - an Owner's view of someone with no role in the session now: `no
     access to api now`; a member's view of someone no fact gives a role
     (a past chat sender): `no role in api now`.

   *Here* is the Share dialog's rule, from the session's listing: "here ·
   driving api/1", "here · watching" or "not here". Opened from a
   pane-bar avatar (or the pane bar's "+N" list) of someone looking at
   that pane's terminal, the line adds "· looking at it", and nowhere else.
   The name is "you" when the place draws the person as you (the daemon's
   `is_you`, or this home's own key); otherwise the machine's name for the
   owners drawn as one person, else the name the place draws.
4. **The role comes from the daemon, never guessed** (D27), in this
   order: the machine's own key is always an owner (its own socket's
   grant, D18), and the owners drawn as one person are always "owner"
   (members are never owners, D18); for an Owner of the machine, once who
   has access is read, its trusted devices are owners, a member's grant in
   this session is their role, and no grant is "no access to api now";
   otherwise (a member's view, or before the first read), the listing's
   role for that key, else the chat's role for it, else "no role in api
   now" for a member's view and no role word for an Owner's.
5. **Buttons only for an Owner looking at a member** (Q17): the role
   choice "Can drive" / "Watch only" and "Remove from api…", once who has
   access has been read and gives the person a grant in this session.
   Never for an owner of the machine, for you, or for anyone a member
   looks at.
6. **Change role is the Share dialog's** (Q18): the choice sends the role
   change, the card says "Changing…" and takes no other choice until
   answered; a refusal is said in the card in the daemon's words.
7. **Remove is the Share dialog's** (Q19): asked in the card from the
   daemon's preview ("Remove kai from api? They are disconnected from it
   now: watching api/1." with "Remove kai from api" and "Keep"), it removes
   them from this session only, exactly as previewed; done, the card
   closes and that window's footer says "kai was removed from api".
8. **The Share dialog keeps People with access unchanged** (Q20): S-061,
   S-065, S-066 and S-069 pass as they are. Its answers now reach the
   window it was asked from, in front or not.
9. **One card per window, kept current** (Q21, T5q.5-2, T5q.5-3): Escape
   closes it (first backing out of a Remove being asked), and a click with
   it open only closes it (as the pane menu: the click does nothing else);
   it is drawn at the avatar it was opened from wherever the scene draws
   that now, and closes when the scene no longer draws it (its pane closed
   or its tab not shown, the chat panel closed, the rail, the row scrolled
   off or gone, the session ended, "+N" with nobody past three). While
   open it follows the listing and, for an Owner, every change of who has
   access its machine tells (`AccessChanged`), within a second; someone
   losing access shows "no access to api now" with the buttons gone; while
   the machine can't be asked, the buttons are drawn dimmed, take no click
   and say "studio isn't answering" or "studio can't be reached now".
10. **Nothing reaches a program while it is open** (T5q.5-5): as the pane
    menu, an app key closes it and runs, any other key is dropped. Nothing
    of it is written anywhere: it lives in memory, in its window.

## State

All of it is the app's, in memory, never in `layout.json` or any file, gone
when the app quits. The daemon's state is unchanged.

**`WindowState::person_card: Option<person_card::Open>`** (one per window;
at most `MAX_WINDOWS`, 8):

```rust
/// What is open of a person card in a window.
pub enum Open {
    /// "+N"'s short list, drawn at that "+N".
    List { more: Place },
    /// One person's card.
    Card(PersonCard),
}

pub struct PersonCard {
    /// Whom, as the place draws them (`Place` names the key).
    pub of: Place,
    /// The avatar or "+N" it is drawn at: `of`, or the "+N" of the list
    /// it was opened from.
    pub at: Place,
    /// What its buttons are doing.
    pub stage: Stage,
    /// The daemon's words for the last refusal, until the next ask.
    pub said: Option<String>,
}

/// Where an avatar is drawn, and whom it stands for: the copy clicked
/// (the same person may be on several rows, entries or groups at once).
pub enum Place {
    PaneBar { pane: PaneId, key: Fingerprint },
    PaneBarMore { pane: PaneId },
    Session { machine: MachineId, session: SessionId, row: SidebarRow, key: Fingerprint },
    SessionMore { machine: MachineId, session: SessionId, row: SidebarRow },
    SharedOwner { machine: MachineId, session: SessionId },
    Asker { pane: PaneId, key: Fingerprint },
    /// The group whose first message is `first`; its device sent it.
    ChatSender { chat: ChatKey, first: MessageNumber },
    ChatPerson { chat: ChatKey, key: Fingerprint },
    History { pane: PaneId, entry: u64, key: Fingerprint },
}

/// A session's own sidebar row, or one of its terminals', under its pin
/// or not.
pub struct SidebarRow { pub terminal: Option<TerminalId>, pub pin: Option<PinId> }

pub enum Stage {
    Shown,
    /// A role asked for under `ask`, until its machine answers.
    Changing { role: Role, ask: u64 },
    /// What removing would end, asked of the daemon under `ask`.
    Previewing { ask: u64 },
    /// "Remove kai from api? …" with the daemon's preview.
    Asking(Untrusting),
    /// The removal asked under `ask`, exactly as previewed.
    Removing { ask: u64 },
}
```

A list has no stage, a card's buttons have one stage at a time, an answer
is tied to the ask it answers, and a removal can only be asked with the
preview it was shown. `ask` numbers come from the workspace's one counter
of asks (the invites' `next_ask`), so no two asks ever share one.

**The drawn person** (derived, never stored): what a place draws now,
from that place's own drawing function (`panebar::people`, a new
`panebar::asker`, `presence::others_in`, `presence::owner_of`, the chat's
`chat_people` and `face_of`, the history tab's `lines` and
`history_colours`), so the card's avatar is the one clicked:

```rust
pub struct Drawn {
    pub machine: MachineId,
    pub session: SessionId,
    pub key: Fingerprint,
    pub name: String,
    pub initials: String,
    pub colour: usize,
    /// The place draws them as you (the daemon's `is_you`, or this home's key).
    pub you: bool,
    /// The place draws the owners as one person, the machine.
    pub owners: bool,
    /// The pane bar whose looking-at report adds "· looking at it".
    pub looking_in: Option<PaneId>,
}
```

`Workspace::drawn(&Place) -> Option<Drawn>`: `None` once that key isn't
drawn there.

**Who has access, per machine: `Workspace::access_reads:
BTreeMap<MachineId, AccessRead>`** (moved out of the Share dialog):

```rust
pub struct AccessRead {
    /// Who has access as last read (`Trust` and `Invites`); `None` until read.
    pub access: Option<Access>,
    /// The read awaited: its number. Only its answer is taken, so an older
    /// answer never lands after a newer one.
    pub reading: Option<u64>,
    /// When it was last asked: at most one read every `READ_EVERY` (1 s).
    pub read_at: Option<Instant>,
    /// Another read is wanted once `READ_EVERY` has passed.
    pub read_again: bool,
}
```

Read numbers come from one counter in the workspace, so an answer to an
entry dropped and made again can't pass for the new entry's.

An entry exists exactly while some window's Share dialog is on that machine
or some window's card is on a session of a machine this home is an Owner
of (members never read `Trust`: the daemon refuses them, and Q17's
alternative B was not chosen). It is made and dropped only by the
workspace's turn, which works the wanted machines out from every window.
Bound: at most two per window, in practice one or two in all. While its
machine can't be asked, it reads nothing: a read is held for when it is
reached (`access_reached`, as the dialog's `share_reached` today).

Why it moves: today the dialog alone reads who has access, one read at a
time per dialog, and the bridge hears `AccessChanged` from one machine at a
time. A card next to a dialog (another window, the same or another
machine) would issue a second read of the same machine, whose answers can
land in either order, or take the bridge's one hearing slot from the
dialog. One store per machine keeps the existing rule (one read at a time,
at most one a second, told on every change) in one place for both, and
makes dialogs in two windows on two machines each hear their own machine.

**The bridge** (`bridge::share`): `hearing: HashMap<MachineId,
JoinHandle<()>>` in place of one, a task per entry (same bound).

**What it says** (derived, never stored): `person_card::shown(&Drawn,
&Facts) -> Shown`, pure:

```rust
pub struct Facts<'a> {
    pub machine_name: &'a str,
    pub session_name: &'a str,
    /// This home is an Owner of the session's machine (its grant).
    pub viewer_owns: bool,
    /// The session as its machine last listed it; `None` once it isn't.
    pub listing: Option<&'a SessionView>,
    /// Who has access as last read: an Owner's only.
    pub access: Option<&'a Access>,
    /// Roles the session's chat gives keys, from its status and names.
    pub chat_roles: Vec<(Fingerprint, Role)>,
    /// The connections looking at `looking_in`'s terminal now.
    pub looking: &'a [Member],
    /// Why the machine can't be asked now, in words.
    pub unreachable: Option<String>,
}

pub struct Shown {
    pub name: String,
    pub initials: String,
    pub colour: usize,
    pub line: String,
    pub key: String,
    /// The session's name, as the line says it.
    pub session: String,
    pub controls: Controls,
}

pub enum Controls {
    None,
    /// An Owner's view of a member of the session.
    Member { role: Role, dimmed: Option<String> },
}
```

The rules are promises 3 to 5; *here* is `share::doing`, generalised from
"this key" to "these connections" so the owners drawn as one person match
every connection with the Owner role (one function for both).

**Unreachable**: one function, `machines::Unreachable::of(&Reach) ->
Option<Unreachable>` (`NotAnswering`, `NotReached`), words "studio isn't
answering" and "studio can't be reached now"; the dialog adds its own ":
sharing waits until it does" / "until it can" to the same words.

## Messages

No protocol message is added or changed. What changes inside the app:

**Targets** (`ui::scene::Target`): `Avatar(PaneId, usize)` and
`AvatarMore(PaneId)` go; in their place `Target::Person(Place)` for every
avatar and "+N" of promise 1 (the avatars keep their tooltips, which are
also their labels for the automation socket: `kai · editor · 4f2c…a91e`),
and `Target::PersonCard(Hit)`: `Outside`, `Card`, `Row(Place)` (a name in
the list, by the place that draws them), `Role(Role)`, `Remove`,
`ConfirmRemove`, `Keep`. The
card's controls are labelled `Role of kai: Can drive` / `Role of kai:
Watch only` (the dialog's labels: the dialog takes every click while open,
so both are never clickable at once), `Remove kai from api…`, then `Remove
kai from api` and `Keep kai`; the list's rows by the name.

**Effects to the bridge** (`ShareEffect`):

- `SetRole`, `Preview` and `Remove` carry `by: Asker`, `Dialog { window:
  WindowId, ask: u64 }` or `Card { window: WindowId, ask: u64 }`, echoed
  back in `ShareNotice::Changed` and `ShareNotice::Previewed`, so an
  answer reaches what asked: the dialog of that window (in front or not)
  while a row of it waits on that ask (`Share::busy` holds each row's
  ask), or the card of that window holding that ask.
- `Hear { machine }` (re)starts hearing that machine (the others go on);
  new `StopHearing { machine }` ends it.
- `Read { machine, read: u64 }`, answered by `ShareNotice::Read { machine,
  read, result }`.
- `Revoke` (the dialog's alone) carries the `WindowId` of the dialog that
  made the code (kept on its `Invitation`), answered as
  `ShareNotice::Revoked { machine, by, result }`; `Changed::Removed` carries the
  sessions the preview said they lose, by name, which the footer of the
  window that asked says ("kai was removed from api").

**`state`** (automation): `person_card`, null while nothing is open; else
`{"list": {"people": [{name, fingerprint, colour, initials, you}]}}`, or
`{"card": {machine, machine_name, session, session_name, fingerprint, you,
owners, name, initials, colour, line, key, controls, said}}` where
`controls` is null or `{role, changing, asking, removing, dimmed}`
(`asking` the question's words while asked). `panes[].bar.members[]` and
`sidebar.sessions[].members[]` are unchanged.

## Transitions

Nothing in this task writes to disk.

| Happens | What changes |
|---|---|
| A click with a card or list open | Inside the card: its control (below). Anywhere else: it closes, and the click does nothing else. |
| A click on an avatar (`Target::Person`) | If the place draws that key now: Jump anywhere, the new-tab menu, the pane menu, the SSH card, the switcher and a drop-down close; `person_card = Some(Card { of: place, at: place, stage: Shown })` (a pane-bar avatar also focuses its pane). If not: nothing. |
| A click on "+N" | `Some(List { more })` (a pane bar's also focuses its pane). |
| A name in the list | `Some(Card { of: <the person's place>, at: more })`. |
| The listing, presence, a chat or a history tab changes | Nothing stored: the words follow on the next frame and in `state`. |
| The workspace's turn (each loop) | The wanted machines are worked out from every window: a new one gets an entry and `Hear`, and `Read` if it can be asked; one no longer wanted loses its entry and `StopHearing`. A held-back read goes when due and reachable. In every window, a card whose controls aren't shown goes back to `Shown` (a stale preview or a waited answer can't act after the controls went). Returns the next due time. |
| `AccessChanged { machine }` | Its entry reads again now, or once `READ_EVERY` has passed. |
| `Read { machine, read, result }` | Taken only if `read` is the entry's awaited one: `Ok` replaces `access`; `Err(why)` is said by the dialog and every card on that machine. A held-back read goes when due. |
| A role chosen | Ignored unless member controls are shown, undimmed, at `Shown`, and the role differs. Else `Changing { role, ask }`, `said = None`, `SetRole { by: Card { window, ask } }`. |
| "Remove from api…" | As a role, from `Shown`: `Previewing { ask }`, `Preview { by: Card { window, ask } }`. |
| `Previewed { by: Card { w, ask } }` | Only for the card of `w` at `Previewing { ask }`: `Ok(preview)` → `Asking(preview)`; `Err(why)` → `Shown`, `said`. |
| "Remove kai from api" | From `Asking(p)`, while the member controls are shown undimmed (dimmed, the buttons wait and take no click): `Removing { ask }`, `Remove { preview: p, by: Card { window, ask } }`. |
| `Changed { by: Card { w, ask } }` | For the card of `w` at the stage holding `ask`: a role's answer → `Shown`; a removal's `Ok` → the card closes; `Err(why)` → `Shown`, `said`. A removal's `Ok` says "kai was removed from api" in `w`'s footer whether the card is still there or not; a refusal whose card has gone is said there too. Access reads again. |
| `Changed`, `Previewed` with `by: Dialog { w, ask }` | To `w`'s dialog while a row of it waits on `ask`; else a refusal is said in `w`'s footer and a preview is dropped. |
| "Keep", or Escape while asking | `Asking` → `Shown`. |
| Escape otherwise | `person_card = None`. |
| A key while it is open | As the pane menu: Escape as above; an app key closes it and runs; anything else is dropped. |
| Another overlay opens in the window (Share dialog, Jump anywhere, a question, the new-tab or pane menu, the SSH card, the switcher, Connect a machine) | The card closes when it opens. |
| A frame is drawn | The card is placed by the rect the scene drew its `at` avatar at; not drawn this frame, the card closes. |
| The machine reached by a new client | Its entry hears again and reads once. |
| The window closes | Its card goes with its `WindowState`; the next turn drops what nothing else wants. |

A join waiting to be asked about (the Share dialog's) waits while a card
is open, as it does for every other card over the window (`overlay_busy`).

## How it fails

- **The app is killed or quits** with a card open: nothing was written; it
  starts with none. A role change or removal already sent is the daemon's
  to finish or refuse; the app hears the outcome in the listing and in who
  has access next time.
- **The daemon restarts or hands over to a new one** (sealed): the
  machine's client reconnects; while it is gone the buttons are dimmed
  with its words and nothing is read; once reached, its entry hears again
  and reads once. An ask in flight when the connection ended comes back as
  the client crate's error and is said in the card.
- **The network loses or delays**: the card shows the last listing and
  access read; nothing is polled. A delayed `Read` can't land after a newer
  one: only the awaited number is taken.
- **A second client at once** (another owner changes kai's role or removes
  him, from their app, the CLI or this app's dialog in another window):
  `AccessChanged` reads again within a second, and the listing follows, so
  the card shows the new role, or "no access to api now" with its buttons
  gone and its stage back to `Shown`. Kai's own app sees his session leave
  its listing; his avatars there go, and his cards with them. A card's ask
  racing another's change is the daemon's to order; whichever lands last
  is what the next read shows.
- **An answer for a card that moved on**: closed with Escape and another
  card opened before a preview lands, the new card holds no ask of that
  number and the preview is dropped; nothing acts on a preview but the
  card that asked, at the stage it asked from.
- **A hostile peer**: names, roles and presence in a listing are a
  machine's word about its own session, shown as text cut to the card,
  never acted on; the buttons appear only from this home's own grant and
  the daemon checks every change anyway (an Owner over the network, D3).
- **The disk fails**: nothing is written.
- **An older daemon of protocol major 1**: every call used is older than
  this app's floor. One that doesn't tell who looks at a terminal never
  adds "· looking at it"; one that names `is_you` only for this connection
  draws fewer avatars as you, and the card follows what is drawn.
- **Many windows**: each has its own card; one store per machine serves
  all; answers find their card or dialog by window id.
- **The click and the frame race**: the target names the key drawn, so a
  person leaving between the draw and the click opens nothing, never a
  neighbour.

Not covered: nothing in the gate asks for a card to follow a rename in the
trust store while open beyond what the place draws.

## Placement and look

A card over the window (`ui::person_card`), 280 px wide, the dialog's
fill and border, radius 12, 16 px in: the avatar 28 px, the name beside it
(semibold), the line and the key line under it (the key in the mono face,
the label colour); for an Owner's view of a member the role choice as the
Share dialog draws it (one function, moved out of `ui::share::person` for
both), "Remove from api…" in the danger style, and in their place while
asking the dialog's question, "Remove kai from api" and "Keep"; "Changing…"
beside the choice while it waits; the daemon's refusal under it in the
needs-you colour; dimmed, the unreachable words under the buttons. It
opens below the avatar, its left edge at the avatar's, moved up over it
where the window has no room below and left where it has none right.
"+N"'s list is the same card with a row per person (20 px avatar, name).
A full-window `Outside` target under the card's own takes every other
click, as the pane menu's does.

## Tests

Written first and seen failing, then the code (`docs/engineering/testing.md`).

- **Model, `person_card::shown`** (pure): each line of promise 3 from
  listings, access and chat roles; the role order of promise 4 (the
  machine's own key an owner without a trusted device; an owners' device
  before and after the read; a member's view from the listing, then the
  chat); Q16's here-words and "· looking at it" only with `looking_in`;
  dimmed with each unreachable's words.
- **Model, workspace**: a test per place of Q15 opening the card for the
  right key, and nothing for a key no longer drawn there; the owner with
  two connections (one avatar, "you"); a history entry made at the
  machine's socket ("studio · owner …", no buttons); "+N" lists exactly
  those past the drawn three and a name opens its card; asks: Escape then
  another card before the preview lands (dropped), a removal's answer
  (card closes, footer), a role answer for another session's card
  (ignored), a stale `Asking` when the controls go (back to `Shown`,
  confirming does nothing); reads: an older answer after a newer one is
  dropped, one read at a time shared by a dialog and a card, hearing
  started and stopped as they open and close, two machines heard at once,
  no read while unreachable; a background window's dialog getting its
  answer. The client crate alone makes an `Untrusting` (its key is
  private), so a unit test can't hold a card at `Asking`: the stale-stage
  and late-answer tests use `Previewing` and `Removing`, which follow the
  same rule, and S-145 asks and confirms a real preview.
- **App, keys**: with a card open nothing reaches the program, Escape
  closes it, an app key closes it and runs.
- **The existing Share dialog tests** pass with its access moved, changed
  only in how they reach it (a turn makes the entry; reads are numbered).
- **Scenario S-145** (`scenarios/app/person_card.rs`, on S-062's people,
  Kai an editor of `api`, Alice driving): Alice clicks Kai's avatar on her
  bar of `api/1`: name "kai", line starting "editor · here · watching",
  with the role choice; Kai clicks hers ("laptop"): line starting "studio ·
  owner · here · driving api/1", no buttons; she clicks "Watch only": Kai's
  app only watches `api`, as its listing now says (his bar, which offered
  "ask" while she drives, offers nothing), her card's line starts
  "viewer · here · watching"; "Remove kai from api…" asks with the
  daemon's preview, "Remove kai from api" removes him: her card closes, her
  footer says "kai was removed from api", his avatar leaves her bar and his
  pane says he was removed.
- **Smoke**: `presence` extended: an avatar's click draws the card (its
  shot), "+N" the list and a name its card, Escape closes it. Run once at
  the end on X11 with `share`, `history` and `handoff`, whose avatars'
  targets changed.

## Docs

`docs/client.md`: Presence (a click opens the card; "+N" the list; "there
is no menu" goes), a new "The person card" section, the Share dialog's
People with access pointing at it, `state`'s `person_card`;
`docs/engineering/scenarios.md`: S-145's notes and the `person_card` row
with its buttons and steps; `docs/engineering/app-testing.md`: the
`presence` check. `docs/product.md` already has *Avatar* and *Person card*
(the gate's commit).

## Files over a limit

Any file this touches that would pass 400 lines is split first, as its own
change, and said so in the report.

## Questions for the owner

Five, answered: T5q.5-1 to T5q.5-5 in the gate's "Open during build", each
as recommended (the owners' card follows the avatar clicked; it closes
with what it was drawn at; the dialog's two unreachable words; terminal
rows open cards and the chat's strip stays a button; keys as the pane
menu). None open.

## Review

Reviewed by the coordinator's independent reviewer, 2026-12-11. Found, and
changed here:

1. The owner's own avatar: places carry the drawn avatar's `you`; the
   machine's own key counts as an owner besides trusted devices (promises
   3, 4; tests for two connections and a socket's history entry).
2. The owners drawn as one person are always "owner"; only *here* comes
   from the listing.
3. The line for an owner's device and for the machine's own key written
   out, in `state`'s `line`, and S-145's words pinned.
4. Every card ask has an id; an answer acts only on the card holding it at
   that stage; the stage goes back to `Shown` when the controls go.
5. Reads are numbered; only the awaited one is taken.
6. One placement rule: drawn at where the scene draws its avatar now,
   closed when it isn't drawn (replacing a list of anchors).
7. Colour and initials from the place's own drawing function.
8. One function words both unreachable states; no read while unreachable;
   the store's entries made only in the turn.
9. A click with a card open only closes it.
10. Promise 4 matches the rules.
11. Tests for keys, asks, reads and the "+N" list closing.
12. The dialog's answers go to the window that asked, by the number of
    its ask (`Dialog { window, ask }`).
