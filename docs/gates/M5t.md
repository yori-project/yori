# Gate M5t: Languages

Status: **Locked** (2026-12-23)
Owner sign-off: the owner, 2026-12-23 (locked)

See [../stage-gates.md](../stage-gates.md) for how gates work.

## Goal

A person picks 日本語 in Settings and the whole app speaks Japanese at once,
in the right letterforms and with lines broken where Japanese breaks them.
English stays the default. Another language is one more language pack, a
config file anyone can add or edit, with no change to the app's code unless
its script needs one. A text a pack lacks shows in English.

## In scope

- **T5t.1 Messages and the English pack.** The pack format, the `language`
  setting, and a check that finds text no pack holds.
- **T5t.2 Every text from the pack.** The app's own words move out of the
  code, one area at a time, and the English is tightened as it goes (Q13).
- **T5t.3 Japanese text.** Font choice by language, line breaking, and
  widths measured rather than counted.
- **T5t.4 The Japanese pack.** Its glossary, the translation and a second
  pass that checks its meaning.
- **T5t.5 Adding and editing languages.** Files in the config folder add a
  language or change a shipped one, with a "how to add a language" guide.
- **T5t.6 Refusals in the app's words.** Reasons the daemon sends as
  values, worded by the app. The daemon's part needs a gate in its own
  repository (Q7).

## Explicitly out

- The `yori` command line, logs, the automation socket's errors, the docs
  and the website: English.
- What people and programs write: terminal output, chat, git's own output,
  names of machines, sessions, files and branches.
- What an extension draws in its own panel. The app's frame around it
  (permissions, install, warnings) is in scope.
- Right-to-left scripts: they need mirrored layout and a gate of their own.
- Downloading packs, or a gallery of them.
- Translating by machine while the app runs.

## What is there today

Measured on `main` at f59bab5 (0.1.27), by a rough count of string literals
that read as words. Treat the counts as upper bounds.

- **About 2,150 different texts** (14,500 words) are written in the code;
  about 820 of the 2,650 places have values put into them. They include
  internal errors a person rarely or never sees. The model holds many of
  them, returned as finished `String`s.
- **Plurals and grammar are written in code** (`if n == 1 { "" } else
  { "s" }`, "was"/"were", "a viewer"/"an editor").
- **Some code decides by English words**: `label == "Agents"` in the
  section label, `"AGENTS"` when revealing a section, `starts_with("lost
  (kept)")` for a row's height, `starts_with("only an owner of ")` in the
  history, and `contains("changed since it was read")` on the daemon's
  refusal of a save. Each would break without a word when translated.
- **Lines break only at spaces**, in several separate wrap functions.
  Japanese has none, so a sentence breaks wherever the width runs out. The
  sidebar's note counts characters, and a Japanese one is about twice as
  wide as a Latin one.
- **No bundled font has Japanese.** Fallback draws it from installed fonts,
  choosing the region by `LC_ALL`/`LANG`, and only among families with
  "CJK" in their name. macOS and Windows name theirs otherwise, so kanji
  there can come out in Chinese forms.
- **The daemon and client crate send finished English sentences**, some
  hundreds of them, though D27 says the daemon sends values and the client
  words them.
- **Tests click by English label** (about 140 clicks). They keep working,
  because scratch homes get the default, English.
- Input methods already work in the app's fields and terminals.

## Questions

### Q1. What picks the language?

- **Proposal:** The setting `language` in `settings.toml`, default `"en"`
  whatever the system's language is. Settings lists each language by its
  own name (English, 日本語), and the row carries a globe icon so it can be
  found by someone who can't read the rest. The quick start's first card
  has the same choice. It applies at once in every window, with no restart.
- **Alternatives:** A) follow the system's language unless one is picked: a
  Japanese system gets Japanese with no step, but the default is then not
  always English. B) Settings only, not the quick start: a new person
  meets the guide before they know there is a choice.
- **Owner's answer:** English is the default; the rest as proposed
  (2026-12-23).
- **Proven by:** S-196

### Q2. What is a language pack?

- **Proposal:** One TOML file per language, named by its tag (`ja.toml`), the
  format `settings.toml`, `keys.toml` and themes already use. It starts with
  the language's own name and font region, then has a table for each area
  with a line for each text:

  ```toml
  name = "日本語"
  font_region = "JP"

  [share]
  title = "{session}を共有"
  terminals = { other = "{count}個のターミナル" }
  ```

  A text with a count may have a form for each of the language's plural
  forms (English `one` and `other`; Japanese only `other`), chosen by
  Unicode's plural rules (`icu_plurals`, Unicode-3.0, allowed by D11). The
  packs Yori ships are the same files, built in.
- **Alternatives:** A) Fluent's format (the first proposal): richer grammar,
  but a second syntax to learn and several files for each language, against
  the owner's "easy to add and edit". B) English text as the key: fixing an
  English typo drops every translation of it, and one English word can't
  have two translations ("Editor" the role and the program).
