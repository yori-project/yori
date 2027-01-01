use super::*;

/// Widths include trailing gaps. Keep the driver's own width for custom bars.
pub(super) fn measure_pieces(fonts: &mut Fonts, d: &Drawing, extra: f32) -> (Widths, people::DriverWidths) {
    let (look, bar, quick) = (d.look, d.bar, d.quick);
    let size = look.ui_size * WORDS_SIZE;
    let mono = look.ui_size * COUNTS_SIZE;
    let title_size = look.ui_size * TITLE_SIZE;
    let mut measure = |t: &str| fonts.measure(Face::Ui, size, t);
    let pill = |inner: f32| inner + 2.0 * PILL_PAD + GAP;
    let driver = people::driver_widths(&mut measure, look, bar);
    let driver_w = if driver.full > 0. { driver.full + GAP } else { 0. };
    let fixed = PAD.0 + PROGRAM + GAP + DOT + DOT_GAP + GAP + driver_w + actions::fixed_width(extra) + PAD.1;
    let title = fonts.measure(TITLE_FACE, title_size, look.languages.show(&bar.title).text());
    let note = bar.note.as_ref().map(|n| fonts.measure(TITLE_FACE, title_size, look.languages.show(n).text()) + GAP);
    let note = note.unwrap_or(0.0);
    let mut measure = |t: &str| fonts.measure(Face::Ui, size, t);
    let members = people::members_width(&mut measure, bar);
    let diff = bar.diff_text().map(|d| pill(fonts.measure(Face::Mono, mono, &d))).unwrap_or(0.0);
    let mut measure = |t: &str| fonts.measure(Face::Ui, size, t);
    let pieces = vec![
        (Piece::Bell, if bar.bell { pill(MARK_DOT + 6.0 + measure(look.show(panes::bell()).text())) } else { 0.0 }),
        (Piece::Cropped, bar.cropped.as_ref().map(|c| pill(measure(look.languages.show(c).text()))).unwrap_or(0.0)),
        (Piece::Folder, bar.folder.as_ref().map(|f| measure(f) + GAP).unwrap_or(0.0)),
        (Piece::Branch, bar.branch.as_ref().map(|b| pill(branch_width(measure(b)))).unwrap_or(0.0)),
        (Piece::Diff, diff),
        (Piece::QuickActionsInline, actions::quick_inline_width(quick)),
        (Piece::Members, members),
        (Piece::Ports, ports::width(&mut measure, bar)),
        (Piece::Mic, if bar.mic.is_some() { actions::BUTTON } else { 0.0 }),
        (Piece::Invite, if bar.invite { actions::BUTTON } else { 0.0 }),
        (Piece::QuickActionsMenu, actions::quick_menu_width(quick.len())),
        (Piece::Browser, actions::BUTTON),
        (Piece::Zoom, if bar.zoomable || bar.to_tab { actions::BUTTON } else { 0.0 }),
        (Piece::Split, actions::BUTTON),
    ];
    let pin_mic = bar.mic.as_ref().is_some_and(crate::model::mic::MicState::is_hot);
    (Widths { fixed, title, note, pieces, pin_mic }, driver)
}
