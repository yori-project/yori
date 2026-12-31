//! Drawing an embedded Browser pane card in Yori's Float look: toolbar with
//! Back/Forward/Reload, editable URL bar (or Preview badge), Open External,
//! Close, and either the live `Item::Surface` texture or runtime setup card.

use super::browser_agent_ui::{draw_consent_banner, draw_driving_controls, draw_expiry_banner};
use super::browser_tabs_ui::draw_tab_strip;
use super::canvas::Canvas;
use super::panebar::icons::{cross, globe_icon};
use super::progress::draw_progress_bar;
use super::scene::{Item, Look, Scene, Target, baseline, over};
use super::sidebar::icons::spinner;
use super::text::Face;
use crate::language::messages::browser as words;
use crate::language::{Said, Shown, Theirs};
use crate::model::browser::agent::AgentConsent;
use crate::model::browser::manifest::ExpiryState;
use crate::model::browser::{
    AGENT_BANNER_H, BROWSER_BAR_H, BROWSER_TAB_BAR_H, BrowserMode, BrowserPane, EXPIRY_BANNER_H, Hit, RuntimeStatus,
};
use crate::model::layout::{PaneId, Rect};
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use std::time::Instant;

pub(super) const BTN: f32 = 24.0;
pub(super) const PAD: f32 = 8.0;
pub(super) const GAP: f32 = 4.0;

pub(super) struct NavBtn {
    pub(super) at: Rect,
    pub(super) hit: Hit,
    pub(super) enabled: bool,
    pub(super) icon: fn(&mut Scene, f32, f32, f32, Rgba),
    pub(super) tip: Said,
}

struct StatusCard {
    title: Shown,
    sub: Option<Shown>,
    progress: Option<Option<f32>>,
    button: Option<(Shown, Hit)>,
}

/// Draw embedded Browser pane `pane` inside `rect`.
pub(super) fn draw(c: &mut Canvas, w: &Workspace, pane: PaneId, rect: Rect, focused: bool) {
    let Some(b) = w.browsers.panes.get(&pane) else { return };
    let ui = c.ui();
    let radius = c.look.theme.pane.radius;
    c.s.pane_card(c.look, rect, focused);

    let mut y = rect.y + 1.0;
    let inner_w = (rect.w - 2.0).max(0.0);
    let is_remote = matches!(b.mode, BrowserMode::RemoteDesktop { .. });
    if b.supports_tabs() {
        let tab_bar = Rect::new(rect.x + 1.0, y, inner_w, BROWSER_TAB_BAR_H - 1.0);
        draw_tab_strip(c, b, tab_bar);
        y += BROWSER_TAB_BAR_H;
    }

    let bar = Rect::new(rect.x + 1.0, y, inner_w, BROWSER_BAR_H - 1.0);
    c.s.rect(Rect::new(bar.x, bar.bottom(), bar.w, 1.0), ui.pane_bar_border, 0.0);
    if is_remote {
        super::browser_remote_ui::draw_toolbar(c, w, b, bar);
    } else {
        draw_toolbar(c, w, b, bar);
    }

    let mut body_y = bar.bottom() + 1.0;
    if b.expiry != ExpiryState::Fresh {
        let banner = Rect::new(rect.x + 1.0, body_y, inner_w, EXPIRY_BANNER_H);
        draw_expiry_banner(c, b.expiry, banner);
        body_y += EXPIRY_BANNER_H;
    }
    if !is_remote && matches!(b.agent, AgentConsent::Pending { .. }) {
        let banner = Rect::new(rect.x + 1.0, body_y, inner_w, AGENT_BANNER_H);
        let Canvas { s, look, fonts } = c;
        s.trusted(banner, |s| {
            s.unnamed_area(banner, Target::Pane(pane));
            draw_consent_banner(&mut Canvas { s, look, fonts }, b, banner);
        });
        body_y += AGENT_BANNER_H;
    }

    let body = Rect::new(rect.x + 1.0, body_y, inner_w, (rect.bottom() - body_y - 1.0).max(0.0));
    if is_remote {
        super::browser_remote_ui::draw_body(c, w, b, body, (radius - 1.0).max(0.0));
    } else {
        draw_body(c, b, body, (radius - 1.0).max(0.0));
    }
}

const TRACK_PAD: f32 = 2.0;

