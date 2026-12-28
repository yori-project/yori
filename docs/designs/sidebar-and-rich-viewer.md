# Design T5w.4–T5w.8: Sidebar context menu, drag-and-drop, rich file viewer, and TUI file links

Gate: [M5w](../gates/M5w.md) · Status: **Reviewed** (2026-12-27)

## Promises

1. The hidden-files eye button is removed from the sidebar machine header row
   and moved to the sidebar right-click context menu (retaining `folder.hidden`
   and `layout.json` persistence).
2. Right-clicking (or macOS Control-clicking) an owned machine, pin, folder,
   or file row opens a `menu_look::card` context menu tailored to that row,
   with keyboard navigation, clamping inside the window, and dimming of
   `"file-ops"` actions on older daemons or offline machines. Shared machines
   never show file-mutation menus.
3. New file, New folder, and Rename use inline sidebar text fields with
   client-side name validation and daemon `AlreadyExists` error feedback
   keeping the field open; New file auto-opens a focused viewer tab; Rename
   updates matching open viewer tabs.
4. Delete always opens a confirmation `Prompt` naming the entry and machine
   before calling `DeletePath`; clean open viewer tabs close on delete while
   dirty tabs stay open to protect unsaved edits.
5. Dragging a file or folder row >4 px in the sidebar moves it on the same
   owned machine via `RenamePath` (no-clobber), refusing self/descendant,
   cross-machine, and colliding drops cleanly.
6. Dropping external OS files onto the main app area opens them in Yori's file
   viewer; dropping OS files or folders onto a sidebar folder/pin/machine row
   copies/uploads them via `CreateFolder` and `WriteFile { create_new: true }`
   (bounded to 500 entries / 256 MiB for the whole drop, over which nothing is
   added; symlinks skipped; a colliding item left as it is while the rest go
   in, both said).
7. Raster images (PNG, JPEG, WebP, GIF, BMP, ICO) decode off-thread by magic
   bytes with pre-allocation bounds (16384×16384 px / 256 MiB RGBA) and render
   on GPU textures with checkerboard transparency and Fit/zoom/pan controls.
8. `.svg` files rasterise with `resvg` (including local font `<text>`, 2 MiB /
   10k element bounds, up to 4096 px per side) and `.md` / `.markdown` files
   render natively via `pulldown-cmark` + `tree-sitter` code blocks with zero
   network requests; both open in Preview with a live Preview/Source toggle.
9. ⌘-click (macOS) / Ctrl-click (Linux/Windows) on plain-text file paths
   (`:line[:col]`, `:line-end_line`, `(line,col)`) or OSC 8 `file://` links
   in a terminal opens the file in Yori's editor in a focused split beside the
   terminal (falling back to a tab when narrow or shared), resolving against
   `cwd` with one session-root fallback and never leaving a broken empty tab.

## State

- **Sidebar context menu (`WindowView::sidebar_menu`):** transient per-window
  `Option<SidebarMenu>` (`target: SidebarMenuTarget`, `at: (f32, f32)`,
  `selected: Option<usize>`), cleared on blur, Escape, outside click, or pick.
- **Inline tree input (`Ui::field`):** extends `FieldFor` with `NewEntry`
  (its machine, pin, parent folder and whether it is a folder) and
  `RenameEntry`; the field holds its refusal and the id of the request it
  waits for.
- **Sidebar drag (`Ui::drag`):** adds `Drag::Entry { at: InTree, folder: bool,
  from: (f32, f32), moved: bool }` and `Ui::entry_drop` for the folder
  marked; `Ui::os_drop` the same for files held over the window from the OS,
  `Ui::os_dropped` the files let go there, gathered into one drop.
