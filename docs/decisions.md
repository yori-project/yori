# Decisions

Short records of lasting choices. Add one when you choose a technology, a
rule, or a trade-off that others must follow. Never edit an accepted entry's
decision; supersede it with a new entry.

Format: **D<n>. Title** (status, date). Decision. Why. Consequences.

---

**D1. Rust for everything shipped** (accepted, 2026-11-03).
Daemon, CLI, app and network code are Rust. One language, one toolchain,
memory safety on a network-facing daemon, and the best terminal and GPU
libraries. The hosted service may use something else.

**D2. The daemon is the authority; clients are views** (accepted, 2026-11-03).
Terminals, screens, members, roles and control live in the per-machine
daemon. This is what makes late join, crash safety and multi-user
enforcement possible. Clients never enforce permissions themselves.

**D3. Roles come from the transport** (accepted, 2026-11-03; refined by D18).
`Daemon::serve(r, w, role)` takes the role from whoever accepted the
connection. The protocol never carries credentials or claimed roles. Adding
a transport means adding verification, not touching session logic.

**D4. One driver per terminal** (accepted, 2026-11-03; refined by D26).
Simultaneous typing is out. The input path stays simple and predictable,
and "who typed that?" always has one answer. Revisit only with user evidence.

**D7. GPUI for the native app** (superseded by D21; accepted, owner, 2026-11-04; proposed 2026-11-03).
Accepted provided the toolkit spike passes on Linux
and on the Mac; if its rendering, input-method or key checks fail, the
owner chooses between GPUI with a workaround and our own UI on winit and
wgpu, and this entry is superseded. GPU-rendered, built for text-heavy
editors, Apache-2.0, with an input-method hook that supports marked text;
it draws with Metal on macOS and Vulkan on Linux (X11 and Wayland), and
part 1 runs on both. Alternatives considered: Iced (less
mature text), egui (immediate mode, weaker for dense text), Slint
(licensing), Tauri (web stack, slower terminal), winit and wgpu with our
own widgets (much more to build), AppKit (a second UI for Linux).
Consequences: the official `gpui` crate from crates.io, pinned exactly
(`=0.2.2`) and moved only on purpose in a pull request of its own; our own
few widgets on its primitives, no widget library; GPUI reached only from the
app's `ui` layer, so a change of toolkit rewrites the views, not the model,
the client crate or the terminal code. Risks: pre-1.0 API churn, rare
releases, no text field, weak screen-reader support (a later gate). The
decision entries `cargo deny` needs for GPUI (`cbindgen`, an MPL-2.0 build
tool, and an `ignore` for each unavoidable unmaintained crate) aren't made
at lock: they come with the spike's findings, before the app's first code.

**D8. VT parser: one family for daemon and app** (superseded by D14).
The daemon's screen model and the app's renderer must agree, or redraws
look different from live output. Candidates: libghostty-vt (MIT; very
complete, C ABI, needs Zig to build), alacritty_terminal (Apache-2.0; Rust,
widely used). `vt100` (MIT) is in the daemon today for milestone 1 and
should be replaced before the app ships. Decide in milestone 3 with a
comparison spike: correctness on a test corpus, speed, build cost.

**D9. Shared structure is a CRDT** (superseded by D23; proposed, 2026-11-03).
Tabs, splits and names are edited by several people at once. A CRDT
(Automerge or Loro, both MIT) merges concurrent edits; last-writer-wins
loses work. Terminal bytes never go in the CRDT.

**D10. No plugin runtime in 1.0** (superseded by D15).
An embedded scripting runtime that draws UI is a large, permanent API and
a security boundary that's hard to get right with multi-user sessions.
Ship a great fixed UI and a complete CLI first. Revisit after 1.0.

