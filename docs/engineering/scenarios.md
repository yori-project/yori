# Scenario testing: the app's end

`yori-app-scenario` runs every scenario with app people. Its catalog
checks local milestones against locked gates. The `yori-scenario` guide
explains how to write and run scenarios.

## Writing a scenario with app people

**App people** (the app's end,
`crates/app-scenarios`: `src/app.rs`, `src/display.rs`,
`src/person/at_app.rs`, the client in `crates/automation`). Their steps
are extension traits on the core's `Person` (`AppSteps`, `TabSteps`, …),
which its prelude brings in: an app scenario's file starts `use
crate::prelude::*;`.
`w.person("alice").on(&laptop).app().await?` is Alice using the real app
(`yori-app`) at the laptop; `alice.opens_app()` opens it. Its `YORI_HOME`
is the laptop's home, so it is that machine's app, with its device key
and the machines it dials (dialed through the run's links, as a CLI
person's are); its `YORI_APP_HOME`, `YORI_CONFIG_HOME`, `HOME` and XDG
folders are its own, in `<root>/app_<person>_<machine>/`, and its
environment is cleared first. The same person may also be at the command
line, or use the app on another of their devices
(`w.person("alice").on(&desktop).app()` after her laptop's): each app has
its own folder and socket, and each person value drives only its own.

It opens its window in the background (`YORI_APP_BACKGROUND=1`: it never
takes the focus, from the person at the machine or from another run's
app; on macOS it launches as an accessory for that) on the
run's display server: on Linux one Xvfb per run, the harness's own
(`-nolisten tcp`, no `-auth`: it listens on no TCP port, only for the
run, in the run's own capped scope), started with the
run's first app person in a process group the watchdog guards, and
stopped at the end; on the Mac each app's own background window. Each
app's window has a place of its own on that screen (960 × 640, or up to
1280 × 900 for a story that asks with
`w.person("alice").on(&laptop).sized(1280, 900).app()`, as S-052 does for
its splits; places of 1280 × 900, two by two, on a 2560 × 1800 screen),
so none covers another. At most 3 apps in a run, and at most 12
terminals open in each: every step that can open one (`splits`, `does`
with `tab.new`, `session.new` or a split, `presses` with their keys,
`clicks` on a button that opens one) is refused at 12, and any step that
leaves more open fails. The app is started directly, never through the
OS's launcher, as the leader of a process group of its own; the run closes
it as closing its window does (`quit`) and kills the group if it hasn't
ended 5 s later. It is never reaped before the watchdog has let its group
go (it is waited for without reaping, its group signalled, the watchdog
told, and only then reaped), and neither is the Xvfb; a killed Xvfb's
socket in `/tmp/.X11-unix` is removed once nothing listens there. It
can't start a daemon: the `yori` it is given (`YORI_APP_YORI`) is a
stand-in that refuses (and notes each call in `yori.asked` beside it).
Only `yori connect` (Add a machine's SSH install) goes on to
the run's `yori`, with `YORI_SSH` set to the run's ssh wrapper, as a CLI
person's `yori connect` has it: the app runs it in a terminal its
machine's daemon starts, whose environment is that daemon's (its `HOME`
the machine's home, where `has_the_server_builds` puts the builds).
The app's runner, `yori-app-scenario`, builds `yori-app` (`cargo build
--workspace --bin yori-app`) when a selected
scenario tagged `app` isn't waiting for a task; `$YORI_APP_BIN` names
another.

They are driven only through the app's automation socket, with the
client the smoke checks use (replies may take 40 s,
`yori_automation::REPLY_WITHIN`): each step is a `do` (a command by its
id, as Jump anywhere runs it), an `input` (keys, text, pointer) or a click
on something by its rectangle in `state`. The socket has no events, so a
check asks for `state` again every 25 ms until it holds or its time is up.
Steps: `opens_app` (done once the app has launched: it has a tab, no tab's
terminal is still starting, and each tab of a session of its own machine has
that session's row in the sidebar, so nothing it opened at launch moves the
rows later), `quits_app`, `does(command, args)`, `presses(key)`,
`clicks(label)` (anything clickable with that label, as `state`'s `buttons`
lists them: never one under something drawn over its centre, such as a
view's own button under an open menu's row of the same name; clicked once its rectangle is the same in two states in a row,
so a row that moved as the app heard a list is never clicked where it was),
`drags_pin_onto(&m, folder, onto)` (pressed on the pin once its row is
settled, as `clicks`, and let go only once `sidebar.pin_drag` says the
drag is over `onto`, following `onto` if a row moved it meanwhile; done
once the group of the two is shown, and failing saying so if it isn't),
`opens_session(&t)` (a click on its session's row in the sidebar, once
the row is where it was in the state before, as `clicks`; also
`attach`), `types(&t, text)` (focusing its pane first, by a click on its
terminal; a key a character), `types_at_once(&t, text)` (one input, as
an input method commits it), `takes` (asks, and returns before the
answer: the app passes keys on only once it hears it drives, so a story
that types next says `drives` first), `hands_back`, `splits(&t)` (a new terminal in `t`'s
session, returned; `splits_down(&t)` the same, below), `tries_to_open_file(&m, path)` (a `file.open` expected to be refused, its words then in `message`), `runs_yori_in(&t, args, done)` (`yori <args>` typed into the pane of a terminal on the app's own machine, by the run's `yori`, waiting for its window to say `done`), `goes_to_the_pane_of(&t)` and `goes_to_the_viewer_of(file)` (`tab.select-<n>`, the tab's place in the strip, the first nine), `closes_the_pane_in_the_app(&t)` (`pane.close`, waiting for it to go), `is_refused_doing(command, args, reason)`, `scrolls_back(&t, rows)` and `keeps_a_shot(path)`
(a picture of the window for a pull request; not a check). Expectations: `sees`,
`drives`, `is_watching`, `sees_driver`, `sees_session_listed`,
`sees_note(&t, text)` (what its pane says; a pane on a machine the
sidebar no longer lists, forgotten, is found by its session's and
terminal's names), `sees_no_machine(name)`, `sees_message`,
`sees_button`, `sees_panes(n)`, `sees_scrolled_back(&t, text)` and
`sees_that(what, |state| ..)`. `takes_a_shot(path, Some(&t))` keeps a
PNG of the window or of `t`'s pane (for the owner's screens with no
board; never committed). The app reaches every machine
its home dials: a terminal on any of them (or in a session shared with
the person) is found by its session's row on its machine, under
"Machines" or "Shared with you", and once that row has gone (access
removed) by its pane's `machine`, `session_name` and `name`.

The steps for what later tasks of part 2 draw read the `state` below. Each
entry was provisional until its task landed and adopted or changed it,
changing the step with it; every task in the table has landed, so the table
is the contract. A step that reads a field the state doesn't have still
fails at once, saying which task draws it, and so do a command the app
doesn't have and a button it doesn't draw. Every field in the table is
**always present**, even when it is null or an empty list (`predicted`
between keystrokes, `tabs` with no tabs), since a step tells "not drawn yet"
from "nothing now" by the key alone. The stories' own `sees_that` checks
aren't named steps: they wait their time out and fail with what the app
showed.

| State, command or button | Status | Read by |
|---|---|---|
| `sidebar.machines[]`: `id` (stable: the machine's fingerprint), `name`, `kind` (`local`, `owner`, `shared`), `state` (one of `local`, `connecting`, `direct`, `not-answering`, `offline`, `not-trusted`, `not-checked`; `MachineState` has the first five and `not-trusted`, the ones a story waits for), `detail` (`18 ms`, `seen 3 min ago`: the later of this run's and this home's daemon's time; null for an offline machine no client of this home is known to have reached: never "never seen"), `meta` (as drawn at rest), `meta_short` (as drawn while its row is hovered: an age in short, `offline · 2d ago`), `starred`, `collapsed`, `addresses`, `sessions` (how many), `rect` (while its row is drawn), `rail_rect` (while the rail is) | **built** | `sees_machine(&m, MachineState::Direct)`, `clicks_machine`, the stories' own checks |
| `sidebar.sessions[]` (every machine's, under "Machines"): as before, plus `machine` (a machine's `id`), `meta` (its state in words), `dimmed`, `members[]` (`name`, `initial`), `shared` (the listed boolean, null for a cached or unavailable fact; never inferred from members) | **built** | S-050, S-182 |
| `sidebar.shared[]`: a session's fields, plus `machine_name`, `label` (`kai-box · pairing`), `role`, `meta` (`watch only · direct · 2 ms`) | **built** | S-054 |
| `sidebar.rail`, `sidebar.scroll`; `panes[].machine`, `panes[].name`, `panes[].session_name` | **built** | the actor, the `rail` smoke check |
| `sidebar.rows_top` (where the rows and the rail's icons start: level with the panes' top, or below macOS's window buttons), `window.buttons` (those buttons as measured, null off the Mac), `strip.jump` `{rect, compact}` (Jump anywhere's box at the strip's right end; `compact`, its magnifier alone) | 0.4.8 (the owner, 2026-11-12), **built** | the `strip_end` smoke check |
| button `Star <machine>` (on a machine not starred); commands `machine.star`, `machine.collapse`, `machine.remove`, `session.leave`, `session.open <id> [machine]` | **built** | `stars` |
| `tabs[].group` `{session, machine, label}` (`machine` the machine's fingerprint as 16 hex digits, `4f2c91d077aba91e`, which `sidebar.machines[].id` must match; `null` for the settings tab and a new session not started yet), `tabs[].dimmed` (shown from the launch cache), `tabs[].dulled` (its machine isn't answering), `tabs[].structure` (the tab's id in its session's structure), `tabs[].rect` and `tabs[].in_view` (where it's drawn, scrolled out of view too, and whether it's wholly in the strip's view); `strip`: `groups[]` (`label`, `session`, `machine`, `tabs`, `dimmed`, `dulled`, and `rect` and `drawn`, the label as drawn, shortened when full), `rect` (where tabs scroll), `scroll` and `drag` (what's dragged in it: `{tab}`, `{group}`, its first tab, or null); `panes[].refused` (an edit's refusal, said in `note` for 5 s); `jump.items[]` lists every open tab, `detail` `tab 3 · deploy · build`; commands `tab.next-session` and `tab.previous-session` | **built** | `sees_tab_group(label, n)`, `sees_the_tab_of(&m)`, S-052, S-053, the `strip`, `strip_drag` and `relaunch` smoke checks |
| `panes[].bar`: `icon` (`{kind: "terminal"}`, or `{kind: "mark", program, name, letters, svg}` for a catalog program; `svg`, the SVG mark's file drawn in place of the letters, or null), `title`, `note`, `folder`, `branch` (null outside a repository, on a machine without git, and in a shared session's panes), `diff` `{added, removed, text}` or null, `ahead` and `behind` (null with no upstream), `stale` (last values from a machine not answering), `driver` (who drives, as drawn, when it isn't this pane; a Viewer's without `· ⌘J take`), `members[]` (`name`, `initial`), `zoomed`, `dropped` (what the drawn bar left out, in this order: `bell`, `cropped`, `folder`, `diff`, `members`, `branch`, `zoom`, `split`; empty for a pane not drawn); top-level `zoomed` (the zoomed pane, or null); command `pane.zoom`; button `Zoom …` / `Zoom back …` | **built** | `sees_pane_bar(&t, branch, Some((added, removed)))`, S-057, the harness's pane bar test |
| `panes[].program` (the catalog program running there, by its catalog id, or null); `sidebar.agents[]`: `program` (its catalog id), `name`, `title`, `place` (`review · build`), `mark` (its letters), `mark_svg` (its SVG mark's file, or null), `machine` (an `id`), `session`, `terminal`, `state` (`running`, `exited`, `unreachable`), `rect` (while drawn); button `Agent <name> on <machine>` (a row); `new_tab_menu` (null while closed): `machine`, `items` (as their buttons are labelled: `New terminal tab`, `Agent <name>`), `selected`, `looking`; buttons `New tab …` (the strip's `+`), `New terminal tab`, `Agent <name>` (the menu's items); `sidebar.machines[].installed` (the catalog ids found there, null until its first look is back); commands `tab.new-menu`, `agent.start <catalog id>` | **built** | `sees_agent_row`, S-057, S-059, the harness's new-tab menu test |
| `sidebar.machines[].ssh` (its SSH address, or null) and `ssh_port` (its port, or null); `editor_opens` (folders given to an editor to open since the app opened); `ssh_card` (null while closed): `machine` (an `id`), `machine_name`, `text` (what's in its field), `suggestions` (`~/.ssh/config`'s hosts), `opens` (the folders it opens once recorded), `saving`, `error`; buttons `Open <folder> in <editor>: needs an SSH address for <machine>` and `Open <folder> in <editor>: <editor> can't take a port: …` (another machine's pin's editor button, asking or dulled), `Use <host>` (a suggestion), `Save and open` / `Save` (the card's); Jump anywhere's items of kind `ssh` (`SSH address for <machine>…`); command `machine.set-ssh <machine>`; while the card is open, keys, a paste and an input method's text go into its field (Enter saves, Escape closes) | **built** | `types_in_the_card`, S-056, the `editor` smoke check |
| `panes[].bar.members[]` (everyone watching the terminal, one per person, you last, none when only you are there): `name`, `initial` (one letter, or two), `colour` and `dulled` (hex), `palette` (its `[members]` entry), `looking`, `you`, `role`, `fingerprint` (16 hex digits), `tooltip`, `drawn`; `panes[].bar.more` ("+N"), `driver_colour` (the dulled colour of who drives, when it isn't this pane), `ring` (`{colour, alpha, driver}`, or null); `sidebar.sessions[].members[]` the same (everyone else in the session) with `more`; `sidebar.shared[].owner` (its machine's owner's avatar); buttons: each avatar's tooltip (`kai · editor · 4f2c…a91e`) and "+N"'s (`and mia, you`) | **built** | `sees_avatar`, `sees_themselves`, S-060, the `presence` smoke check |
| `panes[].bar.driver` (the hand-off board's words: `kai drives · ask`, `asked kai · cancel`, `you drive · hand back`, `nobody drives · type to drive`, or the needs-you note), `bar.link` (its last word, a link), `bar.needs_you`; `panes[].asking` (this pane asks), `askers` (who asks, everyone watching sees), `card` (`{asker, fingerprint, others}` while this pane drives and someone asks), `announced` (`{text, needs_you, drawn}`, the 3 s note and its lines as drawn), `bar.drawn_driver` (the words as drawn, shortened where narrow), `footer_drawn`; `tabs[].asker` (someone asks about a pane of a tab not shown); buttons `Ask to drive …`, `Take control …`, `Cancel request …`, `Hand back …` (the bar's link), `Hand over …` and `Not now` (the card); commands `drive.ask`, `drive.hand-over [person]`, `drive.not-now [person]` | **built**; `hands_back_to` gone (whom handing back gives control to is the daemon's) | S-062, S-063, S-064, S-067, S-068, the `handoff` smoke check |
| `person_card` (null while nothing is open; `{list: {people[]}}`, each `name`, `fingerprint`, `colour`, `initials`, `you`; or `{card: {…}}`: `machine`, `machine_name`, `session`, `session_name`, `fingerprint`, `you`, `owners`, `name`, `initials`, `colour`, `line` (`editor · here · watching`, `studio · owner · here · driving api/1`, `no access to api now`), `key` (`key 4f2c…a91e`), `controls` (null, or `{role, changing, asking, removing, dimmed}`, `asking` the question's words while asked), `said`); `panes[].bar.members[].rect` and `panes[].bar.more_rect`, where they are drawn; buttons: each avatar's tooltip, a list's names, `Role of kai: Can drive` / `Watch only`, `Remove kai from api…`, `Remove kai from api`, `Keep kai` | **built** | `clicks_the_avatar_of`, `sees_the_person_card`, `sees_no_person_card`, `sees_the_bar_offer`, S-145, the `presence` smoke check |
| `share` (null while closed: `machine`, `machine_name`, `session`, `session_name`, `they_can`, `works_for`, `making`, `code` `{code, line, role, invite}`, `copied`, `question` `{name, fingerprint, digits, text, answerable}`, `waiting[]`, `said`, `unreachable`, `read`, `people[]` with `kind`, `name`, `role`, `doing`, `sub`, `fingerprint`, `colour`, `initials`, `invite`, `removing`, `busy`); `panes[].bar.invite`; buttons `Invite people …` (the pane bar), `Watch only`, `Watch and drive when handed control`, `10 minutes`, `1 hour`, `Make key code`, `Copy`, `Let in`, `Refuse`, `Role of kai: Can drive` / `Watch only`, `Remove kai`, `Remove kai from api`, `Keep kai`, `Revoke key code #…`, `Close`; command `session.share` | **built** | `opens_share`, `sees_the_share_dialog`, `sees_a_key_code`, `sees_it_copied`, `sees_with_access`, `sees_no_access_for`, `keeps_no_key_code`, `joins_with_the_line`, S-061, S-065, the `share` smoke check |
| `history` (null unless a session history tab is shown: `machine`, `machine_name`, `session`, `session_name`, `entries[]` newest first, exactly as drawn, each `number`, `at` (ms since 1970), `day` (`Wednesday 11 November 2026`), `time` (`14:02`), `text` (in English as `yori history` prints it, but a count's thousands aren't set apart) and `people[]` (`name`, `initials`, `colour` as hex), `more`, `loading`, `said` (why it can't read, or that nothing is recorded yet; else null)); `tabs[].kind` `history` (its title `api · history`); buttons `Show earlier`, `Open the session's history` (the Share dialog's footer); command `session.history` (no arguments: the focused pane's session; or a session's id and its machine) | **built** | S-066, the `history` smoke check |
| `tabs[].bell` (the tab has the bell mark: one of its panes rang while it wasn't viewed, and it hasn't been viewed since), `panes[].bell_unseen`, `sounds` (`played`: the sounds the app asked the OS for since it opened, which a harness build counts and doesn't play; `last`: the last one's name; `muted_until_seen`: the terminals silent until seen, by id); `settings.values.bell_sound`; input event `{"type": "focus", "focused": bool}` (as the OS says the window gained or lost the focus) | **built** | `sees_bell_mark`, `sees_sounds_played`, `sees_bells`, `focuses_window`, `sets_setting`, S-101 |
| `panes[].agent` (its program's own status as the daemon last said it: `state`, the word or `null` for no record, and `turn`; `null` until the daemon has said one); `settings.values.needs_you_sound`, `finished_sound`, `agent_sound_repeat`; an agent's sounds and the settings tab's previews counted in `sounds` as the bell's are | **built** | `sees_agent_state`, `sees_sounds_played`, `sees_bell_mark`, S-071 |
| `notifications` (`setting`: `mine`, `all` or `off`; `shown`, `withdrawn`, `clicked`: counted since the app opened, a harness build showing none; `last` and `showing[]`, each `id`, `machine`, `terminal`, `kind` (`needs_you` or `finished`), `title` ("docs/1 needs you"), `body` (its line, then "on <machine>"), `desktop_id`; `shows_with`); `settings.values.notify`; input event `{"type": "notification", "action": "click", "id": n}` (as the OS says the person clicked that one) | **built** | `sees_notifications_counted`, `sees_notification_of`, `sees_no_notification_of`, `clicks_the_notification_of`, `sets_setting`, S-073 |
| `echo` (`available`: whether the app has a voice here, macOS only; `speaking`; `text`: what is being read, as spoken; `pane`: the pane it was read from, null for a voice's preview; `echoes`: the echoes the app asked for since it opened, which a harness build counts and doesn't speak; `voices`: the identifiers the settings tab offers, a harness build's being `harness.voice.one` and `harness.voice.two`), `tabs[].echo` (the tab has the echo mark), `settings.values.echo_voice`, `pane_menu` (null, or the pane it is open on, `x`, `y`, its `items` with `label`, `key` and `dimmed`, and `selected`); `dropdown` (null, or the settings tab's open drop-down list: `row`, `"echo_voice"` for the voice's, `items` by name, `selected`, `top` and `rows`; every drop-down's); the buttons "Stop echo" (the echo mark), "Echo voice: <name>" (the drop-down's button, saying the voice set) and "Echo voice option: <name>" (each voice in its open list); input event `{"type": "echo", "action": "finish"}` (the voice finishing, which a harness build's never does by itself); a pointer event's `"button": "right"` opening the menu, in every pane | **built** | `right_clicks_the_pane_of`, `sees_pane_menu`, `sees_no_pane_menu`, `picks_from_the_pane_menu`, `splits_from_the_pane_menu`, `sees_echo`, `sees_echo_mark`, `clicks_the_echo_mark`, `the_voice_finishes`, S-102 |
| `hover_link` (null, or the link marked under the pointer while the link key is held: `pane`, `target`, `spans[]` of `row`, `from` and `to`, one past its last column, in the view), `links` (`opened`: the links the app asked to open since it opened, which a harness build counts and opens none of, `YORI_TEST_LINK_OPENER` naming a stand-in it runs with the target; `last`: the last one's target; both count a text file given to the system to open too; `copied`: the last one "Copy link" put on the clipboard; `opens_with`: `system`, `stand-in` or `harness`); input event `{"type": "modifiers", "held": ["ctrl"]}` (the modifiers held from then on, as the OS says them; a `pointer` event with no `mods` keeps them) | **built** | `holds_the_link_key`, `points_at`, `clicks_on`, `right_clicks_on`, `sees_link_marked`, `sees_no_link_marked`, `sees_links_opened`, `sees_link_copied`, S-110 |
| `panes[].find` (null while the pane's find field is closed; else `query`, `selected` (its words selected: what is typed replaces them), `case` and `regex` (the toggles), `count`, `current` (the match gone to, from 0; null with none), `said` (what the field says: `3 of 20`, `no matches`, what's wrong with a pattern), `error` (what's wrong with a pattern, else null), `lit[]` (each match lit in the view: `row`, `from`, `to`, one past its last column, and `current`)); the field's buttons "Match case", "Regex", "Previous match", "Next match", "Close find"; commands `terminal.find [text]`, `terminal.find-next`, `terminal.find-previous` | **built** | `opens_find`, `types_in_find`, `sees_found`, `sees_find_error`, `sees_lit`, `sees_find_closed`, S-130 |
| `update_pill` (the sidebar footer's update pill): `shown`; `state` (`offer`, `updating`, `reopen`, `failed`, or null while it isn't shown); `words` ("Update 0.4.18", "Update", "Updating 1 of 3…", "Reopen Yori", "Update failed") and `drawn` (the words as the footer drew them, null in the rail); `tooltip`; `clickable` (false while it updates); `version` (the release offered, null when only machines are behind); `updates` (the machines a click would update, by name, this machine first); `at` and `of` (while updating); `not_updated` (how many machines weren't) and `beside` ("1 not updated", or null); `rect`, `beside_rect` (where each was drawn, else null) and `dot` (the rail's dot on the gear, by its centre, else null). `reopens`: how often a reopen was asked for since the app opened ("Reopen Yori" clicked, or Update all ended with this machine updated) (a harness build counts them, starts nothing and doesn't quit). Buttons: the pill by its tooltip (`Updates this machine to …`, `Reopens Yori …`), `See why in Settings` (the words beside it) | **built** | `sees_no_update_pill`, `sees_the_update_pill_offer`, `sees_the_update_pill_say`, `sees_the_update_pill_updating`, `sees_machines_not_updated_beside_the_pill`, `sees_the_update_dot_on_the_rail`, `clicks_the_update_pill`, `clicks_not_updated_beside_the_pill`, `sees_settings_say_why_it_was_not_updated`, `sees_reopens_counted`, S-120 |
| `panes[].predicted` (the characters drawn as predicted, whose echo hasn't come, in order; `null` when none), `panes[].rollbacks` (how often every prediction was taken away); `perf.predicted_key_ms` (`p50`, `p95`, `max`, `keys`: keypress to the frame drawing its prediction) | **built** | `sees_predicted(&t, text)`, `sees_nothing_predicted(&t)`, `records_prediction_times()` (the numbers in the story, never a failure unless no predicted key was drawn), S-051 |
| `sidebar.pins[]`: every pin of every machine this home owns, as drawn: `id`, `machine` (the machine's `id`, as everywhere), `machine_name`, `folder` (its folder's name, `api`), `path` (absolute there), `group` (its group's name, or null), `group_id`, `tabs` (tabs open with a pane in it or under it), `kept` (its daemon has kept it; until then its quick actions say it is still being pinned), `missing`, `open` (its files shown), `rect` (while drawn); `sidebar.pin_drag` (null, or once a dragged pin has moved: `machine`, `pin` and `over`, the pin's or group's `id` it would join if let go now, where the pointer is over the rows as drawn now, or null); `sidebar.files[]`: the trees' rows as drawn (`machine`, `pin`: null in the folder tree, else the open pin's `id`, `path` from home in the folder tree, `""` for "~ (all folders)", absolute in a pin's, `name`, `kind` `folder`, `file`, `more` or `note`, `depth`, `expanded`, `rect`); `sidebar.machines[].folders` (its folders shown); commands `pin.add <machine> <folder>`, `pin.remove`, `pin.open`, `pin.files <machine> <pin>` (its files shown or hidden, as its click), `pin.group <machine> <pin> <onto>`, `pin.ungroup`, `pin.rename-group <machine> <a pin in it> <name>`, `machine.folders <machine>`, `folder.toggle <machine> [path] [pin]` (in that pin's tree, given one), `folder.hidden`, `folder.refresh`, `folder.new-terminal`, `file.copy-path` (a folder or pin by its path from home, absolute, or a pin by its name) | **built** | `pins`, `drags_pin_onto`, S-052, S-056, S-149 |
| `viewer` (focused file viewer or null), `viewers[]` (including splits with `host_pane`, `host_terminal`, `ratio`, zero-based inclusive `highlight_lines`): `pane`, `machine`, `path` (as asked, from home: `src/main.rs`), `file` (as read, absolute), `name`, `read_only`, `dirty`, `state` (`reading`, `reads` (how many reads of it have come back: a test waits for the next), `shown`, `failed`), `error`, `rows` (the lines in view, as drawn), `top`, `lines`, `size`, `highlighted`, `language`, `binary`, `cut`, `encoding`, `notes` (what its bar says), `stamp`, `selection`, `find` (`query`, `matches`, `current`); `tabs[].kind` `viewer`; commands `file.open <machine> <file> [line[-end_line]] [--split\|--tab] [--background]` (reuses an open viewer), `viewer.find [text]`, `viewer.find-next`, `viewer.reload` | **built** | `opens_file`, S-054, S-055, S-219–221 |
| `viewer.mode` (null, or for a file with a preview `preview` or `source`); `viewer.image` (null but for a picture or a drawn SVG preview: `error`, else `format` and `frames` (both null for an SVG), `width`, `height`, `raster` (`[w, h]` as drawn), `texture` (new each time it is drawn again), `zoom` (`"fit"` or the scale) and `pan`); `viewer.markdown` (null but for a drawn Markdown preview: `error`, else `blocks[]` (each kind: `heading`, `paragraph`, `code`, `quote`, `list`, `rule`, `table`), `texts[]`, at most 200 of each, `scroll` and `most`, how far it can scroll); command `viewer.toggle-preview` | **built** | S-236, S-237, S-238 |
| `sidebar.menu` (null while no row's menu is open: `on` (the kind of row), `machine`, `path`, `items[]` of `label` and `dimmed`, `selected`); `sidebar.field` (null while nothing is being named: `for` (`new_file`, `new_folder`, `rename`), `path`, `text`, `error` (why the name was refused, or null), `waiting` (sent and not answered)); `sidebar.drop` (null while nothing dragged has somewhere to go: `machine`, `folder` (from home, `""` for the home), `row` (`machine`, `pin`, `folder`)); input event `{"type": "files", "action": "over", "x": 10, "y": 20, "paths": ["/tmp/a.txt"]}` (`over`, `leave`, `drop`: files dragged from the system) | **built** | `SidebarFileSteps`: `right_clicks_the_row`, `picks_from_the_row`, `sees_the_row_menu`, `names_the_entry`, `sees_the_name_refused`, `drags_the_row_over`, `lets_go_over`, `sees_the_drop_marked`, `holds_files_over`, `drops_files_on`, `drops_files_in_the_window`; S-233, S-234, S-235, S-239, S-240, the `os_drop` smoke check |
| buttons `Show folders on <machine>` and `Hide folders on <machine>`, `Folder ~ on <machine>`, `Folder <name> on <machine>`, `File <name> on <machine>`, `Pin <name> on <machine>` (also a pin's row), `Unpin <name> on <machine>`, `New terminal in <folder> on <machine>` (a pin's; a folder row's is `New terminal in <name> on <machine>`), `New terminal in each of <group> on <machine>`, `Copy path of <name> on <machine>`, `Group <name> on <machine>`; `Start <agent> in <folder> on <machine>` (a pin's agent), `Open <folder> in <editor>` (a pin of this machine's), `Open each of <group> in <editor>` | **built** | S-055, S-056 |
| `sidebar.machines[].meta` is empty while a machine answers (its words are in `detail` and `state`), plus `label` (`This machine` for this one), `this`, `hidden_shown`; `sidebar.shared[].meta` `watch only` while connected; `sidebar.sessions[]` plus `pins` (the pins' `id`s it is drawn under; empty: in its machine's list), `mark` (its first agent's catalog id, or null), `more_agents`, `subtitle` (its agent's title, or null); `sidebar.pins[]` plus `sessions` (the sessions drawn under it); `sidebar.files[]` has no `~` row (home's entries at depth 1, listed once its folders are shown; hidden by default for every machine); `folder.toggle <machine>` with no path is `machine.folders`; buttons `Unpin <name> on <machine>` (a pin row's pushpin); hidden files are shown from a row's menu; `Folder ~ on <machine>` is gone; dropping a pin on its machine's row takes it out of its group | **built** | S-055, S-056, the `files` smoke check |
| `prompt.text` for a branch switch with changed files or other terminals in the checkout ("Switch to feature? 3 uncommitted files come with you."); button `Switch branch` (the question's), `Switch branch from <branch>` (a pane bar's branch, the changes view's branch button), `Show changes` (a pane bar's diff); commands `git.switch-branch [branch]` (no argument opens the switcher), `git.create-branch <branch>`, `changes.open`, `changes.stage-hunk [<path> <n>]`, `changes.unstage-hunk`, `changes.stage-file [path]`, `changes.unstage-file`, `changes.commit [message]`, `changes.next-file`, `changes.previous-file`, `changes.next-hunk`, `changes.previous-hunk`, `changes.layout`, `changes.compare`; `tabs[].kind` `changes`; top-level `changes` (the changes view focused, else the one opened last, or null): `pane`, `machine`, `root`, `title`, `shown`, `branch`, `upstream`, `ahead`, `behind`, `compare` (`uncommitted`, `branch`), `base`, `layout` (`unified`, `side-by-side`), `files[]` (`path`, `from`, `change`: `modified`, `new`, `deleted`, `renamed`, `copied`; `list`: `staged`, `not-staged`, `branch`; `staged`, `added`, `removed`, `binary`, `hunks`, `selected`), `selected`, `hunk`, `rows`, `folds`, `words`, `notes[]` (what the diff says in place of lines), `commit` (the button's label), `message`, `editing`, `reading`, `busy`, `said` (`{ok, text}`: what the last change said), `problem`, `no_git`, `cut`; top-level `switcher` (or null): `pane`, `filter`, `items[]` (`name`, `label`, `kind`: `current`, `local`, `remote`, `create`), `selected`, `listed`, `problem`. `switches_branch` waits for the pane's bar to show a branch, `stages_hunk` for the view to list the hunk, `commits` for the commit to finish (and fails with git's reason) | **built** | `switches_branch`, `stages_hunk`, `commits`, S-058, the harness's changes view test |
| `changes.highlight` (the highlighting of the file shown): `state` (`plain`: no language its path says, or no side read highlighted; `reading`: a side it needs isn't in yet, so every line is still plain; `highlighted`) and `notes[]` (what the file's header says of sides that aren't highlighted: `not highlighted: over 1 MiB`); `changes.lines[]` (the diff's lines from the first row in view, at most 200, an unchanged line listed once side by side, as its left column is drawn): `kind` (`context`, `removed`, `added`), `old` and `new` (its numbers, or null), `text`, and `roles` (each highlighted run and its `[syntax]` role in order, `[["fn", "keyword"], …]`, empty for a highlighted line with none; null for a line that isn't highlighted) | **built** | S-114, the `changes` smoke check |
| `changes` gains: `sync` (the sync button, or null with no branch checked out: `label`, "↓3 ↑2", "Publish branch" or "Pulling…"; `runs`, what a click runs in order, of `pull`, `push`, `fetch`, `publish`; `reason`, why a click does nothing now); `menu` (`open`; `items[]`, the git menu's rows whether it is open or not: `label`, `dimmed`, `reason`, and for a submenu's row its own `items[]`; `selected`; `submenu`: `commit`, `branch`, `stash` or null; `submenu_selected`); `picker` (or null: `purpose`: `stash-apply`, `stash-pop`, `stash-drop`, `delete-branch`, `merge`, `publish`; `filter`, `items[]` (`value`, `label`, `meta`), `selected`, `listed`, `problem`); `field` (the field under the header, or null: `purpose`: `stash`, `stash-all`, `rename`; `text`, `hint`); `conflicts` (how many; each is in `files[]` with `list` `conflicts`); `stashes[]` (`index`, `name`, `subject`, `age`); `outcome` (what the last action said, or null: `ok`, `text`, `run_in_terminal`, the git command's words or null). Buttons `Git menu` (the "⋯" button), `Sync: <label>` (the sync button), the menu's rows by their names (a submenu's `Stash ▸`; a dimmed row's label is its reason), `Run in a terminal`, `Mark <path> resolved` (a conflict's checkbox), `Drop stash` (the question's). Commands `git.pull`, `git.push`, `git.publish`, `git.fetch`, `git.sync`, `git.stash [message]`, `git.stash-all [message]`, `git.stash-apply [n]`, `git.stash-pop [n]`, `git.stash-drop [n]`, `git.rename-branch <name>`, `git.delete-branch [branch]`, `git.merge [branch]`, `changes.amend`, `changes.undo-commit`, `changes.menu`. `picks_from_the_git_menu(rows)` opens the menu and clicks each row once the menu shows it by its whole name, `types_in_the_git_menu(text)` types into the field or a picker's filter once one is open, `sees_git_outcome(ok, text)` waits for the action and the read after it to finish | **built** | `picks_from_the_git_menu`, `types_in_the_git_menu`, `sees_git_outcome`, S-111, S-112, S-113, the harness's changes view test |
| `changes` gains `stage_all` and `unstage_all` (null while not drawn: an empty list, or not Uncommitted; else `{reason}`, null or why it is dimmed) and, on each of `files[]`, `discard` (null, or `{label, asks, reason}`: `Discard changes`, `Delete file` or `Restore file`, whether it asks first, why it is dimmed) and `discard_hunks` (how many of its hunks offer Discard hunk), whether or not its row is hovered; the git menu's rows `Stage all`, `Unstage all` and the selected file's Discard row among `menu.items[]`. Buttons `Stage all`, `Unstage all` (a dimmed one by its reason), `Discard changes`, `Delete file`, `Restore file` (a hovered row's icon), `Discard hunk` (a hovered hunk's), and the question's `Discard changes`, `Delete file`, `Discard hunk` and `Cancel`, with `prompt.text`. Commands `changes.stage-all`, `changes.unstage-all`, `changes.discard-file [path]`, `changes.discard-hunk [path n]`. `clicks_while_pointing_at(over, label)` points at the button `over` (a row by its path, a hunk's `Stage hunk`) and clicks `label` once it is drawn | **built** | `clicks_while_pointing_at`, S-147, S-148 |
| `panes[].kept` (whether its machine lists the pane's terminal kept; null while it isn't listed), and `settings.values.keep_terminals`. | **built** | `sets_switch`, `toggles_keep`, `has_written_down_as_kept`, S-104 |
| no new field: a session's tabs as a group of the strip (`tabs[].group.label` and `tabs[].panes`, each pane's `session_name` and `name`), read as one layout. Its protocol people read the machine's own structure (`sees_layout`, `no tabs` for a solo session). `yori join` of a session of several terminals lists them and ends, which `joins_with` at the command line takes as joined. | **built** | `sees_tabs`, S-103 |
| `panes[].bar.private` (whether its bar, dragged onto a strip, takes its terminal to a private session: a shared session's pane, for an Owner of it); `drag.target` `{"private": true, "before"}` (the first tab of the group its new session's group lands before, or null); command `pane.to-private [pane]`, refused at once for a tab's only pane (nothing is said to the others). | **built** | `drags_to_a_private_session`, `moves_the_pane_to_a_private_session`, `drags_the_pane_but_it_stays`, `sees_the_pane_say`, `sees_no_app_pane_of`, S-105, the `tabs` smoke check |
| `sidebar.machines[].worktrees` (the count beside the worktrees icon on its row, null with no icon); `tabs[].kind` `worktrees`; `worktrees` (null while no worktrees tab is open; client.md, "Automation surface", has every field: the list's `rows`, the shown worktree's `detail` with its `tree`, `diff` and `text`, Clean up's `dialog`, `said`, `reading`, `reads`); buttons `Worktrees on <machine>`, `Worktree <folder>`, `Clean up <folder>`, `Folder <path>` and `File <path>` (from the worktree), `Remove`, `Remove anyway`, `Cancel`, `Also delete branch <branch> if merged`; commands `worktrees.open [machine]`, `worktrees.clean-up [path]`. | **built** | S-115 to S-118, `comes_back_until_they` |
| `worktrees.measured` (how many lists came again by themselves with sizes measured since); each `worktrees.rows[]` in the order drawn, initially biggest first: a `repository` row gains `worktrees`, `size` (bytes together, null while any isn't measured) and `words` ("2 worktrees · 19.3 GB"); a `worktree` row gains `size` (bytes, null while not measured), `size_words` ("104 MB", "measuring…", "size unknown") and `merged`, and loses `removable` (every row is a linked worktree; no row is a main checkout's, so no mark is "main checkout"). Button `Worktrees on <machine>` is the icon on the machine's row | **built** | S-115, S-117, S-118, S-121 |
| `history.entries[].resume` (null, or the Resume button on a terminal's start with an agent's conversation: `program`, the agent's catalog id, and `can_run`, false while dimmed or while a Resume from the tab is starting); `history.said` also says why the machine refused the last Resume, until the tab next reads; button `Resume` (a dimmed one by its tooltip, "yori-fake-agent isn't installed on studio") | **built** | `sees_the_agent_conversing`, `sees_resume_offered`, `is_refused_resuming`, `starts_the_agent_in_a_missing_folder`, `makes_the_folder`, `sees_the_session_id`, S-131 |
| `sidebar.sessions[].terminals[].mark` (the catalog id of the agent or running tool shown on that terminal's sidebar row, or null); `sidebar.sessions[].mark` falls back to the first running tool when the session has no agent | **built** | S-132 |
| `prompt.kind` (`end-watched` for a question about ending a terminal someone else may be on, else `other`) and `prompt.dimmed` (why its confirm does nothing now, or null); `footer` saying who ended a terminal whose pane went ("kai ended `sh` in api"); requests `hold-listing` and `take-listing` (`machine`, by name), for an app a test started | **built** | `closes_the_tab_of`, `is_asked_to_end`, `is_asked_nothing`, `title_of_the_pane_of`, `sees_the_footer`, `holds_the_listing_of`, `takes_the_listing_of`, S-142 to S-144 |
| `panes[].bar.ports[]` (`port`, `local`, `text`: `3000 ↗` or `3000 → 3001 ↗`, `in_menu`), `panes[].bar.more_ports` (`+2`, or null), `ports` in `panes[].bar.dropped`; `forwards` (`told`; `list[]`: `machine`, `machine_name`, `port`, `local`, `listening`, `text`; `said[]`: `machine`, `machine_name`, `text`, `refused`); `links.last` the page a chip, a card's Open or a loopback link opened; buttons `Open port <port> of <machine>` (a chip, and a row of `+N`'s menu), `More ports of <machine>` (`+N`), `Forward a port of <machine>…`, `Open <machine>:<port>`, `Stop forwarding <machine>:<port>`, the field `Port of <machine> to forward`; commands `forward.open <machine> [port]`, `forward.stop <machine> <port>` | **built** | `starts_a_web_server_in`, `sees_port_chips`, `sees_forwards_in_the_app`, `sees_the_card_say_of_forwards`, `is_shown_through_the_forward`, S-161 to S-164 |
| `connect` (always there; a card, with one list, that follows SSH runs): `card` (whether Add a machine's card is open), `shows` (`list`, `advanced`, `pairing`, `run`), `page` (`list`, `advanced`), `nearby` `{state: not-looked, looking (asked, nothing said yet), found (the daemon looks, or a look answered: `machines` is what is waiting, maybe none), failed (`why`); looking (the daemon looks: for as long as the card is open when it tells them, else while a look is under way); told (this machine's daemon tells each machine as it finds it and as it goes: nothing is asked again; false, with `state` `failed`, `looking` false and `why` "this machine's daemon isn't answering", while the connection to it is away; false for a daemon before protocol 30, which is asked again 3 s after each answer while the card is open, its last answer kept while the next look runs); lan_off (this daemon's `lan` is off); machines[]: name, fingerprint, addresses, paired (this home has paired it: listed after the others, with "paired" in place of Add); why}`, `hosts[]` (`~/.ssh/config`'s hosts no machine here has as its SSH address), `pairing` (`null`, or `kind`: `dial`, `window`; `with` (the other device: the machine dialed, or in a window the device that dialed in once its code shows, else `null`), `stage`: `waiting`, `code`, `paired`, `failed`; `code`, `lets_in` (one line), `answered`, `peer_said_yes`, `paired`, `why`, `note`), `code` (the code shown now, `482 · 913`, else `null`), `fields` (`address`, `key`, `key_address`, `key_name`: what's typed), `editing`, `suggestions[]` (every host read), `program` (the `yori` an SSH run runs), `run` (`null`, or `dest`, `name`, `pane`, `state`: `running`, `done`, `failed`; `reaching` (before it has looked: ssh may ask in its terminal), `steps[]` (`step`: `reach`, `look`, `go-ahead`, `copy`, `start`, `trust`, `connect`; `label`, `state`: `pending`, `current`, `done`, `failed`; `detail`), `summary`, `plan` (`null`, or `kind`, `items`, `note`), `question` (`null`, or `id`: `go-on`, `linger`; `text`), `answering`, `done` (`null`, or `name`, `result`, `rtt_ms`, `warning`), `failed` (`null`, or `why` (as `yori connect` said it, or null when it ended without a word), `said` (the card's plain line), `undone`), `exit_code`, `events` (whether it was run with `--events`)), `added` (`null`, or `state`: `adding`, `done`, `failed`; `text`), `refused`; commands `machine.connect`, `pairing.open`, `connect.pair <machine>` (with the card closed: one look, then paired with if listed, else said in the footer), `connect.answer yes\|no`, `connect.look-again`, `connect.install <address> [name]`, `connect.go-on yes\|no`, `connect.linger yes\|no`, `connect.add-key <key> <address> [name]`; buttons `Close the card`, `Add <machine>` (waiting nearby), `Add <host> over SSH`, `SSH address` (the field), `Use <host>`, `Add address`, `Look again`, `Copy yori pair`, `Copy lan = true`, `Let another device add this one`, `Advanced`, `Back`, `Device key`, `Address`, `Call it`, `Add device`, `They match`, `They don't`, `Cancel`, `Stop`, `Close`, `Answer in a terminal`, `Install`, `Keep them running`, `Not now`, `Try again`, `Show details`. A harness build runs `YORI_TEST_CONNECT`'s file in place of `yori connect` while it exists (the `connect` smoke check's stand-in) | **built** | S-050, the `connect` smoke check |
| `settings.values.usage_reports`: `true`, `false`, or null while the setting can't be read or, left out of the file, isn't confirmed yet (10 s); switches `Anonymous usage reports: on` and `Anonymous usage reports: off`, and the button `What is sent, why, and how long it's kept`, which opens the privacy policy (`links.last`). The run's own collector (`UsageCollector`) keeps the reports sent to it; the app is given its address at its start. | **built** | `reports_usage_to`, `runs_without_a_daemon`, `uses_the_app`, `leaves_the_usage_setting`, `has_settings_that_save`, `sees_reports_on_by_default`, `usage_facts_of_the_app`, `sees_reports`, `uses_the_app_unreported`, `sees_usage_kept`, `sees_no_usage_kept`, S-183, S-184 |
| `snippets`: `items[]` (`id`, `name`, `command`, `machine`, `target`, `new_tab`), `file`, `status` (`saved`, `couldn't save: …` or null), `saving`, `selected`, and `form` (null, or `editing`, `from`, `name`, `command`, `machine`, `target`, `new_tab`, `field`, `selection`, `marked`, `changed`, `error`, `rects`); `dropdown.row` `snippet_machine` or `snippet_target`, their buttons (`Machine: Current machine`, `Target: Shell`), rows (`Machine option: build`) and the switch (`Always open a new tab: off`); `jump` items of kind `snippet`, and `jump.selected` null while nothing is selected; the pane menu's `Create snippet`; commands `snippet.create` and `snippet.run <id>` | **built** | S-185 to S-194, S-201 to S-206, the `snippet_form` smoke checks |
| `quick_actions`: `items[]` (`id`, `label`, `kind`), `surfaces` (`pane_bar`, `new_tab_menu`, `pin`, `folder`, `file`: each what is placed there, as the file names it), `show_detected_agents`, `icons[]` (the person's files read) and `file`; in Settings, `rows[]` as listed (`id`, `name`, `group` it is in or null), `selected`, `menu`, `form` (null, or `editing`, `new`, `label`, `kind`, `target`, `items`, `in_pane`, `icon`, `tint`, `machines`, `error`), `preview`, `said`, `can_undo` and `status`; `drag` of kind `quick_action` (`id`, and `says`, what letting go does) | **built** | `scrolls_the_panel_to`, `drags_over`, `lets_go`, `drops_on`, `undoes`, S-207 to S-218, the `quick_actions_form` smoke checks |

A run that fails keeps each app person's `shot.png`, last `state`
(`state.json`) and `app.log` in its report (at most 10 s for each).

**S-050…S-059 notes.** The user stories of the app's
part 2, in `scenarios/app/`, each across two to four process machines
with app people. Each was pending while a task its story needed was
unbuilt (`w.needs(&[…])?` first; `MAY_PEND`); every one of
those tasks is built, so all ten run and none calls `w.needs` now. S-053
runs (its story needs nothing else; it waits for its machines to answer
before opening their sessions), and no story waits for the sidebar or the
strip any more; S-058 runs (Alice switches studio's `web` to
`feature` from the pane bar, told first that her changed files come with
her, opens the changes view, sees a modified, a new and a renamed file,
stages one hunk and commits it; `git log` on studio has it, and the bar's
numbers follow), and S-054 runs with the file viewer (its viewer refused
on kai-box: "only an owner of kai-box can use its files"); S-050 runs too
(Alice opens Add a machine, her
daemon watching (`nearby.told`) and build not waiting (it listens for
nobody yet; studio, which listens for her laptop, is);
Bob then runs `yori pair` on build, and build shows under Waiting
nearby as her daemon finds it, told and never looked for again (no 3 s
look); she pairs by the code Bob is shown, and build shows in her sidebar).
S-051 runs too: across a 150 ms link (each way) it waits
for build to answer, has the shell echo `echo ` where it was typed, then
sees `typed-at-once` predicted (whole, so before its first echo is back:
while it looks, the link is 500 ms each way, a 1 s window under the 2 s a
guess waits, never the 300 ms a busy machine's look at the app could
miss; how fast it is drawn is recorded, not timed) and confirmed by its
echo,
records the predicted keys' times (`records_prediction_times`: failing
only if the window drew frames and none a predicted key; one that drew
none, as on a Mac whose display covers it, has nothing to time, said
so), sees a
program that echoes letters in capitals take every prediction away and
nothing predicted after, then the partition, the bound (9 inputs of 8
KiB, each one input-method commit, `types_at_once`, into a program that
reads and drops them: the first 8 go, the 9th is said not sent) and the
healing (Ctrl+C pressed, as a key, to end that program; then the shell's
echo, `healed-42`), then a longer outage. The keys sent into the outage
reach build as soon as it is heard again. An app person's `types` and
`types_at_once` fail at once on a control character other than Enter and
Tab, which no key types (the app would send nothing), naming it and its key,
which is pressed instead (`presses("ctrl-c")`). In S-055 Bob creates source, a binary and a 10 MB log
in build's `src` by command (writes cap at 8 MiB). Alice opens each via the sidebar. Returning to
`main.rs` refreshes Bob's append. S-052 uses two 1280 × 900 windows (`sized`) for its splits.
S-054's Kai is a protocol person, since removing a member is his daemon's
`Untrust`; kai-box, then trusting nobody, closes Alice's connection saying
why before it stops listening, so her app drops the session at once. Then
kai-box's row is `not-trusted`, not offline, her pane is `detached` (its
note says her access was removed) rather than `reconnecting`, and her `yori
join` window at the command line has ended saying `your access to kai-box
was removed`. The harness tests in `tests/app.rs` prove the actor, and
the sidebar's part of the stories (written while the stories waited for later
tasks): an app person on the laptop sees every machine with its state, opens
a session on another across the link and stars a machine, where ⌘N then
starts a session; another sees a session shared with them, watches it, and
sees its row go and its pane say so when their access is removed; a third
leaves a shared session (`leaves_shared`, "Leave…" and its question), giving
up their access there, and kai-box is forgotten. The pane bar's part of S-057 (all
but the catalog program's icon): an app person on the laptop sees build's
branch and diff on a pane there, read on build; they change after a file is
edited in the pane, go when it `cd`s out of the repository, never show on
studio, which has no git (and nothing is said), and a split in the 960 px
window drops pieces in the order `panes[].bar.dropped` lists, the folder
first; zoom fills the tab and goes again. `bar_shots_for_the_owner`
(ignored; `YORI_SHOTS=<dir>`) takes the pane bar's shots. Every story runs
(`UNBUILT` and `MAY_PEND` are empty). S-057 shows the stand-in agent's mark on build's pane, gone once
it has ended; S-059 shows agents on studio and build in the agents section
with their marks and places, a click going to build's, and build's row
saying "exited" once its agent, the terminal's own program, ends on Ctrl-C.
S-056 starts build's most-used agent from the pin `ci`'s quick action (its
button shows once build's look is back; the story waits for build to have
kept the pin first, since a pin just added is the folder as typed until
then, unless its home was listed first, and its quick actions say it's
"still being pinned"), and opens the laptop's pin `notes` in the stand-in
editor, which notes the folder in the laptop's `editor.opened`. Then build's
pin `ci`: build has no SSH address, so its editor button says it needs one
("Open ci in yori-fake-editor: needs an SSH address for build"); clicked,
the SSH address card opens with its field empty, Alice types `alice@build`
(as an input method commits it, `types_in_the_card`) and presses Enter, the
card closes, and the stand-in editor, run on the laptop with the test
catalog's remote form, notes `--remote alice@build <ci's folder on build>`;
the button then asks for nothing. In a laptop terminal of the same app she
runs `yori machines ssh build ci-box` (the window stays focused): the
sidebar's machine has the new address, and the next click on the button
notes `--remote ci-box …`, with no focus change. `tests/app.rs`'s new-tab
menu test: an app person on the laptop opens the menu from the strip's `+`
on a pane on build, sees build's stand-in agent offered after a terminal,
picks it, and it starts in a new tab of that session with its mark, listed
under Agents. `catalog_shots_for_the_owner` (ignored; `YORI_SHOTS=<dir>`)
takes shots of the catalog's marks and the new-tab menu, with stand-ins
under three catalog programs' names. A
plain shell reports its folder only when told to (OSC 7, which the stories
print after `cd`): the daemon lists a terminal's folder from that, else from
the folder its foreground process is in (the stories still print OSC 7,
which wins), else where it started. And the actor itself: an app person at studio opens, from the sidebar, a
session started on studio from the laptop's command line through the
run's link, and each sees the other's typing; the app takes control,
splits and quits; a failed run keeps the app's shot and last state; one
person's apps on two devices are driven each on its own; an app whose
daemon died starts none; and the stories' machines keep git's settings
out and may have no git. `tests/watchdog.rs`: a killed run leaves no app
or display server. On Linux these run in `cargo test`; on the Mac only
with `YORI_TEST_APP_WINDOWS=1` (`just app-actor`), since there an app's
window opens on the logged-in display.

**S-095 notes.** In `scenarios/app/machine_settings.rs`,
written first and seen failing (the open app kept build after `yori
machines rm build`, the owner's sign-off run). Process machines laptop
and build, paired, and the SSH server studio (S-036's container, its
stand-in ssh). Ben, at build (a protocol person), runs `cat` there and
keeps a file; Lou starts a shell on the laptop. Alice's app on the laptop
shows build: a pane on `cat` she types into, and a viewer tab of the
file; Ben notes her app's connection in build's `yori net`
(`connections_from`), and then Bob, at the laptop's command line, opens
`yori attach --on build` on the same terminal (`peeks_at`). In the
laptop's shell, in the same app, she runs `yori machines rm build`
(`runs_yori_in`), the window staying focused: on one clock from the
removal, within 1 s build's row is gone and its pane says "detached:
build was removed", and within 2 s build's `yori net` no longer lists her
app's connection (`sees_closed`). Bob's window, left as it is,
still works: he takes it and his typing echoes. The pane keeps its
screen, isn't driving, and its tab stays grouped "api · build"; the
viewer refuses `viewer.reload` saying "build was removed"; keys she types
there go nowhere, and closing the pane changes nothing on build (Ben
attaches, takes, types, and never sees her keys; `api` is solo, so its
tabs were her app's own and build keeps none). Then Bob installs Yori on studio with `yori connect`
(S-036's steps) and starts a terminal there, attached; Alice's app lists
studio as soon as it is recorded, with no focus change, and she opens
it. Bob removes it with `yori connect --uninstall`: on one clock from its
end, within 1 s studio's row is gone and Alice's pane says "detached:
studio was removed"; Bob's window there ends only as studio's daemon
ends its terminal ("[terminal ended"), and the laptop dials nothing.
Tagged `app`, `cli`, `ssh`, `network` (skipped where there is no
Docker); milestone M5c.

**S-096 notes.** In `scenarios/app/machine_settings.rs`,
seen failing first against the app before its Machines settings (`no command called
\`settings.machines\``). Process machines laptop, build and studio, the
laptop paired with both. Ben, at build, runs `cat` there; Bob is at the
laptop's command line. Alice's app shows build's pane, driving; Ben notes
her app's connection in build's `yori net` (`connections_from`) and
watches the `cat` terminal. She opens the settings tab on Machines
(`settings.machines`) and sees build's and studio's cards. In build's
name field (`clicks "Name of build"`, then Backspace and
`types_in_the_field`) she types `ci` and presses Enter: the card says
"Renamed", the sidebar's row and the tab's group label ("api · ci") say
ci, and Bob's `yori machines --json` lists build's fingerprint as ci
(`sees_in_the_machines_list`, by fingerprint, whatever its name). She
gives it the SSH address `alice@ci-box` in its card's field: "Saved",
and `yori machines --json` has it. A rename to `studio` is refused under
the field in the daemon's words (`another machine is already called
"studio"`), her text kept, and `yori machines --json` still lists ci and
studio. She types `web` in its place, and while she is typing Bob
renames it at the command line (`yori machines name ci dev`,
`renames_at_the_command_line`): her text `web` stays, the card says it
was renamed to dev elsewhere, and the sidebar says dev. She presses
Enter: hers applies ("Renamed", and `yori machines --json` lists build as
web), which an app sending the old name, ci, would be refused. Nothing
she typed in the settings tab ever reached the `cat` terminal (Ben's
screen). She clicks "Remove web…": the card asks first, saying its open
pane closes (the card brought into view), and she clicks Remove: on one
clock from it, within 2 s the sidebar lists no web and build's `yori
net` lists no connection from her app (`sees_closed`, S-095's check);
its card and its tab are gone, `yori machines --json` doesn't list build,
and the laptop dials only studio. Tagged `app`, `cli`, `network`;
milestone M5d.

**S-060 notes.** In `scenarios/app/sharing.rs`,
written first and seen failing (the app's state had no
`panes[].bar.more`). Process machines laptop, studio
and kai-box, the laptop paired with studio. Alice, at the laptop,
reaches studio across the run's network with her laptop's key (a
protocol person, `connects_to`), starts `api` there and invites an
editor (a protocol invite, as S-035's); Kai joins at his
command line on kai-box (`joins_with`, which records studio in
kai-box's home and opens a window on `api`, which he closes), and Alice
starts `api/2`. Alice's app on the laptop and Kai's on kai-box open `api`
(its two terminals side by side, one tab), Kai's focus on `api/1`. Each
app draws the other in the same colour and initial and itself last
(studio calls Alice's key `laptop`: "L"; Kai is "K"), the two colours
differ, and Kai's tooltip on Alice's bar starts `kai · editor · `. Kai
goes to `api/2`: within a second Alice's `api/2` bar has him looking and
her `api/1` bar has him away. Kai's app starts a session of its own on
kai-box (`session.new`): both of Alice's bars have him away, her
sidebar has no kai-box, and her bars name nobody but Kai and herself.
Last, Kai's `yori attach --on studio api/1` (`numbered()`: the session
has two terminals now) is still one avatar on Alice's `api/1` bar, and
looking, while her `api/2` bar has him away. Tagged `app`, `cli`,
`network`; milestone M6. Steps it added: `sees_avatar(&t, name,
looking)` (exactly one avatar of that name on the bar of `t`'s pane,
looking at it or not: it returns the avatar) and `sees_themselves(&t)`
(their own avatar, last).

**S-061 notes.** In
`scenarios/app/sharing.rs`, written first and seen failing (the pane of `api` had
no "Invite people" to click; S-065's, the app's state had no `share`).
Process machines laptop, studio and kai-box, the laptop paired
with studio. Alice, at the laptop, reaches studio across the run's
network (a protocol person) and starts `api` there with her login shell
(`Program::Default`: its short title leaves the bar room for every
button). Her app opens `api`, sees the bar's invite button and clicks it
(`opens_share`): the Share dialog of `api` on studio, no code, "Watch only"
and 10 minutes chosen. She picks "Watch and drive when handed control",
clicks "Make key code" (`sees_a_key_code`) and "Copy": "Copied"
(`sees_it_copied`), the line copied the one shown, ending `--at <studio's
address as the laptop dials it>`. Kai runs that line at his command line
on kai-box (`joins_with_the_line`): its key code, at the address the run's
network gives kai-box for studio (each machine reaches another at a front
of its own link: the dialog's "or another address of studio they can
reach"), with `--name kai`; the harness reads his window's six digits,
types `y`, and Alice's app shows the question with the same digits: she
clicks "Let in", and his window attaches to `api`. Her dialog says "kai
joined api"; Kai's app (on kai-box) lists `api` under "Shared with you";
her People with access has kai, an editor, here (`sees_with_access`).
No daemon log (laptop, studio, kai-box) and no file of either app (its
log, `window-state.json`, settings, caches) holds the code (`keeps_no_key_code`).
The clipboard itself is the `share` smoke check's: here the line is the
one the app says it put there. Tagged `app`, `cli`, `network`; milestone
M6.

**S-065 notes.** In `scenarios/app/access.rs`,
written first and seen failing (above). S-062's people
(`kai_edits_api`): Kai, an editor, drives `api/1` once Alice hands it
over from Jump anywhere. Alice opens Share with ⌘S on its pane: Kai is
there, "driving api"; she clicks "Role of kai: Watch only" (scrolled to
first: the dialog scrolls in a 960 × 640 window, `scrolls_to`): Kai
watches (that his driving stopped before studio answered is the
daemon's test, `member_role_lowers_a_driver_at_once…`), his pane says
"laptop made you a viewer" (she is in the session, so named), her
list has him a viewer, here, and his ⌘J says "viewers can't drive" without
driving. She makes a key code and revokes it from her list ("Revoke key
code"): gone from the list and the dialog. She clicks "Remove kai": his
row asks first, "Remove kai from api? They are disconnected from it now:
watching api/1…"; "Remove kai from api" removes him: his pane is
detached saying he was removed (as S-054), and her list no longer has
him. Tagged `app`, `network`; milestone M6.

**S-072 notes.** In
`scenarios/agents/status.rs`: laptop, studio and kai-box, three apps (Alice's on
the laptop, Alice's on studio itself, Kai's on kai-box) and Kai's
subscription with kai-box's key, which records every seen turn it is
told (`Subscription::seen_told`; `is_told_seen`,
`was_never_told_it_seen`). The apps' agents section says each agent's
state (`sidebar.agents[].group`; `sees_agent_shown`). Studio restarts in
place; Alice's `yori attach` window on studio (the harness's terminal
sends no focus reports, so it is focused) sees the next turn for her.

**S-073 notes.** In
`scenarios/agents/view.rs`: four machines (laptop, studio, kai-box, mia-box),
one app (Alice's), read through `agents_view.groups[].rows[]` (each row
`sidebar.agents[]`'s fields with `who`, `age` and `button`) and its
filters clicked by their labels. Its `cli` kind: Alice's
command line at the laptop runs `yori agents --all --json`, which lists
the same four in the same order (`needs_you`, `finished`, `working`,
`idle`, the finished one's line its title), and `--mine` her two. Its
notifications, after that,
written first and seen failing (the app's state had no `notifications`),
counted in `state` (a harness build shows none): with the window
unfocused, Ann's agent on the laptop (Alice's person: this machine's
owners are one) asks permission: one, "docs/1 needs you" over its
message; its click (the `notification` input event) goes to its pane;
viewed, the answer's turn ending shows none; on the Agents view's tab, a
turn finishing shows "docs/1 finished", and going to its pane withdraws
it; Kai's agent, which Kai drives, asking again shows her none (`notify =
"mine"`); `notify = "off"` (set in her `settings.toml`) shows none when
hers asks again. How the desktop shows them (`notify-send`'s arguments, a
click through it, SIGINT and SIGTERM) is the `notifications` smoke
check's.

**S-066 notes.** In `scenarios/app/history.rs`,
written while the tab was being built and seen failing (its first run
stopped at Kai's `session.history`, which the app already refused while
the step still expected it done; the tab's `history` wasn't drawn yet). Process machines laptop,
studio and kai-box, the laptop paired with studio. S-061's steps (Alice
shares `api`, on studio, from her app: "Watch and drive", a key code,
copied; Kai runs the line at his command line and she lets him in), then
Kai's app opens `api`; S-062's (he asks, ⌘Y hands over, he hands back),
S-064's (`drive.hand-over kai`, then her ⌘J takes) and S-065's (he drives
again; in the Share dialog she makes him "Watch only", makes a key code
and revokes it). While he is still a viewer, his app's
`session.history` is refused, "only an owner of studio reads its
sessions' history", without opening anything (`is_refused_doing`), and his `yori history api --on
studio` is refused "no session called "api"" by studio. She removes
him, then clicks the dialog's footer link ("Open the session's history",
`scrolls_to` first): the tab has, in order (other entries, such as a
reconnect's, may come between), the key code made, Kai's joining with
it, each hand-over, the hand-back, the take, her making him a viewer and
his driving stopping by it, the second key code made and revoked, and
his removal, each with its time and its people's colours
(`sees_the_history`). Her command line at the laptop (`alicecli`, the
laptop's key) runs `yori history api --on studio --json`
(`reads_the_history`): the same entries, by number and line, as far as
the tab showed. Studio's daemon restarts onto a new build
(`restarts_onto_a_new_build`, which now has the run's network pass
what reaches a machine other machines dialed on to its new daemon's
port, as `daemon_starts_again` does too): the tab, read again as her app
reconnects, and the export say the same. Tagged `app`, `cli`, `network`;
milestone M6. Steps it added: `sees_the_history(session, lines)` (the
app's `history`, a subsequence of lines oldest first, each timed and
coloured; it returns the entries), `reads_the_history(machine, t)` and
`is_refused_the_history(machine, t, text)` (`yori history … --on`).

**S-062 notes.** In `scenarios/app/control.rs` (D26). As S-060's people (`kai_edits_api`): Alice at
the laptop with `api` on studio, Kai on kai-box an editor of it from the
first step (a protocol invite, joined at his command line, whose window
drove `api/1` and closed); both apps open `api`, Alice's driving it (it
attached while nobody drove). Kai's bar says "laptop drives · ask" (studio
calls Alice's key laptop); his keys go nowhere, said in the needs-you colour
(`sees_keys_go_nowhere`: the note and the bar), nothing of them on either
screen (`never_sees_on_the_pane`) nor in anything the program was ever seen
to send (Bob, at studio's own socket, watches `api/1` from the start:
`never_saw`). He clicks the bar's "ask" (`clicks_on_the_pane`): his bar says
"asked laptop · cancel" and Alice's pane shows the card, Kai first, his
fingerprint's ends on it (`sees_the_card`). Her ⌘Y (`presses("cmd-y")`)
hands over: Kai drives, his pane says "laptop handed you control"
(`sees_announced`), her card goes and her bar says "kai drives · take". His
keys reach the program; hers go nowhere and her pane says so, Bob never
seeing them. Kai hands back (⌘J): Alice drives again without ⌘J, her pane
saying "kai handed back: you drive", and her keys reach the program. Tagged
`app`, `network`; milestone M6.

**S-063 notes.** In `scenarios/app/control.rs`, with
studio's asks ending unanswered after the short timers' `ask_wait`, and
its "Not now" holding for their `not_now_wait` (`YORI_TEST_TIMERS`,
testing.md, "Timers in tests"; "the daemon's clock shortened for the
run").
The same people. Kai asks (⌘J's command); Alice clicks "Not now" on the
card: it goes, and Kai's pane says "laptop said not now"; his next ask at
once is refused in the daemon's words ("laptop said not now: ask again in
…", `sees_refused_on`) and puts no card up. 10.5 s after he was told
"not now" (studio's 10 s began before it told him, so it has always
passed) he asks again and clicks "Cancel request": her card goes, his
bar says "laptop drives · ask". He asks once more and nobody answers:
on a clock started before he asks, never before 5 s (studio's wait,
begun once it hears him) and within the 5 s and a check's 10, his pane
says "laptop didn't answer" and hers "kai
asked to drive: no answer, so the ask ended", her card gone, and she
still drives. Tagged `app`, `network`; milestone M6.

**S-064 notes.** In `scenarios/app/control.rs`. The
same people. Alice hands `api/1` to Kai from Jump anywhere's command
(`drive.hand-over kai`): he drives and his keys reach the program.
She presses ⌘J: she drives at once (an owner takes), Kai's pane says
"laptop took control", and his keys after it are dropped by studio: his
pane says so in the needs-you colour, and they are on neither screen
while hers are, nor in anything Bob, at studio's own socket, ever saw of
`api/1`. Tagged `app`, `network`; milestone M6.

**S-067 notes.** In `scenarios/app/control.rs` (D26). The laptop paired with studio; Bob, at studio's own
socket, starts `api`. Alice's app opens it and drives it, and types. Her
app quits while driving; started again, it restores her tab, attaches
`api` once studio answers (the pane waiting meanwhile: a listing that
came before studio was heard no longer leaves it waiting), drives it at
once and types into it: nothing was held for the run that quit. Bob
attaches at studio and drives too, his keys reaching her pane: the
machine's owners are one person. The owner's dev-server report, a pane
that sat at "nobody drives" with every key going nowhere, is what it
proves gone. Tagged `app`, `protocol`, `network`; milestone M6.

**S-068 notes.** In `scenarios/app/control.rs` (D27), written first and seen failing (after Alice's app
started again and Kai handed back, she didn't drive: the app's own record
of who drove before was gone with her app, and his ⌘J released). S-062's
people (`kai_edits_api_from_the_laptop`), and Alice's command line at the
laptop (`alicecli`: a run's person named apart, the laptop's key, so the
same person as her app, D26) with `yori attach --on studio api` (her
window `api on studio`, `peeks_at`), which says "you drive". Kai clicks
"Ask to drive" in his app; her window's title says "kai asks to drive"
and she hands over there (`^] y`): Kai drives and his pane says "laptop
handed you control"; her title says "kai drives". Her app quits and
starts again, opens `api` and watches it. Kai hands back (⌘J): studio
gives control to who drove before, Alice (her new pane, or her window:
one person), her pane says "kai handed back: you drive" and so does her
window's title (`yori attach` words control news as the app does), and
her keys reach the program. Tagged `app`, `cli`, `network`; milestone M6.

**S-069 notes.** In `scenarios/app/access.rs`, written first and seen failing (Bob's key code
wasn't in Alice's list within 2 s: nothing told her app). Process
machines studio, laptop and kai-box, the laptop paired with studio;
Alice, at the laptop, starts `api` on studio and invites Kai as an
editor, who joins at his command line on kai-box and closes his window
(a member who isn't connected); kai-box's `yori machines` says "editor in
api". Bob is a protocol person at studio's own socket. Alice's app opens
`api` and its Share dialog (⌘S): Kai, an editor, "not here", and no
unused key code. Bob makes an invite at studio: within 2 s her list has
an unused key code; he makes Kai a viewer (`MemberRole`,
`changes_the_role_of`): within 2 s her list has Kai a viewer. Nothing
happens in her app meanwhile (no focus change, nobody comes or goes):
studio's `AccessChanged` is what reads it again. Kai's `yori machines`
at kai-box says "viewer in api", the role studio gives him now. Tagged
`app`, `cli`, `network`; milestone M6. Step it added:
`changes_the_role_of(who, &t, role)` (a protocol person's `MemberRole`).

**S-097 notes.** In
`scenarios/app/machine_settings.rs`. A process machine laptop, and the SSH server studio
(S-036's container, the run's ssh wrapper), with the server builds in the
laptop's home and no Yori on studio. Alice's app on the laptop opens Add
a machine (`machine.connect`), clicks its SSH address field, types
`alice@studio` and clicks Add address (`adds_over_ssh`, which returns
the run's pane): `yori connect` runs in a tab behind the card (through
the app's stand-in `yori`, which passes `connect` on to the run's with
`YORI_SSH`, App people above). Nothing is asked of her: studio's host
key, new to the run's ssh, is accepted and its questions answered yes.
`sees_the_steps_tick_until_installed` reads `connect.run` every 25 ms until
it has ended: no step ever fails or goes back, a step after the go-ahead is
seen under way, Looking says "no yori there yet", the plan shown is to
install (copied over ssh to `~/.local/bin/yori`, its size and SHA-256, its
daemon started, studio letting the laptop in as its owner, recorded here as
studio), and it ends `done`, `installed`, every step ticked (or has gone,
its tab closed). Then the card is closed, the footer says "studio is
connected", studio's row is direct, the run's pane is gone and `connect.run`
is null; studio runs the laptop's build and lets in exactly the laptop,
which dials exactly studio. Tagged `app`, `ssh`, `network` (skipped where
there is no Docker); milestone M5f.

**S-136 notes.** In
`scenarios/agents/sounds_by_setting.rs`: written first and seen failing
(with no pane, a finished turn made no sound). Ben is an owner of the
laptop by a device key, as Alice's app is by its socket: one person, so
his stand-in agent is hers. Her app has no pane for it: already asking
when her app opens, nothing; answered, "finished"; asking and finishing
again, silent until seen, which her `yori attach` window (`alicecli`,
the laptop's socket) does as it attaches, the agents section showing it
Idle; its next turn sounds. Its helper (`helper --name t`), typed into
with `yori send` so nobody drives it: finishing silent, asking sounds.
Opened in a pane she views, a turn sounds once (its pane's state at the
turn, then the agents section's Idle, from the listing after it). Kai
joins as an editor from kai-box and runs his own agent: silent under
`"mine"`, heard under `"all"`; then the settings tab's "Notifications:
Off" (a second `notify` line can't be appended: the file would have the
key twice), and the agent's pane is silent. `sounds.played` counts what
the app asked for; the agents section is the step waited on before
saying no sound came. Tagged `app`, `network`; milestone M7b.

**S-115 to S-118 and S-121 in the app.** In `scenarios/worktrees_app.rs` and
`scenarios/worktree_sizes_app.rs` (S-121): the app's part of each story, and
S-116 whole. Alice owns studio, sets its repositories up at its command line
(a protocol person) and uses the app there, so the tab is
"studio · worktrees" on **This machine**. The steps are the app's own
(`does`, `clicks`, `presses`, `sees_that` on `state`'s `worktrees` and
`sidebar.machines[].worktrees`), but one: `comes_back_until_they(what,
check)` (`person/worktrees.rs`) takes the window's focus away and gives
it back, waits for the list that asks for, and looks again, until the
state says `check`, since the tab asks when the window gains focus and
never on a timer, and a repository made since the daemon's search
shows only after its next. S-115: the worktrees icon on studio's row
counts its linked worktree; a click opens the tab; the linked worktree's
card, under its repository, says its branch, its counts
against main, what is uncommitted, "made now", "last commit now" and
the terminal working there ("links · studio"), and the main checkout has
no card; a worktree made since
shows, merged, with "nothing to lose", when she comes back to the window, the
icon counting it; a repository made since, with a worktree, shows after
the next search.
S-116: ↓ and Enter show a worktree's files: a file added on the branch
marked A, a changed one M, a deleted one D and an untracked one "new",
`src` open with its count; a changed file's diff since main (what isn't
committed too), side by side when asked, and an unchanged file's text;
nothing offers staging. S-117 selects active and unmerged worktrees,
adds Ready rows, skips the active one, removes two ready folders and
uses Review next to confirm the unmerged folder separately. Git keeps
all three branches. The main checkout has no card or Clean up. For a
single merged worktree, Remove is the default with its branch checked.
Enter removes it and "Removed done. Deleted branch done." appears once
the folder disappears. A dirty folder shows the loss and its terminal.
Enter cancels. After the fresh list, Remove gets Git's refusal. Only
after another read can Remove anyway (`dialog.ready`) remove it. Git
keeps its unmerged branch and explains why. The command refuses the main
checkout because studio doesn't list it. S-118: Kai, an editor on studio
(joined at his command line, his app on kai-box), has no worktrees icon
on studio's row, and `worktrees.open studio` says "only an owner of studio
lists its worktrees". S-121 uses three repositories. Two each have a
small folder plus one holding 5 MB and 2 MB respectively. One has none.
The app asks once for the icon. Studio sends sizes in a second list
(`worktrees.measured` is 1). Only app tests catch "measuring…" reliably.
Group totals and folder sizes start largest first. Main checkouts and
empty groups stay hidden. Removing the 5 MB folder leaves its group
first. Cleanup results show one verified removal and about 5 MB freed.
`worktrees_shots_for_the_owner` (ignored;
`YORI_SHOTS=<dir>`; `tests/worktrees_shots.rs`) takes the worktrees tab's shots, in
the dark and the light theme. Tagged `worktrees`, `app` (S-118 also
`network`); milestone M5l.

**S-131 notes.** In `scenarios/conversation.rs`, on one process machine, laptop, its app
person alice and its owner bob at the protocol. The test catalog's
stand-in agent has both forms (`--session-id {conversation}`, `--resume
{conversation}`), and says the form and id it was started with ("fake
agent conversation: --resume <id>"). Bob starts `api`'s shell; alice
opens it, `cd`s into `web` and starts the stand-in from the new-tab menu
there: it runs in `api/web` with `--session-id` and a version 4 UUID
(`sees_the_agent_conversing`, which returns the id and the pane's
session). Ctrl-C ends it; `session.history` shows one Resume that can run
(`sees_resume_offered`: `history.entries[].resume`); clicking it runs the
stand-in in `api/web` with `--resume` and the same id, in the same
session. While it runs the tab shows no Resume, and bob's `Start` of the
same conversation is refused, "that conversation is running in api/…"
(`is_refused_resuming`). Bob then ends and removes all three terminals,
so `api` ends; `session.history <its id>` shows both starts' Resume, and
a click runs the stand-in, with `--resume` and the same id, in `api/web`
in a new session named `web`. Last, bob starts the stand-in with a
conversation in a folder of laptop's home that isn't there
(`starts_the_agent_in_a_missing_folder`): its holder starts it in its
home instead, and says so (holder revision 9, `StartedIn`), so that is
the folder recorded. Bob ends it and then makes the folder
(`makes_the_folder`); alice's Resume on that start
(`sees_the_session_id`) runs the stand-in in laptop's home, where it
ran, not in the folder made since.
The daemon's part of each refusal, the
listing and the planned restart are its tests;
a dimmed Resume, and a refusal said in the tab, the app's
(`model/workspace/resume/tests.rs`). Tagged `app`; milestone M7d.

## Running

`just scenarios` runs every scenario here, and `just scenario <args>` the
runner, `yori-app-scenario`, with those arguments, built as `just check`
built it (`scripts/scenario.sh`); its arguments and output are the
core's, as `yori-scenario`'s guide says. It fetches what it takes from a
release, checked with the release key: `yori` when `YORI_BIN` names none
(the latest joint release's, or the one `YORI_DAEMON_RELEASE` names),
and, for `fetch yori-relay` alone (no run starts a relay), the relay
program the `relay` smoke check starts when `YORI_RELAY_BIN` names none (the
latest release's, or the one `YORI_RELAY_RELEASE` names). Under a local
`yori`, a scenario that reaches a server needs `YORI_SERVER_BUILD` naming
a static Linux build of that `yori`'s version, which a daemon checkout's
`yori-scenario build server` makes.

## Catalog

### The app's scenarios

Every scenario with app people (`crates/app-scenarios`): its `tests/catalog.rs` reads this section.

**S-142 to S-144 notes.** In `scenarios/app/closing_watched.rs`, written
first and seen failing. Alice's laptop is paired with studio, where her
protocol client starts `api`; Kai joins it as an editor at his command
line (so each is tagged `cli` too), and in S-142 and S-144 opens it in
his app. A question is read from `prompt` (`kind` `end-watched`, `text`),
answered by its buttons; who ended a terminal from the watcher's
`footer`, the program named by the pane's `title` read before it ends. A
member names the machine's owners by its name, so Kai's footer says
"studio ended …" and his question "studio is watching". S-143 has Alice's
app hold studio's listings aside (`hold-listing`) while Kai attaches with
`yori attach`, so her close names nobody and studio's refusal names him;
`take-listing` lets the question follow him as he detaches. S-144's last
part opens `web` in Alice's desktop's app and her laptop's: the desktop
names the laptop as hers. Each needs a `yori` with the checked end
(`YORI_BIN`). Tagged `app`, `cli`, `network`; milestone M5q.

**S-145 notes.** In `scenarios/app/person_card.rs`, on S-062's people
(`kai_edits_api`: Kai an editor of `api` on studio, Alice's app driving
`api/1`, his watching it, his bar offering "ask": `sees_the_bar_offer`). Alice gives `api/1` a short title and both
apps show the sidebar as its rail, so each bar has room for its avatars
(a bar drops them before its title shortens). Alice clicks Kai's avatar
on her bar once it is drawn (`sees_the_avatar_drawn`,
`clicks_the_avatar_of`, by `panes[].bar.members[].rect`): "kai", a line
starting "editor · here · watching", the role choice
(`sees_the_person_card`). Kai clicks hers, "laptop" (studio's name for
her key): "studio · owner · here · driving api/1", no buttons, and
Escape closes it. Alice clicks "Role of kai: Watch only" on the card:
Kai's app only watches, as its listing now says (his bar offers nothing),
and her card's line starts "viewer · here · watching". "Remove kai from api…" asks with the
daemon's preview (`person_card.card.controls.asking`); "Remove kai from
api" removes him: her card closes, her footer says "kai was removed from
api", his avatar leaves her bar, and his pane says he was removed.

**S-146 notes.** Alice is studio's owner at her command line, Kai at
kai-box's. She starts `api` and invites him with `yori invite`; he joins
at his command line while no app of hers runs, so `api` is shared with no
chat, as a session shared before owner apps opened chats. Kai's app opens
`api`: its pane has the chat button (`sees_the_chat_button`), the chat
stands `unopened` (`sees_the_chat_standing`), and his panel says "api has
no chat yet: an owner of studio opens it, then lets you in." and "Waits
for the chat to open…" (`sees_the_chat_banner`). Alice's app starts on
studio and she opens nothing: `api`'s chat stands `inside` there with no
panel shown. Her home is studio's own, so studio offers Kai the chat (his
stands `offered_by_the_machine`); he accepts at his command line
(`accepts_the_machines_offer`) and his becomes `inside`; what Kai says
at his command line is unread in her app. With her app running she
starts `web` and invites Sam (sam-box) with `yori invite`; he joins at
his command line, her app's chat of `web` stands `inside` with no click,
and Sam, following the chat there, is offered it by studio
(`is_offered_the_chat_by_its_machine`), accepts, and reads what she says
in it.

**S-147 and S-148 notes.** Bob owns studio and sets up its `web` at its
command line; Alice's app on her laptop opens `web`'s changes view
(`scenarios/webs_changes.rs`). S-147: a merge conflict first (a merge
won't start with anything staged), then a modified, a partially staged,
a deleted and a new file; Bob makes `late.txt` after Alice's read; her
Stage all (the heading's icon) leaves `git status` with exactly the four
staged, the conflict unmerged and `late.txt` untracked; Unstage all (from
the git menu) empties Staged and every file's `sha256sum` is as before.
S-148: Discard hunk on the first of two hunks after its question (the
other stays); Cancel on Delete file keeps the file, confirming deletes it;
Restore file asks nothing; Discard changes on a partially staged file
leaves `git diff --cached` byte for byte; Bob edits a file while Alice's
question is open, and her confirmed discard is refused naming it, his edit
kept. Each icon is clicked with the pointer on its row or hunk
(`clicks_while_pointing_at`).

**S-149 notes.** On build, `code/ci` under home and `out` in home's
parent folder (beside home, outside it by its components), pinned from
the laptop's app; ci gets a session from its quick action. Clicking ci's
row ("Pin ci on build: show its files") adds no tab and draws its files
below its session's row (`sidebar.files[].pin` its id, absolute paths,
`sidebar.sessions[].pins` naming it); its tooltip is then
"…: hide its files"; a file opens a viewer; a second click hides them.
out shows the same by `pin.files`, and Jump anywhere finds it first for
"out" (`kind` `pin`, "out · build", "pin · /…"), its pick showing its
files. ci removed: its click opens it with the daemon's words in its note
row and `missing` true; made again, it lists and the mark goes. Build's
daemon killed: a click on closed out says build's state and opens
nothing, ci keeps its rows; started again, a file made before the kill
shows under ci, read again from the reach coming back. The laptop's
daemon killed and started with its pin notes open: a file made before
shows, read again from its client connecting again. Quit and opened
again: every pin closed.

**S-103 notes.** Alice's laptop and desktop are paired with studio, where her protocol
client starts `api`. Solo: the laptop's app opens it and splits it; the
desktop's, with no layout of its own for it, opens it side by side and
splits its first pane down: each keeps its own (`sees_tabs`, reading
`tabs[].panes` and each pane's `session_name` and `name`), and studio's
listing has no tabs of it (`sees_layout(…, "no tabs")`). The desktop's
new terminal, and one started at the command line, are new to the other
device: a tab of their own at the end of api's group. The desktop's
app quits; Kai joins `api` as an editor at his command line (`yori
join` lists a session of several terminals and ends), so studio
lists it shared, and the laptop (the first of Alice's devices studio
hears from) sends its layout, which becomes the structure. Kai's app
and the desktop's, opened again, show it; a split on the laptop shows on
all three. Kai leaves (`leaves_shared`): studio lists no tabs again, both
of Alice's apps keep the shared layout, and a split on the desktop is a
new tab at the end on the laptop.

**S-105 notes.** Real machines: Alice's
laptop is paired with studio, where her protocol client starts `api`;
her app opens it, splits it into three and puts a fourth terminal in a
tab of its own (`[api/1, api/2, api/3] [api/4]`). Solo,
`panes[].bar.private` is `false`. Kai joins as an editor at his command
line, so studio lists `api` shared with her layout, and his app shows
it. His pane doesn't lift (`drags_the_pane_but_it_stays`: no `drag`, the
bar saying `api is shared: its panes stay in their tabs`), and his
`pane.to-private` is refused by studio on the bar (`only an owner of api
can move api/2 to a private session`). A tab's only pane never goes:
`api/4`'s bar says `private` `false`, her app refuses the command
there at once (`it's its tab's only pane`), and studio refuses her
protocol client's ask (`api/4 is its tab's only pane: it can't leave
api`). `api/2`'s bar says `private` `true`;
she drags it by its bar to the strip's end
(`drags_to_a_private_session`: `drag.target` is `{"private": true,
"before": null}` before she lets go): the **same pane** (its `id` and
`terminal`) is alone in a shown tab of `api-2 · studio`, what it showed
still there. The move ended control, so she takes it, and once she
drives, the terminal takes her new tab's size (`panes[].size` is
`panes[].cells`) and her typing goes on in it: typed first, her first key
would take it and resize it at once, and the shell's redraw of its line
for the new width can wipe a line's output from the screen, in any
terminal. Studio's structure of `api`
loses the pane; Kai's pane just closes with it, no bar and no footer of
his saying anything (`panes[].refused` and `message` all null), and
his sidebar never lists `api-2`. She moves `api/3` by the command
(`moves_the_pane_to_a_private_session`): `api-3`'s group lands right
after `api`'s, before `api-2`'s, and again nothing is said to Kai.
`api/1`, left alone in its tab, stays: refused at once.

**S-104 notes.** Ben starts `work` outside the
app (a scratch home has no `keep_by_default`: not kept). Alice opens it
in her app and splits it: the new terminal is listed kept, as
`keep_terminals` is on by default. She sets `keep_terminals = false`
(`sets_switch`) and splits again: that one isn't kept, and the first
still is. In the second, "Keep terminal" (`terminal.keep`) keeps it, and
again no longer keeps it, each as the list says. Once the laptop's
daemon has written the first down as kept, the laptop reboots
(simulated, as in S-025): Carol, new, sees only that one listed, kept;
`work` and the second are gone.

**S-114 notes.** In
`scenarios/diff_syntax.rs`, read from `changes.highlight` and
`changes.lines`. Studio's `web` has a `lib.rs` whose four versions each
have their own line: on `main`, `fn total() -> u32 { 1 }` inside a block
comment that opens at the file's first line, far above the changed line;
in `feature`'s commit `{ 2 }` and no comment; in the index `{ 3 }`; in
the work tree `{ 4 }`. A line is coloured only when it is its side's
line, so each list proves which two sides were read: not staged, the
index's `{ 3 }` and the work tree's `{ 4 }`, as Rust; staged, HEAD's
`{ 2 }` and the index's `{ 3 }`; Branch vs main, main's `{ 1 }` as one
comment, which only its whole file says, beside the branch's `{ 2 }` as
code. A fold opened there ("Show 2 unchanged lines") shows main's
constants as comments: from the old side. `new.py`, a new file, is
coloured as Python from the work tree's file alone. `big.rs`, 1.3 MB with
one line added, is `plain` on both sides, and its header says "not
highlighted: over 1 MiB".

**S-107 notes.** In `scenarios/app/offline.rs`.
Process machines laptop and build, paired. Bob is at the laptop's command
line. Alice's app shows build directly; Bob's `yori machines --json`
lists build online, `seen_ago_s` under a minute (the laptop's daemon kept
when its clients reached it). Her app quits; the laptop's daemon and
build's restart onto new builds (`restarts_onto_a_new_build`), and build's
daemon then dies (`daemon_crashes`). She opens the app again: it never
reaches build in this run, yet build's row says "offline · seen just now"
(or "seen N min ago" on a slow run, never "offline" alone; on Linux as soon as its first dial is
refused, "port unreachable", and on the Mac once that dial has
gone unanswered for a handshake's time, which the step's wait allows for), and so does its card in the settings
tab (`settings.machines`): what the laptop's daemon kept in `trust.json`,
across its restart. Bob's `yori machines` says `offline · seen …`, and
its `--json` lists build offline with `seen_ago_s` (under an hour).
Tagged `app`, `cli`, `network`, `restart`; milestone M5e.

**S-109 notes.** For issue #186, in
`scenarios/app/offline.rs`. Process machines laptop and build, paired. Alice's
app shows build directly. From then on the harness looks at build's row
every 20 ms (`watches_machine`). Build's daemon restarts onto a new
build (`restarts_onto_a_new_build`): it closes her connection saying it
is restarting, and until the new daemon listens (and the run's link
passes datagrams on to its new port) a dial is refused at once on
Linux. Bob starts a terminal on build after the restart; her row says
build is reached directly and her sidebar lists that terminal's
session, so she is on the new daemon. The watch ends: in none of its
looks did the row say offline sooner than a handshake's time
(`handshake_time` in the timer table) after it first changed (it says
what it did see and when: direct, connecting, direct). The rule is what
is checked, not how quick the restart was: on a machine loaded enough
that the restart takes longer than that (it happened once in a full
`restart` run, 3.7 s for the restart alone against the short table's
4 s), the row says offline then, as built, and the scenario still
passes. A state shown for under 20 ms could pass unseen;
an offline machine is dialed again 250 ms later at the soonest, and
without the daemon's word the scenario failed when tried (direct,
offline, direct). On the Mac no dial is refused in the gap, so it
passed before too. Tagged `app`, `network`, `restart`; milestone M4.

**S-108 notes.** For issues #170 and #171, in
`scenarios/app/offline.rs`. Process machines laptop and build, paired. Alice's
app shows build directly. Build's daemon is killed (`daemon_crashes`):
the machine is up, and what the app next sends it (a keepalive at the
latest) is answered "port unreachable", which the run's link passes on.
On Linux the row says offline on that word (a hint: the connection
ends only once a fresh dial has been refused as well, as it is here),
within the idle timeout (`idle_timeout` in the timer table; it takes about a keepalive),
where it said "not answering" until the idle timeout and offline only a
handshake's time after it; its words are "offline · seen just now". On
the Mac the timers still decide, and the step waits the idle timeout and
a handshake's time. Build's daemon starts again (`daemon_starts_again`)
and the row says it is reached directly. Tagged `app`, `network`;
milestone M4.

| Id | Story | Client kinds | Milestone |
|---|---|---|---|
| S-050 | Every machine in one sidebar: connect, states, star, new session on the starred machine | app | M5b |
| S-051 | A far, flaky machine: prediction, not answering, bounded keys, healing, driving again | app | M5b |
| S-052 | The same workspace on a second device: pins, and a shared session's tabs and splits, follow; concurrent splits both kept | app | M5b |
| S-053 | Tabs from every machine in one strip: groups, order, keys, overflow, Jump anywhere | app | M5b |
| S-054 | Shared with you: join, watch, no files or git, removed | app, cli | M5b |
| S-055 | Files on another machine: tree, viewer, binary, big, read again | app | M5b |
| S-056 | Pins, a group and quick actions on two machines | app | M5b |
| S-057 | The pane bar on another machine: icon, folder, branch, diff, no git, narrow | app | M5b |
| S-058 | Branch and changes on another machine: switch, read, stage a hunk, commit | app | M5b |
| S-059 | Agents across machines in the sidebar | app | M5b |
| S-095 | A machine forgotten while the app shows it | app, cli | M5c |
| S-096 | Machines in the settings tab | app, cli | M5d |
| S-097 | A server added over SSH, followed in Add a machine's card | app | M5f |
| S-120 | The update pill shows a newer release (a dot in the rail), one click updates this machine and a server saying how far it is, then the app reopens by itself; a server that can't be reached is counted as not updated, and a machine behind with no newer release shows "Update" | app | M9b |
| S-101 | The bell sounds once until seen and marks its tab; `bell_sound = "off"` marks without sound | app | M7a |
| S-102 | The selection is read aloud; Escape and the tab's echo mark stop it; a right click opens the pane menu | app | M7c |
| S-103 | Two homes for a layout: each device's own while solo, the machine's once shared, each device's copy after | app, cli | M5h |
| S-104 | The terminals the app starts are kept unless its setting says not, and one is kept or not from the app | app | M5i |
| S-105 | An owner takes a pane of a shared session private in the app; the others' panes just close | app, cli | M5h |
| S-107 | A machine reached before everything restarted says when: its row, its card and `yori machines` | app, cli | M5e |
| S-108 | A connected machine whose daemon dies says offline once the next packet is refused, and online again | app | M4 |
| S-109 | A machine whose daemon restarts is never said to be offline in another machine's app while it may still be restarting | app | M4 |
| S-110 | A link a program marks opens with the link key from any pane, a `file://` one only for an owner of the machine, and a right click on one copies it | app | M5j |
| S-111 | Publish, push, pull, fetch and sync from the changes view against a bare remote; a remote that can't be reached fails, says why and runs in a terminal | app | M5k |
| S-112 | Stash, stash with new files, apply, pop and drop from the git menu; a pop that conflicts lists its conflicts and keeps the stash | app | M5k |
| S-113 | Rename, delete and merge a branch, amend and undo the last commit; a pushed commit can't be amended, a merge commit can't be undone, a conflicting merge changes nothing | app | M5k |
| S-114 | The changes view's diff is coloured by each side's whole file; a side over 1 MiB is plain and says so | app | M5k |
| S-115 | A machine's worktrees tab, opened from the worktrees icon on its row, lists the linked worktrees under its home as cards under their repositories, with ages, counts against main, uncommitted changes and the terminals working there; a new repository's worktree shows after the next search | app | M5l |
| S-116 | Clicking a worktree shows its file tree with the changed files marked, a changed file's diff against its merge base and an unchanged file's text | app | M5l |
| S-117 | Clean up removes a merged worktree and its branch; one with changes or a submodule is refused with git's reason, then removed anyway; an unmerged branch is kept; a main checkout is never listed, offered nor removed | app | M5l |
| S-118 | A member of a shared session sees no worktrees icon and is refused both requests | app | M5l |
| S-121 | A worktree's size on disk shows after "measuring…", from the daemon's second answer with nothing asked again; a main checkout and a repository without linked worktrees are never listed; the biggest come first | app | M5l |
| S-126 | Messages sent while a person's app is closed are there when it opens; an ended session's chat is deleted 30 days on | cli, app | M8b |
| S-127 | `yori chat` reads and sends; from inside a terminal only one this machine's own user started, marked as from it; nothing reaches the session history; the app's unread count and notification | cli, app | M8b |
| S-130 | Find in a terminal: ⌘F on a pane finds in its screen and history, counts and lights every match, steps to each (scrolling back to it), with case and regex; new output is found as it comes; Escape closes and leaves the view where it was; in a full-screen program it finds what is shown | app | M5o |
| S-131 | An agent started from the new-tab menu is resumed from the session history, in its folder, in its session while that runs and else in a new one; while it runs there is no Resume and a second start of it is refused; one started in a folder that wasn't there is resumed where it actually ran | app | M7d |
| S-132 | Running tools show their packaged marks in the pane bar, tab strip and sidebar: `node` shows Node, `python3` running a `.py` script shows Python, `python3` running a `.ts` script shows TypeScript, none appears in Your Agents, and returning to the shell restores `>_` | app | M5p |
| S-161 | A server started in a pane shows its chip within a second; one click opens the page | app | M8f |
| S-162 | Open by number from the machine's card and Jump anywhere; stop ends its connections | app | M8f |
| S-163 | ⌘-click on a link to the machine's loopback in its pane opens the machine's page | app | M8f |
| S-164 | A forward opened in the app still serves its page after Reopen Yori | app | M8f |
| S-182 | The actual Fork conversation menu starts native Codex and Claude stand-ins from exact saved IDs in new private tabs, in the same folder, while both originals stay responsive | app, protocol | M10c |
| S-183 | Nothing is reported once usage reports are turned off, or while the setting can't be read | app | M9f |
| S-184 | A day of use sends one report, holding exactly the machines a person owns, their sessions, and the system and release each and the app run | app | M9f |
| S-185 | A command selected in a pane is named, saved, and run from Jump anywhere in the pane it came from, once | app | M5u |
| S-186 | A snippet of several lines runs whole where the program takes a paste as one, and is refused where it doesn't | app | M5u |
| S-187 | A snippet that can't run where the keyboard is says why in Jump anywhere and sends nothing | app | M5u |
| S-188 | A snippet picked while the machine isn't answering is refused, and never runs once it is back | app | M5u |
| S-189 | A hand edit of the file shows at once in Settings and an open Jump anywhere, and an edit in the app keeps the file's comments and the fields it doesn't know | app | M5u |
| S-190 | One bad entry is reported with its line and the rest load; a broken file keeps what was loaded and is never written over | app | M5u |
| S-191 | A snippet changed in the file while its form is open isn't written over: Save is refused and the draft kept | app | M5u |
| S-192 | Delete asks first, naming the snippet; one that couldn't be written leaves it listed and says so | app | M5u |
| S-193 | An unsaved draft is asked about, in the window that shows Settings, before anything takes its place or the app quits | app | M5u |
| S-194 | With more matching places than Jump anywhere lists, a snippet of the name typed is still found and run | app | M5u |
| S-195 | In Japanese, Jump anywhere finds "Split right" by its Japanese title, by "split" and by its id | app | M5t |
| S-196 | A new home is in English under a Japanese system locale; picking 日本語 changes every open window at once, a notice already showing too, and it is still Japanese after a restart | app | M5t |
| S-197 | The views, menus, dialogs and notification a person opens from a pane with the test pack show no text outside a pack, and none of Yori's cut off without a tooltip | app | M5t |
| S-198 | On a Linux system with no Japanese font, picking Japanese offers the font and changes the language once it is there; offline it says why and stays in English; nothing the font has is drawn as a missing-glyph box, kanji take Japanese forms, and no line starts with a closing mark | app | M5t |
| S-200 | A new language's file, made and opened by "Edit language file", appears in Settings and shows as it is saved; a text it lacks is in English; a bad line is reported with its number and the rest applies; one line in `ja.toml` changes that text alone | app | M5t |
| S-201 | A snippet made in Settings for a shell on another machine opens a session there, in its home folder, and runs in place once the keyboard is there | app | M5u |
| S-202 | A snippet's new shell tab has what the login shell sets up, and is a shell to go on in once the command ends or Ctrl+C stops it | app | M5u |
| S-203 | A snippet for a machine that is unknown, shared, not answering or one of two of that name is refused saying which, and nothing opens or runs later | app | M5u |
| S-204 | A snippet for an agent starts it with the command as its prompt, or types into the one in front, and is refused where that one waits for an answer or can't take a prompt at its start | app | M5u |
| S-205 | A snippet whose file says it runs elsewhere, changed while Jump anywhere has it selected, is no longer selected: Enter runs nothing | app | M5u |
| S-206 | With an ended terminal in front, a snippet that says nothing of where it runs is refused as ever, and one for a shell opens a tab | app | M5u |
| S-207 | Quick actions written by hand in the file show at once; one bad entry costs only itself, a broken file changes nothing, and the file is never written unasked | app | M5v |
| S-208 | The sidebar's pin, folder and file rows show the person's quick actions in their order, four at most and the rest under `···`; one runs a snippet in a new terminal in the row's folder, one that can't run says why, and a list taken out of the file is the default again | app | M5v |
| S-209 | Pane bar quick actions render inline with active toggle highlight, fold into `⚡` when narrow, and auto-close when room returns | app | M5v |
| S-210 | The `+` menu lists the person's quick actions over a new terminal and the agents, numbered through both; Enter still opens a terminal, a digit runs the action it shows, one that can't run has no digit, and the last row leads to Settings | app | M5v |
| S-211 | Pane bar snippet actions send via M5u rules (single input + bracketed paste guard) or open splits for snippets and agents | app | M5v |
| S-212 | Shared pane watching/viewer state dims send-to-pane snippets with Q8 words while keeping view-only panels enabled | app | M5v |
| S-213 | Unavailable targets dim with reasons (missing snippet, not installed, offline machine) and `machines` hides on other hosts | app | M5v |
| S-214 | An extension quick action on the pane bar stops at review when unapproved, and toggles open/hidden with draft kept once approved | app | M5v |
| S-215 | Settings → Quick actions UI: live preview, snippet icon/tint picker, hand-written snippet id assignment, custom SVG validation, adding, reordering, removing and resetting with undo, delete confirmation, and unsaved-draft protection | app | M5v |
| S-216 | Jump anywhere (`⌘K`) finds and runs user quick actions, keeps open on dimmed actions, runs via `quick_action.run`, and live-reloads across windows | app | M5v |
| S-217 | Quick action groups: define a group of mixed actions in Settings, hover a pane-bar or sidebar group button to open its vertical dropdown and run a sub-action, open a group flyout submenu in the Tabs `+` menu, and verify deleting a member cleans up the group | app | M5v |
| S-218 | Quick actions dragged in Settings: out of a group, between groups, together into a new one named at once, off the surface and from what can be added; what a group has is refused saying why, Escape puts a drag back, a closed group opens under one, and undo brings back the file as it was | app | M5v |
| S-219 | Agent opens keep focus and edits | app, cli | M10g |
| S-220 | Helper shells use an ancestor and narrow panes use a tab | app, cli | M10g |
| S-221 | A paired machine opens its own file beside the remote shell | app, cli | M10g |
| S-226 | Global mic toggle streams to the focused remote Linux terminal, follows focus across panes, pauses on non-terminal or local panes, and closes capture when off | app | M10i |
| S-227 | Shared session microphone authority shows other_live and live_elsewhere, allows takeover across devices, stops immediately on hand-over, and pauses Viewers | app | M10i |
| S-228 | OS window unfocus keeps the mic live, machine disconnect shuts off without silent resume, and closing a pane pauses cleanly | app | M10i |
| S-229 | Settings device selection persists across restart, the opt-in test meter runs locally, and the shortcut toggles mic pass-through | app | M10i |
| S-230 | A narrow pane bar drops an off mic button but pins a live mic, and shows listening_muted when a remote program records while muted | app | M10i |
| S-233 | A right click on a sidebar row opens its menu, and hidden files are shown from it | app | M5w |
| S-234 | A new file and a new folder are named in the sidebar, a refused name staying to be edited, and an older daemon's rows dimmed | app | M5w |
| S-235 | A rename and a delete in the sidebar reach the open tabs, unsaved edits kept | app | M5w |
| S-236 | A picture of each format opens as one, zooms and moves, and one torn or cut says why it isn't shown | app | M5w |
| S-237 | An SVG is drawn, edited as source and drawn with the edit, and one too heavy shows its source | app | M5w |
| S-238 | Markdown is shown formatted, its links open files, and its source is edited | app | M5w |
| S-239 | A file and a folder dragged onto a folder of the sidebar move there, never over another or into themselves | app | M5w |
| S-240 | Files dropped from the system open in the window, or go into the sidebar's folder, leaving what is there | app | M5w |
| S-241 | A path a program prints opens beside its terminal at its line, for an owner only | app | M5w |
| S-242 | Picking agents leaves tabs alone and requests with nowhere to go start nothing | app, cli | M5x |
| S-243 | A window with only panes can still answer a join request while someone else drives | app, cli | M5x |
| S-244 | A broken layout keeps the last good view, falls back on relaunch and can be mended and reset | app | M5x |
| S-245 | Two windows keep separate layouts and drags until the file changes | app | M5x |
| S-246 | A watched terminal keeps printing through ten layout switches | app | M5x |
| S-247 | A reordered pane bar and controls in the other bars | app | M5x |
| S-248 | Build Agents from Yori in Settings, undo an edit and check the saved file and tree | app | M5x |
| S-249 | One agent in two places has one size | app | M5x |
| S-250 | Windows, tabs and splits survive an older release of the app and this one, turn about, also while the older one's copy of them couldn't be written | app | M5x |
| S-251 | A stranger's picture is refused with a notice and the window still works | app | M5x |
| S-252 | Every look field and back to the original frame | app | M5x |
| S-253 | Pane sizes change a shared terminal once | app | M5x |
| S-060 | Who is here, and where they look | app, cli | M6 |
| S-061 | Sharing a server's session from the laptop | app, cli | M6 |
| S-062 | Ask, hand over, hand back | app | M6 |
| S-063 | Not now, cancel, unanswered | app | M6 |
| S-064 | An owner takes | app | M6 |
| S-065 | Roles changed, people removed | app | M6 |
| S-066 | The session history | app, cli | M6 |
| S-067 | The owner's app, started again, types into what its earlier run drove | app, protocol | M6 |
| S-068 | Who moved control, as the daemon tells it | app, cli | M6 |
| S-069 | Who has access, told when it changes | app, cli | M6 |
| S-071 | "Needs you" and "finished" sound and mark the tab; a reporter's bell is silent but marks; `agent_sound_repeat`, `"off"` and the Sounds switch | app | M7b |
| S-072 | Seen per person: a finished turn seen on one of a person's devices is seen on all of theirs, and on nobody else's; kept across a restart; a `yori attach` window sees too | protocol, cli, app | M7 |
| S-073 | The Agents view and notifications: every agent most urgent first, its buttons and filters; a notification when one needs you or finishes while you can't see it; `yori agents` lists the same | app, cli | M7 |
| S-136 | Agents sound by the notify setting, pane or not: yours and those you drive with no pane, another's only under "all", a helper's finish silent while its parent runs, one sound per change with a pane, and none under "off" | app | M7b |
| S-142 | Closing a pane someone else watches asks, naming them; Cancel changes nothing; confirming ends the terminal for everyone, and its watchers are told who ended it; a tab with watched panes asks once | app, cli | M5q |
| S-143 | Someone who starts watching after the app last heard is named by the daemon's refusal, the pane comes back and nothing ends; the question follows who comes and goes while it is open | app, cli | M5q |
| S-144 | An Editor closing their own watched terminal is asked; a pane of the owner's other device counts; End terminal names who is watching | app, cli | M5q |
| S-145 | A person card from an avatar: name, role and whether they're here; an owner changes a member's role and removes them from the session on it; a member sees the card without buttons | app | M5q |
| S-146 | A member has the chat button from their join, saying there is no chat yet; an owner's app opens the chat with no click once the session is shared, however the join was confirmed and when it starts after the join, and lets the member in | app, cli | M5q |
| S-147 | Stage all stages exactly the files listed, leaving a conflict and a file made after the read; Unstage all unstages every staged file and leaves the work tree as it was | app | M5q |
| S-148 | Discard asks first, then discards a hunk or a file's changes or deletes a new file, keeping a file's staged part; restoring a deleted file asks nothing; a file changed since it was read is refused and left as it is | app | M5q |
| S-149 | A pin's click shows its files under it and a second hides them, a pin outside home too; a missing pin says why, from the daemon; a pin on a stopped machine says so; a pin is found in Jump anywhere | app | M5q |
| S-090 | A private panel installed from the official GitHub URL keeps a draft across machines and moves its card privately | app, cli | M10f |
| S-091…094 | Custom views: reload on edit, broken view reported, permission refused, behaviour in a shared session; a user-added agent appears in the catalog | app | M10 |