- **Owner's answer:** Packs must be easy to add and edit through config files
  (2026-12-23). The format as proposed.
- **Proven by:** the pack's unit tests; S-200

### Q3. How does the code say something?

- **Proposal:** Code makes a **message**: which text, and its values.
  Functions generated at build time from the English pack make them, so a
  missing message or value doesn't compile. A message becomes words only
  when it is drawn, spoken or notified. The model needs no language passed
  in, a notice already on screen changes with the setting, and code can't
  decide by words. What people wrote is a different type from a message.
- **Alternatives:** A) look the words up where they are said today, from a
  language passed down everywhere: smaller edits, but notices already up
  stay in the old language. B) a global current language: the standards
  rule out mutable module-level state.
- **Owner's answer:** As proposed (2026-12-23).
- **Proven by:** S-196, and unit tests that compare messages, not words

### Q4. What if a pack lacks a text?

- **Proposal:** That text shows in English, in a shipped pack as in a
  person's own, and never fails a check or holds a release. So does a
  translation that names a value the English doesn't have. `just languages`
  lists what each shipped pack lacks, for whoever translates next. Only a
  shipped file that isn't valid TOML fails `just check`.
- **Alternatives:** A) a missing text fails the checks (the first proposal):
  never a mixed screen, but every new text waits for its translation.
- **Owner's answer:** Fall back to English; a missing text must not fail a
  release (2026-12-23).
- **Proven by:** S-200, and a unit test with a text missing

### Q5. How do we know nothing was missed?

- **Proposal:** A test-only pack made from the English one that brackets
  and lengthens every message (`⟦Ñéw tàb ···⟧`). Smoke checks open every
  view with it, and any drawn text that is neither bracketed nor a person's
  own fails. The same run finds text that is cut off or overlaps.
- **Alternatives:** A) review by eye: it misses rare dialogs, and new
  English slips in later.
- **Owner's answer:** As proposed (2026-12-23).
- **Proven by:** S-197 for what opens from a pane, and the smoke checks
  `test_language*`, which open the rest

### Q6. How does a person add or edit a language?

- **Proposal:** With a file in the config folder's `languages/`, read and
  watched as `themes/` is, so a save shows at once. A new tag
  (`languages/fr.toml`) adds a language to Settings. A shipped language's tag
  (`languages/ja.toml`) edits it: the file holds only the lines to change,
  and the rest come from the shipped pack, then from English. Settings has
  "Edit language file", which makes the file if there is none, with every
  text and its English beside it as comments, and opens it in the person's
  editor. A bad line is reported with its number and the rest applies.
  **The risk:** a pack holds the words of trust questions ("The codes
  match", "Remove"), so a bad one can mislead in a way a theme can't. Yori
  never fetches one, and Settings marks a language that a person's own file
  changes.
- **Alternatives:** A) shipped packs only, changed by pull request: every
  word is reviewed, but a translator must build the app to see it.
- **Owner's answer:** Yes, added and edited through config files
  (2026-12-23). The details as proposed.
- **Proven by:** S-200

### Q14. Are shipped packs built in, or downloaded?

Raised by the owner, 2026-12-23.

- **Proposal:** Built in. A pack is text: the English is about 14,500 words,
  so on the order of 100 KB a language, less once compressed, against app
  downloads of 19 to 49 MB. Built in, it works offline, always matches the
  app's version and is covered by the app's signature, which matters for
  the words of trust questions. Only the font is big enough to download
  (Q8).
- **Alternatives:** A) downloaded when picked: a fixed translation or a new
  language reaches people without an app release, but it needs hosting,
  signing, matching to each app version and an answer for being offline.
- **Owner's answer:** As proposed (2026-12-23).
- **Proven by:** S-196, with no network

### Q7. What about the daemon's English sentences?

- **Proposal:** Follow D27: the daemon sends the reason as a value and the
  app words it. Raise a gate in the daemon's repository for the refusals a
  person meets in the app: driving, sharing, pairing, files, git and
  worktrees. Japanese doesn't wait for it: as with any text a pack lacks
  (Q4), a refusal not yet sent as a value shows in English, under a line in
  the app's language saying what failed. Rare internal faults and git's own
  output always do.
- **Alternatives:** A) hold the Japanese release until those refusals are
  values: errors are where a person most needs their own language, but it
  ties the release to another repository's. B) the app recognises the
  daemon's sentences and swaps them: breaks with any rewording, and D27
  forbids it. C) the daemon
  translates: it would need each client's language, which D27 also forbids.
- **Owner's answer:** As proposed (2026-12-23).
- **Proven by:** S-199

### Q8. Which font draws Japanese?

