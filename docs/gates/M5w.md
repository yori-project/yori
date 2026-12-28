# Gate M5w: Sidebar file context menu and rich file viewer

Status: **Locked** (2026-12-27)
Owner sign-off: the owner, 2026-12-27 (locked as proposed; confirmed moving the machine-row eye button to right-click, Preview/Source toggle, and removing the 8 MiB read cap)

See [../stage-gates.md](../stage-gates.md) for how gates work.

## Goal

A person browsing any owned machine's files in the sidebar can right-click
(or Control-click on macOS) a machine, pin, folder, or file row to create new
files and folders, rename or delete entries (with explicit confirmation),
toggle hidden files and folders (moving the eye toggle off the machine header
row), refresh listings, copy paths, pin/unpin folders, or open a terminal
there; drag files and folders around inside the sidebar tree to move them;
and drag OS files from their desktop into the app to view them or onto a
sidebar folder to copy/upload them there (local or remote). Clicking a file
path printed in any terminal/TUI opens that file directly in Yori's file
editor (at its line and column when present). Opening a raster image, SVG, or
Markdown file in the file viewer renders it natively—with zoom, pan,
checkerboard transparency, and live Preview/Source toggles for SVG and
Markdown—instead of showing a plain "Binary file" notice or raw source only.

## In scope

- Roadmap tasks:
  - **T5w.4 Sidebar right-click context menu & hidden-files relocation:**
    remove the hidden-files eye button from the machine header row, add a
    sidebar context menu tailored per row kind (machine, pin, folder, file),
    inline text input for New file / New folder / Rename, and confirmation
    prompts for Delete backed by the daemon's `"file-ops"` RPCs.
  - **T5w.5 Raster image & SVG file viewer:** off-thread magic-byte image
    decoding (PNG, JPEG, WebP, GIF, BMP, ICO) and bounded `resvg` SVG
    rendering onto GPU textures with checkerboard transparency, Fit/zoom/pan
    controls, pane-bar metadata, and a Preview/Source toggle for SVG files.
  - **T5w.6 Markdown preview in the file viewer:** CommonMark + GFM parsing
    and native GPU scene rendering (headings, wrapped paragraphs, inline
    emphasis/code/strikethrough, syntax-highlighted fenced code blocks,
    blockquotes, lists/task lists, tables, rules, clickable links) with a
    Preview/Source toggle synced with inline edits.
  - **T5w.7 Sidebar drag-and-drop move & OS file drop:** drag files and
    folders within a machine's sidebar tree to move them via `RenamePath`;
    drag external OS files/folders into the main app area to view them, or
    onto a sidebar folder/pin/machine row to copy/upload them via
    `WriteFile { create_new: true }` and `CreateFolder`.
  - **T5w.8 Clickable file paths in terminal panes (TUI):** ⌘-click (macOS) /
    Ctrl-click (Linux/Windows) on plain-text file paths (with optional
    `:line[:col]` or `:line-end_line`) and OSC 8 `file://` hyperlinks in
    terminal output to open the file in Yori's own file editor.

## Explicitly out

- Cross-machine sidebar drag-and-drop move (moving across two different
  machines is refused cleanly rather than copying and deleting the source).
- Multi-select batch delete/move in the sidebar tree.
- Animated GIF playback loop (first frame is shown, with frame count noted in
  the pane bar).
- Editing raster images (crop, draw, annotate).
- PDF, audio, video, or CSV table viewers.
- Remote image fetching inside Markdown (`![](https://...)`) — Markdown
  preview never makes network requests (D35 / privacy); local/relative image
  embedding in Markdown is out unless requested.
- Syncing sidebar context menu preferences or viewer zoom state across
  devices.

## Questions

### Q1. Moving "Show / hide hidden files" off the machine row

Currently the hidden-files eye button sits on each owned machine's header row
in the sidebar (visible when its folders or any pin are open). Where should
the toggle live now?

