# Private panels in Yori

[M10f](gates/M10f.md) · [API 4 design](designs/panel-approval.md) · [Mac design and threat model](designs/mac-panel.md)

The 0.1.28 desktop candidate includes Extensions on Apple silicon
Macs and x86-64 Linux. Linux requires Bubblewrap and support for user
namespaces. If isolation is blocked, the extension stays closed.
Windows, ARM Linux and plain Cargo builds keep Extensions hidden.
No extension is installed automatically.

## Extensions

Choose **Settings → Extensions** beside Machines. In narrow windows
use the section menu. **Extensions** in Jump anywhere and
`extensions.open` take you to the same section. Search by name,
description, publisher or GitHub repository. Use Tab and Shift+Tab or
arrows to move, Enter to select and Escape to go back. At the list,
Escape closes Settings. A line under the search field appears only when
the catalog isn't current, and says why.

Everything up to a running extension happens on its page here: the
review, its permissions, installation, a failure and removal. When it
opens, Settings closes and it takes its place at the right of the window
under its own name. Nothing else is ever shown there. If you leave the
page while it is still opening, it appears when it is ready, without
taking the keys. Leaving during a review ends the review.

Browsing preserves a running extension. Leaving the section clears the
search and restores the extension's previous visibility. Replacing a
running extension still requires confirmation.

Jump anywhere lists each installed extension by name. Choosing one brings
it back if it is running, even hidden. Otherwise it opens its review,
since permissions start off each time. `extensions.open` with an
extension's repository URL does the same.

- **Discover** shows the current authenticated catalog. Select a result
  to open its page: its name with its source and review beside it, its
  publisher, version and repository, then its screenshots, permission
  requests, release notes and inert README. The page scrolls; Up, Down,
  Page Up, Page Down, Home and End scroll it too. Choose a screenshot to
  see it large: the arrows step through them, Escape or a click closes
  it. **←** or Escape goes back to the list.
- **Installed** offers review and reopening, removal with local private
  data retained, and **Check latest** for a direct GitHub update.
  **Updates** shows newer compatible listings. A replacement requires
  fresh review and grants. An unsuccessful launch preserves the prior
  index and private snapshot.
- **Official** identifies Yori maintenance. **Community** identifies
  other listings. Only **Approved** indicates exact release review.
  An unapproved release needs explicit consent and current signed policy.
  Blocks cannot be overridden by using **Install from URL**. A blocked
  version can be removed or checked for a newer safe release.
- **Report** previews the public fields. Choose Bug or Listing, then
  edit and submit the issue yourself in the browser. **Security** opens
  private reporting only. No note, diagnostics or terminal content is sent.

Use `just registry-proof` for the offline Linux scratch walkthrough.
See [registry checks](registry-verification.md) and the
[design](designs/registry.md).

## Use Notebook

The Apple silicon app owns installation, execution, rendering and storage.
No installation on a terminal machine is needed.
Choose **Settings → Extensions → Install from URL**. In the repository field,
type or paste `https://github.com/yori-project/yori-notebook-plugin`
with Yori’s paste shortcut (⌘V on Mac). A paste replaces the whole field.
Mixed case and a single trailing slash are accepted. Check the URL, then
choose **Review release**. Check the repository and version, and under
**Details** the team and signed release fingerprint. Unlisted releases require **Install anyway**.
This build has no published Notebook release. A missing release stops
review. The app also needs a provisioned independent sandbox probe and policy key.

- Choose **Allow saving on this device** to autosave locally. Otherwise
  edits live only in memory until removal or window close. **Hide** keeps the
  session. Each new session asks again. To restore earlier drafts,
  choose the same publisher and repository and allow storage again.
- Enter a title, Tab to the body and use Enter for a new line. Search
  titles and bodies with **Find** or Enter in **Search notes**. Clear
  the search and choose **Find** again for all records. **Board** and
  **List** use the same notes.
- Select a card or use **New note**. Drag a card to another column,
  click the move button or press Ctrl+Left/Right. Choose **Columns** on
  the **Board** header to add a third column or rename the selected
  card’s column. **Back** keeps an unfinished name. Use **Next** and
  **Previous** to navigate shorter windows.
- **Trash** keeps the record. **Undo trash** restores the last trashed note
  in its original column. Capacity is 32 records including trash, 256
  UTF-8 bytes per title and 8192 per body. If an edit exceeds the
  limit, click the field again to keep the unchanged text and continue.
- **Capture failed** means the notebook is full. No shared text was
  imported. Edit an existing note manually. Undo can free one slot only
  if the current record is an untouched blank created by trashing the
  last visible note. A retry always requires a new confirmation.
- While a panel is busy, wait for its reply. If prompted, refocus the
  intended input and retype. The host cannot safely forward text to an
  input that might now represent a different note.
- **Access** can revoke each grant. Revoking storage retains edits
  in memory and freezes the last save. Confirm before discarding
  these changes. A project name or visible terminal selection needs a
  separate grant and explicit confirmation for each new note. Past shares
  cannot be recalled. There is no sync.

Use **Check latest** to review a replacement. A changed team, publisher
key or repository has different saved data. Incompatible earlier
snapshots remain untouched.
A worker failure keeps the last visible inputs available for recovery.

