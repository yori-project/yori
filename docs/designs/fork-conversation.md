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
The daemon replies with typed ForkCreated (exact destination session and
terminal IDs), a definite pre-dispatch refusal or ForkUncertain. The client
returns Started immediately from those exact IDs, without a listing lookup.
A delayed listing does not turn confirmed creation into uncertainty; attach
only that exact ID and never a replacement. A client with an older peer gives an update
message without sending the request.
A successful launch uses the existing start record, holder ownership,
history, listing and pending-start recovery. No new storage or relay state.

## Transitions

1. Opening the pane menu captures the clicked pane, machine and stable
   terminal ID. A focus change cannot redirect the fork. Disable the row
   if that exact source is missing, replaced or no longer live. Jump
   anywhere and key commands capture the focused terminal on invocation.
   Use the normal provisional-tab start flow. Keep the source open.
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
4. Apply the ordinary new-session success to the provisional tab. Only
   a definite rejection closes that tab and reports the reason. An
   ambiguous answer leaves the tab open with a warning that the outcome
   is unknown and the fork may already exist. Check the machine's sessions
   before retrying. The agent explains login and history errors in its pane.

## Failure and verification

Never retry automatically. A lost answer, a transport failure or a failed
listing after launch cannot prove a refusal. The typed client ForkError
separates Refused(reason) from Unknown(error). Refused excludes errors after
holder dispatch, including a lost acknowledgement or persistence failure. Two
deliberate requests may produce two independent forks. A client cannot
force a resume, give a command or launch in another person's shared
session. A disconnect,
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

The coordinator accepted the independent review corrections for app dispatch
and lost answers. Test focus and listing changes while the menu is open,
missing and replaced sources, and uncertain starts without retries or
closing the source.

The coordinator reviewed the typed exact-ID result correction. Blanket
classification of every error as unknown was rejected because missing saved
IDs, unsupported programs and authority failures need useful refusal reasons.
Both client and app tests distinguish refusal, lost reply and confirmed
creation before listing delivery; a closed provisional ignores late success.

Follow-up review found that the ordinary start settlement assumed a listing
already existed. A confirmed exact destination must remain a distinct
awaiting-listing place through rebuilds and older listings. Its existing pane,
tab and focus survive until that session is listed or the user explicitly
closes it. This state is in-memory, not an address lookup, polling timer or
another fork request. An explicitly closed destination must not reopen when
its first listing arrives. The coordinator required this correction and regression
coverage before final acceptance.

Final review found two additional UI lifecycle races. Keyboard menu selection
must name the selected action, not a row number that can become Fork when
Stop echo disappears. Drawing, state and Enter resolve that action against the
current rows; a vanished action selects nothing. Ports keep their existing
row-clamping behavior through a separate positional selection representation.
A definite refusal closes its provisional tab first, then reports in its
surviving window, or the front window if that last tab closed the window.
The source stays untouched. Regression tests cover Echo completion and moving
the pending tab to its own window before refusal. Independent read-only design
review approved both corrections before production changes, including typed
action versus positional selection and shared row resolution for rendering,
state, navigation and activation.

The follow-up code review also requires drawn mouse targets to carry that same
typed selection, not a numeric terminal-action row. At activation its action
is resolved and revalidated against the current menu before dispatch; a missing
action does nothing. Port targets retain positional behavior. This closes the
equivalent Echo-completion race between drawing and a mouse click.

Final independent read-only code review approved the current keyboard and
mouse action binding, positional port behavior and surviving-window refusal
reporting, not only the earlier confirmed-before-listing correction. A later
test-only addition exercises an actual drawn scene hit; production code is
unchanged since that review. The final packaged tests include that regression.
