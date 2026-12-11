# Gate M5r: The input box

Status: **Locked** (2026-12-11), as a first version to try
Owner sign-off: the owner, 2026-12-11 ("get building a quick MVP of this
so we can test, and then we can flesh it out later")

See [../stage-gates.md](../stage-gates.md) for how gates work.

## Goal

On a far machine, writing a prompt to an agent, or a command to a shell,
feels like typing on this computer. Today every key goes to the program
and is drawn only when its echo comes back (or, with prediction, once a
key of its burst has echoed), and editing in the middle of a line waits
a round trip for every key. At the end of this stage a person opens the
**input box** on a terminal pane and writes there: typing, moving the
caret and deleting are drawn at once, by the app, and Enter sends the
whole text to the program in one go.

## In scope

- Roadmap task: T5.56, the input box: opened and closed by a key on the
  focused terminal pane, edited in the app, sent whole on Enter.

## Explicitly out

The owner asked for a first version to try, fleshed out after (2026-12-11):

- Opening the box by itself on an agent's terminal, and hiding it while
  the agent asks a question.
- Showing what is being written to the session's other people before it
  is sent.
- The agent's own pickers in the box (its slash commands, files named
  with @, pictures).
- The box at a shell's prompt as the shell's line editor: its
  completion, history and prompt marks.
- Moving between lines of the box with Up and Down, and the box's own
  history.

## Questions

### Q1. Where is the box, and how is it opened?

- **Proposal:** on any terminal pane, ⌘I (Ctrl+Shift+I on Linux and
  Windows; `terminal.input-box`) opens it on the focused pane and closes
  it again. It sits over the foot of the terminal, the pane's width less
  a margin, one to six lines tall as its text grows, as the chat's
  composer. It stays open after a send, so the next prompt is written
  there too.
- **Alternatives:** A) only on agents' terminals (needs the agent
  catalog's word on which terminal runs an agent; left for later, so
  the first version can be tried on a shell too). B) open by itself on an
  agent (out, above).
- **Owner's answer:** the proposal, 2026-12-11.
- **Proven by:** `model::input_box`'s tests; the owner's demo.

### Q2. What does the program get?

- **Proposal:** on Enter, the text as one paste, in the program's modes
  (bracketed when it asks), then Enter, as one input: the program sees a
  prompt pasted and sent. Nothing is sent while it is written. A text
  of blanks sends Enter alone.
- **Alternatives:** the text as typed keys, one by one (a program that
  takes a fast run of keys as a paste may then take the Enter as a new
  line).
- **Owner's answer:** the proposal, 2026-12-11.
- **Proven by:** `model::input_box`'s tests; the owner's demo with an
  agent and a shell.

### Q3. Which keys does the box take?

- **Proposal:** text, Shift+Enter (a new line), and the keys that edit
  while there is text: Enter (send), Backspace, Delete, Left, Right, Home
  and End. Every other key goes to the program as before, so Escape
  stops an agent, Ctrl+C interrupts, and with the box empty the arrows
  and Enter answer an agent's question. The app's keys still run, and a
  paste or an input method's text goes into the box.
- **Alternatives:** the box takes every key while open, as find's field
  does (an agent's question then needs the box closed first).
- **Owner's answer:** the proposal, 2026-12-11.
- **Proven by:** `model::input_box`'s tests.

### Q4. Who may use it?

- **Proposal:** whoever may type in the pane: its driver, or anyone when
  nobody drives (D26). The box is the person's own: others see what is
  sent, when it is sent. A pane someone else drives keeps the box's text,
  and Enter there sends nothing and says so, as a key does.
- **Owner's answer:** the proposal, 2026-12-11.
- **Proven by:** `model::input_box`'s tests.

### Q5. What happens to its text?

- **Proposal:** the pane keeps it while it lives: closing the box and
  opening it again brings it back. A send empties it.
- **Owner's answer:** the proposal, 2026-12-11.
- **Proven by:** `model::input_box`'s tests.

## Open during build

| # | Question | Options | Answer |
|---|---|---|---|

## Changes to locked answers

| Question | Old answer | New answer | Date | Why |
|---|---|---|---|---|

## Acceptance

- [x] T5.56's design reviewed (2026-12-11; its fixes built).
- [x] `model::input_box`'s tests fail first and then pass.
- [ ] `client.md`, `product.md`'s glossary and the roadmap say what was
      built.
- [ ] `just quick`, then `just check`, pass.
- [ ] The owner's demo: a prompt written and sent to an agent, and a
      command to a shell, over a slow link.
