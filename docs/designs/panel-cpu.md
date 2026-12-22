# T10f CPU supervision

[Locked gate](../gates/M10f.md) · Reviewed · 21 December

The owner replaced the CPU hold on both platforms. Keep the same
guest and grants, five seconds absolute per exchange, 100 ms CPU per
idle interval and a one-hour CPU resource limit. There is no
automatic restart, transfer retry, protocol change or disk state.

## Host decisions

The app owns a mandatory sampler independent of its request worker.
Attach it to the sandbox. Refuse automatic child reaping. Require a
successful sample and a watchdog acknowledgement before use. Start it before
releasing executable bytes on Linux and immediately after spawning on
Mac, before private input. On Linux use the process CPU clock of the
identified guest and verify its pinned pidfd, never measure the wrapper.
Signal only by pidfd. On Mac keep the direct child unreaped until
supervision joins. Read total user plus system task time, convert Mach
ticks using the system timebase, and retain the resident memory check.
Keep the app's independent Mac probe separate on its existing five
second cap and bounded exchange. Preserve all other isolation limits.

## Transitions and failure

- Count startup as idle from process creation. In idle, sample total
  process CPU periodically and immediately before allowing a request.
  At 100 ms since the last complete response, stop the guest. No
  activity in the worker, including saving a draft, resets the interval.
- Serialize sampling with both transitions. Use the existing absolute
  deadline for writes and reads. Check it again on completion. Start
  the next idle interval immediately on receipt, before parsing, disk
  work or delivery. Never hold the sampling lock across pipe I/O.
- Fail closed on a missing clock, regression, short read, failed
  supervision, process exit or broken exchange. Terminate the pinned
  guest, end the worker and retain existing bounded cleanup. Join before
  reaping. Reject stopped guests before activation and view delivery.
  Do not signal a numeric PID after it can be reused.
- Preserve accepted drafts even if an edit races a previous save or
  timeout. Close draft admission under the same mutex used to accept
  edits. Process the bounded queue in order outside that lock. Honor
  revocation and removal, never send a pending request to a stopped
  guest and reject subsequent edits.
- Sampling incurs scheduling and accounting granularity. It cannot
  enforce an exact instruction boundary or run while the supervisor is frozen.
  Both soft and hard CPU limits are 3600 seconds for plugins. The owner
  accepts this emergency allowance. The host also checks lifetime CPU
  independently. The Mac kernel alone did not stop a test guest
  ignoring the signal. The [Mac supervisor](mac-panel.md#independent-supervision)
  runs separately from the desktop to cover a frozen host.

## Checks

Use the pinned real Linux Notebook for sustained edits and the existing
stall, exit, oversized and confinement cases. Exercise CPU-bound code
in a sandbox without adding downloadable packages or changing the
independent probe. Check busy versus sleeping idle, dispatch races,
unavailable monitoring, deadlines, shutdown, both child identities and
the before and after process inventory. Cross-check Mac types on dev.
The separate native checkout owns native execution and Keychain tests.
