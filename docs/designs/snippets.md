# Design T5u.1: Snippets

Gate: [M5u](../gates/M5u.md) · Status: **Built** (2026-12-24)

A snippet is a command kept under a name on this device, and run in the
focused terminal by picking that name in Jump anywhere. The app does all of
it: no daemon, protocol or client change. The daemon still decides who may
type; every check here only spares the person a refusal they can be told of
at once (D27).

## Promises

1. Running a snippet hands its whole command and one Enter to the focused
   terminal as **one** input, or sends nothing and says why. Never part of
   it, and never once the app knows the terminal's machine isn't answering.
2. What is run is the command the picked row and its preview were drawn
   from: change it on disk while Jump anywhere is open, and the row is no
   longer picked.
3. A command of several lines, or with a tab, runs only where the program
   takes a paste as one unit (bracketed paste).
4. Nothing is written but by Save and a confirmed Delete, and "Saved" is
   said only once the file is on disk.
5. A write changes one entry. Everything else in the file, comments and
   fields this version doesn't know included, stays byte for byte.
6. A write never lands over a change to the same entry that the person
   hasn't seen, nor over a file that can't be read.
7. One bad entry costs only itself; a broken file costs nothing that was
   already loaded.
8. A draft is never dropped without asking.
9. No key, paste or input method's text meant for the form reaches a
   program.

## State

| What | Where | Written by | Bound, and when it goes |
|---|---|---|---|
| The snippets | `snippets.toml` in the config folder | the config thread | the file, 1 MiB as every config file |
| The snippets as last read | memory, the config thread and `Workspace::snippets` | each read of the folder | as the file; kept while the file is broken |
| The draft: name, command, which field has the keys, what it started from, the pane it came from | memory, `Workspace::snippets`, one for the app | the form | a name of 200 characters, a command of 65,523 bytes; goes when saved, or discarded on a yes |
| The write under way | memory | Save, Delete | one at a time |
| What waits for the write, or for the answer about a draft: leaving, another form, a quit | memory | leaving, while a draft or a write is there | one; done once the write lands or the answer is yes, dropped on a failure or a no |
| What the last write did | memory | the config thread's answer | until the next write or another section |
| The row the keys are on | memory | the arrows | while the section is shown |

### The file

```toml
[[snippet]]
id = "4f2c91d077aba91e"
name = "Start the web server"
command = "npm run dev"
```

- `id`: 16 hex digits from the system's random source, never from the name.
  Any id of 1 to 64 letters, digits, `-` and `_` is taken as it is.
- An entry **without an id**, with one that can't be used, or with one an
  entry before it has, loads and runs. The last two are reported. Until the
  app edits it, and gives it an id, it is known by what it says: `~` and a
  hash of its name and command. So it can never be mistaken for another
  entry after the file changes: changed, it is a different one.
- `name`: control and text direction characters are left out of what is
  shown. Empty, or over 200 characters (all that Jump anywhere searches),
  is a problem.
- `command`: CRLF and CR become LF, and line breaks at the end are left
  out; spaces at the end stay. Empty, over 65,523 bytes (64 KiB less the
  paste markers and Enter), or holding a control character other than LF
  and tab, is a problem.
- A problem names the line, from the parser's own positions, and leaves out
  that entry only.
- A file that isn't TOML, whose `snippet` isn't `[[snippet]]` tables, or
  that can't be read, is one problem. The last snippets stay: none, at
  launch.
- A missing file is no snippets and no problem. One that is a link to
  nothing is unreadable, not missing.
- Created 0600 on Unix. One already there keeps its permissions.

## Messages

Nothing between processes changes. Within the app:

- `Request::Snippets(Change)` to the config thread: `Add`, `Edit` and
  `Delete`. The last two carry the entry as it was when the form opened or
  the question was asked.
- `Notice::Loaded` gains the snippets. `Notice::SnippetsChanged(result)` is a
  write's answer, always after the `Loaded` that shows it.
- `snippet.run <id>` and `snippet.create` are commands, so `do` runs them
  too. `snippet.run` needs its id, so no plain key is bound to it and Jump
  anywhere lists snippets rather than the command.

## Transitions

### Running (`snippet.run <id>`, or a pick in Jump anywhere)

One function, for both. The first that holds refuses, with nothing sent:

| Check | Says |
|---|---|
| A clipboard is being read, or a paste sent | a paste is still being sent |
| No snippet has that id | there's no snippet `…` |
| The focused pane isn't a terminal | there's no terminal to run it in |
| Its status takes no keys | the status's own words, or "its terminal is still starting" |
| Its machine isn't answering, or is offline | the pane's own note |
| Nobody drives and this person is a Viewer | viewers can't drive |
| Someone else drives | what typed keys say there |
| Several lines, or a tab, and no bracketed paste | why, and which |

Then the text is encoded for the screen as a paste is, Enter (`\r`) is put
after it, and it goes as one `Effect::Input`. The view goes back to the live
screen and nothing is predicted. With nobody driving, the input takes the
terminal, as a first key does (D26). Jump anywhere closes and remembers the
snippet as used. On a refusal it stays open with the reason in its footer.

Enter is `\r` as a text key sends it, not through the key encoder: shells
and agents take it so. A program that asks for every key by its code gets
the byte.

Accepted by the gate and said in the docs: text already on the line joins
the command (Q4), and a program that isn't a shell gets it (Q5). Where the
catalog, or the daemon's name for it, says what runs there and it isn't a
shell, the footer reads "run in Vim" rather than "run".

### In Jump anywhere

- Results are ordered Places, Snippets, Commands. Of the 50 kept, each group
  is first given up to 10 of its own; what is left goes to the groups in
  order.
- The selected snippet's command is shown under the results: up to three
  lines, each fitted, and "+2 lines" for what isn't shown. It is outside the
  rows, so nothing moves as the selection does.
- A snippet's row shows its name and one fitted line of its command, with
  "+2 lines" where there are more.
- When the snippet selected goes from the list, or says something else than
  it did, nothing is selected until the person moves or types. Enter then
  does nothing: it must never run what slid under it.
- Enter runs a snippet on a press, never on a held key's repeat, so a
  refused one doesn't run by itself once the refusal clears.

### The draft

| From | Event | To |
|---|---|---|
| none | New snippet | empty draft, Name focused |
| none | Edit on a row | draft of that entry, Name focused |
| none | `snippet.create` | the focused pane's selection as Command, Name focused, that pane remembered |
| clean draft | any of the above, Cancel, Escape, leaving | as if there were none |
| changed draft | any of the above, Cancel, Escape, leaving | asked "Discard …?" in the window that shows Settings; yes goes on with it, no keeps the draft |
| draft | Save, ⌘Enter | checked; refused in the form, or **written**, the form taking no edits meanwhile |
| writing | any key or press | ignored; the focus stays in Settings when the write lands |
| writing | anything that would leave, or open another form | held until the write is answered: done if it was written, dropped if it failed |
| writing | written | none; "Saved"; the focus goes to the remembered pane if it is still open, Settings still has the focus and nothing was pressed since Save |
| writing | failed | the same draft, saying why, Settings brought forward |