- **Proposal:** Remove the eye icon button from the machine row completely so
  the row stays uncluttered. Put **"Show hidden files"** / **"Hide hidden
  files"** (reflecting that machine's current state) in the sidebar
  right-click context menu for that machine's rows (machine, pin, folder, and
  file rows). Keep the existing `folder.hidden` command in Jump anywhere
  (`⌘K`) and keep per-machine persistence in `layout.json` unchanged.
- **Alternatives:**
  - A) Keep the eye button on the machine row *and* add it to the right-click
    menu — leaves the clutter the owner asked to move out.
  - B) Make hidden-files visibility per-folder instead of per-machine —
    fragments state and breaks `layout.json` / `folder.hidden` simplicity.
- **Owner's answer:** Confirmed: move the eye button off the machine header row into the sidebar right-click menu (owner, 2026-12-27).
- **Proven by:** S-233 and updated sidebar smoke check (`tests/smoke/part2.rs`).

### Q2. Sidebar context menu actions per row kind

Which actions appear when right-clicking each kind of sidebar row, and what
happens on shared machines or older daemons?

- **Proposal:** Reuse Yori's `menu_look::card` menu styling (same card,
  padding, row height, hover/keyboard selection, dividers, Escape/outside-click
  dismissal, and macOS Control-click support as the pane menu). Only owned
  machines show file-tree actions (shared machines under "Shared with you"
  have no folder tree and show no file-mutation menu):
  - **Machine row (owned):**
    - Show folders / Hide folders
    - Show hidden files / Hide hidden files
    - *(divider)*
    - New file… *(in `~`)*
    - New folder… *(in `~`)*
    - Refresh folders
    - *(divider)*
    - New terminal in `~`
    - Copy path
  - **Pin row:**
    - Show files / Hide files
    - Show hidden files / Hide hidden files
    - *(divider)*
    - New file… *(in pin's folder)*
    - New folder… *(in pin's folder)*
    - Refresh
    - *(divider)*
    - New terminal here
    - Open in editor
    - Copy path
    - Unpin
  - **Folder row:**
    - Expand / Collapse
    - New file… *(inside this folder)*
    - New folder… *(inside this folder)*
    - *(divider)*
    - Rename…
    - Delete…
    - *(divider)*
    - Show hidden files / Hide hidden files
    - Refresh
    - *(divider)*
    - New terminal here
    - Pin folder / Unpin folder
    - Copy path
  - **File row:**
    - Open
    - New file… *(in parent folder)*
    - New folder… *(in parent folder)*
    - *(divider)*
    - Rename…
    - Delete…
    - *(divider)*
    - Show hidden files / Hide hidden files
    - Refresh
    - *(divider)*
    - Open in editor
    - Copy path
  - **Older daemon (lacking `"file-ops"` capability):** `New file…`,
    `New folder…`, `Rename…`, and `Delete…` remain visible but **dimmed**,
    with a tooltip explaining that the machine's daemon must be updated.
  - **Offline / unreachable machine:** mutation items are dimmed with the
    machine's reachability note.
- **Alternatives:**
  - A) Hide mutation items silently on older daemons — confusing when a user
    wonders why New file / Rename vanished on one remote host.
  - B) Omit Copy path / New terminal / Pin from the context menu because they
    also exist as hover buttons — forces users to remember which actions are
    hover-only vs right-click-only, especially if they customised `actions.toml`
    to hide default hover buttons.
- **Owner's answer:** Approved as proposed (owner, 2026-12-27).
- **Proven by:** S-233, S-234, and sidebar menu unit tests.

### Q3. Inline UX for New file, New folder, and Rename

How does a person type the name when creating or renaming an entry, and what
happens on validation errors or success?

