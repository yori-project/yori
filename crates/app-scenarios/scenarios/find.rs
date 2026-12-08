//! Find in a terminal.

use crate::prelude::*;

/// What Ben prints: three needles over more than a screen of numbers,
/// each word found written with `printf`'s octal escapes (`\145` is
/// `e`, `\105` `E`, `\157` `o`, `\146` `f`) so that only the output
/// has them, never his command line.
const PRINTS: &str = "clear; printf 'alpha N\\145edle \\157ne\\n'; seq 1 60; \
                      printf 'n\\145edle two N\\105EDLE thr\\145e\\n'; seq 61 120; printf 'end-of-\\146ind\\n'\r";

/// The two rows the needles are on.
const FIRST: &str = "alpha Needle one";
const SECOND: &str = "needle two NEEDLE three";

/// S-130: find in a terminal: ⌘F on a pane finds in its screen and history, counts and lights every match, steps to each (scrolling back to it), with case and regex; new output is found as it comes; Escape closes and leaves the view where it was; in a full-screen program it finds what is shown.
// Ben runs a shell on the laptop and prints
// three needles, two of them a screen and more back in its history, and
// Alice has it open in her app. ⌘F opens the field at the pane's top
// right, and typing finds as typed, case ignored: "3 of 3", the nearest
// above the view the current one, scrolled back to, every match on its
// rows lit. Enter, Shift+Enter and ⌘G step, wrapping. Match case and
// Regex narrow it; a broken pattern says what's wrong and finds nothing.
// A needle Ben prints while it is open is counted, and the view stays on
// the match. Escape takes the field away and leaves the view scrolled
// back. In a full-screen program find sees only what the program shows,
// found again as it draws.
#[scenario(id = "S-130", tags = ["app"])]
async fn find_in_a_terminal_counts_lights_and_steps_to_every_match(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let (ben, work) = runs_a_shell(w, &laptop).await?;
    let alice = opens_it_in_the_app(w, &laptop, &work).await?;
    ben.types(&work, PRINTS).await?;
    alice.sees(&work, "end-of-find").await?;

    finds_and_steps(&alice, &work).await?;
    case_and_patterns(&alice, &work).await?;
    output_and_closing(&ben, &alice, &work).await?;
    finds_what_a_full_screen_program_shows(&ben, &alice, &work).await
}

/// Ben, at `laptop`'s command line, attached to the shell `work` he starts there.
async fn runs_a_shell(w: &mut World, laptop: &Machine) -> Result<(Person, Terminal)> {
    let ben = w.person("ben").owner_on(laptop).await?;
    let work = ben.start(laptop, "work", Program::Shell).await?;
    ben.attach(&work).await?;
    Ok((ben, work))
}

/// Alice, in her app on `laptop`, with `work`'s pane focused.
async fn opens_it_in_the_app(w: &mut World, laptop: &Machine, work: &Terminal) -> Result<Person> {
    let alice = w.person("alice").on(laptop).app().await?;
    alice.opens_app().await?;
    alice.opens_session(work).await?;
    alice.goes_to_the_pane_of(work).await?;
    Ok(alice)
}

/// Found as typed, then stepped through.
async fn finds_and_steps(alice: &Person, work: &Terminal) -> Result<()> {
    finds_as_typed(alice, work).await?;
    steps_wrapping(alice, work).await
}

/// Found as typed, case ignored, over the history; the nearest
/// match above the view is gone to, every match on its row lit.
async fn finds_as_typed(alice: &Person, work: &Terminal) -> Result<()> {
    alice.opens_find(work).await?;
    alice.sees_found(work, "", 0, None).await?;
    alice.types_in_find("needle").await?;
    alice.sees_found(work, "needle", 3, Some(2)).await?;
    alice.sees_scrolled_back(work, SECOND).await?;
    alice.sees_lit(work, SECOND, &[(0, 6), (11, 17)], Some(11)).await
}

/// Enter, Shift+Enter and ⌘G step, wrapping, scrolling to each.
async fn steps_wrapping(alice: &Person, work: &Terminal) -> Result<()> {
    alice.presses("enter").await?;
    alice.sees_found(work, "needle", 3, Some(0)).await?;
    alice.sees_scrolled_back(work, FIRST).await?;
    alice.sees_lit(work, FIRST, &[(6, 12)], Some(6)).await?;
    alice.presses("shift-enter").await?;
    alice.sees_found(work, "needle", 3, Some(2)).await?;
    alice.presses("cmd-g").await?;
    alice.sees_found(work, "needle", 3, Some(0)).await
}

