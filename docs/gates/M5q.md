# Gate M5q: Sharing, changes and pins

Status: **Locked** (2026-12-11)
Owner sign-off: the owner, 2026-12-11 (locked)

See [../stage-gates.md](../stage-gates.md) for how gates work.

## Goal

An owner who closes a pane someone else watches is asked first, naming who, and ending it is
checked by the daemon, so nobody's terminal ends on a stale picture; the watchers are told who
ended it. A click on any avatar opens that person's card, where an owner changes their role or
removes them. A member has the chat button from the moment they join, and the chat opens
without anyone opening it. The changes view stages or unstages everything listed at once, and
discards a file's or a hunk's changes after asking. A pin's click shows its folder's files
under it, and pins are found in Jump anywhere. The daemon's part (the checked end, who ended or
removed a terminal, the client crate's git writes, the "not there" reason) is gate M5q in the
daemon's repository; this part builds on its published crates.

## In scope

- Roadmap tasks: T5q.4, closing a watched pane asks; T5q.5, the person card; T5q.6, the chat
  from the first join; T5q.7, Stage all, Unstage all and Discard; T5q.8, a pin's click shows its
  files, pins in Jump anywhere, and "missing" from the daemon's reason.

## Explicitly out

- `yori code`: dropped by the owner on 2026-12-11.
- An undo for discards (Q34), and Discard all (Q40).
- Closing a window or tab of a shared session closing those panes for every member (the
  structure is shared): not asked here.

## Questions

### Q1. What happens when the session's owner closes a pane someone else is watching?

Today ⌘W ends and removes a terminal without asking when the app sees nobody else on it, and
keeps it running, pane gone for everyone in a shared session, when it does.

- **Owner's answer:** ask "kai is watching: end it for everyone?" and on confirm end it for all.
  Closing or quitting the app window still never ends anything (Q10 reads this).
- **Proven by:** S-142.

### Q2. Who counts as "on it": other people only, or your own other devices and `yori attach` windows too?

- **Proposal:** both. Other people get Q3's words; your own other connections are named by the
  device the daemon names: "your laptop is watching: end it there too?". Today ⌘W on the
  desktop ends a solo session's terminal shown on the laptop without a word.
- **Alternatives:** A) Other people only: your other device's view ends silently. B) Your own
  devices keep it running without asking: a terminal left with no pane where you closed it.
- **Owner's answer:** in: your other devices count for the closing question (owner, 2026-12-11).
- **Proven by:** S-144.

### Q3. Exact words for one, two, and three or more people, and for the driver?

- **Proposal:** "kai is watching: end it for everyone?", "kai and sam are watching: end it for
  everyone?", "kai and 2 others are watching: end it for everyone?", named in the daemon's
  order; the driver is one of the watchers, with no words of their own. Buttons [End for
  everyone] [Cancel], Enter and Escape, asked in the pane as End terminal is.
- **Alternatives:** A) Name the driver apart: truer, longer. B) Name the program too: redundant
  in the pane itself.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** model tests for 1, 2 and 3+ people, with and without a driver among them.

### Q4. What does confirming do, and what does Cancel do?

- **Proposal:** End for everyone ends the program and removes the terminal; its pane goes for
  everyone (Q6). Cancel changes nothing. No third choice: "close, keep running" recreates
  today's pane-less terminal, and its watchers lose their pane anyway.
- **Alternatives:** A) A third button, Keep running, closing the pane for everyone.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** S-142, with a Cancel run where pane, terminal and kai's view are unchanged.

### Q5. Who decides, at the moment of ending, that only the people asked about are on it?

- **Proposal:** the daemon (D27). The app asks the daemon's repository for a checked end: end the
  terminal only if those on it now are the people named, else refuse naming who is on it, behind
  a capability. Plain ⌘W with nobody else seen names nobody; the question's confirm names whom
  it asked about.
- **Alternatives:** A) The app's own check from its listing, as today: a newcomer's terminal ends
  silently. B) An unconditional end behind a "force" the person confirmed for someone else.
- **Owner's answer:** in: the checked end, in the daemon, with who ended it (owner, 2026-12-11).
- **Proven by:** S-143.

### Q6. In what order are the end and the pane edit sent, and what if the end is refused?

- **Proposal:** the pane closes on screen at once; the checked end goes first, and the structure's
  close (shared) or the local close (solo) only once it is answered done. When it is refused,
  the pane comes back and the question is asked naming whom the daemon said.
- **Alternatives:** A) Close first, end after: a refused end leaves a running terminal whose
  pane has gone for everyone.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** S-143: kai attaches after the owner's app last heard the listing (a test hook
  holds it back); ⌘W brings the pane back asking "kai is watching: end it for everyone?".

### Q7. While the question is open, what happens when people come or go, the terminal ends, or the machine stops answering?

- **Proposal:** it follows the daemon's listing (the prompt holds the terminal, not fixed text):
  reworded as people arrive or leave, confirm naming whoever it names then; with everyone gone,
  "Nobody else is watching now: end it?" [End] [Cancel], nothing done by itself; gone when the
  terminal exits or is removed or the pane closes elsewhere; confirm dimmed with "studio isn't
  answering" while it isn't.
