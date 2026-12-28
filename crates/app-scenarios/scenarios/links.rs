//! Links.

use crate::prelude::*;

/// The last line Alice prints, and the same as she types it (`l` as
/// `printf`'s octal escape): only the output shows it, never her command
/// line, so seeing it means the links are on the screen.
const PRINTED: &str = "end-of-links";
const PRINTED_AS_TYPED: &str = "end-of-\\154inks";

/// Where two of the links lead.
const DOCS: &str = "https://example.com/docs";
const WRAPPED: &str = "https://example.com/wrapped";

/// S-110: a link a program marks opens with the link key from any pane, a `file://` one only for an owner of the machine, and a right click on one copies it.
// S-062's people. Alice drives `api` on
// studio from her app and prints four links (OSC 8): to a web page, a
// file, a scheme of no known kind, and one wrapped over two rows. Kai
// watches it in his app, on another machine. Pointing at one marks
// nothing until he holds the link key (⌘ on macOS, Ctrl elsewhere); then
// the whole link is marked, on both rows of the wrapped one, and the
// pointer is a hand; off a link nothing is; letting go takes the mark away. A plain click opens
// nothing; with the key held a click opens the link, whatever its
// scheme, in his pane though he only watches, except a file's: that is
// studio's, opened in Yori for its Owners alone (S-241); a click off a link
// opens nothing. A right click on a link puts "Copy link" first in the pane
// menu, which copies it. Then Alice's program asks for the mouse: in
// the pane she drives a link still opens with the key and the program
// hears nothing of it, while a plain click reaches it. `links.opened`
// counts what each app asked to open (a harness build opens nothing).
#[scenario(id = "S-110", tags = ["app", "network"])]
async fn a_link_a_program_marks_opens_with_the_link_key_from_any_pane(w: &mut World) -> Result<()> {
    let (_studio, api, alice, kai) = super::app::kai_edits_api(w).await?;
    let columns = prints_links(&alice, &kai, &api).await?;
    marks_a_link_only_while_the_key_is_held(&kai, &api, columns).await?;
    opens_links_with_the_key_in_a_pane_he_watches(&kai, &api).await?;
    kai.is_watching(&api).await?;
    copies_a_link_from_the_pane_menu(&kai, &api).await?;
    runs_a_program_that_asks_for_the_mouse(&alice, &api).await?;
    opens_a_link_with_the_key_that_the_program_never_hears(&alice, &api).await?;
    a_plain_click_reaches_the_program(&alice, &api).await
}

/// Alice prints the four links on `api`, and Kai, watching, sees them;
/// returns how wide `api` is.
async fn prints_links(alice: &Person, kai: &Person, api: &Terminal) -> Result<u16> {
    let columns = alice.columns_of(api).await?;
    let wrapped = format!("{}tail012345", "w".repeat(usize::from(columns)));
    let links = [
        ("see ", "docs", " here", DOCS),
        ("file ", "notes", "", "file:///tmp/notes.txt"),
        ("app ", "custom", "", "x-yori-test:one"),
        ("", wrapped.as_str(), "", WRAPPED),
    ];
    let lines: Vec<String> =
        links.iter().map(|(before, text, after, to)| format!("{before}{}{after}", osc8(to, text))).collect();
    alice.types(api, &format!("clear; printf '{}\\n{PRINTED_AS_TYPED}\\n'\r", lines.join("\\n"))).await?;
    kai.sees(api, PRINTED).await?;
    kai.is_watching(api).await?;
    Ok(columns)
}

/// Nothing is marked until the key is held; then the whole link
/// under the pointer is, and nothing off a link.
async fn marks_a_link_only_while_the_key_is_held(kai: &Person, api: &Terminal, columns: u16) -> Result<()> {
    kai.points_at(api, "docs").await?;
    kai.sees_no_link_marked().await?;
    kai.holds_the_link_key(true).await?;
    let marks: [(&str, Option<Marked>); 3] = [
        ("docs", Some((DOCS, vec![(0, 4, 8)]))),
        ("tail", Some((WRAPPED, vec![(3, 0, columns), (4, 0, 10)]))),
        ("here", None),
    ];
    for (text, marked) in marks {
        kai.points_at(api, text).await?;
        sees_marked(kai, marked).await?;
    }
    kai.points_at(api, "docs").await?;
    kai.holds_the_link_key(false).await?;
    kai.sees_no_link_marked().await
}

