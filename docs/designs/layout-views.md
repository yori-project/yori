# Design T5x.2d: One terminal in several places

Gate: [M5x](../gates/M5x.md) · Status: **Being built** (corrected against the
code 2026-12-29; what is built is at the end)

Part of [layout-files.md](layout-files.md), and the last to be built: the
`terminal` block, more than one `panes`, a stack's names, and the shipped
layouts that need them. Paths are in `crates/app/src` unless they say otherwise.

## Promises

1. **A terminal is attached once** for each machine connection, however many
   places show it.
2. **It has one size** (Q18): that of the place with the keyboard, or the last
   to have had it. The others crop, or have room to spare.
3. **Looking at an agent never changes the tabs**, here or for anyone else.
4. **Closing a place that only looks never ends a program.**
5. **Switching layouts ends nothing, attaches nothing again and loses no
   scrollback.**

## Why a second attachment can't work

An earlier draft gave each `terminal` a pane with its own attachment. The daemon
refuses it: "already attached on this connection" (`crates/daemon/src/attach.rs`
in the daemon's repository, with a test in `tests/sharing.rs`), and the app has
one client for each machine (`Clients`, `bridge/run.rs`). Size, looking and
driving are also kept by connection there.

*Options.* A) A second connection for each place (more channels and another
reader of everything; and the daemon would see the person twice). B) Show only
the tab's pane (the agent must then be in a tab of this window, so looking adds
tabs, and can change a shared session's). C) **One attachment and one screen for
each terminal, owned by the app, with any number of views.** **Recommended: C.**

**It was already needed.** A shared session's structure can have one terminal in
two panes. Each pane had its own screen and attached for itself, so the second
got that refusal and said it couldn't attach.

## State

A place that shows a terminal is a **pane**, named by a `PaneId`, whether it is
in a tab or in a `terminal` block: what is on screen, what has the keyboard,
hits, keys and menus all go by that already.

| What | Holds | Kept |
|---|---|---|
| `Pane` (`model/pane.rs`) | The terminal: attachment, screen, frame, status, presence, size, title, bells, predictions, replies, find, selection, scroll | While a pane shows it |
| `Panes` (`model/panes.rs`) | Every `Pane` once, which one each `PaneId` shows, and in which pane each was used last | |
| `SeenPane` | A `Pane` as one place has it: which place, and its cells there | While it is drawn |
| `BlockPanes` of a window | The pane of the agent picked, and of each `terminal` that was given one | With the window, on this device |

- **A terminal's own name** is the pane it was first shown in (`Pane::id`); ids
  are never used again. Its attachment, the effects and the bridge go by it, and
  it stays when that pane goes and another shows it still. Effects name whatever
  pane something was done in, and are given their terminal's name in one place,
  as they are taken (`effects_by_terminal`). When a session pane changes
  terminals, it gets a fresh app pane id. A start reply shares any screen
  already opened for that terminal on that machine.
- **Scroll, selection and find are the terminal's**, so the same in each place.
  Q18 says the others show the same screen. A scroll for each would need a
  second screen fed the same bytes, for little.
- **`terminal_windows`** goes by the panes in tabs, as before. A `terminal`
  block gives no terminal a window.

## Transitions

**Attach** when the first place that shows it is one a person could see.
**Detach** when the last pane that shows it goes. A pane in a tab counts, shown
or not. So does what a window's `terminal` blocks were given, whether its layout
now has them or not: that is how a layout is switched and switched back with
nothing attached again. It goes with its window, with "Show nothing here", and
when another is picked in its place. The bridge orders successive attachments
by machine and terminal. A new pick can take over a pending attachment before
it has sent any events. Closing a view during a paste ends the paste before
releasing the terminal's held replies.

**The size** is that of the pane used last, the one with the keyboard in the
window used last; else of the first with a place. It is settled as the turn's
effects are taken, and sent once. The connection is the same, so there is no
lead to pass between places. Other devices and people are the daemon's to weigh,
as now (D26).

**Looking** is said once for the terminal: some place that shows it is looked at.

**Drawing.** The frame is brought up to date once, shaping the rows visible in
any of its places. Each place crops it by its
own cells, with the cursor where it falls. A click is turned into a cell by the
place it was in.

**Ending.** ⌘W in a tab's pane goes by the panes in tabs only
(`workspace/tabs/closing.rs`). A block showing that terminal then has its last
screen and says how it ended. With the keyboard in a `terminal` block, ⌘W,
splits, zoom and what moves a pane are refused, and it says why: what they would
act on isn't what the person is looking at. "Show nothing here" empties the
block.

**The keyboard** is in a `terminal` block from a click there, or a pick, until a
tab or a pane is chosen (`Layout::aside_in`). In a layout with no `panes`, it is
in the first `terminal` that shows something. It never goes elsewhere because
what it is in went out of sight. Keys then go nowhere, even if narrowing
hides every `panes` block. A request to drive gets one card per terminal
across all visible copies in the window.

**New tabs and agents** use the chosen terminal's machine, session and folder.
A tab opens after the chosen tab. From a terminal block it goes at the end
of that session. If the destination changes while the menu is open, the
action is refused.

## `terminal`

- **`picked`** shows the agent last picked in the window. A layout has one: the
  reader passes another by, with a notice, as it does another `chat`.
  **`chosen`** is one the person chose for that block. Neither is in the file: an
  id means nothing on another machine, and would tell others about this one.