- **Proposal:** **Inline text field in the sidebar tree** (matching the
  existing inline rename field for pin groups):
  - **New file / New folder:** Automatically shows/expands the target folder
    if collapsed, places a temporary inline input row with a file or folder
    icon inside that folder, and focuses it. `Enter` submits to the daemon;
    `Escape` or clicking outside cancels without touching disk.
  - **Rename:** Replaces the row's label with a focused inline text input
    pre-filled with the current name. For regular files with an extension
    (e.g. `notes.md`, not dotfiles like `.env`), pre-select the stem before
    the last `.` so typing replaces the base name without losing the
    extension; for folders and dotfiles, select all.
  - **Validation & daemon refusals:** Client-side rejects empty names, `.`,
    `..`, or names containing `/` or NUL before sending. If the daemon
    refuses (e.g. structured `AlreadyExists` or permission error), keep the
    inline field open with the localised reason shown so the user can edit
    the name rather than losing what they typed.
  - **On success:**
    - `New file`: refresh the parent folder and open the new file in a
      focused viewer/editor tab immediately.
    - `New folder`: refresh the parent folder and expand the new folder.
    - `Rename`: refresh the parent folder; if an open viewer tab points to
      the renamed file (or a file inside a renamed folder), update that
      viewer tab's path and title in place. If a pin pointed to a renamed
      folder, leave pin updates out unless the user re-pins (daemon's
      "missing" indicator already handles moved pins honestly).
- **Alternatives:**
  - A) Modal dialog box for entering names — heavier than an inline tree
    field and breaks visual context in the folder tree.
  - B) Don't auto-open newly created files — adds an extra click every time
    someone creates a file to write in it.
- **Owner's answer:** Approved as proposed (owner, 2026-12-27).
- **Proven by:** S-233, S-234, S-235.

### Q4. Confirmation and open-tab behaviour for Delete

How does Delete satisfy Yori's UX rule (*"Nothing destructive without saying
so"*) and interact with open viewer tabs?

- **Proposal:**
  - Always open Yori's confirmation `Prompt` before sending `DeletePath`,
    naming both the entry and machine:
    - File or symlink: *"Delete `{name}` on `{machine}`? This cannot be
      undone."* (button: `Delete`).
    - Folder: *"Delete folder `{name}` and everything inside it on
      `{machine}`? This cannot be undone."* (button: `Delete folder`).
  - For folders, send `DeletePath { recursive: true }` once confirmed (the
    prompt explicitly warns that everything inside will be deleted).
  - **Open viewer tabs:** On successful delete, close any clean viewer tab
    showing the deleted file (or a file inside the deleted folder). If a
    matching viewer tab has **unsaved edits**, keep it open and mark it
    dirty/changed so the user never loses unsaved work unexpectedly.
  - Refresh the parent folder listing on success and collapse any expanded
    tree state under a deleted folder.
- **Alternatives:**
  - A) Try `recursive: false` first and show a second confirmation if
    `NotEmpty` — safer for accidental clicks on non-empty folders, at the
    cost of two sequential prompts.
  - B) Close even dirty viewer tabs on delete — risks losing unsaved edits.
- **Owner's answer:** Approved as proposed (owner, 2026-12-27).
- **Proven by:** S-235.

### Q5. Daemon dependency (stated in words, per cross-repo rule)

What does the app need from the daemon and client crate?

- **Proposal:** The app needs the `"file-ops"` capability and typed client
  methods (`create_file`, `create_folder`, `rename_path`, `delete_path`, and
  `create_new` on `write_file`), structured `AlreadyExists` and `NotEmpty`
  errors, and a capability check so the app can dim unsupported items on
  older daemons. During joint development before release, the worktree may
  temporarily patch the local client/proto crates; before release, it takes
  the published crate versions from crates.io.
- **Alternatives:** Implement file creation/rename/delete in the app via
  `Exec` — violates D27.
- **Owner's answer:** Approved as proposed (owner, 2026-12-27), plus unbounded `ReadFile` (`max_bytes = 0`) and streamed `WriteFile` for `"file-ops"` daemons.
- **Proven by:** `just check` and S-233–S-235.

