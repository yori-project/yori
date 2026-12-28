# Open questions for the app

The app's questions the owner hasn't answered yet: a question is settled
in the gate that needs it and deleted from here.

## Extensibility (last milestone, M10)

[M10f](gates/M10f.md) answers Q-VIEW-1…4 for the private native panel
feature only. [M5x](gates/M5x.md) answers how a window is arranged (layouts)
and rules out scripts and mods: general views are sandboxed extensions
(D40). The rest of the questions below are the panel API's gate's.

- **Q-EXT-1.** Does extensibility ship in 1.0, or in a release after it?
- **Q-EXT-2.** Adding your own agent: a file per agent (name, detect
  command, start command, status support, icon), edited by hand or from
  settings? Can it be shared with collaborators?

- **Q-VIEW-1.** Mechanism: embedded JavaScript (fast to write, agents are
  good at it), WebAssembly (sandboxed, any language), or a declarative
  format (safest, least powerful)?
- **Q-VIEW-2.** What may a view do: run programs, read files, use the
  network? Ask the user per permission, or trust views like the user's own code?
- **Q-VIEW-3.** Shared sessions: if Kai's view is in a session Mia joins,
  does it show for Mia? Whose machine runs it?
- **Q-VIEW-4.** Where do views live, and how are they shared between
  people (a repo, a gallery, a file)?

## Keys

- **Q-KEY-4** (raised as ⌘⇧D was settled on macOS, with the app running
  on Linux too). On Linux and Windows ⌘ is Ctrl+Shift, so ⌘⇧D
  (split down) and ⌘⇧[ / ⌘⇧] (previous and next tab) land on the same keys
  as ⌘D and ⌘[ / ⌘]. Which keys do those two take there? *Proposal
  (client.md, Keys):* Ctrl+Shift+Alt+D for split down. *Deferred by the
  owner:* keymaps become editable data files (`keys.toml`), with default
  maps per OS and keyboard layout chosen by OS or keyboard detection;
  settled when keymaps are tackled, not before the app's first code.

## Screens and display

- **Q-DISP-1** (a later gate; deferred from M3, then from M6).
  Display facts: should a client tell the daemon its colours and
  cell size, so the daemon answers programs' queries the same whoever is
  attached? Until then a driving pane's own libghostty-vt answers, and a
  watching pane's answers are dropped.
- **Q-FONT-1** (later; from M5a). A setting for ligatures (off in
  part 1), and a bundled symbols font for icon glyphs (symbol fonts mix
  several licences).
- **Q-A11Y-1** (a later gate; from M5a). Screen-reader support in
  the app. Icon buttons carry labels from the start (client.md, Icons).
