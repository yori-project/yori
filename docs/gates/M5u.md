# Gate M5u: Snippets

Status: **Locked** (2026-12-24; amended 2026-12-25 for T5u.2)

Owner sign-off received 2026-12-24 (T5u.1) and 2026-12-25 (T5u.2).

See [stage gates](../stage-gates.md).

## Goal

Keep a command under a name and run it again, in any terminal on any
machine, by picking that name in Jump anywhere, without typing or pasting
it again.

## In scope

- T5u.1 Snippets: kept in a file of this device's, made from a pane's
  selection or in Settings, edited and deleted there, and run from Jump
  anywhere.
- T5u.2 Snippet execution targets: optional machine pin (owned machines),
  optional target (`Focused pane`, `Shell`, or a catalog agent), and optional
  "Always open a new tab" switch, with honest Jump anywhere previews and
  verified CLI prompt starts for catalog agents.

## Explicitly out

- Buttons that run a snippet (in the sidebar or a pane bar).
- A key bound to a snippet.
- Snippets shared between a person's devices.
- Variables and placeholders in a command.
- A `yori snippet` command.
- Per-snippet working directory pins.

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

### Q22. What target choices does a snippet offer?

- **Proposal** Three choices: **Focused pane** (default, exact V1 behaviour),
  **Shell** (a shell pane; opens a new Shell tab if focused on a non-shell
  or another machine), or a catalog **\<Agent\>** (matches that live agent,
  or opens a new tab running it). **Always open a new tab** is shown for
  **Shell** and **\<Agent\>** only.
- **Alternative** Two choices (`Shell` and `<Agent>`), which would change
  what untargeted V1 snippets do when an agent pane is focused.
- **Owner's answer** Approved as proposed (2026-12-25).
- **Proven by** S-201, S-202, S-203

### Q23. How is a prompt delivered to a newly started agent tab, and what if a targeted agent is blocked?

- **Proposal** Verified catalog CLI `prompt` form only (passed as one
  argument through the login shell's `exec`, with a verified subcommand guard
  where needed; never added to `resume`). No `OSC 7501` ready-wait queue.
  Agents without a verified `prompt` form still work when focused, and refuse
  when a new tab is needed. When a snippet explicitly targets an agent whose
  focused pane is in `Blocked` state (permission, question or auth), refuse
  rather than pasting into the prompt.
- **Alternative** `OSC 7501` ready-wait queue, which violates Q6 and risks
  confirming a permission prompt.
- **Owner's answer** Approved as proposed (2026-12-25).
- **Proven by** S-204, unit tests of `prompt_argv`

### Q24. What happens to a new Shell tab once its command finishes (or after Ctrl+C)?

- **Proposal** Run through the machine's interactive login shell so the
  person's rc setup and aliases apply, handle leading `-` safely, and drop
  into a usable interactive login shell after the command ends or after
  Ctrl+C.
- **Alternative** `[shell, -l, -c, command]`, which skips `.zshrc`/`.bashrc`
  and leaves a dead exited pane.
- **Owner's answer** Approved as proposed (2026-12-25).
- **Proven by** S-202

### Q25. Should kept chat recovery across reboot still work for agent snippets?

- **Proposal** Yes: update `yori-daemon`'s kept-chat allowlist (`agents.toml`
  and `kept_chat/agent.rs`) so guarded interactive prompt starts are
  recognised and resume without replaying the prompt. Ship in the joint
  release.
- **Alternative** Accept losing chat recovery for agent snippets.
- **Owner's answer** Approved as proposed (2026-12-25).
- **Proven by** `yori-daemon` `kept_chat` unit tests

### Q26. Where does a cross-machine new tab open, and what does "Create snippet" default to?

- **Proposal** When the focused pane is on another machine (or no terminal is
  focused), open a new session on the target machine in its home folder; when
  already on the target machine, open a new tab in the focused session after
  the active tab (inheriting its folder). Right-click **Create snippet**
  starts unpinned (focused pane / current machine).
- **Alternative** Open in the last-used session on the target machine, or
  pre-fill the source pane's machine.