- **Alternatives:** A) Fixed text, corrected only by the refusal. B) Closing itself when the last
  watcher leaves: a later ⌘W then ends with no question.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** model tests under listing changes; S-143 (kai leaves while it is open).

### Q8. What does the app do with a daemon of the same major that lacks the checked end?

- **Proposal:** the same question, from its listing, then a plain end as today: the race stays
  open on that machine until it is updated. The app says nothing about it.
- **Alternatives:** A) Never end there, only close the pane: safe, but pane-less terminals.
  B) Refuse ⌘W on a watched pane: "update studio to end terminals others watch".
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** an app test against a daemon without the capability.

### Q9. Closing a tab with watched panes in it?

- **Proposal:** one question for the tab: "kai is watching 2 of this tab's terminals: end them for
  everyone?". Confirm ends those and the tab's unwatched ones and closes the tab; Cancel closes
  nothing.
- **Alternatives:** A) One question per pane, in turn. B) Close the unwatched panes, ask the rest.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** a model test, a tab of three panes, two watched; S-142.

### Q10. Closing a window that isn't the last ends unwatched terminals after asking today; does it still?

- **Proposal:** yes, reading the request as "never ends a watched terminal": it asks "Close 4
  tabs? 3 terminals end." for terminals nobody else is on, never ends a watched one, never asks
  Q1's question; quitting and closing the last window end nothing.
- **Alternatives:** A) A window close never ends anything, unlike closing its tabs one by one.
- **Owner's answer:** keep today's window close (owner, 2026-12-11).
- **Proven by:** the existing window-close test, with a watched terminal that keeps running.

### Q11. What happens when a member closes a pane someone else watches?

- **Proposal:** an Editor closing a terminal they started gets the same question (they may end
  it); closing any other watched pane closes it for everyone and the terminal keeps running, as
  today; a Viewer only hides it. The daemon decides every end.
- **Alternatives:** A) Ask owners only: an Editor's own terminal ends silently under its watchers.
  B) Refuse an Editor's close of a pane others watch.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** S-144: kai, an Editor, closes their own api/3 the owner watches and is asked
  "studio is watching: end it for everyone?".

### Q12. What do the watchers see when it ends?

- **Proposal:** their pane goes and their footer says "kai ended `cargo run` in api", from who
  ended it as the daemon tells it; from a daemon that doesn't tell, "`cargo run` in api ended".
- **Alternatives:** A) Nothing, as today. B) The structure's note with no "who".
- **Owner's answer:** in: watchers are told who ended it (owner, 2026-12-11).
- **Proven by:** S-142, the watcher's footer read from `state`.

### Q13. Does End terminal ask the same way when others watch?

- **Proposal:** it names them: "End `cargo run` in api? kai is watching: it ends for everyone."
  [End] [Cancel], sent as a checked end with those people. (`yori kill` is the daemon's gate's.)
- **Alternatives:** A) Leave End terminal as it is.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** a model test of the prompt with a watcher; S-144.

### Q14. What does a click on an avatar do?

Today a pane-bar avatar's click only focuses its pane; Change role and Remove are only in the
Share dialog's People with access.

- **Owner's answer:** it opens a person card with their name, role and whether they're here.
  Owners also get Change role and Remove, so you no longer go through the invite button.
- **Proven by:** S-145: the owner clicks kai's avatar; the card shows "kai", "editor", "here ·
  watching".

### Q15. Which avatars open it?

- **Proposal:** every avatar standing for a person in a session: the pane bar (also focusing its
  pane, as today), the sidebar's session row and the "Shared with you" owner, the ask card, the
  chat's sender groups and people view, and the history tab. "+N" opens a short list whose names
  open cards. The footer's own avatar and the Share dialog's rows open nothing new.
- **Alternatives:** A) Pane bar and sidebar only. B) "+N" keeps only its tooltip.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** a model test for each place, opening the card for the right key.

### Q16. What does "here" mean on the card?

- **Proposal:** as the Share dialog says it, from the daemon's listing: "here · driving api/1",
  "here · watching" or "not here"; a pane-bar avatar of someone looking at this terminal adds
  "· looking at it" (looking at is told only to the terminal's watchers).
- **Alternatives:** A) "here" or "not here" only.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** model tests from listings.

### Q17. What does the card show, for whom?

- **Proposal:** the avatar (28 px) and name, then `editor · here · watching`, then `key
  4f2c…a91e`. A member's card seen by an owner adds the role choice "Can drive" / "Watch only"
  and "Remove from api…". The machine's owners (one person): "studio · owner", no buttons. Your
  own: "you", no buttons. Seen by a member: the same facts, no buttons (roles from the listing,
  or the chat's roles; "no role in api now" for a past chat sender). From the history tab, for
  someone without access now: "no access to api now".
- **Alternatives:** A) Members get no card. B) A member sees everyone with access: a protocol
  addition, showing members who else was invited.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** model tests per kind; `state`'s new `person_card`.

### Q18. How does Change role work on the card?

- **Proposal:** as in the Share dialog: the choice sends the role change and the card waits
  ("Changing…"); a refusal is said in the card in the daemon's words; the member's pane says
  "studio made you a viewer: you watch api/1", as built.