### Q6. Raster image formats, dependencies (D11), and security bounds

Which raster image formats are supported, which crates decode them, and what
safety limits protect the app from corrupt or malicious files?

- **Proposal:**
  - **Formats:** PNG, JPEG, WebP, GIF (first frame; animated GIFs note frame
    count in the pane bar), BMP, and ICO.
  - **Dependency (D11):** Add the pure-Rust `image` crate (MIT OR Apache-2.0,
    pinned exact version, `default-features = false`, enabling only `png`,
    `jpeg`, `webp`, `gif`, `bmp`, `ico`), verified clean by `cargo deny`.
  - **Detection:** Sniff by magic bytes first (with extension hint for ICO,
    which shares weak magic bytes), independent of the NUL-byte binary check.
  - **Bounds & off-thread decoding:**
    - On `"file-ops"` daemons, read image files without the legacy 8 MiB
      `MAX_READ` cap (`max_bytes = Some(0)`). On older daemons that cut a
      file past 8 MiB (`cut == true`), refuse partial decoding with *"Image
      cut at 8 MB by older daemon; update daemon to preview full image"*.
    - Decode on the worker/bridge thread (never blocking UI frames).
    - Enforce pre-allocation dimension limit of **16384 × 16384 px** and
      decoded RGBA memory limit of **256 MiB** (using `image::Limits` so
      decompression bombs fail before allocation without rejecting normal
      high-resolution photos).
    - Corrupt or unsupported files display *"Couldn't decode image: …"*
      cleanly without crashing or rendering binary garbage.
    - Keep `MAX_VIEWERS` (32) eviction releasing GPU textures immediately
      when a viewer tab closes or is evicted.
- **Alternatives:**
  - A) Decode PNG only using the already-present `png` crate — leaves out
    JPEG, WebP, GIF, BMP, ICO, which users commonly open.
  - B) Add separate decoder crates one by one (`zune-jpeg`, `image-webp`,
    `gif`, etc.) — duplicates limit checking and format dispatch.
- **Owner's answer:** Approved as proposed with no 8 MiB read cap for `"file-ops"` daemons (owner, 2026-12-27).
- **Proven by:** Unit tests for magic-byte sniffing, bomb/dimension/size
  limits, corrupt-file handling, and S-236.

### Q7. Image viewport interaction, GPU rendering, and pane bar

How are raster images and rendered SVGs displayed and controlled in the
viewer?

- **Proposal:**
  - **Rendering:** Upload decoded BGRA8888 pixels to a dedicated wgpu texture
    store (or non-colliding surface id namespace sharing `Item::Surface`'s
    smooth-sampled quad pipeline) so images composite cleanly inside rounded
    panes, under overlays/menus, and inside automation screenshots.
  - **Transparency:** Draw a subtle theme-aware checkerboard behind the image
    bounds for formats that support alpha (PNG, WebP, GIF, ICO, SVG).
  - **Zoom & Pan:**
    - Default mode: **Fit** (fits within the pane with padding, preserving
      aspect ratio, capping initial fit at 100% so small 32×32 icons aren't
      blown up blurry unless the user zooms in).
    - Step zoom (`25%`, `50%`, `75%`, `100%`, `150%`, `200%`, `300%`,
      `400%`, `800%`) via pane-bar `-` / `%` / `+` controls, `⌘+` / `⌘-` /
      `⌘0` (`Ctrl+Shift+…` on Linux/Windows), or `Ctrl`/`Cmd` + scroll wheel.
    - When zoomed larger than the pane, dragging with the mouse or scrolling
      pans smoothly clamped to the image bounds; clicking the zoom pill or
      pressing `⌘0` toggles between **Fit** and **100%**.
  - **Pane bar:** Show format (`PNG`, `JPEG`, `SVG`, …), natural dimensions
    (`1920 × 1080`), file size (`245 KB`), and zoom controls (`-`, `Fit` /
    `150%`, `+`).