/// Match case and Regex, and a pattern that isn't one.
async fn case_and_patterns(alice: &Person, work: &Terminal) -> Result<()> {
    matches_case(alice, work).await?;
    matches_a_pattern(alice, work).await?;
    says_whats_wrong_with_a_pattern(alice, work).await?;
    back_to_plain_text(alice, work).await
}

/// Match case finds only `needle`; off again, all three, the current
/// match the one it was while it still matches.
async fn matches_case(alice: &Person, work: &Terminal) -> Result<()> {
    alice.clicks("Match case").await?;
    alice.sees_found(work, "needle", 1, Some(0)).await?;
    alice.sees_lit(work, SECOND, &[(0, 6)], Some(0)).await?;
    alice.clicks("Match case").await?;
    alice.sees_found(work, "needle", 3, Some(1)).await
}

/// ⌘F again selects the field's words, so a pattern typed replaces them.
async fn matches_a_pattern(alice: &Person, work: &Terminal) -> Result<()> {
    alice.clicks("Regex").await?;
    alice.sees_found(work, "needle", 3, Some(1)).await?;
    alice.presses("cmd-f").await?;
    alice.types_in_find("(one|three)$").await?;
    alice.sees_found(work, "(one|three)$", 2, Some(1)).await?;
    alice.sees_lit(work, SECOND, &[(18, 23)], Some(18)).await
}

/// A pattern that isn't one says what's wrong and finds nothing.
async fn says_whats_wrong_with_a_pattern(alice: &Person, work: &Terminal) -> Result<()> {
    alice.types_in_find("(").await?;
    alice.sees_find_error(work, "unclosed group").await?;
    alice.presses("backspace").await?;
    alice.sees_found(work, "(one|three)$", 2, Some(1)).await
}

/// Regex off, and the needles again.
async fn back_to_plain_text(alice: &Person, work: &Terminal) -> Result<()> {
    alice.clicks("Regex").await?;
    alice.presses("cmd-f").await?;
    alice.types_in_find("needle").await?;
    alice.sees_found(work, "needle", 3, Some(1)).await?;
    alice.sees_scrolled_back(work, SECOND).await
}

/// Output found as it comes, then closing.
async fn output_and_closing(ben: &Person, alice: &Person, work: &Terminal) -> Result<()> {
    finds_output_as_it_comes(ben, alice, work).await?;
    closes_and_stays_where_it_was(alice, work).await
}

/// A needle printed while find is open is counted, and the view
/// stays on the match it is on.
async fn finds_output_as_it_comes(ben: &Person, alice: &Person, work: &Terminal) -> Result<()> {
    ben.types(work, "printf 'n\\145edle four\\n'\r").await?;
    ben.sees(work, "needle four").await?;
    alice.sees_found(work, "needle", 4, Some(1)).await?;
    alice.sees_scrolled_back(work, SECOND).await?;
    alice.sees_lit(work, SECOND, &[(0, 6), (11, 17)], Some(0)).await
}

/// Escape takes the field and the lit matches away, and the view
/// stays where it was.
async fn closes_and_stays_where_it_was(alice: &Person, work: &Terminal) -> Result<()> {
    alice.presses("escape").await?;
    alice.sees_find_closed(work).await?;
    alice.sees_scrolled_back(work, SECOND).await
}

/// On the alternate screen, only what the program shows, found again
/// as it draws.
async fn finds_what_a_full_screen_program_shows(ben: &Person, alice: &Person, work: &Terminal) -> Result<()> {
    ben.types(work, "printf '\\033[?1049h\\033[Hshown n\\145edle\\n'; cat\r").await?;
    alice.sees(work, "shown needle").await?;
    alice.opens_find(work).await?;
    alice.sees_found(work, "needle", 1, Some(0)).await?;
    // `cat` and the terminal's echo: two rows more.
    ben.types(work, "more needle\r").await?;
    alice.sees_found(work, "needle", 3, Some(0)).await?;
    alice.presses("escape").await?;
    alice.sees_find_closed(work).await
}