- **Alternatives:** A) Ask first, "Make kai a viewer?": a step for something that can be undone.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** S-145: "Watch only" on the card makes kai a Viewer, and kai's pane says so.

### Q19. How does Remove work on the card?

- **Proposal:** as in the Share dialog, asked in the card from the daemon's check: "Remove kai
  from api? They are disconnected from it now: watching api/1." [Remove kai from api] [Keep].
  It removes them from this session only; then the card closes and the footer says "kai was
  removed from api". Never offered for an owner, for you, or the last owner.
- **Alternatives:** A) "Remove from every session of studio".
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** S-145: Remove cuts kai off api, and the card and kai's avatar go.

### Q20. Does the Share dialog keep People with access?

- **Proposal:** yes, unchanged: the one place listing people who aren't here and unused invites.
- **Alternatives:** A) Drop the role choice and Remove there: people not here could no longer be
  changed.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** the existing share scenarios still pass.

### Q21. What happens to the card while things change?

- **Proposal:** one card per window, closed by Escape, a click outside or its pane closing; it
  follows the listing (and access news for owners) while open; "no access to api now" with its
  buttons gone when the person loses access; buttons dimmed with "studio isn't answering".
- **Alternatives:** A) A snapshot taken when it opens.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** model tests of an open card under listing and access changes.

### Q22. When do members get the chat button, and who starts chats?

Today a member's app shows no chat button until an owner opens the chat by hand and the member
opens the panel with ⌘⇧C. Only a client can open a chat: it makes the MLS group with a chat key,
which no daemon holds.

- **Owner's answer:** the owner's app starts the session's chat as soon as someone joins, so
  members have the button straight away. Only owners still start chats.
- **Proven by:** S-146.

### Q23. What starts the chat, and on what?

- **Proposal:** every owner app watches the chat of every shared session on each machine its home
  owns, from the moment the daemon says the session is shared, pane or not; the client crate
  then opens it, as it does when an owner watches a session with no chat. Two owner devices at
  once are settled by the daemon. The daemon can't start it itself: that would make the machine
  a reader of every chat.
- **Alternatives:** A) On the app's own Let in: misses joins confirmed by `yori invite` or another
  owner device. B) The daemon opens it as the machine's device: breaks end-to-end encryption.
  C) The daemon keeps key packages before a chat opens: still needs an owner's client.
- **Owner's answer:** every owner app opens the chat when the daemon says the session is shared:
  any owner app, any join path (owner, 2026-12-11).
- **Proven by:** S-146: a join confirmed by `yori invite` while the owner's app runs, and the
  chat opens with no click.

### Q24. How does the member's app get the button straight away, and what does it show before the chat opens?

- **Proposal:** it watches the chat of every session its home has a role in, on each machine it
  reaches; the button shows on every pane of such a session in every standing, "no chat yet"
  included, with the existing banner "api has no chat yet: an owner of studio opens it, then lets
  you in." and "Waits for the chat to open…"; once open, the member is let in as built.
- **Alternatives:** A) The button from "waits" onward only. B) Watch only sessions with a pane.
- **Owner's answer:** the member's button at once, with the "no chat yet" banner (owner,
  2026-12-11).
- **Proven by:** S-146: kai joins while the owner's app is closed, has the button and the banner;
  the owner's app starts, the chat opens and kai is let in.

### Q25. Which owner clients open the chat: the app only, or `yori invite` and `yori chat` too?

- **Proposal:** the app only. `yori chat` already opens it when an owner runs it; `yori invite`
  exits after the join, so it couldn't let the member in.
- **Alternatives:** A) `yori invite` opens it too.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** no test (unchanged).

### Q26. Sessions already shared with no chat, and chats that end or are dropped?

- **Proposal:** already-shared sessions get their chat once an updated owner app reaches their
  machine; a chat that ends opens again at once while an owner app watches (the existing
  Restart); the drop card says "starts a new chat at once".
- **Alternatives:** A) Only sessions shared after the update.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** model tests on the drop words; S-146 with a session shared before the update.

### Q27. What happens with older peers?

- **Proposal:** no protocol change, so nothing breaks: an older owner app opens no chat by itself
  (a newer member sees "no chat yet" until an owner opens one); an older member app shows no
  button until ⌘⇧C. Recorded in `client.md`.
- **Alternatives:** none.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** the scenarios above.

### Q28. Where do Stage all and Unstage all go, and what are they called?

Today each file's checkbox stages or unstages it; Stage file and Stage hunk are in the diff.

- **Proposal:** small text buttons at the right of each list's heading ("NOT STAGED · 5": Stage
  all; "STAGED · 3": Unstage all); commands `changes.stage-all` and `changes.unstage-all` in Jump
  anywhere, no plain key; nothing said on success, git's reason in the foot on failure.
- **Alternatives:** A) Rows in the git menu only. B) Plain keys `a` and `A` too.
- **Owner's answer:** "It should be an icon [as editors commonly do] or in the git dropdown": icon
  buttons on the list headings, tooltips "Stage all" and "Unstage all", and the same actions in
  the git menu; the commands and the rest as proposed. Icons are Yori's own (D12) (owner,
  2026-12-11).
- **Proven by:** S-147.

### Q29. What does Stage all stage?