- **Alternatives:**
  - A) Fit-only with no zoom or pan — frustrating for inspecting screenshots,
    diagrams, or small icons.
  - B) Upscale tiny images to fill the whole pane in Fit mode — makes 16×16
    and 32×32 icons look blurry on open.
- **Owner's answer:** Approved as proposed (owner, 2026-12-27).
- **Proven by:** Viewer image viewport unit tests and S-236.

### Q8. SVG preview & Source toggle

How should `.svg` files be rendered, bounded, and edited?

- **Proposal:**
  - Render `.svg` files with `resvg = "=0.49.0"` (already in `Cargo.toml`
    with `default-features = false` — zero network access, zero external
    image/script loading).
  - **SVG `<text>` elements:** Decide whether to keep `resvg`'s
    `default-features = false` (no `<text>` rendering, zero fontdb coupling)
    or enable `resvg`'s `text` feature using Yori's existing `fontdb` so
    diagrams/flowcharts with text labels render their text. **Proposal:**
    Enable `resvg`'s `text` feature wired to Yori's already-loaded bundled/UI
    fonts (never external URLs or system-font network fetches) so SVG
    diagrams with labels actually show text; keep `model/icon.rs` on strict
    no-text bounds for program marks.
  - **Bounds:** Separate viewer SVG bounds from `model/icon.rs`'s small-icon
    bounds: up to **2 MiB** source bytes, **10,000** elements, bounded
    clip/filter/mask complexity, rasterised at current zoom × device scale
    capped at **4096 px** per side (re-rasterising cleanly when zoom changes).
    If an SVG exceeds bounds or fails to parse, fall back cleanly to Source
    mode with a clear notice in the pane bar.
  - **Preview / Source toggle:** Open `.svg` in **Preview** mode by default,
    with a `Preview` / `Source` pill button in the pane bar (and
    `viewer.toggle-preview` command). Switching to **Source** exposes the
    full editable syntax-highlighted XML view; switching back to **Preview**
    renders the current buffer (including unsaved edits!).
- **Alternatives:**
  - A) Keep `resvg` with `text` disabled — architecture diagrams and Mermaid
    SVGs would appear with blank boxes and missing labels.
  - B) Open `.svg` in Source mode by default — makes clicking an SVG feel
    inconsistent with clicking a PNG.
- **Owner's answer:** Approved as proposed: Preview/Source toggle confirmed (owner, 2026-12-27).
- **Proven by:** SVG bounds unit tests and S-237.

### Q9. Markdown preview & Source toggle

How should `.md` / `.markdown` files be parsed, rendered, and toggled with
the inline editor?

- **Proposal:**
  - **Dependency (D11):** Add `pulldown-cmark` (MIT, pure Rust, pinned exact
    version, `default-features = false`), enabling CommonMark + GFM tables,
    strikethrough, and task lists (`Options::ENABLE_TABLES |
    ENABLE_STRIKETHROUGH | ENABLE_TASKLISTS`).
  - **Native GPU rendering:** Lay out and render Markdown directly onto
    Yori's `Scene` using theme colours and Yori's `Fonts` (proportional UI
    font for prose/headings, monospace font for code):
    - Headings H1–H6 (scaled sizes, subtle divider under H1/H2).
    - Word-wrapped paragraphs with inline bold, italic, bold-italic,
      strikethrough, inline code pills, and styled clickable links (opening
      via Yori's existing safe link opener; hover shows URL tooltip).
    - Fenced code blocks in a rounded surface card, syntax-highlighted using
      Yori's existing `tree-sitter` highlighter (when the fence language is
      known).
    - Blockquotes (accent left bar + muted tint), unordered/ordered lists
      (nested), task-list checkboxes (`[ ]` / `[x]`), horizontal rules, and
      GFM tables with header styling and cell borders.
    - Vertical scrolling, text selection / copy, and `viewer.find` support
      (or find switches/searches blocks; at minimum scrolling + clickable
      links + find across rendered text).
    - Zero external network requests: image syntax `![alt](url)` renders an
      inline alt-text badge rather than fetching remote URLs.
  - **Preview / Source toggle:** Open `.md` / `.markdown` files in
    **Preview** mode by default (or Source? Proposal: **Preview** default,
    with a prominent `Preview` / `Source` toggle in the pane bar and
    `viewer.toggle-preview` command). Unsaved edits in Source mode reflect
    live when toggled back to Preview; unsaved-dot and `⌘S` save work in both
    modes. Clicking a task-list checkbox stays read-only in Preview (edit in
    Source) so preview never silently mutates files.