- **Leaving** is another section by any way there, closing the settings tab
  or its window, and quitting (closing the last window, "Reopen Yori" and
  the automation's `quit` too). A reopen that is declined is forgotten.
- A draft with a selection in it counts as changed from the start.
- `snippet.create` reads the selection before Settings takes the focus. With
  none it is refused, and its row is dimmed; text a program copied by itself
  isn't one. A selection that isn't a command that could be kept (too long)
  is refused with the reason, before anything opens.
- A quit while a delete is being written waits for it in the same way.
- The question goes in the window that shows Settings. If that window is
  already asking something, what would ask is refused ("answer the question
  in the window with Settings first") and that window comes forward.
- Closing a window that shows a changed draft asks about the draft first,
  then about its terminals.
- The question's Enter answers only a press, never a held key's repeat, so
  the Enter that picked "Create snippet" can't also discard a draft. The
  same Enter's repeats don't type in the form: it takes a repeat only of a
  key pressed in the field that has the keys.

### Saving and deleting

The config thread, for each change:

1. Reads the file again. Unreadable or not TOML: refused.
2. Finds the entry the change starts from. Gone, or saying something else:
   refused as changed on disk. Two that can't be told apart (the same name
   and command, no id): refused, to be changed by hand. For `Add`, and an `Edit` that renames, the
   name must be free, letter case aside.
3. Splices the file's own text at the parser's positions: only the values
   that changed. An entry with no usable id gets one. A deleted entry takes
   the comment lines directly above it with it; those a blank line apart
   stay. Everything else, CRLF line ends too, is never written out again.
4. Parses the result again. Unless it holds exactly the snippets meant, it
   is refused, saying to edit the file by hand. So is one over 1 MiB, which
   the next read would refuse.
5. **Writes** to a new file beside it, synced, renamed over it.
6. Reads the folder again, tells the window, then says how the write went.

Delete asks first, naming the snippet. Its row stays until step 6.

### The form's keys

Name: one line. Enter and Tab go to Command. Command: Enter is a new line,
Tab a tab, Shift+Tab goes to Name. In both: ⌘Enter (Ctrl+Enter off the Mac)
saves, Escape cancels, and the file editor's keys move, select, undo and
delete. With no form open: ↑ and ↓ move over "New snippet" and the rows,
Enter opens one, Delete asks to delete it.

An app key runs as anywhere, with the draft kept.

A paste goes to the draft and field it was asked in, whole into Command and
its first line into Name; if that draft has gone, nowhere. Save is refused
while a clipboard is being read, and while an input method is composing.

## How it fails

- **Killed at a write**: before the rename the old file is whole, after it
  the new one. A draft is lost with the process; nothing on disk says it was
  saved.
- **The disk fails a write**: the file is as it was, the row or draft stays
  and says why; saving again tries afresh.
- **Two changes at once**: an editor, or a second app with the same config
  folder, writing between step 1 and step 5 is overwritten, as with
  `settings.toml`. The window is one parse long; a file lock wouldn't bind
  an editor.
- **The file changes under an open form**: Settings and the card follow; the
  draft stays, and Save is refused (step 2).
- **The terminal ends, or its driver changes, after the hand-over**: the
  daemon refuses the input, and the pane says so as for typed keys. Nothing
  sends it again.
- **The machine stops answering in the moment after the check**: the input
  waits in the connection as typed keys do, and goes if the same connection
  comes back. The app doesn't know yet that it isn't answering, and an input
  can't be taken back (gate, "Open during build" 2).
- **A hostile file** (someone else's `snippets.toml` copied in): text only.
  Nothing runs without a pick, the preview shows what would run, and
  direction characters can't disguise a name. In a command they are shown
  as visible marks in the preview.
- **A hostile daemon** gets the text the person chose to run there, as with
  anything typed.
- **An older app** has no such file and ignores it. A newer one's fields
  survive this one's edits.
- **The daemon hands over**: the pane is reconnecting; refused.

Not covered: an OS session end or a kill of the app doesn't ask about a draft.
On macOS, the Quit menu item (⌘Q) is redirected to `UserEvent::QuitAsked` so
it goes through the same check as closing the last window.
Commands are plain text in the file and in the automation socket's `state`,
both readable by this user only; the section says not to keep secrets there.

## Questions for the owner

Resolved in the gate's "Open during build" (2026-12-24): a tab without
bracketed paste is refused (1), the moment after the machine check is
accepted (2), and ⌘Q on macOS redirects the Quit menu item through the same
quit check (3).

## Review

Round 1 (2026-12-24), by a separate agent that had not seen the design being
written: not ready to build. What it found, and what was done:

1. "Never later" was contradicted by an input waiting in the connection. The
   promise is narrowed to what the app can know; the rest is asked.
2. ⌘Q on macOS never asks about a draft. Redirected the Quit menu item to
   `UserEvent::QuitAsked` (`ui/platform/quit.rs`) so it goes through
   `quit_if_asked`.
3. Leaving, quitting or typing during a write was undefined, and a quit could
   lose a queued write. Held until the answer; the focus return is dropped
   by a key.
4. A second question could replace the one a window was asking, and closing a
   window closed Settings unasked. Refused, and the draft asked about first.
5. A save could make the file too big to read again. Refused.
6. A snippet could change under the selection. It is then not selected.
7. Writing the parsed document out again changes CRLF files. The text is
   spliced instead.
8. Paste and composition were missing. Added.
9. The row's own line of the command had been left out. Restored.
10. The macOS watch list, entries that can't be told apart and a held Enter:
    each taken up. Dropping the selection is limited to snippets.

No second round was held: what changed follows the reviewer's own fixes.