- **Proposal:** exactly the files Not staged shows as last read: changed, deleted and new files
  (past the first 200 too); a partially staged file whole; not a file that appeared after the
  read; not Conflicts (staging marks one resolved: a per-file click); a listed submodule as its
  checkbox would; a listed file gone since is passed over, saying "1 listed file was gone: read
  again". The glossary keeps "nothing is staged but what a person picks", adding "or every file
  listed, with Stage all".
- **Alternatives:** A) `git add -A`: stages what the person never saw, such as a credentials
  file that isn't ignored. B) Tracked files only.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** S-147: a modified, a partially staged, a deleted and a new file and a conflict,
  and a file made after the read: exactly the four are staged.

### Q30. When are the buttons absent, dimmed or queued?

- **Proposal:** absent when their list is empty and in Branch vs main; Stage all dimmed when the
  read was cut ("Not every change is listed: stage them in a terminal"); a click while a change
  runs joins the view's queue.
- **Alternatives:** A) Stage what is listed of a cut read: "Stage all" would be untrue.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** model tests: a cut read dims it with that reason, an empty list has none.

### Q31. One change or one per file?

- **Proposal:** one change, one entry in the queue and one read after, through the client crate's
  list write (the daemon's gate: the paths go on the exec's input). Past its 1 MiB bound the
  button is dimmed: "Too many files to stage at once: stage them in a terminal".
- **Alternatives:** A) One write per file: hundreds of execs, stopping partway on a failure.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** S-147; a model test of the dimmed button.

### Q32. What does Unstage all do?

- **Proposal:** unstages every file in Staged (a rename's both names), so a partially staged file
  is wholly not staged; the work tree is never touched; it works before the first commit;
  nothing said on success, and no question, since nothing is lost.
- **Alternatives:** A) Ask first.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** S-147: Staged empties and every file's bytes hash as before; a model test with
  no commit.

### Q33. What is item 5 called, and where are its buttons?

The request said "revert"; in git, a revert is a new commit undoing an old one.

- **Proposal:** **Discard**, each button saying what happens: Discard changes (a modified file),
  Delete file (a new file), Restore file (a deleted file), Discard hunk; code `discard`;
  commands `changes.discard-file` and `changes.discard-hunk` in Jump anywhere.
- **Alternatives:** A) Revert file and Revert hunk, the request's word. B) One label, "Discard",
  for every kind: hides that a new file is deleted.
- **Owner's answer:** Discard, as proposed, as icons: "It should be an icon [as editors commonly
  do] or in the git dropdown". Hover icon buttons on each Not staged file row and on each hunk,
  their tooltips the labels above; Yori's own icons (D12). Proposed within the answer: the git
  menu gains a group before Commit ▸ with Stage all, Unstage all and the selected Not staged
  file's own (Discard changes, Delete file or Restore file), each dimmed with its reason when it
  can't be done (owner, 2026-12-11).
- **Proven by:** S-148; a model test of each kind's tooltip.

### Q34. Confirmation or undo?

- **Proposal:** an undo, with no question: the daemon keeps what is thrown away (7 days, at most
  1 GiB), Undo on the outcome line and a Discarded ▸ menu on any of the owner's devices, a
  question only for content too big to keep; a protocol addition.
- **Alternatives:** A) A confirmation, like Drop stash, and no protocol change: a misclick past it
  is lost. B) Both. C) An undo the app keeps in memory: lost on quit. D) Kept in the repository
  as a stash or ref: an agent's `git stash pop` could take it.
- **Owner's answer:** a confirmation, asked every time, for a file and a hunk alike, and no undo:
  "This should just be using git commands [as editors commonly do] so no need to keep it". So a
  discard is a git write through Exec, like staging, with no protocol change (the daemon's gate).
  Proposed wording within the answer, asked as Drop stash is:
  - "Discard the changes to src/main.rs? This can't be undone." [Discard changes] [Cancel]
  - "Delete notes.txt? It was never committed, so this can't be undone." [Delete file] [Cancel]
  - "Discard this hunk of src/main.rs? This can't be undone." [Discard hunk] [Cancel]
  - Restore file asks nothing: restoring a deleted file from the index throws nothing away.

  (owner, 2026-12-11)
- **Proven by:** S-148: Cancel changes nothing; confirming discards.

### Q35. Which side can be discarded?

- **Proposal:** Not staged only, for files and hunks: the work tree goes back to the index, so a
  file's staged part stays, and only the lines on screen go. Staged has no Discard: unstage, then
  discard.
- **Alternatives:** A) In Staged too, back to the last commit: its diff hides the unstaged edits
  that would go too. B) In Staged only when there are no unstaged changes: a button that comes
  and goes with state that list doesn't show.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** S-148: a partially staged file discarded from Not staged keeps its staged hunk.

### Q36. Which kinds of file get which buttons?

- **Proposal:** a modified file (content, mode, binary, symlink): Discard changes, and Discard
  hunk on its hunks (a binary has none); a new file: Delete file, no Discard hunk; a deleted
  file: Restore file; a submodule's entry and a conflict: none.
- **Alternatives:** A) No Delete file for a new file: the most common thing to throw away after
  an agent's run.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** S-148; model tests per kind.

### Q37. A file changed since it was shown?