fn draw_toolbar(c: &mut Canvas, w: &Workspace, b: &BrowserPane, bar: Rect) {
    let ui = c.ui();
    let tab = b.active_tab();
    let cy = bar.y + bar.h / 2.0;
    let track_h = BTN + 2.0 * TRACK_PAD;
    let track_y = cy - track_h / 2.0;
    let track_fill = over(ui.text.with_alpha(0.035), ui.pane);

    let left_track = Rect::new(bar.x + PAD, track_y, 3.0 * BTN + 2.0 * TRACK_PAD, track_h);
    c.s.rect(left_track, track_fill, track_h / 2.0);
    let mut x = left_track.x + TRACK_PAD;
    let left_btns = [
        (Hit::Back(b.pane), tab.can_back, back_icon as fn(&mut Scene, f32, f32, f32, Rgba), Said::from(words::back())),
        (Hit::Forward(b.pane), tab.can_forward, fwd_icon, Said::from(words::forward())),
        (Hit::Reload(b.pane), true, reload_icon, Said::from(words::reload())),
    ];
    for (hit, enabled, icon, tip) in left_btns {
        draw_nav_btn(c.s, c.look, NavBtn { at: Rect::new(x, cy - BTN / 2.0, BTN, BTN), hit, enabled, icon, tip });
        x += BTN;
    }
    x = left_track.right() + PAD;

    let right_track_w = 2.0 * BTN + 2.0 * TRACK_PAD;
    let right_track = Rect::new(bar.right() - PAD - right_track_w, track_y, right_track_w, track_h);
    c.s.rect(right_track, track_fill, track_h / 2.0);
    let close_at = Rect::new(right_track.right() - TRACK_PAD - BTN, cy - BTN / 2.0, BTN, BTN);
    draw_nav_btn(
        c.s,
        c.look,
        NavBtn { at: close_at, hit: Hit::Close(b.pane), enabled: true, icon: cross, tip: words::close().into() },
    );
    let ext_at = Rect::new(close_at.x - BTN, cy - BTN / 2.0, BTN, BTN);
    draw_nav_btn(
        c.s,
        c.look,
        NavBtn {
            at: ext_at,
            hit: Hit::OpenExternal(b.pane),
            enabled: true,
            icon: external_icon,
            tip: words::open_external().into(),
        },
    );
    let right = draw_driving_controls(c, b, right_track.x - PAD, cy);

    let addr = Rect::new(x, cy - 12.0, (right - x).max(40.0), 24.0);
    draw_address_bar(c, w, b, addr);
}

pub(super) fn draw_nav_btn(s: &mut Scene, look: &Look, btn: NavBtn) {
    let ui = &look.theme.ui;
    let target = Target::Browser(btn.hit);
    let hovered = btn.enabled && look.hover.as_ref() == Some(&target);
    if hovered {
        s.rect(btn.at, over(ui.text.with_alpha(0.12), ui.pane), BTN / 2.0);
    }
    let colour = if !btn.enabled {
        ui.muted.with_alpha(0.4)
    } else if hovered {
        ui.pane_bar_title
    } else {
        ui.pane_bar_action
    };
    (btn.icon)(s, btn.at.x + btn.at.w / 2.0, btn.at.y + btn.at.h / 2.0, 12.0, colour);
    s.hit_area(btn.at, target, look.show(btn.tip));
}

fn draw_address_bar(c: &mut Canvas, w: &Workspace, b: &BrowserPane, at: Rect) {
    let tab = b.active_tab();
    let editable = b.address_editable();
    let ui = c.ui();
    let size = c.look.ui_size * 12.0 / 13.0;
    let fill = over(ui.text.with_alpha(if tab.editing_address { 0.085 } else { 0.045 }), ui.pane);
    let radius = at.h / 2.0;
    if tab.editing_address {
        c.s.boxed(at, fill, ui.accent, 1.0, radius);
    } else {
        c.s.rect(at, fill, radius);
    }

    let (label, is_hint) = address_label(c.look, w, b);
    let colour = if is_hint { ui.muted } else { ui.text };
    let fitted = c.fonts.fit_shown(Face::Ui, size, label, (at.w - 20.0).max(0.0));
    let text_w = c.fonts.measure(Face::Ui, size, fitted.text());
    let base_y = baseline(c.fonts, Face::Ui, size, at.y, at.h);
    if tab.editing_address && tab.address_selected && !is_hint && text_w > 0.0 {
        c.s.rect(
            Rect::new(at.x + 8.0, at.y + 4.0, (text_w + 4.0).min(at.w - 16.0), at.h - 8.0),
            ui.accent.with_alpha(0.28),
            3.0,
        );
    }
    c.s.items.push(Item::Text {
        x: at.x + 10.0,
        baseline: base_y,
        face: Face::Ui,
        size,
        spacing: 0.0,
        colour,
        text: fitted,
    });
    if tab.editing_address && !tab.address_selected && editable {
        let cx = (at.x + 10.0 + text_w + 1.0).min(at.right() - 6.0);
        c.s.rect(Rect::new(cx, at.y + 5.0, 1.5, at.h - 10.0), ui.accent, 0.5);
    }
    if editable {
        c.s.hit_area(at, Target::Browser(Hit::Address(b.pane)), c.look.show(words::address_hint()));
    }
}

