use super::*;
use crate::panel::protocol::Component;
mod controls;
mod extensions;
mod permissions;
fn button(c: &mut Canvas, rect: Rect, hit: Hit, label: &str, panel: &Panel) {
    let ui = c.ui();
    let target = Target::Panel(panel.generation, hit);
    let primary = panel.browser.focus == Some(hit) || hit == panel.primary() || matches!(hit, Hit::Install);
    let (fill, colour) = if primary {
        (ui.accent, ui.text_on_accent)
    } else if c.look.hover.as_ref() == Some(&target) {
        (ui.selected, ui.text)
    } else {
        (ui.pane, ui.secondary)
    };
    c.s.rect(rect, fill, 6.0);
    let set = Type { face: Face::UiMedium, size: c.look.ui_size, colour };
    c.fitted(Rect { x: rect.x + 12.0, w: rect.w - 24.0, ..rect }, set, label);
    let description = control_label(panel, hit, label);
    c.s.hit_area(rect, target, description);
}

fn control_label(panel: &Panel, hit: Hit, label: &str) -> String {
    if panel.browser.open {
        return label.to_string();
    }
    if !fixture() {
        return String::new();
    }
    if let (Hit::Button(_, id), Stage::Ready(_, view)) = (hit, &panel.stage) {
        for c in &view.components {
            let group = match c {
                Component::List { label, items } if items.iter().any(|i| i.id == id) => Some(label),
                Component::Columns { lists } | Component::Board { lists, .. } => {
                    lists.iter().find(|l| l.items.iter().any(|i| i.id == id)).map(|l| &l.label)
                }
                _ => None,
            };
            if let Some(name) = group {
                return format!("{name} · {label}");
            }
        }
    }
    label.into()
}

const WIDTH: f32 = 394.0;
const PAD: f32 = 14.0;
const STEP: f32 = 34.0;

pub(in crate::ui) fn beside(area: Rect) -> Rect {
    if area.w < WIDTH + 290.0 {
        return area;
    }
    Rect { w: area.w - WIDTH, ..area }
}

fn storage_hint(panel: &Panel) -> &'static str {
    if panel.allowed(Scope::Storage) {
        "Saved on this device · autosave on"
    } else {
        "Memory only · closing discards changes"
    }
}
pub(in crate::ui) fn draw(s: &mut Scene, panel: &Panel, look: &Look, fonts: &mut Fonts) {
    if !panel.visible {
        return;
    }
    let mut c = Canvas { s, look, fonts };
    let ui = c.ui();
    let (w, h) = c.s.size;
    if panel.browser.open {
        extensions::draw(&mut c, panel);
        return;
    }
    let width = WIDTH.min(w);
    let card = Rect::new(w - width, 54.0, width - 10.0, h - 64.0);
    if panel.focused() {
        c.s.cursor = None;
    }
    c.s.boxed(card, ui.dialog, ui.dialog_border, 1.0, 12.0);
    c.s.hit_area(card, Target::Panel(panel.generation, Hit::Background), "");
    let row = Rect::new(card.x + PAD, card.y + 10.0, card.w - 2.0 * PAD, 28.0);
    let set = Type { face: Face::UiMedium, size: look.ui_size, colour: ui.label };
    let ready = matches!(panel.stage, Stage::Ready(..));
    let source = if fixture() { "Fixture" } else { "Private panel" };
    let caption = match panel.package() {
        Some(p) if ready && fixture() => format!("{source} · {}", p.name),
        Some(p) if ready => format!("{} · {}", p.name, p.version),
        _ => source.to_owned(),
    };
    c.fitted(Rect { w: row.w - if ready { 235.0 } else { 76.0 }, ..row }, set, &caption);
    if !ready && !panel.removing && panel.browser.return_to {
        button(
            &mut c,
            Rect { x: row.right() - 184., w: 112., ..row },
            Hit::Browse(crate::panel::browser::Nav::Refresh),
            "Extensions",
            panel,
        );
    }
    if ready && !panel.removing {
        button(
            &mut c,
            Rect { x: row.right() - 230.0, w: 70.0, ..row },
            Hit::Access,
            if panel.access { "Back" } else { "Access" },
            panel,
        );
        button(&mut c, Rect { x: row.right() - 154.0, w: 82.0, ..row }, Hit::Remove, "Remove", panel);
    }
    button(&mut c, Rect { x: row.right() - 66.0, w: 66.0, ..row }, Hit::Hide, "Hide", panel);
    let body = Rect { y: row.bottom() + 10.0, ..row };
    draw_content(&mut c, panel, body, set);
    let foot = Rect { y: card.bottom() - 37.0, ..row };
    let hint = storage_hint(panel);
    let hint =
        panel.warning().unwrap_or(if matches!(panel.stage, Stage::Ready(..)) { hint } else { "Esc hides the panel" });
    c.fitted(
        foot,
        Type {
            colour: if panel.warning().is_some() || (ready && !panel.allowed(Scope::Storage)) {
                ui.needs_you_text
            } else {
                ui.muted
            },
            ..set
        },
        hint,
    );
}