- **Alternatives:**
  - A) Open `.md` in Source mode by default — requires an extra click to
    read READMEs and design docs.
  - B) Render Markdown in an embedded WebView — heavy, breaks theme/font
    consistency and offline/sandbox simplicity.
- **Owner's answer:** Approved as proposed: Preview/Source toggle confirmed (owner, 2026-12-27).
- **Proven by:** Markdown layout/parsing unit tests and S-238.

### Q10. Language packs and test/automation updates

How are all new strings localised and verified?

- **Proposal:** Add every new context-menu label, inline-field placeholder,
  confirmation prompt, tooltip, refusal reason, and viewer notice to both
  `crates/app/languages/en.toml` and `crates/app/languages/ja.toml` (D36),
  passing `just languages`. Update `tests/smoke/part2.rs` (which currently
  asserts the machine-row eye icon label) to verify hidden-files toggling via
  the sidebar context menu and `folder.hidden`, and expose sidebar context
  menu + viewer mode/image/markdown fields in `state` JSON for scenarios.
- **Alternatives:** None (D36 requires every user-visible string in packs).
- **Owner's answer:** Approved as proposed (owner, 2026-12-27).
- **Proven by:** `just languages`, `just app-smoke`, and S-233–S-241.

### Q11. Dragging files and folders inside the sidebar to move them

How should dragging a file or folder row in the sidebar behave?

- **Proposal:**
  - **Gesture:** Pressing and holding left-click on a file or folder row and
    dragging past 4 px lifts it into a `Drag::Entry` move (clicks below 4 px
    continue to open the file or toggle the folder on release, matching
    `Drag::Pin`).
  - **Valid drop targets (same owned machine only):**
    - Dropping onto a **folder row** moves the entry into that folder.
    - Dropping onto a **file row** moves the entry into that file's parent
      folder (so dropping anywhere in a folder's file list lands in that
      folder cleanly).
    - Dropping onto a **pin row** moves into that pin's folder; dropping onto
      the **machine row** moves into `~`.
  - **Visual feedback & invalid drops:** Highlight the resolved destination
    folder row with the accent drop outline (matching `pin_row`'s drop
    outline). Dropping onto the entry's own current parent folder is a silent
    no-op; dropping a folder onto itself or one of its own descendants, onto
    a different machine, or onto an older daemon without `"file-ops"` shows
    no valid drop highlight and refuses cleanly with a notice if dropped.
  - **Execution & tab sync:** Sends `RenamePath { from, to }` (atomic
    no-clobber: if a file/folder with that name already exists at the
    destination, the daemon returns `AlreadyExists` and the app shows a clear
    notice without overwriting). On success, refreshes both source and
    destination folders and updates any open viewer tabs whose path was
    moved.
- **Alternatives:**
  - A) Allow cross-machine sidebar drags by copying and deleting the source —
    non-atomic across hosts and risks data loss if interrupted.
  - B) Prompt to overwrite on name collision during drag — adds modal
    friction for an accidental drop; refusing with `AlreadyExists` is safer.
- **Owner's answer:** Approved as proposed (owner, 2026-12-27).
- **Proven by:** S-239 and sidebar drag-drop unit tests.

### Q12. Dragging external OS files into the app (to view) and into the sidebar (to add)