**D11. Permissive dependencies only** (accepted, 2026-11-03; bundled fonts: D20).
Yori may be sold and distributed closed-source. Allowed licenses: MIT,
Apache-2.0, BSD-2/3-Clause, ISC, Zlib, Unicode-3.0, CC0. MPL-2.0 only with
a decision entry. No GPL, LGPL or AGPL. Enforced by `cargo deny`.

**D12. Clean implementation** (accepted, 2026-11-03).
Yori is written from these docs. Don't copy code, text, names, icons or
visual design from other products. Learning from how other tools behave
is fine; reproducing their implementation is not.

**D13. Usage reporting is opt-in** (superseded by D35; accepted, 2026-11-03).
Off until the user turns it on, and it shows exactly what it sends.

**D14. libghostty-vt is the terminal core, in the app and the daemon** (owner decision, 2026-11-03).
Supersedes D8. Ghostty's VT library parses, keeps the screen and
scrollback, reflows on resize, and encodes keys and mouse, in both the
daemon (screens for late joiners) and the app (rendering), so a redraw is
identical to live output. It is MIT licensed and has a C ABI. Consequences:
the build needs Zig; we write our own bindings and wrapper in a
`yori-vt` crate (D12: no copied wrappers), built first in M2 (owner);
`vt100` leaves the daemon in M2. Ghostty comes in as a git
submodule pinned to one commit, with Zig pinned to match.
Rendering on top of it is ours.

**D15. Users can add their own views** (owner decision, 2026-11-03).
Supersedes D10. Extensibility (adding your own agents and your own
views or viewports) is the **last** milestone (M10), looked at after
everything else; the rest of the app is not built on it. Open at its gate:
whether it ships in 1.0 or after (Q-EXT-1), the mechanism (embedded scripting, WebAssembly, or
declarative), what a view may access, how views behave in shared sessions
(whose code runs, and on whose machine), and how they're shared. The
app keeps them among its open questions.

*M10f exception (owner, 2026-12-19 UTC).* Bring the private native Rust
panel forward. T10f.2 covers private Mac storage and verified installation.
T10f.3 keeps package policy and native rendering in the app (D27).
Plugins choose bounded controls locally, independent of machines and
sessions. Keep user-defined agents and general views in M10. Shipping
and API stability remain separate decisions.

*M5x and the panel API (owner, 2026-12-28).* Layouts come forward too (D40), and
the panel API after them, in a gate of its own.

