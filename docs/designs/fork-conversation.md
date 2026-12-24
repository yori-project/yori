# Design T10c.1 — Fork conversation

Gate [M10c](../gates/M10c.md) · Status **Reviewed** (2026-12-20)

## Promises

1. A machine owner may ask to fork a live owner-started agent in an
   unshared session. No helper, no other machine and no terminal address
   reused by another process can supply the source.
2. Use only a native fork of an exact saved chat. Leave the original
   conversation and pane alone. No transcript, prompt or shell command
   is assembled from terminal output. Both agents work on the same files.
3. A fork starts a new private session in another tab. It never claims
   its parent's conversation as its own, even for reboot recovery.

## State and messages

The daemon keeps the existing holder observations and session-start
hook reports. A local command's explicit UUID or the matching foreground
process's hook UUID identifies a saved chat. Never fall back to the last
session, a title, a launch address or a picker. The agent decides how
much history it has saved. A turn still running may not appear yet.

An additive major-one request behind the fork-conversation capability
carries the stable source terminal ID, terminal size and keep preference.
No caller-supplied conversation ID, folder, executable or shell arguments.
The daemon replies with the existing Created or refusal. A client with
an older peer gives an update message without sending the request.
A successful launch uses the existing start record, holder ownership,
history, listing and pending-start recovery. No new storage or relay state.

## Transitions

1. On Fork conversation in the terminal pane menu, resolve the focused
   terminal and its machine from the current layout. Use the normal
   provisional-tab start flow. Keep the active source terminal alive.
2. Require machine ownership before lookup. Check a running non-helper,
   its starter still trusted as an owner, a private source session, a
   live holder and a usable folder. On the blocking pool resolve the
   existing bound foreground report, require its process identity and
   foreground group still match, and validate the folder and UUID.
   Recheck the source before launching. Refuse a changed or missing
   source. No request carries the private ID back to the app.
3. Launch the installed program directly with fixed arguments.
   Codex receives fork and the source UUID. Claude Code receives
   --resume UUID --fork-session. No native fork is offered for agy.
   The new agent owns its new identifier. Recognise a fork launch as
   unidentified until a hook reports its own chat, so recovery never
   resumes the parent based on this command line.
4. Apply the ordinary new-session answer to the provisional tab. A
   refusal closes the pending tab and reports the reason. No success
   claim about agent login or saved history. The agent explains such
   errors in its own pane.

## Failure and verification

A lost answer never triggers a retry. Two deliberate requests may
produce two independent forks. A client cannot force a resume, give a
command or launch in another person's shared session. A disconnect,
handover or failed disk write follows existing new-session rules,
including abandonment of pending starts. The fork starts privately
even if sharing begins after validation. A stopped or stale agent
must not be guessed from an earlier process.

Use synthetic private sessions with a stand-in agent for S-182. Assert
the native argv, same folder and a distinct destination, refusal for
unknown IDs, stale observations, helpers or shared sources, an older
peer and unsupported tools. Check the source stays live and the target
does not reserve its ID. Test the action, capability, codec and call
at their boundaries.

## Review

Independent review, 2026-12-20. Keep the source UUID out of the
command shown and recorded. Never recover the fork with its parent ID,
even on a matching report. Use strict folder handling and check source
identity and ownership after any blocking lookup.
