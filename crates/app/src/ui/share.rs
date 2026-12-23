//! The Share dialog, drawn over the
//! window as Jump anywhere's card is (620 px, radius 18, its scrim): its
//! title and line, "They can" and "Invite works for" as segments,
//! "They join from" under them (the ShareAnywhere board),
//! the key code panel on a soft card (or the join asked about), People
//! with access on a soft card and the footer's line. What the board doesn't
//! draw (confirming a join, Copy for a key code, another machine's
//! session, refusals, removing someone, nobody with access yet) follows
//! the board's tokens. Nothing is cut short where room is
//! short: long words wrap, and every button keeps its word.

pub(in crate::ui) mod button;
mod code_panel;
mod footer;
mod hit;
mod join_from;
mod person;
mod pieces;
pub(in crate::ui) mod role_choice;
pub(in crate::ui) mod shift;
pub(in crate::ui) mod wrap;

use super::menu_look;

use super::scene::{Item, Look, Scene, Target, baseline, clip, over};
use super::text::{Face, Fonts};
use crate::model::layout::Rect;
use crate::model::role_words;
use crate::model::share::{self, Kind, Share, Works, join_from as words};
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use button::{Style, button};
pub use footer::HISTORY_LINK;
use footer::footer_lines;
pub use hit::Hit;
use person::{row, row_height};
use shift::shift;
pub(super) use wrap::wrap;
use yori_client::Role;

/// The card's padding at its sides (the board's 24 px).
const PAD: f32 = 24.0;
/// A person's avatar (the board's 32 px).
const AVATAR: f32 = 32.0;
/// A small button's height (the board's 32 px).
const BUTTON: f32 = 32.0;

#[allow(clippy::too_many_arguments)] // one run of text: where, in what, and what
fn text(s: &mut Scene, fonts: &Fonts, face: Face, size: f32, x: f32, y: f32, h: f32, colour: Rgba, t: String) {
    s.items.push(Item::Text {
        x,
        baseline: baseline(fonts, face, size, y, h),
        face,
        size,
        spacing: 0.0,
        colour,
        text: t.into(),
    });
}

/// The dialog's title line: `studio · 2 terminals` (the board's
/// "studio-mac · 2 panes · started 3h ago": the daemon says no start).
fn about(w: &Workspace, share: &Share) -> String {
    let n = w.sessions_of(&share.machine).iter().find(|s| s.id == share.session).map_or(0, |s| s.terminals.len());
    let terminals = if n == 1 { "1 terminal".to_string() } else { format!("{n} terminals") };
    let here =
        if &share.machine == w.machines.local_id() { "this machine".to_string() } else { share.machine_name.clone() };
    format!("{here} · {terminals}")
}