**D18. Roles come from a transport grant** (accepted, owner, 2026-11-04).
Refines D3, whose rule stands. The transport hands `Daemon::serve` a
**grant**, not one role: *Owner of this machine* (the local socket; your
own devices from M4) or *a role in these sessions* (an invite from M4;
the harness's in-process mode now). A connection joins a session and is a
member with the role its grant gives there; one with no grant for a
session is refused before anything about it is sent. Why: an invite
grants a role in one session, while your own device is Owner of the whole
machine. Consequences: messages still never carry a role or a
credential, and adding a transport still means producing a reader, a
writer and a verified grant.

**D20. OFL-1.1 for bundled font files only** (superseded by D32; accepted, owner, 2026-11-04).
Font files Yori ships may be under the SIL Open Font Licence 1.1, which
D11 doesn't list; code never may. Each bundled font is listed in
`THIRD_PARTY_NOTICES.md` with its licence text. Why: almost every good
monospace font is OFL, and OFL lets fonts be bundled with any software,
sold or not, as long as the font isn't sold on its own and keeps its name
and licence; it says nothing about the program it ships with.
Consequences: the app ships JetBrains Mono (regular, bold, italic, bold
italic) for terminals and IBM Plex Sans for the UI, as the designs do;
`cargo deny` is unaffected (fonts aren't crates); D11's list for code is
unchanged.

**D21. winit and wgpu for the native app, with our own UI layer** (accepted, owner, 2026-11-04).
Supersedes D7. The native app uses winit (windows, input, input methods)
and wgpu (drawing), with our own small UI layer and text rendering. Why:
the GPUI spike only partly passed on Linux:
GPUI 0.2.2 gives no physical key codes and no modifier sides (so no
application keypad mode, and no left and right Option on the Mac); its
X11 backend keeps a 60 Hz timer while a window is visible, against "no
timers while idle"; it can't render offscreen, so `shot` worked only by
reading the window back on X11 and not at all on Wayland; its X11 client
needed an app-side workaround to draw at all without a window manager;
and `cargo deny` found 16 errors in its graph, among them `option-ext`
(MPL-2.0) linked into the app, 12 unmaintained crates, and a forced
`libc` downgrade for the whole workspace. Consequences: we write our own
widgets (sidebar, tabs, panes, pane bar, Jump anywhere, settings), on a
small layout and drawing layer of our own over wgpu, with no widget
library, so the look is the design's (D12); text shaping, rasterising and
fonts come from a permissive library, named and licence-checked in the
second spike, and the glyph
atlas and cell placement are ours; the app is event-driven, with zero
CPU when idle: no timers and no frames when nothing changes; `shot` renders
the window or one pane offscreen to a wgpu texture, on every platform; winit
and wgpu come from crates.io, pinned exactly and moved only on purpose in a
pull request of their own. Both are reached only from the app's `ui` layer,
so the model, the client crate and the terminal code don't depend on them.
Risks: much more to build in part 1 (every widget, layout, the single-line
text field, the input-method plumbing); input methods and keys rely on each
winit backend (the second spike checks them on X11, Wayland and the Mac);
screen-reader support stays for a later gate.

**D23. Shared structure is ordered by its daemon, not a CRDT** (accepted, owner, 2026-11-06).
Supersedes D9. A session's structure (its tabs and splits) is kept by its
machine's daemon, and a machine's pins and groups by that machine's
daemon. A client sends an edit as an intent naming ids,
never positions (`Arrange`, `EditPins`), with the ids of what it makes
chosen by itself at random (that part accepted by the owner, 2026-11-07);
the daemon applies edits one at a time under the grant and
tells every subscriber each change as an event, numbered as every event is.
Two edits that both make sense are both kept (two splits of one pane at once
happen one after the other); one that no longer makes sense (splitting a
pane someone has just closed) is refused, saying what happened (`that pane
was closed on desktop`), so nothing is ever dropped silently. No CRDT
library. Why: the daemon is already the one hub between your devices and the
authority for its machine (D2), "the daemon decides; clients ask"
(D27), and the documents are small trees with a dozen kinds of edit; a
CRDT would put merge decisions in clients, bring a large dependency and a
merge rule we don't choose. Consequences: an edit needs the machine to
answer, so while it isn't answering its structure is read-only in the app
(an edit is refused at once, never queued), and the app keeps the last
structure it was told to show at launch; a tab travels flat, its parts in
preorder, so no side recurses on what the other sent; terminal bytes never
go in it (as D9 said).
*Amended (owner, 2026-11-12; built):* only a
**shared** session's structure is its machine's, as its daemon says
(`SessionInfo::shared`); a solo session's tabs and splits are each
device's own (`window-state.json`), never sent, so its edits never wait for its
machine. The daemon still orders every edit of a shared one.

**D24. A program's own mark may name that program; D12 forbids copying interfaces** (accepted, owner, 2026-11-06).
D12 forbids copying other products' *interface*: their icons for actions,
their layouts, their look. Showing a program's own mark to name that
program, which owner requirement 8 asks for, isn't that. A mark is shipped
only if its owner's published brand terms allow that use, recorded in
the app's `SOURCES.md` beside its icons (where from, the terms, the date
checked), drawn unchanged but for size and the pane bar's dulling. Where
the terms don't allow it, say nothing, or haven't been checked, the
program shows **our own mark**: its letters on a rounded square in its
catalog colours. Program names appear only in the catalog file,
`SOURCES.md` and UI text that names a program, never in code identifiers
or docs prose. The first catalog shipped own marks for every entry, since no terms
had been checked; each official mark
comes in a pull request of its own, with its rasteriser crate checked by
`cargo deny` (D11). What "its owner's published brand terms allow that use" means is a
written check: an official source and the file's hash, terms
that allow naming the program at 12–16 px and allow scaling (and the
pane bar's dulling), quoted in `SOURCES.md`; a repository's licence is
never enough for a trademark, and unclear terms mean our own mark.
*Changed 2026-11-10 (owner):* the brand-terms
condition is dropped. Every catalog program shows its owner's own
published mark, taken only from that owner's site or repository (never
redrawn, never from a third-party icon site), converted mechanically
where it breaks the SVG bounds (a style sheet's rules
written as the presentation attributes they set, an editor's
bookkeeping attributes dropped; the same shapes and colours).
`SOURCES.md` still records each mark's source, its hash and the terms as
checked, so it's on record that they weren't met. Where an owner
publishes no file the app can draw (none at all, or one that breaks the
SVG/PNG bounds or draws nothing solid at 12 px), the program keeps our
own mark (since M5e a stroked spark in its catalog colour, not
letters on a square; an editor the generic code icon) until the owner of
Yori supplies one, or a file of their own in `$YORI_CONFIG_HOME/icons/`
(`.svg` or `.png`) is drawn in its
place. *Updated 2026-11-21 (owner):* marks may be bounded
PNGs (up to 256 KiB, 2048 × 2048 px, decoded with the already-pinned
`png` crate) as well as SVGs, and SVG bounds allow bounded `<mask>` and
safe `<filter>` primitives, unlocking official marks for every shipped
catalog entry.

**D25. Releases are signed with minisign; a build trusts only the key built into it** (accepted, owner, 2026-11-10).
A release's `SHA256SUMS` is signed with the owner's minisign key (Ed25519,
prehashed), its trusted comment `yori <version> <commit>`; every build of
`yori` carries the public key (`release.pub`) and installs
nothing whose list it doesn't check, nor a build whose SHA-256 the list
doesn't give, nor a list signed as another version than asked for. Where a
release is fetched from is never trusted: a stand-in folder or a mirror
is checked the same. Verifying uses `minisign-verify` (MIT, no
dependencies, D11); the tests sign with `minisign` (MIT), the pipeline
with the `minisign` tool. A key change ships in a release signed by the
old key.

**D26. Driving is between people, not windows** (accepted, owner, 2026-11-10; refines D4).
D4's one driver is one *person*. Every connection of a machine's owners
(its own socket and each key it trusts as a device) types into a
terminal, and the terminal takes the size of the one that last typed or
resized: on your own there is nothing to take, ask or wait for. With
other people there, one person drives at a time; an Owner takes, an
Editor asks, the driver hands over or back. When the driver goes, nobody
is waited for: the first key from anyone watching who may drive takes
it. Rules that held a terminal for a client that might come back are
removed: each was right for its case, and together they left one person's
own windows locked against each other. "Who typed that?" still has one
answer: a person.

**D27. What the daemon, the client crate, the app and the command line each own** (accepted, owner, 2026-11-11; refines "the daemon decides; clients ask").
The daemon is Yori's lowest layer, running on every machine one person
has. It gives the tools Yori runs on, and stays light. The app builds the
complete experience on it. Each layer owns:

- **The daemon owns four things, and nothing else.**
  1. *Authority:* every permission and every decision about who may do
     what (roles, driving, invites, trust). A client may hide what it
     knows will be refused; only the daemon refuses.
  2. *Facts only it knows, stated plainly:* who did something, what
     became of a request and why, the current state of each session,
     terminal and person, and each change of them, sent to everyone
     entitled to hear it. A client never has to guess, time out or poll
     for them. It sends facts and outcomes as structured values, never
     sentences: the client words them.
  3. *State that must outlive any client:* terminals and their
     scrollback, the trust store, invites, each session's history as raw
     events.
  4. *Settling races between clients:* two first keys at once, the order
     of asks.

  Its cost follows what happens in its terminals, not what a client
  shows. It sends events only when something changes and never polls. It
  has no timers for display and keeps no state for one client's UI. Its
  memory is bounded.
- **The client crate** is the plumbing every client shares: the protocol
  and its versions, reconnecting and subscribing again, and turning
  events into a model. Anything the app and the command line both need
  lives here, so the two can't disagree (a member's colour from their
  key, for one).