- **Viewer rich media (`model::viewer::Viewer`):**
  - `Shown::Image(Box<ImageDoc>)` (decoded BGRA8888 pixels, format, natural
    dimensions, frame count, file size, transparency flag, `texture_id: u64`).
  - `ViewerMode`: `Preview` | `Source` (for SVG & Markdown; SVG holds cached
    rasterised preview + source `Doc`; Markdown holds parsed block tree +
    source `Doc`).
  - `ImageView`: `zoom: ImageZoom` (`Fit` | `Scale(f32)`), `pan: (f32, f32)`.
  - GPU textures stored in `Gpu::surfaces` under a high-bit viewer namespace
    (`VIEWER_SURFACE_BIT | id`) so they never collide with `BrowserId`, kept
    only for the viewers in view.

## Messages & Effects

- New `Effect` variants in `model::workspace::effect`:
  `FileOp` (`CreateFile`, `CreateFolder`, `RenamePath`, `DeletePath`,
  `UploadDrop`, `ProbeTerminalFile`) and `ViewerWork`, a viewer's highlighting
  and previews (`ProbeTerminalFile` probes existence before opening a
  viewer tab so non-existent terminal paths never leave broken tabs).
- `ReadFile` reads the whole file when the machine's daemon supports
  `"file-ops"`, else its first 8 MiB. `ProbeTerminalFile` reads one byte of
  each candidate path, so a probe never carries a file.
- Create, rename and move requests carry an operation id that only grows; an
  answer acts only on the window and field that still wait for it.
- SVG and Markdown previews are worked out on the bridge's blocking threads,
  for viewers on screen only, and an answer for an older text or zoom is dropped.

## Transitions

1. **Right-click sidebar row:** `pointer_down` (Right) → hit-test sidebar row
   → open `SidebarMenu` at `(x, y)` → arrow/hover/Enter/click dispatches
   command, inline `Field`, or confirmation `Prompt`.
2. **Inline submit:** validate name → emit daemon `Effect` → on `Ok`, clear
   field, refresh parent folder, open new file / expand new folder / update
   open viewer tabs; on `AlreadyExists` or error, keep field open with error
   text.
3. **Sidebar drag move:** press `Target::Entry` → move >4 px sets `moved = true`
   and updates `entry_drop` → release on valid target emits `RenamePath`.
4. **OS drop:** `HoveredFile` updates `os_drop` over sidebar;
   `DroppedFile`s over the sidebar are gathered into one `UploadDrop`; over main area
   opens local viewer tab (or shows folder hint).
5. **Rich viewer load:** bridge reads file → detects raster image (magic
   bytes), `.svg`, or `.md`/`.markdown` → decodes/parses off-thread → UI
   uploads BGRA texture once per `texture_id` and draws in `ui/viewer.rs`.
6. **TUI file link:** modifier held → `model::link::link_or_path_at` finds
   OSC 8 link or plain-text file path token → click resolves path against
   terminal `cwd` → `ProbeTerminalFile` checks/reads via daemon → opens focused
   split viewer at line/col or shows brief notice on `NotThere`.

## How it fails

- **Corrupt / bomb image:** the header's width × height × 4 is checked against
  256 MiB before decoding, and a GIF's frames are counted from its block headers;
  the viewer shows a localised decode error.
- **Oversized / invalid SVG:** exceeds 2 MiB, 10k elements (those in filters,
  masks and clip paths counted) or the filter bounds, or doesn't parse → opens in
  Source mode with a clear bar note.
- **Hostile Markdown:** nested past 64 levels it is drawn at the 64th; over
  512 KiB it shows its source. Its links open only `http`, `https` and
  `mailto` on this device, and files in a viewer on the same machine.
- **Files dragged in on Wayland:** the window library has no file drops there,
  so nothing arrives. On X11, macOS and Windows the vendored copy says where the
  pointer is during the drag.
- **Older daemon:** `"file-ops"` capability false → mutation items dimmed in
  context menu; drag-move and sidebar OS drop refuse with update message;
  images >8 MiB cut by older daemon show clear update notice.
- **Dirty tab during delete:** stays open with unsaved marker so edits are
  never lost.

## Questions for the owner

None; all questions locked in [M5w](../gates/M5w.md).

## Review

Reviewed against M5w gate promises, D11 dependency rules, D27 authority split,
and D36 language-pack rules (2026-12-27): no gaps found.