- **Where a pick opens** is one function, `opens_in(terminal)`. A layout with
  both `panes` and a `picked` one: an agent opens in the `terminal`, and the
  panes stay as they are; a terminal that is no agent opens in the panes. With
  one of the two, everything opens there. With neither, the card.
  "Open in the panes", in the agent row's menu and in Jump anywhere, opens it
  there on purpose. If the terminal is in no tab, that adds one, as a click does
  today. A hidden block or one inside a hidden container keeps its choice
  but cannot receive a pick. A fold or stack can open to show the pick.
- **Choosing one.** An empty block opens a menu under its button. A chosen
  block lists running terminals including agents, then Jump anywhere with
  terminals alone. The command `block.choose-terminal` opens that search for
  the block with the keyboard or the first. A picked block lists running
  agents or says there are none. A pick uses the same view as the agents
  list. `block.show-nothing` empties the block.
- **At most 64 terminals** are attached for `terminal` blocks alone, in the whole
  app. A machine's connection has 256 channels (`MAX_CHANNELS`), shared with
  chats, transfers and commands, and a file could ask for a thousand. Over that a
  block says "Too many terminals are shown". One attached for a tab costs nothing
  more, and `attach_refused` still counts all. When the last tab goes,
  any excess blocks keep their screens and wait for room again.

## More than one `panes`

Each group owns its selection. A missing selection means an empty card,
even when another group has a tab. The window selection alone still drives
a layout with one group.

- **The `panes` used last** is where a new tab, a picked tab and a tab's keys go.
- **The strip** highlights that one's tab. A tab another `panes` shows has the
  lighter mark that tabs have under the pointer. Pressing it moves the
  keyboard to a visible copy, or opens it in a usable group when every
  copy is hidden.
- **At first**, only the first group inherits the selected tab. Saved groups
  keep their choices. Closing a tab clears each group showing it. A click
  on an empty card puts the focus ring there and leaves terminal focus.
  New tabs go to that group alone.
- **An empty card** offers the new tab menu under its button when connected,
  except at the remote welcome. In several groups it lists open window tabs
  first and marks those shown elsewhere. Choosing one explicitly shows it
  here too. The strip menu stays as it was. Menus are transient and use
  stable identities so a closed tab or ended terminal cannot redirect a pick.
- **A tab nothing shows** is sized by the `panes` it was last in. One tab in two
  is sized as any terminal in two places.
- **Zoom** is the block's. **Next pane** goes on into the next block.
- **Saved** with the window by node. `selected` stays the last used one's, for
  older versions. Each group restores its own tab until the person chooses
  another, even if the saved session comes online later. A stack remembers
  its child with the file's default. Changing the default or removing the
  child clears that turn.

## How it fails

- **The attachment drops** (network, a restart): once for the terminal, and every
  place says so.
- **A place is closed while the attach is on its way:** if it was the last, the
  app detaches when it is answered.
- **The terminal is taken from this person:** all its places say what one does.
- **The terminal has gone from its machine** when the app starts: the block says
  it ended while Yori was closed.
- **A crash:** what blocks show is saved with the window, and which panes there
  are is worked out again from tabs and layouts.

## The shipped layouts

| Layout | | Waits |
|---|---|---|
| **Yori** | With T5x.2c | |
| **Focus** | `panes` alone | A shorter pane bar, T5x.4 |
| **Agents** | `agents` listing all, 320 wide with a drag edge, and a `terminal` showing the pick | Its pieces, T5x.4 |
| **Scene** | Ships with T5x.3 | It is an image, a font and see-through terminals; without them it is Yori under another name |

## The order of the work

1. One attachment and any number of panes on it. **Built.** Nothing looks
   different, but that one terminal in two panes of a tab now shows in both.
2. `terminal`, with the agents list. **Built.** Window state keeps the machine, session and terminal for each pick or choice. A choice also names its layout and node.
3. Focus and Agents ship. **Built.** Both use the same reader as a layout from the config folder.
4. More than one `panes`. **Built.** Each node has its own selection, stored by layout and node with the window.
5. A stack's names. **Built.** The row and Jump anywhere use the same names. Repeated blocks use their node ids.

## Tests

- **One attach:** a structure with a terminal in two panes: both draw, one
  attachment is asked for. Close one, then the other
  (`workspace/tabs/shown_twice_tests.rs`, `model/panes/tests.rs`).
- **S-249:** one agent in `panes` and in `terminal`, against the harness's
  daemon, the keyboard moved between them, one much smaller: the size follows
  once each time, and the other crops.
- **S-242**, whole, with the Agents layout: picked agents show, no tab is added
  here or in a shared session, and the terminal is typed into.
- **Each of Focus and Agents** narrowed step by step and widened (Q12), and S-246
  again with both. S-246 reads a marker back from scrollback. The model
  tests count attachment requests through those switches.
- **The limit:** 65 `terminal` blocks on 65 terminals, including losing the
  last tab for one of them and making room again.
- **An ending** with a block looking on: the block keeps the last screen, and
  ⌘W there is refused.
- **Several groups and stacks.** The `panes_in_a_stack` smoke check clicks the
  empty second group, opens a new tab there, hides and reveals it, then picks the
  other tab in the strip. The model tests also cover closing, zoom, sizing,
  restoring by node, opening chat and turning a stack without its row.
