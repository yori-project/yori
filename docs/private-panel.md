# Private panels in Yori

[M10f](gates/M10f.md) · [API 4 design](designs/panel-approval.md) · [Mac design and threat model](designs/mac-panel.md)

**Development only.** Standalone default app builds hide panels and
Extensions. The following steps require a supported development build
with the explicit `panels` feature or the isolated harness.
The [portable panel experiment](portable-panel.md) needs its own
test catalogue and an independently pinned runner.

## Extensions

Open **Extensions** in Jump anywhere or use the grid beside Add a machine
in the sidebar footer. Search names, descriptions, publishers or GitHub
repositories. Use Tab and Shift+Tab or arrows, Enter and Escape.
Opening this page preserves an active panel. Switching requires explicit
confirmation when unsaved edits could be lost.

- **Discover** shows the current authenticated catalog. Select a result
  to see release notes, inert README content, permission requests and
  screenshots. Use Next and Previous on a small screen.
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
In Jump anywhere choose **Private panel**. In the repository field,
type or paste `https://github.com/yori-project/yori-notebook-plugin`
with Yori’s paste shortcut (⌘V on Mac). A paste replaces the whole field.
Mixed case and a single trailing slash are accepted. Check the URL, then
choose **Review release**. Check the repository, version, team and signed
release fingerprint. Unlisted releases require **Install anyway**.
This build has no published Notebook release. A missing release stops
review. The app also needs a provisioned independent sandbox probe and policy key.

- Choose **Allow private storage** to autosave locally. Otherwise edits
  live only in memory until removal or window close. **Hide** keeps the
  session. Each new session asks again. To restore earlier private drafts,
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
  in memory and freezes the last private save. Confirm before discarding
  these changes. A project name or visible terminal selection needs a
  separate grant and explicit confirmation for each new note. Past shares
  cannot be recalled. There is no sync.

The Mac app uses a per-identity Keychain key and one encrypted writer at
a time. Losing the key can make drafts unrecoverable. Removal preserves
encrypted saves. Use **Check latest** to review a replacement. A changed team, publisher key or repository
has a different vault. Incompatible earlier snapshots remain untouched.
A worker failure keeps the last visible inputs available for recovery.

On a change of editor or Hide, the host cancels an unfinished input method
composition. If the origin of later text is uncertain, Yori keeps it out
of the terminal and the panel. A local notice says **Input not sent**.
Start a new composition with visible marked text and confirm it, then
direct commits work again. If your input method commits immediately,
use regular keys or switch to a composing input method to complete this
step. Dismissing the notice cannot authorize an uncertain commit.
Hide the panel before requesting an automation screenshot.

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
