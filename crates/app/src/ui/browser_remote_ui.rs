//! Frameless TailRemote Remote Desktop chrome and setup/status cards rendered
//! inside an embedded Browser pane when `BrowserMode::RemoteDesktop` is active.

use super::browser::{
    BTN, GAP, NavBtn, PAD, draw_action_pill, draw_centred_line, draw_nav_btn, draw_runtime_body, external_icon,
    reload_icon,
};
use super::canvas::Canvas;
use super::panebar::icons::{cross, monitor_icon};
use super::scene::{Item, Target, baseline, over};
use super::text::Face;
use crate::language::messages::browser as words;
use crate::language::{Said, Shown, Theirs};
use crate::model::browser::tailremote::RemoteDesktopStatus;
use crate::model::browser::{BrowserMode, BrowserPane, Hit, RuntimeStatus};
use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;

/// Draw the slim frameless header for a Remote Desktop pane (no URL bar or Back/Forward).
pub(super) fn draw_toolbar(c: &mut Canvas, w: &Workspace, b: &BrowserPane, bar: Rect) {
    let BrowserMode::RemoteDesktop { machine, status, .. } = &b.mode else { return };
    let cy = bar.y + bar.h / 2.0;
    let ui = c.ui();

    let mut right = bar.right() - PAD;
    let close_at = Rect::new(right - BTN, cy - BTN / 2.0, BTN, BTN);
    draw_nav_btn(
        c.s,
        c.look,
        NavBtn { at: close_at, hit: Hit::Close(b.pane), enabled: true, icon: cross, tip: words::close().into() },
    );
    right = close_at.x - GAP;

    let ready = matches!(status, RemoteDesktopStatus::Ready { .. });
    let ext_at = Rect::new(right - BTN, cy - BTN / 2.0, BTN, BTN);
    draw_nav_btn(
        c.s,
        c.look,
        NavBtn {
            at: ext_at,
            hit: Hit::OpenExternal(b.pane),
            enabled: ready,
            icon: external_icon,
            tip: words::open_external().into(),
        },
    );
    right = ext_at.x - GAP;

    let reconnect_at = Rect::new(right - BTN, cy - BTN / 2.0, BTN, BTN);
    draw_nav_btn(
        c.s,
        c.look,
        NavBtn {
            at: reconnect_at,
            hit: Hit::Reload(b.pane),
            enabled: true,
            icon: reload_icon,
            tip: words::desktop_reconnect().into(),
        },
    );
    right = reconnect_at.x - PAD;

    let mut x = bar.x + PAD + 4.0;
    monitor_icon(c.s, x + 6.0, cy, 13.0, ui.pane_bar_action);
    x += 18.0;
    let dot_colour = status_dot_colour(ui, status);
    c.s.dot(x + 3.0, cy, 6.0, dot_colour);
    x += 12.0;

    let mname = w.machines.get(machine).map(|m| m.name.as_str()).unwrap_or(machine.as_str());
    let heading = format!("{} · {mname}", c.look.show(words::remote_desktop()).text());
    let sz = c.look.ui_size * 12.0 / 13.0;
    let fitted = c.fonts.fit_shown(Face::UiSemibold, sz, c.look.show(Theirs::name(heading)), (right - x).max(40.0));
    c.s.items.push(Item::Text {
        x,
        baseline: baseline(c.fonts, Face::UiSemibold, sz, bar.y, bar.h),
        face: Face::UiSemibold,
        size: sz,
        spacing: 0.0,
        colour: ui.pane_bar_title,
        text: fitted,
    });
}

