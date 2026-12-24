# Gate M5u: Snippets

Status: **Locked** (2026-12-24)

Owner sign-off received 2026-12-24.

See [stage gates](../stage-gates.md).

## Goal

Keep a command under a name and run it again, in any terminal on any
machine, by picking that name in Jump anywhere, without typing or pasting
it again.

## In scope

- T5u.1 Snippets: kept in a file of this device's, made from a pane's
  selection or in Settings, edited and deleted there, and run from Jump
  anywhere.

## Explicitly out

- Buttons that run a snippet (in the sidebar or a pane bar).
- A key bound to a snippet.
- Snippets shared between a person's devices.
- Variables and placeholders in a command.
- A `yori snippet` command.
- Snippets for one machine only: the focused pane is always where one runs.

## Questions

### Q1. Is this a milestone of its own, and what does it leave out?

- **Proposal** A milestone of its own, with one task, leaving out what
  "Explicitly out" lists.
- **Alternative** Buttons and keys now. Both depend on how snippets are
  stored and run, which this settles first.
- **Owner's answer** Approved as proposed.
- **Proven by** nothing: scope

### Q2. Is "Snippet" the word, and how does it differ from a text key?

- **Proposal** Yes. A **text key** is a key that sends raw bytes as typed; a
  **snippet** is a named command, found by its name, pasted and submitted.
  Both glossary entries say so.
- **Owner's answer** Approved as proposed.
- **Proven by** the vocabulary in `docs/product.md`

### Q3. May Jump anywhere list snippets and run them?

- **Proposal** Yes, in a group of their own between "Sessions and tabs" and
  "Commands", found by name. The two rules that say what it searches name
  snippets.
- **Owner's answer** Approved as proposed.
- **Proven by** S-185

### Q4. What if text is already typed at the prompt?

- **Proposal** The snippet joins onto it and runs. The app can't tell what
  is on the line, and clearing it first would be wrong in other programs.
  The docs say so.
- **Alternative** Send Ctrl+U first. Wrong in a program that isn't a shell.
- **Owner's answer** Approved as proposed. Picking a snippet always inserts
  it and presses Enter.
- **Proven by** `docs/client.md`, Snippets

### Q5. What if the program in the pane isn't a shell?

- **Proposal** Send it all the same, with the card naming the program it
  goes to: sending a snippet to an agent is wanted.
- **Alternatives** Refuse, or ask every time.
- **Owner's answer** Approved as proposed.
- **Proven by** unit tests of the card's footer

### Q6. What if the pane's machine isn't answering?

- **Proposal** Refuse, saying so. Queued, the command would run later with
  nobody watching.
- **Owner's answer** Approved as proposed.
- **Proven by** S-188

### Q7. What about several lines where the program hasn't asked for bracketed paste?

- **Proposal** Refuse, saying why: each line would run as it arrives, and an
  earlier command could read a later one as its input.
- **Alternative** Send line by line.
- **Owner's answer** Approved as proposed.
- **Proven by** S-186

### Q8. How large may a command be, and which characters may it hold?

- **Proposal** What fits one 64 KiB piece of input together with the paste
  markers and Enter, so it is handed over whole or not at all. Line feeds
  and tabs are the only control characters. More is refused, never cut.
- **Owner's answer** Approved as proposed.
- **Proven by** unit tests, and the `snippet_bytes` smoke check

### Q9. What does running one promise?

- **Proposal** Jump anywhere closes once the command is handed over; a later
  refusal by the daemon shows on the pane, as for typed keys.
- **Owner's answer** Approved as proposed.
- **Proven by** S-185, S-187

### Q10. What is the file, and who makes the ids?

- **Proposal** `snippets.toml` in the config folder, a `[[snippet]]` table
  for each, with `id`, `name` and `command`. The app makes random ids, never
  from the name. An entry written by hand without one loads and runs, and
  gets one the first time the app edits it. Loading never writes. Fields
  this version doesn't know, and comments, survive an edit.
- **Alternative** A table named by its id. File order is lost and one id
  used twice breaks the whole file.
- **Owner's answer** Approved as proposed.
- **Proven by** S-189, S-190

### Q11. What if a snippet changes in the file while its form is open?

- **Proposal** Refuse the save, keep the draft and say why.
- **Owner's answer** Approved as proposed.
- **Proven by** S-191