fn confirm(c: &mut Canvas, panel: &Panel, row: Rect, set: Type) {
    let prompt = if matches!(panel.stage, Stage::RemoveInstalled | Stage::Review)
        && let Some(p) = panel.package()
    {
        c.fitted(Rect { y: row.y + STEP, ..row }, set, &format!("{}   ·   {}", p.name, p.version));
        "Remove this extension and keep its saved data?"
    } else if panel.bad_index() {
        "Forget cached metadata and keep private data?"
    } else if panel.recovery.is_some() {
        "Discard the last visible draft?"
    } else if panel.allowed(Scope::Storage) {
        "Remove plugin and keep private data?"
    } else {
        "Discard changes since the last save?"
    };
    c.fitted(row, set, prompt);
    button(c, Rect { y: row.y + 2.0 * STEP, ..row }, Hit::ConfirmRemoval, "Confirm removal", panel);
    button(c, Rect { y: row.y + 3.0 * STEP, ..row }, Hit::Cancel, "Cancel", panel);
}
fn draw_content(c: &mut Canvas, panel: &Panel, body: Rect, set: Type) {
    let row = body;
    if panel.removing {
        confirm(c, panel, row, set);
        return;
    }
    match &panel.stage {
        Stage::Review => permissions::draw(c, panel, body, set),
        Stage::Checking(_) => {
            c.fitted(body, set, "Checking publisher and approval…");
        }
        Stage::Ready(..) if panel.access => permissions::draw(c, panel, body, set),
        Stage::Ready(_, view) => controls::draw(c, panel, body, view),
        Stage::Install(url) => installer(c, panel, row, set, url),
        Stage::Stopped(why) if panel.recovery.is_some() => permissions::recover(c, panel, body, set, why),
        Stage::Stopped(why) => {
            if panel.bad_index() {
                button(c, Rect { y: body.y + 3. * STEP, ..row }, Hit::Remove, "Forget cached manifest", panel);
            } else if panel.package().is_some() && panel.kept_release().is_none() && *why != "panel removed" {
                button(c, Rect { y: body.y + 3.0 * STEP, ..row }, Hit::Remove, "Remove cached plugin", panel);
            }
            c.fitted(body, set, why);
            button(c, Rect { y: body.y + STEP, ..row }, Hit::Retry, "Back to installation", panel);
            if let Some(kept) = panel.kept_release() {
                let label = format!("Installed {} was kept · reopen it", kept.version);
                button(c, Rect { y: body.y + 2.0 * STEP, ..row }, Hit::Reopen, &label, panel);
            }
        }
        Stage::Pending(_) => {
            c.fitted(body, set, "Opening panel…");
        }
        Stage::Closed | Stage::RemoveInstalled => {}
    }
}

fn installer(c: &mut Canvas, panel: &Panel, row: Rect, set: Type, url: &str) {
    c.fitted(row, Type { face: Face::UiSemibold, size: set.size + 3., colour: c.ui().text }, "Install from GitHub");
    c.fitted(Rect { y: row.y + STEP, ..row }, set, "Paste a public GitHub repository URL");
    editor(c, panel, Rect { y: row.y + 63., h: 36.0, ..row }, Field::Repository, ("Repository", url, false));
    button(c, Rect { y: row.y + 106.0, ..row }, Hit::Inspect, "Review release", panel);

    c.fitted(
        Rect { y: row.y + if panel.packages.len() > 1 { 214. } else { 148. }, ..row },
        set,
        "Older panel data stays separate.",
    );
    if panel.packages.len() > 1 {
        for (index, package) in panel.packages.iter().enumerate() {
            button(c, Rect { y: row.y + 148.0 + index as f32 * STEP, ..row }, Hit::Choose(index), &package.name, panel);
        }
    }
}