/// Draw either the live Remote Desktop `Item::Surface` or a centred status/setup card.
pub(super) fn draw_body(c: &mut Canvas, w: &Workspace, b: &BrowserPane, body: Rect, radius: f32) {
    let BrowserMode::RemoteDesktop { machine, status, .. } = &b.mode else { return };
    if matches!(status, RemoteDesktopStatus::Ready { .. }) {
        if matches!(b.status, RuntimeStatus::Ready) {
            c.s.items.push(Item::Surface { id: b.active_id().0, rect: body, radius });
            c.s.unnamed_area(body, Target::Browser(Hit::Viewport(b.pane)));
        } else {
            draw_runtime_body(c, b, body, radius);
        }
        return;
    }

    let mname = w.machines.get(machine).map(|m| m.name.as_str()).unwrap_or(machine.as_str());
    let card = match status {
        RemoteDesktopStatus::Checking => {
            DesktopCard { title: c.look.show(words::desktop_checking()), sub: None, primary: None, secondary: None }
        }
        RemoteDesktopStatus::Starting => {
            DesktopCard { title: c.look.show(words::desktop_starting()), sub: None, primary: None, secondary: None }
        }
        RemoteDesktopStatus::Stopped => DesktopCard {
            title: c.look.show(words::desktop_stopped(Theirs::name(mname))),
            sub: None,
            primary: Some((c.look.show(words::desktop_start()), Hit::RemoteDesktopStart(b.pane))),
            secondary: None,
        },
        RemoteDesktopStatus::NotInstalled => DesktopCard {
            title: c.look.show(words::desktop_not_installed(Theirs::name(mname))),
            sub: Some(c.look.show(words::desktop_not_installed_hint())),
            primary: Some((c.look.show(words::desktop_install()), Hit::RemoteDesktopInstall(b.pane))),
            secondary: Some((c.look.show(words::desktop_open_github()), Hit::RemoteDesktopDocs(b.pane))),
        },
        RemoteDesktopStatus::Failed(err) => DesktopCard {
            title: c.look.show(words::remote_desktop()),
            sub: Some(c.look.show(Said::AsSent(err.clone()))),
            primary: Some((c.look.show(words::retry()), Hit::RemoteDesktopRetry(b.pane))),
            secondary: None,
        },
        RemoteDesktopStatus::Ready { .. } => return,
    };
    draw_desktop_card(c, body, card);
}

struct DesktopCard {
    title: Shown,
    sub: Option<Shown>,
    primary: Option<(Shown, Hit)>,
    secondary: Option<(Shown, Hit)>,
}

fn draw_desktop_card(c: &mut Canvas, body: Rect, card: DesktopCard) {
    let ui = c.ui();
    let cx = body.x + body.w / 2.0;
    let max_w = (body.w - 48.0).max(80.0);
    let mut y = body.y + (body.h / 2.0 - 56.0).max(24.0);
    monitor_icon(c.s, cx, y, 30.0, ui.accent);
    y += 28.0;

    let title_sz = c.look.ui_size * 15.0 / 13.0;
    draw_centred_line(c, cx, y, (Face::UiSemibold, title_sz, ui.text, max_w), card.title);
    y += 28.0;

    if let Some(sub) = card.sub {
        let sub_sz = c.look.ui_size * 12.0 / 13.0;
        draw_centred_line(c, cx, y, (Face::Ui, sub_sz, ui.secondary, max_w), sub);
        y += 32.0;
    }

    match (card.primary, card.secondary) {
        (Some((p_lbl, p_hit)), Some((s_lbl, s_hit))) => {
            let sz = c.look.ui_size;
            let pw = c.fonts.measure(Face::UiSemibold, sz, p_lbl.text()) + 32.0;
            let sw = c.fonts.measure(Face::UiSemibold, sz, s_lbl.text()) + 28.0;
            let total = pw + 10.0 + sw;
            let x0 = cx - total / 2.0;
            draw_action_pill(c, x0 + pw / 2.0, y, p_lbl, p_hit);
            draw_secondary_pill(c, Rect::new(x0 + pw + 10.0, y, sw, 32.0), s_lbl, s_hit);
        }
        (Some((p_lbl, p_hit)), None) => draw_action_pill(c, cx, y, p_lbl, p_hit),
        _ => {}
    }
}

fn draw_secondary_pill(c: &mut Canvas, btn: Rect, label: Shown, hit: Hit) {
    let ui = c.ui();
    let sz = c.look.ui_size;
    let target = Target::Browser(hit);
    let hovered = c.look.hover.as_ref() == Some(&target);
    let fill = over(ui.text.with_alpha(if hovered { 0.14 } else { 0.08 }), ui.pane);
    c.s.boxed(btn, fill, ui.border, 1.0, 8.0);
    c.s.items.push(Item::Text {
        x: btn.x + 14.0,
        baseline: baseline(c.fonts, Face::UiSemibold, sz, btn.y, btn.h),
        face: Face::UiSemibold,
        size: sz,
        spacing: 0.0,
        colour: ui.text,
        text: label.clone(),
    });
    c.s.hit_area(btn, target, label);
}

fn status_dot_colour(ui: &crate::model::theme::UiColours, status: &RemoteDesktopStatus) -> Rgba {
    match status {
        RemoteDesktopStatus::Ready { .. } => ui.accent,
        RemoteDesktopStatus::Failed(_) => ui.needs_you_text,
        RemoteDesktopStatus::Checking
        | RemoteDesktopStatus::Starting
        | RemoteDesktopStatus::Stopped
        | RemoteDesktopStatus::NotInstalled => ui.muted,
    }
}