### Q12. May two snippets have one name?

- **Proposal** Not in the app, letter case aside. Two written by hand both
  load, and the file's problems say so.
- **Owner's answer** Approved as proposed.
- **Proven by** unit tests

### Q13. Who can read the file, and is it safe for secrets?

- **Proposal** The app creates it readable by this user only (0600). Settings
  and the docs say commands are kept as plain text.
- **Owner's answer** Approved as proposed.
- **Proven by** unit tests

### Q14. What does "Create snippet" do with nothing selected, and in a file viewer?

- **Proposal** It is dimmed with nothing selected, never hidden, and is
  offered in a terminal's pane and a viewer's.
- **Owner's answer** Approved as proposed.
- **Proven by** S-102, S-185

### Q15. Is text a program copied by itself a selection?

- **Proposal** No. Only what this device selected is.
- **Owner's answer** Approved as proposed.
- **Proven by** S-102

### Q16. What happens to an unsaved draft?

- **Proposal** It is never dropped without asking: not by a second "Create
  snippet", another section, closing the tab or quitting. The question is
  asked in the window that shows Settings.
- **Owner's answer** Approved as proposed.
- **Proven by** S-193

### Q17. Where does the focus go after saving?

- **Proposal** Back to the pane a snippet was made from, so it can be run at
  once. One made in Settings stays there.
- **Owner's answer** Approved as proposed.
- **Proven by** S-185

### Q18. Do sessions and tabs stay above a snippet of exactly the name typed?

- **Proposal** Yes: picked by mistake they go somewhere, where a snippet
  runs something. Each group keeps room among the results, so many matching
  places never hide a snippet.
- **Owner's answer** Approved as proposed.
- **Proven by** S-194

### Q19. How much of the command does Jump anywhere show?

- **Proposal** One line fitted to the card, with "+2 lines" for the rest,
  and more of the selected one.
- **Owner's answer** Approved as proposed.
- **Proven by** unit tests, and a shot in the pull request

### Q20. In what order are they listed?

- **Proposal** The file's order in Settings. In Jump anywhere the last used
  first, then the file's order, as for its other rows.
- **Owner's answer** Approved as proposed.
- **Proven by** unit tests

### Q21. Is the keyboard's way around the form for this section only?

- **Proposal** Yes: Tab from Name to Command and Shift+Tab back, Tab typing a
  tab in Command, ⌘Enter saves and Escape cancels. The other sections stay
  as they are.
- **Owner's answer** Approved as proposed.
- **Proven by** S-185, and the `snippet_form` smoke check

## Acceptance

- [x] Independent design review before implementation
- [x] S-185 to S-194 and S-102 pass with JSON report
- [x] The `snippet_bytes`, `snippet_form` and `snippet_form_paste` smoke
  checks pass
- [x] Snippet docs updated
- [ ] Owner demo: a command selected in a pane, saved and run again from
  Jump anywhere

## Open during build

| # | Question | Options and recommendation | Built meanwhile | Raised by / date | Owner's answer |
|---|---|---|---|---|---|
| 1 | What about one line with a tab in it, where the program hasn't asked for bracketed paste? | Refuse it as several lines are (Q7), since a shell would complete at the tab and run something else, or send it. Refusing is recommended. | Refused, saying why | App / 2026-12-24 | Approved as proposed (2026-12-24) |
| 2 | A machine can stop answering just after the check that it answers. The input then waits in the connection, as typed keys do, and runs if that connection comes back. May it? | Accept it for the moment before the app can know (recommended: nothing tells the app sooner, and taking an input back would need the client crate), or ask for a way to withdraw an input | Accepted; refused as soon as the app knows | Design review / 2026-12-24 | Approved as proposed (2026-12-24) |
| 3 | On macOS the menu's Quit (⌘Q) ends the app without telling it, so a changed draft goes unasked, against Q16. Everything else that quits asks. | Take over that menu item so ⌘Q goes through the same quit check (recommended), or accept the gap | Redirected the Quit menu item to `UserEvent::QuitAsked` | Design review / 2026-12-24 | Approved: fix before release (2026-12-24) |

## Changes to locked answers

| Q | Was | Now | Date | Why |
|---|---|---|---|---|
