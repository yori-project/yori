# Design T5x.3: The window itself

Gate: [M5x](../gates/M5x.md) · Status: **Draft** (2026-12-29)

Part of [layout-look.md](layout-look.md): what each system can do for a
see-through window, a blurred one, and one without a title bar. Read in the
sources of winit 0.30.13 (`vendor/winit`, with Yori's patches) and wgpu 30.0.1,
on 2026-12-29. The [window checks](../engineering/app-testing.md#layout-windows)
use headless displays. Visual checks are marked *by hand*. Paths are in `crates/app/src` unless they say otherwise.

## What each can do

| | macOS | Windows | X11 | Wayland |
|---|---|---|---|---|
| **See-through** | Yes, live | Yes, with a new window | Yes with a compositor, with a new window | Yes, live |
| **Blurred** | Yes, live | Windows 11 from build 22621 | No call in winit; see below | Where the desktop offers it |
| **No title bar** | Yes, live | Yes, live | Yes, live, if the window manager agrees | Yes, live |
| **Moved by an empty place** | Yes | Yes | Yes | Yes |
| **Resized by its edges, without a bar** | The system does it | Yori does | Yori does | Yori does |
| **Shadow around it, without a bar** | Yes | Yes, winit's option | The desktop's | The desktop's, usually none |

## See-through

A window is see-through when three agree: the window, its drawing surface, and
the first colour drawn (its opacity 0). The surface's part is wgpu's
`alpha_mode`, which defaults to "auto" for solid windows. The other
windows use the platform mode below.

**Yori's colours are multiplied by their opacity already**, which is what each
system wants. Where a mode isn't offered the window is solid, over the theme's
desk.

- **macOS.** wgpu offers "opaque" and "post-multiplied", and the second does one
  thing: it marks the layer as not solid (`wgpu-hal`, `metal/surface.rs`).
  Despite the name, the system expects multiplied colours, so Yori asks for that
  mode and changes nothing in its shader. *By hand:* a half see-through white
  must look white, not grey. `set_transparent` works live.
- **Windows.** wgpu's DirectX surface on an ordinary window is only ever solid.
  It offers multiplied colours when it draws through the system's compositor
  (`Dx12SwapchainKind::DxgiFromVisual`, `dx12/adapter.rs`), and the window must
  be made without the solid surface Windows gives it (winit's
  `with_no_redirection_bitmap`; the documentation of `CreateWindowEx` styles
  puts it at creation). The first is an option of wgpu's whole instance. So the
  first see-through layout in a run makes the instance, the device and every
  window's drawing again with DirectX. A saved see-through layout starts
  with this device on Windows. `Gpu::remade` copies the resident
  frames of viewers and web pages to the new device, so even an idle page
  keeps its pixels without a permanent second copy. The layout picture
  loader uploads the selected pictures again. A solid layout needs none
  of this. Without a DirectX 12 device the window stays solid with a notice.
- **X11.** The window must be made with a visual that has opacity, which winit
  does only at creation (`with_transparent`; its `set_transparent` does nothing
  here). Without a compositor what is behind is black, so Yori looks whether one
  runs (the owner of `_NET_WM_CM_S<screen>`) and stays solid otherwise. The mode
  is whatever the driver offers.
- **Wayland.** `set_transparent` tells the desktop which part is solid, live.
  The mode is the driver's, as on X11.

**[P14] The window made again.** On Windows and X11, turning to or from a
see-through layout closes the window and opens one in the same place, size,
screen and state, once: a blink. Terminals, tabs, the focus and what is typed
stay, as they belong to Yori and not to the window. An input method that is
composing ends its word first. *The other choice* is to make every window able
to be see-through from the start: no blink, but everyone would pay for it, and
the second promise says no.

## Blurred

`"behind": "blur"` asks the system to blur what is behind the window, which Yori
can't see and can't do itself. How strong it is, is the system's; there is no
number for it.

- **macOS.** winit's `set_blur`, live. It is a call Apple doesn't document
  (`CGSSetWindowBackgroundBlurRadius`), with a fixed radius of 80. It is safe
  outside the App Store, where Yori isn't. If a later macOS drops it, the window
  is see-through.
- **Windows.** winit's `set_blur` is empty. Its `set_system_backdrop` has the
  system's own material: `TransientWindow` is the blurred one. Microsoft
  documents it as drawn *"behind the entire window bounds"*, from [Windows 11
  build
  22621](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwm_systembackdrop_type).
  *By hand:* whether it shows through Yori's surface as it is, or needs the
  frame extended into the window first (`DwmExtendFrameIntoClientArea`). And
  that Windows drops it by itself when it saves battery or has its transparency
  effects off, leaving text that can be read.
- **Wayland.** winit knows one desktop's own protocol
  (`org_kde_kwin_blur_manager`). There is now a common one,
  `ext-background-effect-v1`, still marked as being tested, which [its
  page](https://wayland.app/protocols/ext-background-effect-v1) lists as in
  seven compositors, the two most used desktops' among them. The crate winit
  already uses has it (`wayland-protocols` 0.32.13). The sixth patch to the
  vendored winit uses the common one first, falling back to the other
  where the common one is missing or lacks blur. The common one also says whether it can blur, so Yori needn't guess.
- **X11.** There is no common way. One desktop reads a property on the window,
  and says so with one on the root window. Yori sets it only where that is
  announced. *By hand,* and left out if it doesn't work there.

**[P15] Where it can't be blurred** the window is see-through, or solid if the
layout says `"if-no-blur": "solid"`, and a notice says which, once for each
layout. Text over a busy desktop can't be read without the blur, and only the
layout knows how solid its panes are.

## Without a title bar

- **macOS.** Yori's window already runs under its bar, whose title is hidden,
  with the three buttons over the content (`ui/platform.rs`). Hiding the bar is
  hiding those three (`standardWindowButton`, through the window's handle),
  live. winit's `set_decorations(false)` isn't used: it rewrites the window's
  style without the part that lets the content reach the top, and turning it
  back leaves a gap. Full screen, minimising by key and the window's round
  corners stay.
- **Windows.** `set_decorations(false)`, live, with `with_undecorated_shadow` so
  that there is a shadow and, on Windows 11, round corners. winit notes a line
  one pixel high at the top with it. The menu Windows shows over the maximise
  button isn't there without that button. *By hand:* the line over a see-through
  window, the corners, and snapping to a side.
- **X11.** `set_decorations` asks the window manager, live. One that ignores it
  keeps its bar, and Yori can't tell.
- **Wayland.** `set_decorations` asks for no frame. Where the desktop draws none
  by itself, winit draws a plain one, and hides it here.

**[P16] Moving it.** With the bar hidden these move the window when dragged:
`empty` blocks, the gaps and the root's padding, a list's head, and the room
left in the tab strip. The last two do already on macOS (`Target::MoveWindow`).
A double click maximises or restores the window. A gap that is
also a `drag-edge` still resizes the block. A layout with none of these can't be
moved with the pointer: that is allowed (Q7), and the system has a key for it.

**Resizing it.** macOS does it at the edges. Elsewhere the outer 6 px of the
window (12 at the corners) show the arrows and start `drag_resize_window`. A
block there gets the click only further in, as in any window.

**Closing it.** `window.close` is a command. `window.minimize` and
`window.maximize` are new, in Jump anywhere on all systems, with no key of their
own. The buttons are question 12: as recommended they are a piece,
`window-buttons`, for T5x.4. **Until that is built**, a layout that hides the
bar on Windows or Linux has the commands and the system's keys.

**The space kept for the Mac's buttons** (`window_buttons`) is 0 while they are
hidden, so the logo moves to the edge.

## Asking and changing

One value says what a window should be, and one function makes it so:

```rust
struct WindowKind { behind: Behind, bar: Bar }
```

`ui/window_kind.rs` compares it with what the window is: the same, do nothing;
what can change live, change; else make the window again. What the system can do
is asked once (`Behind::possible(platform, surface)`), as facts, so the notice
and the drawing go by the same answer. A window in full screen keeps its kind
and is shown solid.

`state` in the app's automation says what was asked, what was given and why, so
a smoke check can tell "solid because asked" from "solid because it can't".

## If it goes wrong

| When | Then |
|---|---|
| The new window can't draw its first frame | Keep the old window and its previous configuration, and show a notice |
| The device can't be made again (Windows) | The old instance is kept until the new one works; the same |
| The compositor stops while Yori runs (X11) | Yori looks again each time the window gets the focus, and then makes it solid |
| The person moves it to another screen | Nothing changes: none of this depends on the screen |
| The layout is reset | The window has its bar and is solid again, by the same path |

## Replacement and recovery

A replacement starts inactive, hidden, with its final frame style and the
normal client bounds. The current window still receives events. Once fonts
are ready Yori draws directly to the candidate before mapping it. Only a
successful acquisition, submission and presentation replaces the window,
input producer and shared drawing device. The graphics API reports errors
through device scopes. It cannot confirm when the desktop shows the frame.
Failure keeps the working window and reports a
notice. A failed live change restores its previous configuration. If that
fails, or a surface is lost, Yori creates a fresh surface.

Focus follows only a still focused original. On X11 the request waits for
visibility. Maximisation follows mapping and desktop full screen changes
follow the window manager's state. Native input ends only for the retiring
window. Socket input has its own lifetime.

A rejected blur request uses the layout's fallback. Wayland changes of
capability choose the common effect, then the desktop's own, then the
fallback. The system can still suspend an accepted effect without telling
the application. Access questions keep opaque personal colours even when
the layout sets only the window. Backdrop blur replaces the covered
fraction of each pixel, including its opacity. Further fills blend over it.

Native edges take precedence over content, including cards, like the frame
of a decorated window. Moving uses only uncovered gaps. Neither operation
changes an edit or the active group. Full screen and maximised windows have
no resize targets. Two clicks must be nearby and a drag ends the sequence.