fn address_label(look: &Look, w: &Workspace, b: &BrowserPane) -> (Shown, bool) {
    let tab = b.active_tab();
    if tab.editing_address && b.address_editable() {
        return (look.show(Theirs::address(&tab.address)), false);
    }
    match &b.mode {
        BrowserMode::Preview { machine, remote_port, .. } => {
            (preview_address_label(look, w, machine, *remote_port), false)
        }
        BrowserMode::Agent { .. } => (agent_address_label(look, &tab.url), false),
        BrowserMode::Browse if tab.address.is_empty() => (look.show(words::address_hint()), true),
        BrowserMode::Browse => (look.show(Theirs::address(&tab.address)), false),
        BrowserMode::RemoteDesktop { .. } => (Shown::default(), true),
    }
}

fn preview_address_label(look: &Look, w: &Workspace, machine: &crate::model::machines::MachineId, port: u16) -> Shown {
    let mname = w.machines.get(machine).map(|m| m.name.as_str()).unwrap_or("");
    let text = if machine == w.machines.local_id() || mname.is_empty() {
        format!("Preview · localhost:{port}")
    } else {
        format!("Preview · {mname} · localhost:{port}")
    };
    look.show(Theirs::address(text))
}

fn agent_address_label(look: &Look, url: &str) -> Shown {
    let text =
        if url.is_empty() || url == "about:blank" { "Agent Browser".to_string() } else { format!("Agent · {url}") };
    look.show(Theirs::address(text))
}

pub(super) fn draw_runtime_body(c: &mut Canvas, b: &BrowserPane, body: Rect, radius: f32) {
    draw_body(c, b, body, radius);
}

fn draw_body(c: &mut Canvas, b: &BrowserPane, body: Rect, radius: f32) {
    let tab = b.active_tab();
    let preview_waiting = matches!(b.mode, BrowserMode::Preview { local_port: None, .. });
    match &b.status {
        RuntimeStatus::Ready if !preview_waiting => {
            c.s.items.push(Item::Surface { id: tab.id.0, rect: body, radius });
            c.s.unnamed_area(body, Target::Browser(Hit::Viewport(b.pane)));
            if tab.url == "about:blank" && tab.frame_seq == 0 {
                let card = StatusCard {
                    title: c.look.show(words::browser()),
                    sub: Some(c.look.show(words::address_hint())),
                    progress: None,
                    button: None,
                };
                draw_centred_status(c, body, card);
            }
        }
        RuntimeStatus::Ready | RuntimeStatus::Starting => draw_centred_status(
            c,
            body,
            StatusCard { title: c.look.show(words::starting()), sub: None, progress: Some(None), button: None },
        ),
        RuntimeStatus::Installing(prog) => draw_centred_status(
            c,
            body,
            StatusCard {
                title: c.look.show(words::installing()),
                sub: Some(c.look.show(Said::AsSent(prog.step.clone()))),
                progress: Some(prog.fraction()),
                button: None,
            },
        ),
        RuntimeStatus::NotInstalled => draw_centred_status(
            c,
            body,
            StatusCard {
                title: c.look.show(words::title_not_installed()),
                sub: Some(c.look.show(words::install_hint())),
                progress: None,
                button: Some((c.look.show(words::install()), Hit::Install(b.pane))),
            },
        ),
        RuntimeStatus::Failed(err) => draw_centred_status(
            c,
            body,
            StatusCard {
                title: c.look.show(words::browser()),
                sub: Some(c.look.show(Said::AsSent(err.clone()))),
                progress: None,
                button: Some((c.look.show(words::retry()), Hit::Install(b.pane))),
            },
        ),
    }
}