On a change of editor or Hide, the host cancels an unfinished input method
composition. If the origin of later text is uncertain, Yori keeps it out
of the terminal and the panel. A local notice says **Input not sent**.
Start a new composition with visible marked text and confirm it, then
direct commits work again. If your input method commits immediately,
use regular keys or switch to a composing input method to complete this
step. Dismissing the notice cannot authorize an uncertain commit.
Hide the panel before requesting an automation screenshot.

## Where a panel's data is kept

With permission, Yori saves a panel's data on this device, on Mac and
Linux alike. The app writes it and the panel never sees a file. Each
publisher, repository and plugin has its own, and only one window writes
at a time.

- **New data** is an ordinary file, `notes.json` in a `panel-data-…` folder
  of the app's home. Other plugins and other accounts on the machine cannot
  read it. Programs that run as you can, and your backups include it.
- **Data saved by an earlier version** on a Mac is encrypted with a
  Keychain key. It stays encrypted, in its `panel-vault-…` folder, and its
  panel keeps using it. Without its key it cannot be opened.
- **Removal** keeps saved data. Installing the same plugin from the same
  publisher and repository finds it again.
- **Cannot check for saved data** means that a folder in the app's home
  cannot be read. Yori stops, so that it never starts afresh beside data it
  could not see. Give your account access to its app home and try again.
- **Saved data exists twice** can follow from running an older version of
  the app after a newer one. Neither is changed. Move the folder you don't
  want out of the app's home, and keep it until you are sure.

## Move from a native panel

A publisher can replace a native panel with a portable one that has the
same key. Yori asks before it moves you, even if you have no notes.

- **Move and bring my notes** opens the new panel with a copy.
- **Move and copy my notes unencrypted** appears instead when the native
  notes are encrypted. The copy is an ordinary file.
- **Move and start without notes**, or **keep earlier portable notes**,
  leaves the native notes where they are.

The native notes are never changed or removed. If you bring them over
earlier portable notes, those are kept as a copy in the same folder. A
panel from another publisher key never gets any of it.

## Verification on dev

See the [21 December review](panel-continuity.md) for the observer and input checks.

See the [API 4 verification report](panel-verification.md) for results and remaining native checks.

**Fixture** identifies a controlled response serving a compiled, locally
pinned Notebook from [test assets](../crates/app/tests/fixtures/README.md).
It never uses Keychain or real notes. On a private display use
`just panel-try` to start a scratch, daemonless app. Close the window to
discard the test notes. On Linux x86-64 require Bubblewrap at
`/usr/bin/bwrap`, user namespaces, seccomp, sealed anonymous files and
close_range. On Apple silicon the same mandatory Mac launcher and denial
probe apply in fixture mode.

On Linux run `just panel-proof` for an automated scratch example. In one
app process it edits a multiline note, moves the card, removes the
fixture with confirmation and opens **Test results**. It filters to the
failed parser check, expands and collapses the detail, then hides the
panel. See `target/panel-proof/proof.json` and the PNGs. The remote-only
app can show a connected synthetic local entry. The proof checks zero
remote machines and panes, scans the scratch daemon home for sockets
and inspects the app's descendants independently. It hashes the running
image at both ends. No terminal session is opened.

Run `just panel-demo` on dev with Xvfb and a compatible yori on PATH.
S-090 runs two apps and three scratch machines. It edits a multiline note,
switches to a shared terminal, verifies a separate viewer receives only
terminal input and checks a delayed composition after Hide. Inspect
`target/scenarios/S-090` and the installation, Notebook and viewer images
in `target/panel-demo`. The notes are invented. The fixture uses a synthetic
storage key only in the scratch home.
The daemonless proof also changes signed approval responses, refuses
permissions, revokes storage, reopens, checks offline approval and restarts
the app to verify the last authorised draft. S-090 exercises selection,
project transfer, a delayed click after switching machines and revocation.

## Distribution boundary

Read the [operator and package guide](../crates/app/panels/README.md).
The app asks GitHub for the latest stable release once on initial review.
It uses the target manifest and asset under the exact tag. No GitHub
response can choose the approval endpoint or sandbox probe. HTTPS uses
native roots, no proxy or credentials and a 15 second timeout per request.
Only asset requests allow one redirect to the GitHub release asset host.
The limits are 32 KiB of headers, 1 MiB of GitHub metadata, 256 KiB per
signed object and 2 MiB of executable. Cached executables and signed
manifests must verify before reuse. Approval is checked again on every
review. No unlisted consent can override failed publisher verification.

The Mac resident memory monitor
samples every 40 ms. It cannot guarantee a hard allocation limit between
samples. Both platforms enforce a five-second response deadline,
100 ms of CPU per idle interval and an emergency one-hour CPU ceiling.
See [CPU supervision](panel-cpu.md) for startup, monitoring and cleanup.

## Native panel API 4

Follow the [reviewed design](designs/panel-approval.md) and the standalone
Rust project's `docs/panel-v4.md` with starter and results examples.
API 4 uses strict, bounded JSON over stdin and stdout. The app supplies
an opening snapshot, typed submit, board move or confirmed one-shot
transfer. The guest chooses plain text, headings, sections, inputs, actions, lists,
columns and a board. It must echo restored drafts exactly. It has no
session protocol, clipboard, file, key, command or network API.