fn editor(c: &mut Canvas, panel: &Panel, rect: Rect, field: Field, content: (&str, &str, bool)) {
    let ui = c.ui();
    let focused = panel.focus == Some(field);
    let (label, text, multiline) = content;
    let hit = Hit::Edit(field);
    c.s.hit_area(rect, Target::Panel(panel.generation, hit), control_label(panel, hit, label));
    let set = Type { face: Face::Ui, size: c.look.ui_size, colour: ui.text };
    let caption = matches!(field, Field::Input(_)) && rect.h >= 54.0;
    let rect = if caption {
        c.fitted(Rect { h: 20.0, ..rect }, Type { colour: ui.secondary, ..set }, label);
        Rect { y: rect.y + 20.0, h: rect.h - 20.0, ..rect }
    } else {
        rect
    };
    c.s.boxed(rect, ui.pane, if focused { ui.focus } else { ui.dialog_border }, 1.0, 6.0);
    let mut row = Rect { x: rect.x + 9.0, y: rect.y + 5.0, w: rect.w - 18.0, h: 21.0 };
    if text.is_empty() && !caption {
        c.fitted(row, Type { colour: ui.muted, ..set }, label);
    }
    let cursor = if focused { panel.cursor.min(text.len()) } else { 0 };
    let lines = if multiline {
        visual_rows(text, |value| c.measure(set, value) <= row.w - 3.0)
    } else {
        std::iter::once(0..text.len()).collect()
    };
    let line = lines.partition_point(|range| range.start <= cursor).saturating_sub(1);
    let visible = ((rect.h - 8.0) / row.h).max(1.0) as usize;
    let start = (line + 1).saturating_sub(visible);
    for (i, range) in lines.iter().enumerate().skip(start).take(visible) {
        let value = &text[range.clone()];
        if focused && i == line {
            active_line(c, row, set, value, &text[range.start..cursor]);
        } else {
            c.fitted(row, set, value);
        }
        row.y += row.h;
    }
}

// Preserve every space and empty line. Limit shaping to a small slice
// even when an entire note is one unbroken word.
fn visual_rows(text: &str, mut fits: impl FnMut(&str) -> bool) -> Vec<std::ops::Range<usize>> {
    let mut rows = Vec::new();
    let mut start = 0;
    for line in text.split('\n') {
        let end = start + line.len();
        while start < end {
            let value = &text[start..end];
            let boundaries: Vec<_> = value.char_indices().map(|(i, _)| i).chain([value.len()]).take(129).collect();
            let n = boundaries.partition_point(|&i| fits(&value[..i])).saturating_sub(1).max(1);
            let mut len = boundaries[n];
            if len < value.len()
                && let Some(space) = value[..len].rfind(' ')
            {
                len = space + 1;
            }
            rows.push(start..start + len);
            start += len;
        }
        if line.is_empty() {
            rows.push(start..end)
        }
        start = end + 1;
    }
    rows
}

fn active_line(c: &mut Canvas, row: Rect, set: Type, value: &str, prefix: &str) {
    let offsets: Vec<_> = prefix.char_indices().map(|(i, _)| i).chain([prefix.len()]).collect();
    let start = offsets.partition_point(|&i| c.measure(set, &prefix[i..]) > row.w - 18.0);
    let offset = offsets[start.min(offsets.len() - 1)];
    c.fitted(row, set, &value[offset..]);
    let x = row.x + c.measure(set, &prefix[offset..]);
    c.s.rect(Rect::new(x, row.y + 1.0, 1.5, row.h - 2.0), c.ui().accent, 0.0);
}

#[test]
fn wrapped_body_preserves_multibyte_characters_spaces_and_blank_lines() {
    let text = "abc  文文文\n\nend\n";
    let rows = visual_rows(text, |piece| piece.chars().count() <= 3);
    let shown: Vec<_> = rows.iter().map(|row| &text[row.clone()]).collect();
    assert_eq!(shown, ["abc", "  ", "文文文", "", "end", ""]);
    assert_eq!(visual_rows("文", |_| false)[0], 0..3);
}

#[test]
fn ordinary_automation_has_no_panel_labels() {
    let panel = Panel::default();
    for hit in [Hit::Edit(Field::Input(1)), Hit::Button(1, 2)] {
        assert!(control_label(&panel, hit, "private").is_empty());
    }
}