- **The app** owns the experience:
  - what a person sees and does: wording, layout, how long a note
    stays up;
  - workflows (holding a question until nothing else is open, a guard
    before "Let in" takes a click);
  - preferences and layouts;
  - searching and grouping (the history view);
  - combining several machines into one view: each daemon knows only
    itself.
- **The command line** offers the app's capabilities, built on the client
  crate.

Where something goes is the first of these that answers yes:

1. Could a wrong value in a client let someone do more than they may?
   The daemon decides.
2. Does only the daemon know it, or know it for sure? The daemon sends
   it as a fact.
3. Must it outlive the app, or be the same for every client? The daemon
   keeps it.
4. Would the app and the command line disagree if each worked it out?
   The client crate.
5. Is it how something looks, reads or flows? The app.

**D32. OFL-1.1 for font files only** (accepted, 2026-12-05; supersedes D20, whose rule it keeps, with the fonts the app ships now; a font the app downloads added by the owner, 2026-12-24).
Font files Yori ships, or downloads for the person, may be under the SIL Open Font Licence 1.1, which
D11 doesn't list; code never may. Each such font is listed with its
licence text in the app's notices. Why: almost every
good monospace font is OFL, and OFL lets fonts be bundled with any
software, sold or not, as long as the font isn't sold on its own and keeps
its name and licence; it says nothing about the program it ships with.
Consequences: the app ships JetBrains Mono (regular, bold, italic, bold
italic) for terminals, Manrope (regular, medium, semibold) for the
interface by default, and IBM Plex Sans (regular, medium, semibold) for
the interface as a setting and for the outline of the app's icon, and on
Linux may download Noto Sans JP from its publisher;
`cargo deny` is unaffected (fonts aren't crates); D11's list for code is
unchanged.

**D35. Usage reporting is anonymous, and on until turned off** (owner decision, 2026-12-23).
Supersedes D13. The app reports active use, the machines a person owns,
their number of sessions and, from 0.1.31, the system (macOS, Linux or
Windows) and Yori release of the app and of each machine, under random IDs made only for this and never
linked to a name, address or key ([M9f](gates/M9f.md)). Why: so few people
turn reporting on that the counts would say little. Consequences: a setting
says what is sent and turns it off at any time; a privacy policy linked
from the README and the setting describes it; the reports go
to Yori's own private collector.

**D36. The app's words live in language packs** (accepted, owner, 2026-12-23; gate [M5t](gates/M5t.md)).
Every text the app shows comes from a pack: one TOML file per language,
built in, English the default. A person adds or changes one with a file in
the config folder's `languages/`; Yori never downloads one. A text a pack
lacks shows in English and never fails a check or holds a release. Why:
packs are small, so building them in works offline, matches the app's
version and is covered by its signature, which matters for the words of
trust questions. Consequences: code makes messages, never sentences, and
decides nothing by words; a font a language needs and the system lacks is
downloaded once, when asked for, checked against a hash built into the app
(D32's rule on font licences holds for it too).

**D11 · local runtime comparison, 22 December 2026.** Under
[T10f.10](gates/M10f.md), the owner permits Apache-2.0 WITH LLVM-exception
for the separate experimental compiler and its dependencies only.
Compare the same guest, protocol and sandbox without linking a compiler
into the app. The distribution dependency policy remains unchanged.

**D37. Out-of-process CEF runtime for the optional Browser panel** (accepted, owner, 2026-12-27; gate [M8g](gates/M8g.md)).
The optional Browser panel runs Chromium Embedded Framework (CEF Extended
Stable) in a separate, out-of-process helper binary (`YoriBrowser` /
`yori-browser`) installed on demand, communicating with `yori-app` over a
line-framed JSON + POSIX shared-memory protocol
(`crates/app/src/model/browser/protocol.rs`). Why: native OS webviews
cannot embed inside `winit` on Linux Wayland, conflict with `wgpu`
overlay z-order in split panes, and lack Chrome DevTools Protocol on
macOS. Consequences: CEF's third-party LGPL components (such as FFmpeg)
are permitted strictly inside the separate CEF runtime (with full
third-party notices), never linked into `yori-app`, whose Cargo graph
stays under D11 and `cargo deny`; `YoriBrowser` `dlopen`s the pinned CEF
Extended Stable framework at runtime and follows Extended Stable on an
automated security cadence.

**D38. A browser belongs to the device that shows it** (accepted, owner, 2026-12-27; gate [M8g](gates/M8g.md); extends D2 and D27).
A Browser panel runs on this app's device, not on a remote machine's
daemon, so this device's app owns its state, placements, profiles and
permission decisions (including agent CDP access). Agent browsing runs
in a separate OS-process-isolated helper (`agent-profile`, wiped on
spawn) while the personal `Browse` helper always runs with
`remote_debugging_port = 0`. Remote daemons authenticate callers by
transport grant and terminal token (D3, D18), tunnel consented CDP
streams over the existing QUIC/`yori-relay` connection, and never
dictate browser permissions or persist browser state in shared sessions.

**D39. Optional TailRemote Remote Desktop via process boundary and origin-locked Browser pane** (accepted, owner, 2026-12-27; gate [M8h](gates/M8h.md); extends D11 and D38).
Remote desktop viewing in `yori-app` integrates with the user's own
installed [TailRemote](https://github.com/LewisOrton/tailremote) binary
over Yori's existing authenticated `Exec` channel and displays TailRemote's
HTTPS WebRTC web viewer inside a frameless, origin-locked personal
Browser pane (`BrowserMode::RemoteDesktop`). Why: TailRemote already solves
cross-platform Wayland/X11/macOS desktop capture and low-latency WebRTC
streaming over Tailscale, while its AGPL-3.0 licence must never enter
Yori's source tree or binary distribution. Consequences: zero TailRemote
code is linked, vendored, or bundled; Yori strictly streams whatever real
desktop session TailRemote serves (never synthesising a headless desktop);
proxy access allows localhost, LAN, and Tailscale developer endpoints
while blocking link-local/cloud metadata and Yori's own internal loopback
ports (proxy and Agent CDP ports), tearing down tracked Remote Desktop
tunnels immediately on pane close or untrust; the CEF helper enforces the
viewer origin on all navigations and popups; and Remote Desktop panes stay
ephemeral and device-local (`window-state.json` excludes them).

**D40. A layout is data and can change or hide anything; code comes only as a sandboxed extension** (accepted, owner, 2026-12-28; gate [M5x](gates/M5x.md); extends D15).
A person arranges and restyles the whole window through a layout: a folder
of their own holding a tree of blocks, its images and its fonts. Yori's own
layout and theme are the owner's taste, a default and never a limit, so no
block is required and any may be hidden, among them who is driving and a
live microphone. A layout names no program, script or address. What it can't
do is an extension's, through the panel API, with its isolation and
permissions; there are no scripts or mods beside it. Why: people should be
limited by their imagination and not by Yori, while Yori reaches every
machine a person has, so code that isn't isolated would too. Consequences:
where a layout has no place for something, Yori says so, with a trace to
copy for an agent, and never opens it over the layout; only a dialog that
waits for an answer, and the card that says why something failed, open over
any layout; layouts are each device's own and never sent, so the daemon and
a shared session's structure don't change.