/// Draw the dialog over everything, its hits on top.
pub fn draw(s: &mut Scene, w: &Workspace, share: &Share, look: &Look, fonts: &mut Fonts) {
    let ui = &look.theme.ui;
    let (sw, sh) = s.size;
    let base = look.ui_size;
    let small = base * 12.0 / 13.0;
    let line_h = (base * 1.5).round();
    let small_h = (small * 1.5).round();
    s.rect(Rect::new(0.0, 0.0, sw, sh), ui.window.with_alpha(0.55), 0.0);
    s.hit_area(Rect::new(0.0, 0.0, sw, sh), Target::Share(Hit::Outside), "");
    let width = (sw - 32.0).clamp(300.0, 620.0);
    let inner = width - 2.0 * PAD;
    let top = (sh * 0.08).clamp(12.0, 72.0).round();
    let x0 = ((sw - width) / 2.0).round();
    // Drawn into a scene of its own first, so the card is as tall as what
    // it holds; then the card, then what it holds.
    let mut body = Scene { size: (sw, sh), ..Scene::default() };
    let x = x0 + PAD;
    // Scrolled where the window is shorter than the dialog (the window's
    // drawing holds it within what there is).
    let mut y = top + 20.0;

    // The title, the line under it, and the close button.
    let title_w = inner - 44.0;
    let title_lines =
        wrap(fonts, Face::UiSemibold, base * 20.0 / 13.0, &format!("Share {}", share.session_name), title_w);
    for l in title_lines {
        text(&mut body, fonts, Face::UiSemibold, base * 20.0 / 13.0, x, y, 28.0, ui.text, l);
        y += 28.0;
    }
    y += 4.0;
    for l in wrap(fonts, Face::Ui, base, &about(w, share), title_w) {
        text(&mut body, fonts, Face::Ui, base, x, y, line_h, ui.muted, l);
        y += line_h;
    }
    let close = Rect::new(x0 + width - PAD - 36.0 + 12.0, top + 14.0, 36.0, 36.0);
    let target = Target::Share(Hit::Close);
    let (fill, colour) = if look.hover.as_ref() == Some(&target) {
        (ui.selected, ui.text)
    } else {
        (over(ui.text.with_alpha(0.08), ui.dialog), ui.muted)
    };
    body.rect(close, fill, close.h / 2.0);
    let (cx, cy, d) = (close.x + 18.0, close.y + 18.0, 6.0);
    body.line((cx - d, cy - d), (cx + d, cy + d), 1.8, colour);
    body.line((cx - d, cy + d), (cx + d, cy - d), 1.8, colour);
    body.hit_area(close, target, "Close");
    y += 16.0;

    let unreachable = w.share_unreachable();
    // "They can" and "Invite works for": side by side, or one above
    // the other where the card is narrow.
    let enabled = share.making.is_none() && share.question.is_none();
    let side_by_side = inner >= 440.0;
    let left_w = if side_by_side { (inner * 0.6).floor() } else { inner };
    let right_x = if side_by_side { x + left_w + 16.0 } else { x };
    let right_w = if side_by_side { inner - left_w - 16.0 } else { inner };
    menu_look::label(&mut body, look, fonts, Rect::new(x, y, 0.0, small_h), "They can");
    let they_can = [Role::Viewer, Role::Editor].map(|role| pieces::Segment {
        shown: role_words::they_can_short(role),
        name: role_words::they_can(role),
        hit: Hit::TheyCan(role),
        chosen: share.role == role,
    });
    let at = Rect::new(x, y + small_h + 6.0, left_w, 0.0);
    let ly = at.y + pieces::segments(&mut body, look, fonts, at, &pieces::Choice { options: they_can, enabled });
    let ry = if side_by_side { y } else { ly + 12.0 };
    menu_look::label(&mut body, look, fonts, Rect::new(right_x, ry, 0.0, small_h), "Invite works for");
    let works = [Works::TenMinutes, Works::OneHour].map(|works| pieces::Segment {
        shown: works.words(),
        name: works.words(),
        hit: Hit::Works(works),
        chosen: share.works == works,
    });
    let at = Rect::new(right_x, ry + small_h + 6.0, right_w, 0.0);
    let ry = at.y + pieces::segments(&mut body, look, fonts, at, &pieces::Choice { options: works, enabled });
    y = ly.max(ry) + 14.0;
    // "They join from", under them.
    let place = join_from::JoinFromChoice {
        machine: &share.machine_name,
        from: share.from,
        line: &w.share_where_line().unwrap_or_default(),
        enabled,
    };
    y += join_from::draw(&mut body, look, fonts, Rect::new(x, y, inner, 0.0), &place) + 16.0;

    // The key code panel, or the join asked about.
    let panel_top = y;
    let pad = 16.0;
    let pin = inner - 2.0 * pad;
    let mut py = y + pad;
    let mut panel_items = Scene { size: (sw, sh), ..Scene::default() };
    let accent_border = share.question.is_some();
    if let Some(q) = &share.question {
        let asked = q.text(&share.session_name);
        for l in wrap(fonts, Face::Ui, base, &asked, pin) {
            text(&mut panel_items, fonts, Face::Ui, base, x + pad, py, line_h, ui.text, l);
            py += line_h;
        }
        py += 6.0;
        let digits = share::shown_digits(&q.digits);
        text(&mut panel_items, fonts, Face::Mono, base * 26.0 / 13.0, x + pad, py, 38.0, ui.text, digits);
        py += 38.0 + 8.0;
        let hint = "Let them in only if their screen shows these digits. Escape refuses.";
        for l in wrap(fonts, Face::Ui, small, hint, pin) {
            text(&mut panel_items, fonts, Face::Ui, small, x + pad, py, small_h, ui.muted, l);
            py += small_h;
        }
        py += 10.0;
        let right = x + pad + pin;
        // A moment after it shows, its buttons take a click: never
        // one meant for what was under the pointer as it opened.
        let ready = q.answerable(std::time::Instant::now());
        let (yes, no) = if ready { (Style::Accent, Style::Plain) } else { (Style::Waiting, Style::PlainWaiting) };
        let r = button(&mut panel_items, look, fonts, right, py, "Let in", Hit::LetIn, "Let in".into(), yes);
        button(&mut panel_items, look, fonts, r.x - 8.0, py, "Refuse", Hit::Refuse, "Refuse".into(), no);
        py += BUTTON;
    } else if let Some(i) = w.share_code() {
        let anywhere = i.invite.anywhere.is_some();
        let code = code_panel::CodePanel {
            code: &i.code,
            line: &i.line,
            copied: share.copied,
            address_line: anywhere.then(|| words::address_line(&share.machine_name)),
            works_line: words::works_line(anywhere, share.works, &share.machine_name),
        };
        py += code_panel::draw(&mut panel_items, look, fonts, Rect::new(x + pad, py, pin, 0.0), &code);
    } else {
        let (say, colour) = match &unreachable {
            Some(why) => (why.clone(), ui.needs_you_text),
            None => ("Nothing is made until you ask. The key code then works once.".to_string(), ui.muted),
        };
        let bw = fonts.measure(Face::UiSemibold, base, "Make key code") + 32.0;
        let room = (pin - bw - 16.0).max(120.0);
        let lines = wrap(fonts, Face::Ui, small, &say, room);
        let lines_h = (lines.len() as f32 * small_h).max(BUTTON);
        let mut ly = py + (lines_h - lines.len() as f32 * small_h) / 2.0;
        for l in lines {
            text(&mut panel_items, fonts, Face::Ui, small, x + pad, ly, small_h, colour, l);
            ly += small_h;
        }
        let style = if share.making.is_some() || unreachable.is_some() { Style::Waiting } else { Style::Accent };
        let label = if share.making.is_some() { "Making…" } else { "Make key code" };
        button(
            &mut panel_items,
            look,
            fonts,
            x + pad + pin,
            py + (lines_h - BUTTON) / 2.0,
            label,
            Hit::Make,
            "Make key code".into(),
            style,
        );
        py += lines_h;
    }
    py += pad;
    let panel = Rect::new(x, panel_top, inner, py - panel_top);
    // The join asked about is ringed in the accent; a code for anywhere
    // quietly (the board's ring).
    let (border, border_w) = match (accent_border, w.share_anywhere().is_some()) {
        (true, _) => (ui.accent, 2.0),
        (false, true) => (ui.dialog_border, 1.0),
        (false, false) => (Rgba::default(), 0.0),
    };
    body.boxed(panel, over(ui.text.with_alpha(0.06), ui.dialog), border, border_w, 14.0);
    body.items.append(&mut panel_items.items);
    body.hits.append(&mut panel_items.hits);
    y = panel.bottom() + 18.0;

    for (said, colour) in what_was_said(w, share, ui) {
        for l in wrap(fonts, Face::Ui, base, said, inner) {
            text(&mut body, fonts, Face::Ui, base, x, y, line_h, colour, l);
            y += line_h;
        }
        y += 8.0;
    }

    // People with access.
    menu_look::label(&mut body, look, fonts, Rect::new(x, y, 0.0, small_h), "People with access");
    y += small_h + 8.0;
    let (people_top, under) = (y, body.items.len());
    let people = w.share_people();
    // The board's footer, its last words the link to the session's history.
    let footer = footer_lines(fonts, small, inner);
    for p in &people {
        let removing = share.removing.as_ref().filter(|r| Some(r.preview.fingerprint) == p.key);
        let h = row_height(fonts, look, p, removing.map(|r| r.text(&share.session_name)), inner);
        row(
            &mut body,
            w,
            share,
            look,
            fonts,
            p,
            removing.map(|r| r.text(&share.session_name)),
            Rect::new(x, y, inner, h),
        );
        y += h;
    }
    pieces::soft_card(&mut body, ui, under, Rect::new(x - 12.0, people_top - 4.0, inner + 24.0, y - people_top + 8.0));
    y += 12.0;
    if w.access_of(&share.machine).is_none() {
        let say = match &unreachable {
            Some(_) => format!("Who has access shows once {} answers.", share.machine_name),
            None => "Reading who has access…".into(),
        };
        text(&mut body, fonts, Face::Ui, small, x, y, small_h, ui.label, say);
        y += small_h + 4.0;
    } else if people.iter().all(|p| p.kind == Kind::You) {
        let say = "Nobody else has access yet: make a key code above to let someone in.";
        for l in wrap(fonts, Face::Ui, small, say, inner) {
            text(&mut body, fonts, Face::Ui, small, x, y, small_h, ui.label, l);
            y += small_h;
        }
        y += 4.0;
    }
    y += 8.0;
    for l in footer {
        let mut lx = x;
        let links: Vec<bool> = l.iter().map(|(_, link)| *link).collect();
        for (i, (word, link)) in l.into_iter().enumerate() {
            let ww = fonts.measure(Face::Ui, small, &word);
            if link {
                let target = Target::Share(Hit::History);
                let hovered = look.hover.as_ref() == Some(&target);
                let colour = if hovered { ui.text } else { ui.secondary };
                // Its space underlined too where the link goes on after it.
                let on = links.get(i + 1) == Some(&true);
                let sw = if on { ww } else { fonts.measure(Face::Ui, small, word.trim_end()) };
                text(&mut body, fonts, Face::Ui, small, lx, y, small_h, colour, word.trim_end().to_string());
                // Underlined, as a link is: the accent, the text's colour hovered.
                body.rect(Rect::new(lx, y + small_h - 3.0, sw, 1.0), colour.with_alpha(0.6), 0.0);
                body.hit_area(Rect::new(lx - 1.0, y - 3.0, sw + 2.0, small_h + 6.0), target, HISTORY_LINK);
            } else {
                text(&mut body, fonts, Face::Ui, small, lx, y, small_h, ui.muted, word);
            }
            lx += ww;
        }
        y += small_h;
    }
    y += 20.0;

    // The card is as tall as what it holds, or the room there is, and
    // what it holds scrolls in it.
    let whole = y - top;
    let room = (sh - top - 12.0).max(120.0);
    s.share_overflow = (whole - room).max(0.0);
    let scrolled = share.scroll.clamp(0.0, s.share_overflow);
    shift(&mut body, -scrolled);
    let card = Rect::new(x0, top, width, whole.min(room));
    s.rect(card, ui.dialog, 18.0);
    s.hit_area(card, Target::Share(Hit::Card), "");
    let view = Rect::new(card.x + 1.0, card.y + 1.0, card.w - 2.0, card.h - 2.0);
    s.items.push(Item::Clip(Some(view)));
    s.items.append(&mut body.items);
    s.items.push(Item::Clip(None));
    // What can be clicked, cut to what shows; what is scrolled out of view
    // keeps a place at the edge it is beyond, with no height, so it can be
    // scrolled to and is never clicked unseen.
    for mut h in body.hits.drain(..) {
        match clip(h.rect, view) {
            Some(r) => h.rect = r,
            None => {
                let y = if h.rect.y >= view.bottom() { view.bottom() } else { view.y };
                h.rect = Rect::new(h.rect.x, y, h.rect.w, 0.0);
            }
        }
        s.hits.push(h);
    }
    if s.share_overflow > 0.0 {
        // A thin bar at the card's right edge says how far it scrolled.
        let frac = (view.h / whole).clamp(0.1, 1.0);
        let at = scrolled / whole.max(1.0);
        let bar = Rect::new(view.right() - 5.0, view.y + 8.0 + at * (view.h - 16.0), 3.0, frac * (view.h - 16.0));
        s.rect(bar, ui.label.with_alpha(0.6), 1.5);
    }
}

/// What happened last ("kai joined api"), or why something was refused, then
/// what the machine noticed of joins with the key code: each with its colour.
fn what_was_said<'a>(w: &'a Workspace, share: &'a Share, ui: &crate::model::theme::UiColours) -> Vec<(&'a str, Rgba)> {
    let said = share.said.iter().map(|said| {
        let refused =
            !said.ends_with(&format!("joined {}", share.session_name)) && !said.contains(" was removed from ");
        (said.as_str(), if refused { ui.needs_you_text } else { ui.secondary })
    });
    said.chain(w.share_notice(share).map(|notice| (notice, ui.needs_you_text))).collect()
}
