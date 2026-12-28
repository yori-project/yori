# App requirements

What the app must be: the owner's requirements and the UX rules, which
were sections of [product.md](product.md). That doc keeps what Yori is,
its principles, its scope and the glossary, whose words these use
([product.md](product.md#vocabulary)).

## Owner requirements (2026-11-03)

Stated by the owner. They are fixed; the details each one leaves open are
listed in [open-questions.md](open-questions.md) and settled at the gate of
the milestone that builds them.

1. **A proven terminal core as the base.** Smooth rendering, and resizing
   that reflows perfectly. (D14)
2. **Rounded panes.** Panes are rounded cards with space between them, clean and modern.
3. **Feels like a terminal, not a dashboard.** No global top bar and no
   global footer. Chrome is minimal: a sidebar, a thin tab strip, and each
   pane's own bar.
4. **One simple side navigation.** A single sidebar is the only navigation
   structure: machines, their folders and pins, sessions, and agents.
5. **Integrated file viewer in the sidebar.** Browse and manage each owned
   machine's folders in the sidebar (right-click for new file/folder, rename,
   delete, and hidden-files toggle; drag files/folders to move; drag OS files
   onto the sidebar to copy/upload or onto the app to view), open files in a
   rich viewer (code editing, raster images, SVG and Markdown previews),
   ⌘/Ctrl-click file paths in terminals to open in Yori's file editor, and pin
   folders.
6. **Groups of pins.** Drag a pin onto another to make a named group.
7. **Quick actions on pins and groups.** Hovering shows three buttons:
   new terminal tab here, the most-used agent here, and open in an editor
   (the one picked in Settings, over SSH for other machines). Clicking a pin
   shows its folder's files under it, as the folder tree shows them, and
   clicking it again hides them. (No "combine" action: removed by the owner,
   2026-11-03. Changed by the owner, 2026-12-11, gate M5q: a click opened a
   new terminal tab, now the hover's button, and a pin no longer shows how
   many tabs are open in it: its sessions are listed under it. Extended by
   the owner, 2026-12-24, gate M5v: quick actions are customisable across
   left-hand sidebar hover rows, pane bar action tracks and the tabs `+`
   dropdown, with these three kept as the pin defaults.)
8. **Real program icons.** When an agent or tool runs, its official icon
   appears in the pane bar, the tab, the agents section and the quick actions.
9. **Splits and pane keys.** ⌘D splits; ⌘[ and ⌘] move between panes.
10. **Global tabs.** One tab strip shows tabs from every session, so you can
    switch between them, while staying visibly grouped by session.
11. **Agents section.** A quick overview of every agent in the sidebar.
12. **Extensibility, last.** User-defined agents and views stay in M10
    (D15). The owner brought forward a private Mac panel in M10f.
13. **Branches and diff.** See the branch, switch it, and see the diff. The
    diff must be substantially better than earlier tools' (see open questions).
14. **Star a key machine.**
15. **Pane bar.** Shows that the program is running (or its agent state),
    the folder, the branch, the diff, the ports its programs listen on
    (one click opens one in the browser: M8f), a microphone pass-through
    indicator on remote Linux terminals (never dropped while live: M10i),
    and window actions, plus who's in the session and a button to invite
    people. It must stay clean.
16. **Machines on the network are found automatically.** Adding one is a click.
17. **Yori installs itself on a machine that doesn't have it**, once you've
    given access and confirmed.
18. **Many agents.** A broad agent catalog, not one or two.
19. **One command to build and install your own build** (`just install`),
    including your own modified versions, on the Mac and on Linux.
20. **Use Yori to build Yori.** Build inside Yori, install, quit and
    relaunch: every terminal is still there and still running, and the new
    build picks up exactly where the old one was. (The holder process makes
    daemon restarts safe; built in M2.)

## UX rules

These come from studying earlier tools in this space and the bugs their
users reported most often.

- **Never take keys from the program.** Plain Ctrl+letter, Alt+letter and
  Ctrl+number always reach the terminal. App shortcuts use Cmd on macOS and
  Ctrl+Shift on Linux and Windows, with the same letters on every platform.
- **Keyboard layouts and input methods are first-class.** Dead keys, AltGr,
  Option-as-Alt, IME composition (Chinese, Japanese, Korean, Vietnamese) must
  work on day one, with tests per platform.
- **Unknown input never falls back to "the current thing".** A command with
  a bad argument fails with a message; it does not act on whatever is focused.
- **Success messages only after success.** Never show "up to date" or "saved"
  when the operation failed or wasn't checked.
- **Nothing destructive without saying so.** Ending a terminal, revoking a
  member or removing a machine says what will happen first.
- **Privacy is said plainly.** Anonymous usage reporting is on until the user
  turns it off, and the setting says exactly what is sent (D35).
  Clipboard reads by programs are never allowed (the daemon takes them out
  of every terminal's output, for every client); clipboard writes can be
  turned off.
- **One navigation structure.** The sidebar is the only navigation
  structure. Jump anywhere (⌘K) is the keyboard way to get anywhere;
  it searches what the sidebar shows, the open tabs, the person's snippets,
  their quick actions and the commands, nothing else.
- **No global bars.** Nothing spans the top or bottom of the window. What
  would go there belongs in the sidebar or a pane bar.
- **Panes don't vanish.** When a program exits, its pane shows that it
  exited, with the exit code and last lines, until the user closes it.
- **Every word comes from a language pack.** English is the default, and a
  text a pack lacks shows in English. No text is written in the code, and no
  code decides by the words shown (D36).
- **Names are set once.** A session is named from its folder when it is
  created; a terminal by its number, or the name it was started with.
  Neither ever changes, and ids never change.