- **Proposal:** the write refuses, changing nothing: "src/main.rs changed since it was read: read
  again" (files and hunks alike, the daemon's gate). A hunk discard is refused in the view until
  the read after the last change is in: "git is still making the last change: discard the next
  hunk once it shows".
- **Alternatives:** A) Check hunks only: a file discard could throw away an agent's later edit.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** S-148: the file is edited on studio after the read; the discard is refused.

### Q38. Who may discard, and what do others see?

- **Proposal:** an Owner of the machine only, as all git (the daemon refuses a member's exec); the
  app never offers git to a member. Another device's view of the repository sees it at its next
  read; members see what their terminals show; no session history entry; no warning to terminals
  working in that checkout, since the question already comes before anything is thrown away.
- **Alternatives:** A) Warn when a terminal works there, as the branch switcher does: a second
  question on most discards. B) Record discards in those terminals' session history.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** the existing refusal of a member's git; S-148.

### Q39. Older daemons and lost connections?

- **Proposal:** an older daemon needs nothing new, since it is an exec; Stage all and Discard work
  against it. While studio can't be reached, the buttons are dimmed with "studio can't be
  reached". A dropped connection ends the exec as any exec; the next read shows what happened.
- **Alternatives:** none.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** a model test of the dimmed buttons.

### Q40. Is there a Discard all?

- **Proposal:** no. Stash ▸ Stash including new files already sets every change aside where it
  can be brought back.
- **Alternatives:** A) Discard all on the Not staged heading: one click throws away a session's
  work.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** nothing to build.

### Q41. What does a pin's click do?

Today it opens a new terminal tab in the pin's folder; the hover's quick actions are the editor,
new terminal tab and the agent.

- **Owner's answer:** it opens the pin's folder's files in the existing folder tree, no longer a
  terminal tab. This changes owner requirement 7 of 2026-11-03, rewritten with the date.
- **Proven by:** S-149: clicking `Pin ci on build` adds no tab, and lists ci's entries.

### Q42. Is a new terminal tab still one hover away, and is it all app-side?

- **Owner's answer:** yes, from the pin's hover button (it exists: "New terminal in ci on
  build"). App-only, no protocol change: the daemon lists any folder for an Owner, and an older
  daemon the same way.
- **Proven by:** S-056 still clicks `New terminal in ci on build` and gets a tab in ci.

### Q43. Where in the tree do the pin's files appear?

- **Proposal:** in place, under the pin's own row: the pin becomes the top of a tree of its
  folder, drawn as the machine's folder tree (same rows, chevrons, hover buttons, a file's click
  opening a viewer, same bounds and reads again), for every pin, one outside home or behind a
  symlink too.
- **Alternatives:** A) Reveal it in the home tree: can't show a pin outside home, and pushes the
  pin off screen. B) Re-root the machine's tree at the pin: one folder per machine.
- **Owner's answer:** files under the pin, in place, drawn like the folder tree (owner,
  2026-12-11).
- **Proven by:** S-149, a pin under home and one outside it; a model test for a symlinked pin.

### Q44. Under an open pin, which come first: its sessions or its files?

- **Proposal:** its sessions, then its files, so the sessions' rows don't move when it opens.
- **Alternatives:** A) Files first: a big folder pushes the sessions down by up to 500 rows.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** S-149 checks the files' rows start below the pin's sessions.

### Q45. What does a second click on an open pin do?

- **Proposal:** it closes it; each opening reads the folder again.
- **Alternatives:** A) Read again and stay open. B) A double-click opens a terminal tab.
- **Owner's answer:** a second click closes it (owner, 2026-12-11).
- **Proven by:** S-149: two clicks; ci's rows go, and no tab opens.

### Q46. Can several pins be open at once, alongside the machine's folders?

- **Proposal:** yes, each independent, sharing the machine's bounds (64 folders expanded, 4
  listings in flight, 64 waiting); a folder open in two places is listed once, drawn in both.
- **Alternatives:** A) One open pin per machine. B) Opening a pin hides the home tree.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** a model test: two pins and the home tree open; the 65th expansion closes the
  oldest.

### Q47. Is an open pin kept across windows and launches?

- **Proposal:** the same in every window of this app, never sent to another device, not kept
  across launches, as expanded folders.
- **Alternatives:** A) Kept in `layout.json`. B) Per window.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** a model test with two windows; S-149's restart shows the pin closed.

### Q48. A click on a pin of a machine that can't be listed now?

- **Proposal:** as a folder's: the reason in the usual notice ("build is offline"), nothing
  opened; "ci is still being pinned" while pinning. An open pin keeps its rows when its machine
  stops answering and reads again when the daemon says it is back (no timer). Unpinned while
  open (anywhere): it closes.
- **Alternatives:** A) Open it with a note row: open while nothing in it can be read.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** S-149 with build's daemon stopped; a model test of unpin while open.

### Q49. What does a missing pin's click show?

- **Proposal:** it opens, with the daemon's words under it in the tree's note row; each click asks
  again, so a folder that's back lists normally.
- **Alternatives:** A) Refuse as today ("ci is missing: it isn't there any more").
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** S-149: ci's folder removed, then made again.

### Q50. Is "missing" a fact the daemon tells, instead of the app reading the daemon's words?