/// A link marked: where it leads, and its cells (row, first column, one
/// past the last).
type Marked = (&'static str, Vec<(u16, u16, u16)>);

/// The link to `target` marked over `spans`, or none.
async fn sees_marked(kai: &Person, marked: Option<Marked>) -> Result<()> {
    match marked {
        Some((target, spans)) => kai.sees_link_marked(target, &spans).await,
        None => kai.sees_no_link_marked().await,
    }
}

/// A plain click opens nothing; with the key any scheme opens, in
/// a pane he only watches, but a file of studio's; off a link, nothing.
async fn opens_links_with_the_key_in_a_pane_he_watches(kai: &Person, api: &Terminal) -> Result<()> {
    kai.clicks_on(api, "docs").await?;
    kai.sees_links_opened(0, None).await?;
    kai.holds_the_link_key(true).await?;
    let opens = [("docs", DOCS), ("custom", "x-yori-test:one"), ("tail", WRAPPED)];
    for (opened, (text, target)) in (1..).zip(opens) {
        kai.clicks_on(api, text).await?;
        kai.sees_links_opened(opened, Some(target)).await?;
    }
    for opens_nothing in ["notes", "here"] {
        kai.clicks_on(api, opens_nothing).await?;
        kai.sees_links_opened(3, Some(WRAPPED)).await?;
    }
    kai.holds_the_link_key(false).await
}

/// "Copy link", first in the pane menu on a link, copies it; off a
/// link the menu is as it was.
async fn copies_a_link_from_the_pane_menu(kai: &Person, api: &Terminal) -> Result<()> {
    kai.right_clicks_on(api, "docs").await?;
    kai.sees_that("sees \"Copy link\" first in the pane menu", |s| {
        s["pane_menu"]["items"][0]["label"] == "Copy link" && s["pane_menu"]["items"][1]["label"] == "Copy"
    })
    .await?;
    kai.picks_from_the_pane_menu("Copy link").await?;
    kai.sees_link_copied(DOCS).await?;
    kai.right_clicks_on(api, "here").await?;
    kai.sees_that("sees \"Copy\" first in the pane menu", |s| s["pane_menu"]["items"][0]["label"] == "Copy").await?;
    kai.presses("escape").await
}

/// In the pane Alice drives, a program that asks for the mouse and shows
/// what it is sent.
async fn runs_a_program_that_asks_for_the_mouse(alice: &Person, api: &Terminal) -> Result<()> {
    let docs = osc8(DOCS, "docs");
    alice.types(api, &format!("clear; printf 'see {docs}\\n\\033[?1000h'; cat -v\r")).await?;
    alice
        .sees_that("sees the program ask for the mouse", |s| {
            s["panes"].as_array().is_some_and(|p| p.iter().any(|p| p["focused"] == true && p["mouse_tracking"] == true))
        })
        .await?;
    // "see docs" is only in the output: her command line holds an escape there.
    alice.sees(api, "see docs").await
}

/// The key's click opens the link, and the program hears nothing of it.
async fn opens_a_link_with_the_key_that_the_program_never_hears(alice: &Person, api: &Terminal) -> Result<()> {
    alice.holds_the_link_key(true).await?;
    alice.clicks_on(api, "docs").await?;
    alice.sees_links_opened(1, Some(DOCS)).await?;
    alice.holds_the_link_key(false).await?;
    alice.types(api, "xyz").await?;
    alice.sees(api, "xyz").await?;
    alice.never_sees_on_the_pane(api, "^[[M").await
}

/// Without the key, the click is the program's, and opens nothing.
async fn a_plain_click_reaches_the_program(alice: &Person, api: &Terminal) -> Result<()> {
    alice.clicks_on(api, "docs").await?;
    alice.sees(api, "^[[M").await?;
    alice.sees_links_opened(1, Some(DOCS)).await
}

/// `text` as a link to `target` (OSC 8), as `printf` writes it from
/// inside single quotes.
fn osc8(target: &str, text: &str) -> String {
    format!("\\033]8;;{target}\\033\\\\{text}\\033]8;;\\033\\\\")
}