fn draw_centred_status(c: &mut Canvas, body: Rect, card: StatusCard) {
    let ui = c.ui();
    let cx = body.x + body.w / 2.0;
    let max_w = (body.w - 48.0).max(80.0);
    let now = Instant::now();
    let mut y = body.y + (body.h / 2.0 - 58.0).max(24.0);
    if card.progress.is_some() {
        spinner(c.s, cx, y, 24.0, ui.accent, now);
    } else {
        globe_icon(c.s, cx, y, 28.0, ui.accent);
    }
    y += 26.0;

    let title_sz = c.look.ui_size * 15.0 / 13.0;
    draw_centred_line(c, cx, y, (Face::UiSemibold, title_sz, ui.text, max_w), card.title);
    y += 28.0;

    if let Some(sub) = card.sub {
        let sub_sz = c.look.ui_size * 12.0 / 13.0;
        draw_centred_line(c, cx, y, (Face::Ui, sub_sz, ui.secondary, max_w), sub);
        y += 26.0;
    }

    if let Some(frac) = card.progress {
        let bar_w = (body.w - 64.0).clamp(120.0, 260.0);
        draw_progress_bar(c.s, Rect::new(cx - bar_w / 2.0, y + 2.0, bar_w, 6.0), ui, frac, now);
        y += 20.0;
    }

    if let Some((label, hit)) = card.button {
        draw_action_pill(c, cx, y + 4.0, label, hit);
    }
}

pub(super) fn draw_centred_line(c: &mut Canvas, cx: f32, y: f32, style: (Face, f32, Rgba, f32), text: Shown) {
    let (face, size, colour, max_w) = style;
    let fitted = c.fonts.fit_shown(face, size, text, max_w);
    let w = c.fonts.measure(face, size, fitted.text());
    c.s.items.push(Item::Text {
        x: cx - w / 2.0,
        baseline: baseline(c.fonts, face, size, y, 22.0),
        face,
        size,
        spacing: 0.0,
        colour,
        text: fitted,
    });
}

pub(super) fn draw_action_pill(c: &mut Canvas, cx: f32, y: f32, label: Shown, hit: Hit) {
    let ui = c.ui();
    let sz = c.look.ui_size;
    let lw = c.fonts.measure(Face::UiSemibold, sz, label.text());
    let btn = Rect::new(cx - (lw + 32.0) / 2.0, y, lw + 32.0, 32.0);
    let target = Target::Browser(hit);
    let hovered = c.look.hover.as_ref() == Some(&target);
    let fill = if hovered { ui.accent } else { ui.accent.with_alpha(0.88) };
    c.s.rect(btn, fill, 8.0);
    c.s.items.push(Item::Text {
        x: btn.x + 16.0,
        baseline: baseline(c.fonts, Face::UiSemibold, sz, btn.y, btn.h),
        face: Face::UiSemibold,
        size: sz,
        spacing: 0.0,
        colour: ui.text_on_accent,
        text: label.clone(),
    });
    c.s.hit_area(btn, target, label);
}

fn back_icon(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let stroke = (2.0 * k).max(1.2);
    s.line((cx + 3.0 * k, cy - 6.0 * k), (cx - 3.0 * k, cy), stroke, colour);
    s.line((cx - 3.0 * k, cy), (cx + 3.0 * k, cy + 6.0 * k), stroke, colour);
}

fn fwd_icon(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let stroke = (2.0 * k).max(1.2);
    s.line((cx - 3.0 * k, cy - 6.0 * k), (cx + 3.0 * k, cy), stroke, colour);
    s.line((cx + 3.0 * k, cy), (cx - 3.0 * k, cy + 6.0 * k), stroke, colour);
}

pub(super) fn reload_icon(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let stroke = (2.0 * k).max(1.2);
    let r = 6.5 * k;
    s.boxed(Rect::new(cx - r, cy - r, 2.0 * r, 2.0 * r), Rgba::default(), colour, stroke, r);
    s.line((cx + r - 3.5 * k, cy - 3.0 * k), (cx + r + 1.0 * k, cy - 1.5 * k), stroke, colour);
}

pub(super) fn external_icon(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let stroke = (1.8 * k).max(1.1);
    s.line((cx - 4.0 * k, cy + 4.0 * k), (cx + 4.0 * k, cy - 4.0 * k), stroke, colour);
    s.line((cx, cy - 4.0 * k), (cx + 4.0 * k, cy - 4.0 * k), stroke, colour);
    s.line((cx + 4.0 * k, cy - 4.0 * k), (cx + 4.0 * k, cy), stroke, colour);
}