- **Proposal:** yes: asked of the daemon's repository, a structured "not there" reason on a folder
  or file listing's refusal, behind a capability. With an older daemon the app shows its words
  and marks nothing missing.
- **Alternatives:** A) Keep matching the words: breaks D27.
- **Owner's answer:** in: the daemon says "missing" (owner, 2026-12-11).
- **Proven by:** S-149 sees "missing" from the reason.

### Q51. How is a pin reached from the keyboard?

- **Proposal:** a command `pin.files <machine> <pin>`, "Show or hide a pin's files"; Jump anywhere
  lists each pin of the machines this home owns as "ci · build", and picking one opens its files
  and scrolls the sidebar to it.
- **Alternatives:** A) The command only: no keyboard way to a pin. B) Jump's pick opens a tab.
- **Owner's answer:** in: pins in Jump anywhere (owner, 2026-12-11).
- **Proven by:** a Jump anywhere model test; S-149 runs `pin.files`.

### Q52. The exact words and marks?

- **Proposal:** a chevron after the pushpin, right when closed, down when open; the row's tooltip
  "Pin ci on build: show its files" ("…: hide its files" when open); the quick action stays "New
  terminal in ci on build"; `pin.open` keeps its id, titled "New terminal tab in a pin"; in
  `state`, `sidebar.pins[].open`, and `sidebar.files[]` gains `pin` (absolute paths in a pin tree).
- **Alternatives:** A) No chevron. B) A folder mark instead of the pushpin: loses one-click unpin.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** S-149 finds both tooltips; the `files` smoke check draws an open pin.

### Q53. The pin's row still promises a tab count; fix that?

- **Proposal:** yes: `product.md` (Pin) and requirement 7 drop the tab count, as the row is built
  ("no count: its sessions are under it").
- **Alternatives:** A) Bring the count back.
- **Owner's answer:** as proposed (owner, 2026-12-11: the rest as drafted).
- **Proven by:** this commit's docs.

## Acceptance

The stage is done when all of these hold:

- [ ] Each task's design in `docs/designs/` reviewed before it was built
- [ ] Scenarios: S-142 to S-149 pass, and S-056 still does (`--json` report attached)
- [ ] Model tests named in the questions; the `files` smoke check passes
- [ ] `just check` clean, on the daemon's crates released with its part of M5q
- [ ] Docs updated: `docs/client.md` (closing and ending, with the stale "ends nothing" line; window
  closing; presence and the person card; the Share dialog; the chat button and which chats are
  watched; Git in part 2; the sidebar's pins); `docs/engineering/scenarios.md` (S-142 to S-149,
  `state`'s `prompt`, `person_card`, `sidebar.pins[].open`, `sidebar.files[].pin`, the new buttons
  and commands); `docs/product.md` and `docs/app-requirements.md` (this commit)
- [ ] Owner demo: two homes share api. Kai joins and has the chat button at once; the chat opens
  and kai is let in. The owner clicks kai's avatar, sees "editor · here · watching", and makes
  them a viewer from the card. ⌘W on a pane kai watches asks "kai is watching: end it for
  everyone?"; Cancel changes nothing, End for everyone ends it and kai's footer says who. In a
  repository an agent changed, the owner stages all, unstages all, discards a hunk after the
  question and deletes a new file. A pin's click shows its files, a file opens in a viewer, the
  hover's button opens a tab, a second click closes it; a pin outside home, and one on a stopped
  machine that says so.

## Open during build