What happens when a user drags files or folders from Finder / their OS file
manager onto Yori's window (`HoveredFile` / `DroppedFile`)?

- **Proposal:**
  - **Drop onto the sidebar (owned machine row, pin row, folder row, or file
    row):**
    - While hovering, highlight the target folder/pin/machine row with the
      accent drop outline.
    - On drop, copy/upload the dropped local file(s) — and dropped folders
      recursively (bounded to 500 entries and 256 MiB total, skipping symlinks
      so external targets are never exfiltrated) — into the target folder on
      that machine (local or remote!) using `CreateFolder` and
      `WriteFile { create_new: true }`.
    - **Collision handling:** Never silently overwrite. If a dropped item's
      name already exists in the destination folder (`AlreadyExists`), refuse
      that item and report it clearly (leaving the existing file untouched),
      and refresh the target folder once done.
    - Dropping onto a shared machine or an older daemon without `"file-ops"`
      refuses cleanly with a notice.
  - **Drop onto the main app area (outside the sidebar — pane area, viewer,
    tab strip, or empty workspace):**
    - Opens each dropped regular file directly in Yori's file viewer (using
      the local machine's daemon on macOS/Linux, or direct local read-only
      viewer in daemonless mode on Windows).
    - Dropping a folder onto the main area (outside the sidebar) shows a
      brief hint *"Drop folders onto the sidebar to add them"* rather than
      failing cryptically.
- **Alternatives:**
  - A) Dropping an OS file onto a terminal pane pastes its shell-escaped path
    or uploads via `Put` instead of opening the viewer — conflicts with the
    owner's request to drag files into the app to view them; could be offered
    behind Shift-drop later if desired.
  - B) Auto-rename colliding dropped files (`photo (2).png`) instead of
    refusing — silently creates duplicate copies on accidental double-drops.
- **Owner's answer:** Approved as proposed (owner, 2026-12-27).
- **Proven by:** S-240 and external-drop unit tests.

### Q13. Opening file paths from terminal / TUI output in Yori's file editor

How are file paths detected and opened when interacting with a terminal pane?

- **Proposal:**
  - **Gesture:** Same modifier-hover + click gesture as existing terminal
    links: hold **⌘** (macOS) or **Ctrl** (Linux/Windows) to underline the
    file path under the pointer with a hand cursor, and left-click to open it
    in Yori's file editor (never stealing plain clicks from TUI programs or
    mouse-reporting apps). Right-clicking a path in a terminal also offers
    **"Open in editor"** in the pane menu.
  - **What is detected (priority order):**
    1. Existing **OSC 8 hyperlinks**: `http://`/`https://` keep opening in
       the browser / port forward as today; **`file://` OSC 8 hyperlinks**
       (with optional `#L42` or `:42:10` line/column suffix) now open in
       Yori's file editor on that pane's machine!
    2. **Plain-text file paths** on the logical (soft-wrapped) line under the
       cursor: absolute paths (`/a/b.rs`), home-relative (`~/notes.md`), and
       relative paths containing a `/` or file extension (`src/main.rs`,
       `./Cargo.toml`, `../README.md`, `foo.rs:42`, `foo.rs:42:10`,
       `foo.rs:42-50`, `foo.ts(10,3)`), stripping surrounding quotes, brackets,
       and trailing sentence punctuation (reusing `model::link`'s trimming
       discipline).
  - **Resolution & placement:**
    - Relative paths resolve against that terminal's current working
      directory (`cwd` reported by the daemon, else the session's folder,
      else machine home); if the daemon returns `NotThere` and the session's
      root differs from `cwd`, retry once against the session/git root before
      reporting *"No file at …"* (never leaving an empty failed viewer tab
      open on a non-existent path!).
    - Opens in a **focused split beside the terminal** when it fits (reusing
      M10g's local split-viewer placement so the TUI output stays visible next
      to the file, falling back to a viewer tab on narrow windows or shared
      sessions), jumping to and tinting the parsed line/column/range!
    - **Authority:** Only Owners of the pane's machine may open files from it
      (enforced by the daemon; on a machine shared with you, refuses cleanly).
