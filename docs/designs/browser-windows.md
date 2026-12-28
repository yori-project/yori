# Design T10h.7: The browser on Windows, first part

Gate: [M10h](../gates/M10h.md) (Q3) · Status: **Built** (hosted workflow ready; physical Windows 11 PC checks pending per Open #3)

The M8g-0 spike never ran on Windows. This design covers a proof that must
pass before the rest is designed: Chromium sandboxed, painting into Yori,
taking input, and driven by an agent on a Linux server. If the sandbox
can't be on, work stops and the question goes back to the gate.

## What is known

From the pinned build (CEF 156.0.35, `windows64_minimal`, 136 MiB; its
SHA-1 matched the publisher's index) and CEF's sandbox guide:

- Since Chromium 138 a program can't link the sandbox itself. Our helper
  must be a **DLL**, loaded by the `bootstrap.exe` that comes with CEF,
  which makes the sandbox and passes it to our `RunWinMain`.
- The same executable must run every process of the browser.
- `bootstrap.exe` renamed to `YoriBrowser.exe` loads `YoriBrowser.dll`
  from its own folder. If its icon or version is changed, it must be
  signed again after.
- `libcef.dll`, its data files and the bootstrap must sit together.

So the Mac's structure (one small program loading Chromium at run time)
doesn't carry over. Most of the helper does: commands, tabs and events are
plain C++ over CEF's C interface. What differs is the entry point, finding
CEF, and shared memory.

## Promises

1. The sandbox is on. The helper refuses to start without the pointer the
   bootstrap passes, and never sets `no_sandbox`.
2. Frames can be read only by the same Windows user.
3. No helper outlives the app, even when the app is killed.
4. The personal browser never has a debugging port (M8g stands).
5. The Mac helper's behaviour doesn't change.

## State

| What | Where | Forgotten |
|---|---|---|
| Helper, bootstrap, CEF files | `%LOCALAPPDATA%\Yori\state\browser\156.0.35-<helper hash>\` | when a newer one has started and none runs from it |
| Profiles | in `browser\`: `profile` and `agent-profile`, as on the Mac | `agent-profile` at each start |
| Two frame sections for each tab | memory | when the tab or helper ends |

`YoriBrowser.dll` comes in Yori's zip (Q3) and is copied from there into
that folder, beside CEF's files and the renamed bootstrap. A new helper or
a new CEF makes a new folder. For the proof the files are unpacked by the
test. The signed download is
T10h.8's design.

## Messages

The line protocol over the helper's input and output is unchanged. In
`Frame`, `shm` holds the section's name on Windows.

**Sections:** `Local\yori-browser-<128 random bits>-<slot>`, made with an
access list naming only this user, failing if the name exists. The app
opens it to read, checks its size against the frame's before copying, and
applies the same 64 MiB limit as elsewhere.

**Input and output:** a windowed program has no console, but inherits the
pipes the app gives it. Whether the bootstrap passes them on is check 2.

## The proof

A throwaway workflow, started by hand, on a GitHub Windows runner, under an
ordinary user made for the run: an administrator's token hides sandbox
failures. Then the marked checks on a real Windows 11 computer.

| # | Check | Passes when | Real PC |
|---|---|---|---|
| 1 | Sandbox | read from outside the process, the renderer's token is restricted and at untrusted or low integrity; the GPU and network processes' are recorded | yes |
| 2 | Pipes | `ready` arrives and `quit` ends it, with no console window | |
| 3 | Frames | a known page's pixels are right at 2560×1600; on the real PC, at least 50 a second | yes |
| 4 | Another user | a second user's process in the **same** logon session, given the exact name, gets "access denied"; it can open a control section that allows everyone; the access list, read back, names only this user | |
| 5 | Input | click, wheel, `<select>`, clipboard, Japanese input | yes |
| 6 | Proxy | a server's port opens at `localhost:<port>` through the app's proxy; the metadata address is refused | |
| 7 | Agent | an agent stand-in on a Linux server opens a page and reads its title; the runner and server pair through the test relay | yes |
| 8 | Killed app | with the helper suspended, so it can't end by itself, killing the app leaves none of its processes after a second | |
| 9 | Paths | works from a user folder with spaces and Japanese letters | |
| 10 | Display | sharp at 150% scale, and moved between two scales | yes |

Check 8 uses a job object that ends its processes when the app's handle
closes. The helper is started already in it, so no child escapes, and the
handle isn't inherited. Whether Chromium's own jobs nest in it is
part of the check.

**Stops the work:** 1 or 2 failing. **Blocks shipping until fixed:** 4, 6,
7, 8 or 9. **Changes the design:** 3, 5 or 10. The report goes in `docs/designs/browser-windows-report.md`, with what
wasn't run named as such.

## How it fails

- **Helper crashes:** the pane shows **Retry**, as on the Mac.
- **Antivirus removes a file:** starting fails with that file's name.
- **An older helper still running during an update:** each helper and
  CEF has its own folder, so files in use are never replaced.
- **A hostile page:** contained by check 1's sandbox. A compromised helper
  can send any frame size; the app checks it before reading.
- **A hostile program of the same user:** can read anything of theirs
  already. Not covered.
- **Session locked or remote desktop:** frames may stop and must resume.
  Tried on the real computer, and reported.

## After the proof

Its own design: the build and packaging in the release, the download
(T10h.8), notices, and the clean-account check (T10h.9). Linux (T10h.6)
doesn't wait for this.

## Questions for the owner

Both answered 2026-12-28, in the gate's **Open during build**:

1. The owner has a real Windows 11 computer but can't reach it now. The
   work goes on with the checks a hosted one can run, which still stop or
   block it as above. Those marked "Real PC" are reported as **not run**,
   and stay open in the gate's acceptance until they are.
2. The Windows programs aren't signed until Yori starts to get users, when
   the owner buys a certificate. Until then Windows may warn about an
   unknown publisher, and security software may block the helper. The
   pane's failure message names the file, and the release notes say so.

## Review

Round 1, independent reviewer, 2026-12-28. Found that checks 4 and 8 could
pass with no protection in place, that a new helper on the same CEF would
overwrite files in use, and that some failed checks had no consequence.
All changed above. Nothing has run on Windows yet.