Questions found while building. Each one blocks the work that depends on it.
The recommendation is the right option, never the built one
([../stage-gates.md](../stage-gates.md), "What a good recommendation
looks like"); what was built while waiting goes in its own column.

| # | Question | Options and recommendation | Built meanwhile | Raised by / date | Owner's answer |
|---|---|---|---|---|---|
| T5q.4-1 | Which watcher is this app's own connection? The listing marks every connection of yours as "you", so your laptop and this app can't be told apart (Q2). | A) The daemon's listing marks this connection per member, in each snapshot (no client guess). B) The app counts its "you" watchers against its own panes and guesses (D27 rules it out). **Recommended: A.** | | T5q.4 builder, 2026-12-11 | As recommended (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.4-2 | Does the daemon's check cover your own other devices? Its gate's Q1 leaves the caller's own person out, while Q2 counts your other devices and Q5 says the daemon decides. | A) The checked end names your own other connections too (by device) and refuses when one not named is on it. B) Checked from the listing only; the race stays open for them. **Recommended: A** (changes the daemon gate's Q1). | | T5q.4 builder, 2026-12-11 | As recommended (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.4-3 | Who ended a terminal whose exited state the app never heard (running, then gone, in one listing)? | A) The client crate's removal news carries who ended it, published before the listing without the terminal; a session's last terminal's removal told before the session's. B) Unnamed words whenever it was missed. **Recommended: A.** | | T5q.4 builder, 2026-12-11 | As recommended (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.4-4 | Words the gate doesn't give: your own devices only, people and devices together, a tab with one watched terminal, a tab with everyone gone, End terminal with two or more, your own device's end in a watcher's footer, several at once. | "your laptop and your desktop are watching: end it there too?" [End there too]; "kai and your laptop are watching: end it for everyone?"; "kai is watching 1 of this tab's terminals: end them for everyone?"; "Nobody else is watching this tab's terminals now: end them?" [End]; Q3's patterns in End terminal's line; "your desktop ended `cargo run` in api" (the daemon names the device); one footer line per terminal, the last shown. **Recommended: these.** | | T5q.4 builder, 2026-12-11 | As recommended (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.4-5 | A tab's confirm where one terminal's end is refused. | A) Each terminal settles alone: the confirmed ones end, the refused ones come back and are asked about. B) All or nothing (a several-terminal checked end in the daemon). **Recommended: A.** | | T5q.4 builder, 2026-12-11 | As recommended (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.4-6 | A tab's question for a tab that isn't shown (its strip x, `tab.close` by id). | A) The tab is shown and asked over its panes. B) Asked over the shown tab, naming the other. **Recommended: A.** | | T5q.4 builder, 2026-12-11 | As recommended (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.4-7 | An Editor closing a terminal they may not end, nobody else on it (today an end the daemon refuses, "couldn't end the terminal", the pane closed). | A) Close it and keep it running, sending no end, from the listing's role and starter. B) As today. **Recommended: A.** | | T5q.4 builder, 2026-12-11 | As recommended (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.4-8 | Two orders for the same people: the listing's join order (Q3's "daemon's order") and the daemon design's `Watched` (owners first, then by name). | A) `Watched` and `others()` in the listing's join order. B) The app sorts both the daemon's way. **Recommended: A.** | | T5q.4 builder, 2026-12-11 | As recommended (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.4-9 | May Enter confirm a question the app raised from a refusal, not from the person's own key? | Decided: not until its pane is focused and the question is drawn there; a click on its button always works. | | coordinator, 2026-12-11 | As recommended (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.4-10 | When the people a question names grow while it is open, what does Enter do? And how is a connection on this same device named? | Decided: the next Enter only marks the newcomers in the words; a further Enter confirms. Another window on this device reads "another window here" ("another window here is watching: end it there too?"). | | coordinator, 2026-12-11 | As recommended (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.5-1 | An owner's avatar drawn per device ("laptop"): whose card does it open? | A) the owners as one person, "studio", the machine's colour and key; B) the avatar clicked: "laptop", its colour and key, "studio · owner · here · …"; the chat's and "Shared with you"'s owners (drawn as the machine) "studio", "owner · here · …". Recommended B: a card that changes the name, colour and key of what was clicked reads as another person | nothing | T5q.5 builder, 2026-12-11 | B (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.5-2 | What else closes the card, besides Escape, a click outside and its pane closing? | A) also whatever it was opened from no longer drawn (a tab switched away, a chat panel closed, the rail, the session ended); B) only those three. Recommended A: otherwise it points at nothing | nothing | T5q.5 builder, 2026-12-11 | A (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.5-3 | The card's words while its machine can't be reached at all | A) the Share dialog's two, "studio isn't answering" and "studio can't be reached now"; B) "isn't answering" for both. Recommended A: the same words for the same fact | nothing | T5q.5 builder, 2026-12-11 | A (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.5-4 | Avatars at the edges of Q15's list: the sidebar's terminal rows, the chat's people strip | Terminal rows open cards as session rows do; the strip stays the button to the people view. Recommended both | nothing | T5q.5 builder, 2026-12-11 | As recommended (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.5-5 | Keys while the card is open | A) as the pane menu: nothing reaches a program, Escape closes (first backing out of a Remove asked), an app key closes it and runs; B) only Escape taken. Recommended A | nothing | T5q.5 builder, 2026-12-11 | A (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.6-1 | Q23 and Q24 make every app watch a chat for each shared session (owner) or session with a role (member), each watch a channel on that machine's connection, out of the 256 it shares with attached terminals and transfers; a listing has no bound on its sessions. How many chats may an app watch by itself on one machine? | **Recommended:** B now and C raised for the daemon's next gate. A) No bound of the app's own: past 256 the machine refuses what asks next, so an attach can fail because chats nobody opened hold the channels, and a hostile listing starts as many runners. B) At most 64 chats watched by the app itself per machine (held and listed together, in the order they come; one a person opens always is); past it a chat is watched once a person opens it, its button still shows, the app's log says so once per machine. C) A protocol addition in the daemon's repository: chat watches stop taking terminal channels, and the bound is the machine's. | nothing (design stage) | T5q.6 design, 2026-12-11 | B: at most 64 of the app's own (automatic) chat watches per machine; a chat a person opens is always watched and doesn't count. C needs a wire change to the channel space: not in this gate, raised in words for the daemon repository's next gate (the coordinator on the owner's word, 2026-12-11) |
| T5q.6-2 | With at most 64 of the app's own chat watches on a machine (T5q.6-1), which chats take the slots, when this home holds some there (`chats_held`) and the machine lists more? | **Recommended:** held chats first, in the answer's order, then the listed sessions in the machine's listing order, the app starting none of its own until the held answer is in: deterministic, never a race between the held answer and the listing. Or: listing order alone (held chats only where it leaves room). | nothing (design stage) | T5q.6 design review, 2026-12-11 | Recommended (the coordinator on the owner's word, 2026-12-11) |
| T5q.7-1 | Unstage all on a cut read? | A) dimmed: "Not every change is listed: unstage them in a terminal" (**recommended**: "all" stays true; the staged diff can be cut too). B) unstage what is listed. | nothing | T5q.7 builder, 2026-12-11 | As recommended (coordinator on the owner's 'we discussed enough', 2026-12-11) |
| T5q.7-2 | Unstage all past the 1 MiB bound: its words? | A) "Too many files to unstage at once: unstage them in a terminal" (**recommended**). B) Stage all's words for both. | nothing | T5q.7 builder, 2026-12-11 | As recommended (coordinator on the owner's 'we discussed enough', 2026-12-11) |
| T5q.7-3 | Words for a machine that can't be reached (Q39)? | A) the machine's own refusal words, one rule: "studio is offline", "studio isn't answering", "studio isn't connected yet", "not connected to the daemon" (**recommended**: they say which). B) "studio can't be reached" for these buttons alone. | nothing | T5q.7 builder, 2026-12-11 | As recommended (coordinator on the owner's 'we discussed enough', 2026-12-11) |
| T5q.7-4 | A file whose diff the cut ends inside (shown in part)? | A) no Discard either, from the client crate's per-file fact that it wasn't carried whole (**recommended**). B) offer it, checked by its ids. | nothing | T5q.7 builder, 2026-12-11 | As recommended (coordinator on the owner's 'we discussed enough', 2026-12-11) |
| T5q.7-5 | Kinds the gate doesn't name: a rename or copy in Not staged, a type change (listed twice)? | A) no Discard on a rename or copy; a type change gets one Discard changes, back to the index (**recommended**). B) no Discard on either. | nothing | T5q.7 builder, 2026-12-11 | As recommended (coordinator on the owner's 'we discussed enough', 2026-12-11) |
| T5q.7-6 | Words the gate doesn't give (the git menu's Discard row with no file, a file with no Discard, nothing to stage or unstage, outside Uncommitted, the gone count, Jump anywhere names)? | As listed in the task's design (**recommended**). | nothing | T5q.7 builder, 2026-12-11 | As recommended (coordinator on the owner's 'we discussed enough', 2026-12-11) |
| T5q.7-7 | The icons' shapes? | Two stacked boxes, the front ticked (Stage all) or dashed (Unstage all); an eraser (Discard changes, Discard hunk); a bin (Delete file); a page with a rising arrow (Restore file) (**recommended**; seen in the demo). | nothing | T5q.7 builder, 2026-12-11 | As recommended (coordinator on the owner's 'we discussed enough', 2026-12-11) |
| T5q.7-8 | A repository of its own (`inner/`) in Not staged: what do Stage all and its checkbox do? | A) refuse with a reason: "inner is a repository of its own: add it in a terminal" (Stage all dimmed with it) (**recommended**). B) pass it over. | nothing | T5q.7 builder, 2026-12-11 | As recommended (coordinator on the owner's 'we discussed enough', 2026-12-11) |
| T5q.8-1 | Jump anywhere's words after a pin's title "ci · build" (Q51 gives the title only)? | A) "pin · ~/code/ci", its folder from home, absolute outside home: the kind, as other items say theirs, and the folder, so two pins called ci are told apart. B) "pin" alone. Recommended: A. | none | T5q.8 builder, 2026-12-11 | A (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.8-2 | When a machine answers again, is its open home tree read again too, or only its open pins (Q48)? | A) Every open tree of that machine, home's too, by the same event. B) Open pins only. Recommended: A: one rule for every folder drawn. | none | T5q.8 builder, 2026-12-11 | A (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.8-3 | A folder reached through a symlink in home and pinned at its real place has two paths: listed once (Q46)? | A) One listing for each path asked, the same entries drawn in both; a file opened from each is a viewer for each. B) Map paths through the folders the daemon has resolved so far and share. Recommended: A: the daemon resolves paths, and B goes stale when a link changes. | none | T5q.8 builder, 2026-12-11 | A (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.8-4 | How does `folder.toggle` name a folder in a pin's tree, when one path can be drawn in several trees? | A) A third argument, the pin (`folder.toggle build /srv/ci/src ci`). B) The deepest open pin holding the path. Recommended: A: B picks the wrong tree when pins nest. | none | T5q.8 builder, 2026-12-11 | A (coordinator on the owner's "we discussed enough", 2026-12-11) |
| T5q.8-5 | The eye for hidden entries while only a pin is open (it is on the machine's row only while its folders are shown)? | A) Drawn while the folders are shown or any of the machine's pins is open. B) As today. Recommended: A: a setting that changes rows on screen has its control on screen. | none | T5q.8 builder, 2026-12-11 | A (coordinator on the owner's "we discussed enough", 2026-12-11) |

## Changes to locked answers

| Q | Was | Now | Date | Why |
|---|---|---|---|---|
| Q37 | Files the read carried no content for were discarded unchecked (the daemon's gate). | Every listed file's discard is checked against the work-tree hash the read gave it; a file past a cut read has no Discard button. | 2026-12-11 | With no undo (Q34), an unchecked discard could throw away work nobody saw; the owner took the recommendation (the daemon's gate, Changes to locked answers). |