- **Alternatives:**
  - A) Plain click without ⌘/Ctrl — steals clicks from TUIs (vim, tmux,
    agents) and text selection.
  - B) Always open in a new tab instead of a split beside the terminal —
    hides the compiler error or TUI output that you just clicked from.
- **Owner's answer:** Approved as proposed (owner, 2026-12-27).
- **Proven by:** S-241 and terminal file-path parser / resolver unit tests.

## Acceptance

The stage is done when all of these hold:

- [ ] Design doc in `docs/designs/sidebar-and-rich-viewer.md` written and
      reviewed before code
- [ ] `just check`, `just languages`, and affected smoke checks pass
- [ ] Scenarios **S-233** through **S-241** pass (`--json` report attached):
  - **S-233:** Right-clicking a machine, pin, folder, or file opens the
    tailored context menu; the hidden-files eye button is gone from the
    machine row and toggling hidden files from the context menu shows/hides
    dotfiles and persists across restart.
  - **S-234:** Creating a new file and new folder inline from the sidebar
    context menu (including auto-opening the new file, rejecting invalid
    names, and keeping the field open on daemon `AlreadyExists`), plus
    dimming mutation items on an older daemon without `"file-ops"`.
  - **S-235:** Renaming a file or folder inline (updating open viewer tabs),
    and deleting a file and a non-empty folder through the confirmation
    prompt (closing clean open tabs, preserving dirty tabs).
  - **S-236:** Opening PNG, JPEG, WebP, GIF, BMP, and ICO files renders
    natively with dimensions and format in the pane bar, Fit/zoom/pan
    controls, checkerboard transparency, and safe rejection of oversized
    (> 8 MiB) or corrupt images.
  - **S-237:** Opening an `.svg` file renders natively with `resvg`
    (including text labels), toggles cleanly between Preview and editable
    Source with live preview of edits, and rejects out-of-bounds SVGs
    gracefully into Source mode.
  - **S-238:** Opening a `.md` file renders formatted Markdown (headings,
    lists, tables, syntax-highlighted code blocks, clickable links) without
    network requests, and toggles cleanly between Preview and editable Source
    with live preview of unsaved edits.
  - **S-239:** Dragging a file or folder in the sidebar onto another folder
    (or pin/machine row) moves it via `RenamePath`, refreshes source and
    destination folders, updates any open viewer tabs, refuses self/descendant
    and colliding drops without overwriting.
  - **S-240:** Dragging an OS file onto the app area opens it in the file
    viewer (including images); dragging OS file(s)/folder onto a sidebar
    folder copies/uploads them into that folder (local and remote) without
    silently overwriting existing entries.
  - **S-241:** ⌘/Ctrl-clicking a plain-text file path (`src/main.rs:42:10`)
    or OSC 8 `file://` hyperlink in a terminal pane opens it in Yori's file
    editor beside the terminal at line 42, column 10; non-existent paths show
    a clear notice without leaving a broken tab; non-owner shared panes are
    refused.
- [ ] Docs updated: `docs/product.md`, `docs/app-requirements.md`,
      `docs/client.md`, `docs/roadmap.md`, `docs/engineering/scenarios.md`
- [ ] Owner demo: right-click in the sidebar to toggle hidden files, create a
      folder and file, rename, drag-move, and delete with confirmation; drop
      an OS file to view and into the sidebar to add; ⌘/Ctrl-click a file
      path in a terminal to open it in Yori's editor; and open a PNG, SVG,
      and Markdown file in the upgraded viewer

## Open during build

| # | Question | Options and recommendation | Built meanwhile | Raised by / date | Owner's answer |
|---|---|---|---|---|---|

## Changes to locked answers

| Q | Was | Now | Date | Why |
|---|---|---|---|---|