- **Proposal:** The system's own Japanese font: Hiragino Sans on macOS and Yu
  Gothic on Windows, which both have, and an installed one on Linux. A Linux
  system with none is offered Noto Sans JP (OFL, D32; regular and medium,
  about 9 MB) when Japanese is picked. The app downloads it once from
  Yori's own releases and checks it against a hash built into the app. The
  app stays in its present language until the font is there, and says why if
  it can't be fetched. The UI's Latin stays Manrope. The pack's font region
  also orders fallback for the rest of the app, terminals included, before
  `LANG`, so kanji take Japanese forms.
- **Alternatives:** A) bundle it on Linux (the first proposal): works
  offline, but every Linux download grows by about 9 MB for a font few of
  them need. B) neither: some Linux systems show boxes.
- **Owner's answer:** As proposed (2026-12-23).
- **Proven by:** S-198 on Linux; a manual check on a Mac and on Windows

### Q9. Who says the Japanese is good?

- **Proposal:** Claude drafts it from the glossary below, then checks it in a
  separate pass that translates the trust, pairing, sharing and removal
  texts back to English and compares the meaning. No native reader has to
  sign it off before the first version. Corrections come as edits to
  `ja.toml`.
- **Alternatives:** A) a native reader's review before release (the first
  proposal): surer, above all for the trust questions, but it waits for a
  person.
- **Owner's answer:** Claude's translation is good to go for the first
  version (2026-12-23).
- **Proven by:** the second pass's report, attached to T5t.4's pull request

### Q10. Which Japanese words and what tone?

- **Proposal:** Sentences in です/ます; buttons and menu items as short nouns
  (削除, 共有). Product, agent and git command names stay in Latin letters.
  Proposed:

  | English | Japanese | | English | Japanese |
  |---|---|---|---|---|
  | machine | マシン | | drive | 操作する |
  | session | セッション | | driver | 操作中の人 |
  | terminal | ターミナル | | watch | 閲覧する |
  | pane | ペイン | | take | 操作を引き継ぐ |
  | tab | タブ | | hand over | 操作を渡す |
  | pin | ピン | | Owner | オーナー |
  | agent | エージェント | | Editor (role) | 編集者 |
  | worktree | ワークツリー | | editor (program) | エディター |
  | Share | 共有 | | Viewer | 閲覧者 |

- **Alternatives:** A) keep the roles and control words in English: exact,
  but these are the words a new person most needs to understand.
- **Owner's answer:** As proposed (2026-12-23).
- **Proven by:** the second pass's report (Q9)

### Q11. How does Japanese text wrap and fit?

- **Proposal:** One wrap function replaces the separate ones and follows
  Unicode's line-breaking rules (UAX #14), so no line starts with 。 or 」.
  Every height comes from measured text. Small spaced capitals apply only
  to scripts that have capitals. A label too long for its place shortens
  with "…" and shows whole in its tooltip.
- **Alternatives:** A) break between any two characters: simpler, and reads
  as careless in Japanese.
- **Owner's answer:** As proposed (2026-12-23).
- **Proven by:** S-198

### Q12. Does Jump anywhere still find English names?

- **Proposal:** Yes. In Japanese it lists Japanese titles and matches the
  Japanese title, the English title and the command's id, so "split" works
  without switching the input method. Ids in `keys.toml` never change.
- **Alternatives:** A) the shown language only: fewer matches, but every
  search needs the input method on.
- **Owner's answer:** As proposed (2026-12-23).
- **Proven by:** S-195

### Q13. In what order does it land?

- **Proposal:** T5t.1 first. Then T5t.2 as one pull request per area, each in
  two steps: the words move exactly as they are, then a commit of its own
  tightens the English (shorter, plainer, one way to say one thing), with a
  before-and-after list for the owner. Trust, pairing, sharing and removal
  texts still say everything they said. The areas: settings and commands;
  sidebar, tabs and pane bar; sharing, presence and chat; machines and
  pairing; files, changes and git; worktrees, history and agents;
  extensions, notices and notifications. T5t.3 runs beside it. The language
  row appears in Settings once every area has moved and Japanese has
  had its second pass (Q9). An
  area with an open feature branch moves after that branch merges.
- **Alternatives:** A) one branch for all of it: one review, but it touches
  most of the app and conflicts with every open branch.
- **Owner's answer:** As proposed (2026-12-23).
- **Proven by:** each area's existing scenarios and smoke checks, unchanged

## Scenarios

Each joins [the catalog](../engineering/scenarios.md) with the task that
writes it.

