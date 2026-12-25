# The manual input matrix

Status: **Agreed**

Once per input-touching pull request, on each platform with its real input
sources: the owner (or his Mac agent) on macOS, and on Linux on the dev
server's desktop. Mark each case pass or fail per platform in the pull
request; a case that can't be run there (an input method not installed) is
marked n/a with why. The automated layer (the `keys_reach_program`,
`layouts`, `ime` and `basics` smoke checks, app-testing.md) covers what it
can headlessly; the last column says what it already proves, so a manual
failure there points at the OS's own input path.

## Setting up

Run the app against a scratch home, never your own setup:

```sh
s=$(mktemp -d /tmp/yori-XXXX)
cargo build -p yori-app
YORI_HOME=$s/home YORI_APP_HOME=$s/app YORI_CONFIG_HOME=$s/cfg YORI_BIN=$(just scenario fetch yori) \
    target/debug/yori-app
```

`just scenario fetch yori` prints the path of the latest release's
`yori`, fetched and checked; `YORI_BIN` may name any other.

For Option-as-Alt, write `$s/cfg/settings.toml` (`option_as_alt = "left"`,
then `"both"`), or change it in the settings tab (⌘,): it applies at
once, with no restart. When done, quit the app, end the
scratch terminals and stop the scratch daemon (its holders outlive it
on purpose, so the terminals are ended first).

**Seeing the bytes a program reads.** In a pane, this reads exactly 8
bytes in raw mode and prints them (`\033` is ESC); change 8 to the
number the case sends:

```sh
stty raw -echo; head -c 8 | od -An -c; stty sane
```

## Input sources

