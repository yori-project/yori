# Design T5.56: The input box

Gate: [M5r](../gates/M5r.md) · Status: **Reviewed** (2026-12-11)

Written before the task's first line of code, reviewed by someone who didn't
write it, and kept true as the task is built: a fix that needs a new
mechanism changes this file first (`docs/stage-gates.md`, step 4).
When the task is built, what users and other agents need moves into the
docs it describes, and this file stays as the record of why.

## Promises

1. ⌘I (Ctrl+Shift+I off the Mac; `terminal.input-box`) on the focused
   terminal pane opens its input box, and closes it again. Nothing is sent
   to the program by opening or closing it.
2. While the box is open on the focused pane, text typed, pasted or
   committed by an input method goes into the box, never the program, and
   is drawn in the same frame: no key the box takes waits for the network.
3. Shift+Enter starts a new line in the box. Enter, Backspace, Delete,
   Left, Right, Home, End and the line keys (⌘←, ⌘→, ⌘⌫) edit the box
   while it holds text; while it is empty they are the program's.
4. Enter with text in the box sends the program one input: the text as a
   paste in its modes (bracketed when it asks), then an Enter encoded in
   its modes. The box empties and stays open. A text of blanks sends the
   Enter alone.
5. Every other key (Escape, Tab, Up, Down, function keys), and any key
   with Ctrl, Super or an Alt the layout didn't use for its text, is the
   program's as before; the app's own keys still run.
6. The program never gets the Enter without its text: they are one
   input, delivered or refused whole.
7. A held key stays with whoever took its press: the box decides on the
   press, and its repeats and release follow. A repeat the box would send,
   or give to the program, is held back.
8. Enter while the pane may not take typing (someone else drives, or its
   terminal isn't running), or while a paste is still going out, sends
   nothing, keeps the text, and says why.
9. A send the daemon refuses, or that lost a race to take the pane, is
   written back into the box if nothing new is being written.
10. A paste goes into the box whole, whoever drives, or is left out and
    said when it doesn't fit (16 KiB).
11. A pane keeps its box's text while it lives: closed and opened again,
    the text is there. Nothing of the box reaches the daemon, other people
    or the disk until it is sent.

## State

- `model::input_box::InputBox`, one in each `Pane`
  (`Pane::input_box`): whether it is open; its text and caret, the chat
  composer's `Composer` (at most 16 KiB, control characters left out but
  for line breaks); and what it last sent, until a refusal puts it back.
  Written by the window's keys, pastes and input method; forgotten with
  the pane.
- `PasteTo::InputBox(pane)`: a clipboard read on its way to a box, chosen
  when ⌘V is pressed.

## Messages

None new. A send is the existing input to the terminal
(`Workspace::type_bytes`, so `Effect::Input`), the bytes a paste and an
Enter key make today, joined: at most 16 KiB of text, far under what the
daemon passes on whole. An older daemon sees nothing new.

## Transitions

Whose a key is: the pure `InputBox::key` (`model::input_box`), given the
key's name, its text, Shift, whether another modifier is held, whether
it's dead, and whether it's a press or a repeat of a press the box took;
`ui::input_box` only applies its answer.

| Happens | Box | Program gets |
|---|---|---|
| ⌘I, focused terminal pane | open ↔ closed, text kept | nothing |
| text key, paste, input method commit; box open | text at caret | nothing |
| dead key; box open | held back | nothing |
| Shift+Enter; box open | new line at caret | nothing |
| editing or line key; box open with text | edited | nothing |
| same keys, or Enter; box open and empty | unchanged | the key |
| Enter; text; pane takes typing; no paste going | emptied | paste + Enter, one input |
| Enter; text; someone else drives, terminal ended, or a paste going | unchanged; said | nothing |
| repeat of a press the box took, that would send or be the program's | unchanged | nothing |
| repeat of a press the program took | unchanged | the repeat |
| any other key, or one with Ctrl, Super or a spare Alt | unchanged | the key |
| the send refused, or keys went nowhere | written back if empty | — |
| pane closed | gone | — |

A key the box took never reaches the program, released either
(`App::app_keys`, as find's field does). Find's field, open on the same
pane, has the keys, a paste and the input method first.

## How it fails

- **The link is slow or lost.** Editing is local; only the send crosses
  the network, as one input.
- **The input is refused** (the daemon's queue for the terminal full) or
  **another took the pane first**: the program got nothing of it (one
  input, promise 6), and the text comes back (promise 9).
- **Another person drives.** The box's text is this person's alone; Enter
  is refused and said (promise 8), as a key is.
- **The program reads keys one at a time** (an agent's question, a full-
  screen program): with the box empty, Enter, the arrows and Escape pass
  through, so such a question is answered with the box open, though the
  box covers the bottom rows where a program draws its own input line.
- **The program doesn't ask for bracketed paste.** The text then goes as
  typed, each line break a carriage return: a multi-line text in a shell
  runs line by line, and a program that takes a fast run of keys as a
  paste may take the final Enter into it. The owner's demo checks an agent
  and a shell.
- **The program reports every key (a keyboard mode that does).** Shift
  pressed for a capital in the box is still the program's to see, as a
  modifier alone always is; harmless.
- Not covered: watchers seeing the text before it's sent, the program's
  own completion while writing, and showing what an input method composes
  (gate M5r, explicitly out; find's field doesn't show it either).

## Questions for the owner

None beyond the gate.

## Review

An independent reviewer (Opus 5.5) read the draft and the code it
relies on, 2026-12-11. What changed:

- HIGH: the Enter went as a separate input after the paste's last piece,
  so a refused paste piece could leave the Enter delivered alone,
  submitting the program's own line, with the box already empty. Now the
  text and the Enter are one input (promise 6), and a refusal writes the
  text back (promise 9).
- HIGH: the box decided each repeat afresh, so a held Backspace emptied
  the box and went on into the program's line, and a held Enter sent the
  prompt then Enters to the agent. Now a key stays with whoever took its
  press (promise 7).
- MEDIUM: modifiers (Alt+B, Ctrl+Left) were edits; now they are the
  program's (promise 5). The Mac's line keys edit the box while it holds
  text (promise 3). A paste has a way of its own into the box, whole,
  never refused for driving (promise 10). The input method is allowed
  while the box is open, whoever drives. Unbracketed programs, and a box
  covering the program's input line, are said in "How it fails".
- MEDIUM: whose a key is moved into one pure function in
  `model::input_box`, so the promises are proven by its tests.
- LOW: find's field first, the keyboard mode that reports every key, and
  a stopped terminal (said, not silent) are written down.
- Sound, as the reviewer checked: opening and closing send nothing;
  releases follow `app_keys`; the box guesses nothing and a send closes
  guesses; a send brings the view back to the live screen; the box is per
  pane; who may type follows D26; ⌘I and Ctrl+Shift+I clash with no other
  key.