| Id | Scenario |
|---|---|
| S-196 | A new home is in English under a Japanese system locale; picking 日本語 changes every open window at once, a notice already showing too, and it is still Japanese after a restart |
| S-197 | Every view, menu, dialog and notification opened with the test pack shows no text outside a pack, and none cut off without a tooltip |
| S-198 | On a Linux system with no Japanese font, picking Japanese offers the font and changes the language once it is there; offline it says why and stays in English; there are no missing-glyph boxes, kanji take Japanese forms, and no line starts with a closing mark |
| S-199 | In Japanese, a refused save, a refused drive and a failed pairing each say why in Japanese; git's own words stay as git wrote them |
| S-200 | A new language's file in `languages/` appears in Settings and shows as it is saved; one line in `ja.toml` changes that text alone; a text no pack has is in English; a bad line is reported with its number and the rest applies |
| S-195 | In Japanese, Jump anywhere finds "Split right" by its Japanese title, by "split" and by its id |

## Acceptance

**Signed off by the owner, 2026-12-25** ("Great it works nicely! Lets sign
this off"), after using 0.1.33: T5t.1 to T5t.5, with the owner's own use as
the demo. T5t.6 and S-199 are not part of it: they wait for a gate in the
daemon's repository (Q7), so the gate stays Locked rather than Done.

**First release, 2026-12-25, version 0.1.33**, on the owner's word ("Looks
great lets release") after fifteen screens in both languages. It has T5t.1 to
T5t.5. The stage stays open for T5t.6 and S-199, which wait for a gate in the
daemon's repository (Q7). S-195 to S-198 and S-200 pass. The Japanese had its
second pass (T5t.4), and nobody has looked at 直, 骨 and 刃 on a real Mac or
Windows yet. Of what was there before, S-136 and the smoke checks `idle`,
`splits` and `windows` fail as they did before the stage; the owner has the
three smoke checks fixed in a release after this one (2026-12-24).

The stage is done when all of these hold:

- [x] Each task's design in `docs/designs/` reviewed before it was built
- [ ] Scenarios: S-195 to S-200 pass (`--json` report attached)
- [ ] Every scenario and smoke check from before passes in English, its
      expected words changed only where the owner's list changes them
- [x] The second pass's report on the Japanese pack (Q9)
- [x] Docs updated: `client.md`, `product.md` (language pack, message),
      `app-requirements.md`, `decisions.md`, `THIRD_PARTY_NOTICES.md`, and
      the "how to add a language" guide
- [ ] Owner demo: switching to Japanese and back in a running app, then
      sharing a session and meeting a refusal in Japanese

## Open during build

Questions found while building. Each one blocks the work that depends on it.
The recommendation is the right option, never the built one
([../stage-gates.md](../stage-gates.md), "What a good recommendation
looks like"); what was built while waiting goes in its own column.

| # | Question | Options and recommendation | Built meanwhile | Raised by / date | Owner's answer |
|---|---|---|---|---|---|
| 1 | Is a translation used when it leaves out a value English has, such as the name in "Remove {name}?"? | A) No: English shows and the line is reported. Only a count may be left out, and only in a form that stands for exactly one number (English `one`, never Japanese `other`). B) Yes, and only report it. **A**: a removal that doesn't say what it removes is worse than one in English. | Nothing | T5t.1's design / 2026-12-23 | **A** (2026-12-23) |
| 2 | Where does the font a Linux system may download (Q8, one file of 9.6 MB) stand on Yori's releases? | A) In a prerelease of its own (`fonts-1`), which every app version points at. B) With every app release: each carries the same 9.6 MB again, and an old app's address goes with its release. **A**. | The app asked for A's address; nothing was published | T5t.3's design / 2026-12-24 | **Neither** (2026-12-24): Yori hosts no fonts. The app downloads it from its publisher's repository, at a fixed version, checked against the hash built in |
| 3 | D32 allows the OFL for bundled fonts only. May a font the app downloads have it too? | A) Yes, with its licence beside the file and the font named in the notices. B) No: no Japanese font under another allowed licence is as complete. **A**. | The download, as A | T5t.3's design / 2026-12-24 | **A** (2026-12-24) |
| 4 | "Edit language file" (Q6) opens the person's editor. What if they have none that Yori knows? The catalog has one editor today. | A) What the system opens text files with. B) Say no editor is installed, and where the file is. C) Yori's own viewer, which edits files under pins only. **A**: it works for everyone, in a program they chose. | B, until answered | T5t.5's design / 2026-12-24 | **A** (2026-12-25) |

## Changes to locked answers

| Q | Was | Now | Date | Why |
|---|---|---|---|---|
| Q8 | The font comes from Yori's own releases | It comes from its publisher's repository at a fixed version | 2026-12-24 | The owner doesn't want Yori to host fonts |
| Q13 | The English moves word for word | It moves word for word, then is tightened in a commit of its own | 2026-12-23 | The owner: streamlining some of the text helps as well |
| Q13 | Each area merges to `main` | Everything gathers on `feature/m5t-languages`, brought up to date with `main` as it goes, and merges when it is ready to release | 2026-12-23 | The owner wants it on its own branch until then |