- **Owner's answer** Approved as proposed (2026-12-25).
- **Proven by** S-201, S-203

## Acceptance

- [x] Independent design review before implementation (T5u.1)
- [x] S-185 to S-194 and S-102 pass with JSON report
- [x] The `snippet_bytes`, `snippet_form` and `snippet_form_paste` smoke
  checks pass
- [x] Snippet docs updated (T5u.1)
- [x] Owner demo (T5u.1): a command selected in a pane, saved and run again
  from Jump anywhere (verified in v0.1.32)
- [x] Independent design review before implementation (T5u.2, 2026-12-25)
- [x] S-201 to S-206 pass with JSON report (plus S-185 to S-194, S-102, S-197)
- [ ] `yori-daemon` kept-chat prompt-start recovery tests pass
- [x] Snippet docs and language packs updated for T5u.2
- [ ] Owner demo (T5u.2): machine-pinned Shell snippet and Agent snippet run
  from another machine and in-place

## Open during build

| # | Question | Options and recommendation | Built meanwhile | Raised by / date | Owner's answer |
|---|---|---|---|---|---|
| 1 | What about one line with a tab in it, where the program hasn't asked for bracketed paste? | Refuse it as several lines are (Q7), since a shell would complete at the tab and run something else, or send it. Refusing is recommended. | Refused, saying why | App / 2026-12-24 | Approved as proposed (2026-12-24) |
| 2 | A machine can stop answering just after the check that it answers. The input then waits in the connection, as typed keys do, and runs if that connection comes back. May it? | Accept it for the moment before the app can know (recommended: nothing tells the app sooner, and taking an input back would need the client crate), or ask for a way to withdraw an input | Accepted; refused as soon as the app knows | Design review / 2026-12-24 | Approved as proposed (2026-12-24) |
| 3 | On macOS the menu's Quit (⌘Q) ends the app without telling it, so a changed draft goes unasked, against Q16. Everything else that quits asks. | Take over that menu item so ⌘Q goes through the same quit check (recommended), or accept the gap | Redirected the Quit menu item to `UserEvent::QuitAsked` | Design review / 2026-12-24 | Approved: fix before release (2026-12-24) |
| 4 | In a new Shell tab (Q24), Ctrl+C stops the program that is running, and what follows it in the snippet still runs: of `sleep 60; echo next`, the `echo`. Typed at a prompt, the whole line would stop. Which should it be? | Stop the whole snippet, as at a prompt (recommended: someone who presses Ctrl+C means all of it), or keep going. Having the trap start the shell that stays does it in zsh and dash, but bash still ran the rest when tried, so it needs a form that works there too | It keeps going, as the reviewed design's form does; `docs/client.md` says so | App / 2026-12-25 | |

## Changes to locked answers

| Q | Was | Now | Date | Why |
|---|---|---|---|---|
| Q1 | One task (T5u.1); snippets for one machine only out of scope | Adds T5u.2: optional machine pin, target (`Focused pane`, `Shell`, or `<Agent>`), and `new_tab` | 2026-12-25 | Owner tested v0.1.32 and wanted machine-scoped commands (e.g. Mac runner) and agent prompt snippets |
| Q5 | Always send to whatever program runs in the focused pane | Unchanged for default (`Focused pane`) snippets; explicit `Shell` and `<Agent>` targets route around a non-matching program into a new tab, and refuse a `Blocked` targeted agent | 2026-12-25 | Keeps shell commands out of agents and lets agent snippets launch their agent (Q22, Q23) |
| Q9 | Jump anywhere closes once the command is handed over | For in-place runs unchanged; for new-tab runs Jump anywhere closes once the new terminal start is requested, and any daemon refusal shows on the new pane | 2026-12-25 | Matches ⌘N / ⌘T / new-tab menu behaviour |
| Q21 | Tab goes from Name to Command and Shift+Tab back | Tab walks `Name → Machine → Target → New tab (when shown) → Command` and Shift+Tab back; Tab inside Command still inserts a tab | 2026-12-25 | Makes the new form controls reachable by keyboard without breaking literal tabs in Command |