| Platform | Layouts | Input methods |
|---|---|---|
| macOS | System Settings → Keyboard → Input Sources: British, U.S. International – PC, French, U.S. | Japanese – Romaji, Pinyin – Simplified, 2-Set Korean, Vietnamese (Telex) |
| Linux (dev server) | `setxkbmap gb`, `setxkbmap us -variant intl`, `setxkbmap fr`, `setxkbmap de` (on Wayland, the compositor's keyboard layout setting) | Fcitx 5: Mozc is installed (Japanese); Chinese pinyin needs `fcitx5-chinese-addons`, Korean `fcitx5-hangul`, Vietnamese `fcitx5-unikey`. Start the app with `XMODIFIERS=@im=fcitx` on X11. |

## Cases

| # | Case | macOS: do | Linux: do | Expect | Automated |
|---|---|---|---|---|---|
| 1 | Ctrl+letter | Ctrl+C, Ctrl+D, Ctrl+Z | same | `003 004 032` | every Ctrl+letter, `input` |
| 2 | Ctrl+number | Ctrl+2, Ctrl+3, Ctrl+8 | same | `\0 033 177` | every Ctrl+number, `input` |
| 3 | Classic Ctrl keys | Ctrl+[, Ctrl+I, Ctrl+M, Ctrl+Enter | same | `033 \t \r \r` | `input` |
| 4 | Ctrl+Shift+letter | Ctrl+Shift+A | Ctrl+Shift+A, then Ctrl+Shift+E | Mac `001`; Linux: A is the app's (select all, nothing sent), E has no binding and sends `005` | `input`; X11 and Wayland real keys |
| 5 | Alt as Alt | — (see 6–8) | Alt+B, Alt+F | `033 b 033 f` | `input`; X11 and Wayland real keys |
| 6 | Option-as-Alt off (default) | Option+B on U.S. | — | `∫` | `input` |
| 7 | Option-as-Alt `left` | left Option+B, right Option+B | — | `033 b`, then `∫` | `input` |
| 8 | Option-as-Alt `both` | left and right Option+B | — | `033 b 033 b` | `input` |
| 8a | Option-as-Alt `left` on Option's dead keys | left Option+E, U, I, N and ` (U.S.) | — | `033 e 033 u 033 i 033 n 033 \``: each the key's own letter after ESC, never the accent's dead key; with `off` they're dead keys, as case 11 | — (the window's Option-as-Alt, the Mac's own path) |
| 9 | UK `#` and `£` | British: Option+3, Shift+3 | `gb`: the `#` key (left of Enter), Shift+3 | `#`, `£` | `input`; X11 and Wayland real keys |
| 10 | AltGr | — | `de`: AltGr+Q, AltGr+E | `@`, `€` | `input`; X11 and Wayland real keys |
| 11 | Dead keys, US International | Option+E then E; Option+U then U; Option+N then N (U.S.) | `us intl`: ' then E; Shift+' then U; Shift+` then N | `é`, `ü`, `ñ` (the accent alone sends nothing) | `input`; X11 and Wayland real keys |
| 12 | Dead key, French | French: ^ then E | `fr`: ^ then E | `ê` | `input`; X11 and Wayland real keys |
| 13 | Japanese | Japanese – Romaji: `nihon`, Space, Enter | Mozc: `nihonn` (a lone n waits), Space, Enter | `日本`; while composing, the kana then kanji drawn at the cursor, underlined, nothing read; the candidate window at the cursor | composition and commit through `input` |
| 14 | Chinese pinyin | Pinyin: `nihao`, 1 | pinyin: `nihao`, 1 | `你好`, composed as 13 | `input` |
| 15 | Korean | 2-Set Korean: `gks` then `rmf`, then Space | Hangul: same | `한글` (한 is sent when the next jamo starts 글) | `input` |
| 16 | Vietnamese Telex | Telex: `eej`, Space | Unikey Telex: same | `ệ` | `input` |
| 17 | Escape cancels | Japanese: `niho`, Escape, Escape | Mozc: same | the first Escape cancels and sends nothing, the second sends `033` | `input` |
| 18 | Watching composes nothing | another person (an editor of the session, handed control) drives the terminal; type with Japanese | same | no marked text, nothing sent | `input` |
| 19 | Select and copy | drag, double-click a word, triple-click a line, ⌘A, then ⌘C and paste in another app | same with Ctrl+Shift+A, Ctrl+Shift+C | the selection drawn; the text pasted elsewhere is exactly it | `basics` (the window's own clipboard) |
| 20 | Paste | copy `a` newline `b` in another app; in a pane, `printf '\033[?2004h'; stty raw -echo; head -c 15 \| od -An -c; stty sane`, then ⌘V | Ctrl+Shift+V | `033 [ 2 0 0 ~ a \n b 033 [ 2 0 1 ~` | `basics` |
| 21 | A program writes the clipboard | `printf '\033]52;c;aGk=\a'`, then paste in another app | same | `hi`; with `clipboard_writes = false`, the clipboard is unchanged | `basics` |
| 22 | Mouse reports | `printf '\033[?1000h\033[?1006h'; cat -v`, click a cell, then Shift+click, then Ctrl+C and `printf '\033[?1000l'` | same | `^[[<0;col;rowM^[[<0;col;rowm` for the click; Shift+click selects and shows nothing | `basics` |
| 23 | Focus reports | `printf '\033[?1004h'; cat -v`, switch to another window and back, then Ctrl+C and `printf '\033[?1004l'` | same | `^[[O^[[I` | `basics` (the window's focus events) |
| 24 | Bell | `printf '\a'` | same | "bell" on the pane bar for a moment, no sound | `basics` |
| 25 | Alternate scroll | `seq 1 300 \| less`, then the wheel (or two-finger scroll) down and up; then Shift+wheel; `q` | same, with a mouse wheel | less scrolls with the wheel, by about three lines a notch, both ways; Shift+wheel doesn't move it | `alternate_scroll` (the wheel's events through `input`) |
| 26 | Caps Lock reaches the program | Caps Lock on; in a pane `printf '\033[>9u'; stty raw -echo; head -c 9 \| od -An -c; stty sane; printf '\033[<u'`, then A; Caps Lock off again | same | `033 [ 9 7 ; 6 5 u` (the lock's bit, 64) | `lock_keys`; X11 and Wayland real locks |
| 27 | The keypad and Num Lock | `printf '\033='; stty raw -echo; head -c 2 \| od -An -c; stty sane`, keypad 1 then + (a Mac has no Num Lock) | the same with Num Lock on; again with Num Lock off and keypad 1 (`head -c 3`) | Num Lock on (and the Mac): `1 +`; off: `033 [ F` | `lock_keys`; X11 and Wayland real locks |
| 28 | Ctrl with a non-ASCII letter | German: Ctrl+Ä (`head -c 2`) | `de`: Ctrl+ä, then Ctrl+ü | `ä`, `ü` (not `033 [ 2 2 8 ; 5 u`, not ESC) | `lock_keys` (`input`) |
| 29 | Super keys | ⌘ with keypad 1, and with F13 if the keyboard has it: nothing reaches the program | Super+B, then Super+Ctrl+Shift+D (where the desktop doesn't take them) | nothing read; no split | `lock_keys` (`input`) |
| 30 | Composing in a snippet's form | Settings → Snippets → New snippet; Japanese: `nihonn`, Space, Return, in Name and again in Command | Mozc: same, Enter | `日本` in each field, the marked text drawn at its caret; the Enter that commits doesn't leave Name or add a line in Command | `snippet_form` (`input`) |
| 31 | Pasting into a snippet's form | copy two lines in another app; ⌘V in Command, then in Name | Ctrl+Shift+V | Command has both lines, Name the first only; nothing reaches a terminal | `snippet_form_paste` |
| 32 | The snippet form's own keys | Tab from Name to Command and Shift+Tab back; Space on Target, ↓, Return; Space on "Always open a new tab"; Tab in Command, then ⌘Return; the last again with Machine's list open | the same, then Ctrl+Enter | Tab stops at Name, Machine, Target, the switch while shown, and Command, where it types a tab; ↓ and Return pick Shell; the last saves, adds no line and picks nothing | `snippet_form` (`input`) |

## Running the Linux half headlessly

The dev server's agents run the Linux column with real input on displays
of their own, never anyone's desktop: `YORI_SMOKE_MATRIX=1 just app-smoke
x11 1 input_matrix` and `YORI_SMOKE_MATRIX=1 just app-smoke wayland 1
input_matrix` (`crates/app/tests/smoke.rs`, `input_matrix`). On X11 an X
server of the run's own, with `setxkbmap` for the layouts, `xdotool` for
real key presses and the pointer, and `xclock` as the other window; on
Wayland the check's own headless compositor, a virtual keyboard with each
layout's real keymap and a virtual pointer, and another workspace as
"another window". Input methods are Fcitx 5 with Mozc, started on that
display only, in a session bus of its own (`dbus-run-session`), with
Mozc active and XIM's on-the-spot composition (the app draws it). The
other program reading and owning the clipboard is a helper process on the
same display. Each case's result goes to `target/tmp/input-matrix-<x11 |
wayland>.json`.

Case 13 runs the rapid six-key sequence first. The second pass
checks progress after each physical tap within a single composition
deadline. The intermediate spelling is diagnostic only. Both runs
require にほん, conversion with Space and exactly 日本 in the program.
For the independent producer check run
`just app-smoke both 1 --exact mozc::native_composition_does_not_release_canceled_automation`.
It mixes a canceled socket composition with real Mozc conversion and
checks the bytes delivered after recovery.

## Results

Copy this into the pull request and fill in the macOS column. Linux, run
2026-11-05 as above:

| # | macOS | Linux X11 | Linux Wayland |
|---|---|---|---|
| 1–5 | | pass | pass |
| 6–8, 8a | | n/a (the Mac's) | n/a (the Mac's) |
| 9–12 | | pass | pass |
| 13 | | pass (Fcitx 5, Mozc: `nihonn`, Space, Enter) | pass (Fcitx 5, Mozc) |
| 14–16 | | not run: no pinyin, Hangul or Unikey engine installed | not run: the same |
| 17–18 | | pass (Fcitx 5, Mozc) | pass (Fcitx 5, Mozc) |
| 19–24 | | pass | pass |
| 21 with `clipboard_writes = false` | | pass | pass |
| 25 | | not run (added after the 2026-11-05 run; `alternate_scroll` passes on both) | not run (the same) |
| 26–29 | | not run by hand (added after the 2026-11-05 run; `lock_keys` passes on both, with real locks) | not run by hand (the same) |
| 30–32 | | not run by hand (added after the 2026-11-05 run; `snippet_form` and `snippet_form_paste` pass) | not run by hand (the same) |
