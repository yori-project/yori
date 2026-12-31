//! The sidebar's marks: a row's icon, a machine's state dot and icon, the
//! star, the spinner, a person's avatar and the rail's icons. Its own
//! module as the marks the rows, the rail and other views draw alike.

use super::{cap, prompt_height, text};
use crate::language::Theirs;
use crate::model::layout::Rect;
use crate::model::machines::{MachineView, Reach};
use crate::model::presence::Avatar;
use crate::model::theme::Rgba;
use crate::ui::scene::{Look, Scene, baseline};
use crate::ui::text::{Face, Fonts};

/// A row's icon left at `x`, sitting on the text whose baseline is `b`
/// (its `size`), as tall as that text's capitals: the
/// agent's mark, else `>_`; dulled unless `bright`. Where it ends.
#[allow(clippy::too_many_arguments)]
pub(crate) fn row_icon(
    s: &mut Scene,
    fonts: &mut Fonts,
    look: &Look,
    agent: Option<&crate::model::catalog::Mark>,
    bright: bool,
    x: f32,
    b: f32,
    size: f32,
    colour: Rgba,
) -> f32 {
    let c = cap(size);
    match agent {
        Some(mark) => {
            // A mark is square: a little taller than the capitals, centred on them.
            let m = c + 3.0;
            let mark = if bright { mark.clone() } else { mark.dulled() };
            crate::ui::scene::mark(s, fonts, look, &mark, Rect::new(x, b - c / 2.0 - m / 2.0, m, m));
            x + m
        }
        // Under the capitals, its bottom on the baseline, centred on them.
        None => {
            let h = prompt_height(size);
            let end = crate::ui::files::prompt_icon(s, x, b - (c - h) / 2.0, h, colour);
            end.max(x + c)
        }
    }
}

/// What a machine is, as its icon draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Device {
    /// The machine the app runs on: a monitor.
    Desktop,
    /// Local hardware-isolated sandbox VM: a monitor with a shield inside.
    SecureDesktop,
    /// Every other: two boxes, one on the other.
    Server,
}

/// A machine's state dot: green when local or connected, the dulled
/// working colour when not answering, grey offline, red when it refuses
/// this machine; a grey ring while connecting or not checked.
pub(crate) fn state_dot(s: &mut Scene, look: &Look, cx: f32, cy: f32, reach: &Reach) {
    let ui = &look.theme.ui;
    let d = 7.0;
    match reach {
        Reach::Local | Reach::Online { .. } => s.dot(cx, cy, d, ui.running),
        Reach::NotAnswering => s.dot(cx, cy, d, ui.unreachable),
        Reach::Offline { .. } => s.dot(cx, cy, d, ui.exited),
        Reach::NotTrusted { .. } => s.dot(cx, cy, d, ui.needs_you),
        Reach::Connecting | Reach::NotChecked => {
            s.boxed(Rect::new(cx - d / 2.0, cy - d / 2.0, d, d), Rgba::default(), ui.exited, 1.5, d / 2.0)
        }
    }
}

pub(super) fn device(m: &MachineView) -> Device {
    if m.is_sandbox {
        Device::SecureDesktop
    } else if m.kind == crate::model::machines::Kind::Local {
        Device::Desktop
    } else {
        Device::Server
    }
}

/// A secure computer icon (monitor with shield), for the Mac Sandbox sidebar
/// row and the inline Trust protection section in Settings → Machines.
pub(crate) fn secure_computer_icon(s: &mut Scene, x: f32, y: f32, size: f32, colour: Rgba) {
    machine_icon(s, Device::SecureDesktop, x, y, size, colour);
}

/// A server's icon (two boxes, one on the other), for an SSH host in Add
/// a machine.
pub(crate) fn server_icon(s: &mut Scene, x: f32, y: f32, size: f32, colour: Rgba) {
    machine_icon(s, Device::Server, x, y, size, colour);
}

/// A machine's state colour: green when this one or
/// connected, the dulled working colour when not answering, grey offline,
/// red when it refuses this machine, a fainter grey while connecting or
/// not checked.
pub(super) fn state_colour(look: &Look, reach: &Reach) -> Rgba {
    let ui = &look.theme.ui;
    match reach {
        Reach::Local | Reach::Online { .. } => ui.running,
        Reach::NotAnswering => ui.unreachable,
        Reach::Offline { .. } => ui.exited,
        Reach::NotTrusted { .. } => ui.needs_you,
        Reach::Connecting | Reach::NotChecked => ui.exited.with_alpha(0.6),
    }
}

/// A machine's icon in a box of `size` at `(x, y)`: a
/// monitor for this machine, two boxes for the others, stroked in its
/// state's colour; heading its row, it keeps the heavier 1.5 px.
pub(super) fn machine_icon(s: &mut Scene, device: Device, x: f32, y: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let st = if size >= 16.0 { 1.5 } else { crate::ui::files::STROKE };
    let at = |px: f32, py: f32| (x + px * k, y + py * k);
    let rect = |s: &mut Scene, x0: f32, y0: f32, x1: f32, y1: f32| {
        s.boxed(Rect::new(x + x0 * k, y + y0 * k, (x1 - x0) * k, (y1 - y0) * k), Rgba::default(), colour, st, 2.0 * k);
    };
    match device {
        Device::Desktop => {
            rect(s, 3.5, 4.0, 20.5, 15.5);
            s.line(at(12.0, 15.5), at(12.0, 19.5), st, colour);
            s.line(at(8.0, 19.5), at(16.0, 19.5), st, colour);
        }
        Device::SecureDesktop => {
            rect(s, 3.0, 3.5, 21.0, 15.8);
            s.line(at(12.0, 15.8), at(12.0, 19.8), st, colour);
            s.line(at(8.0, 19.8), at(16.0, 19.8), st, colour);
            let shield: [(f32, f32); 6] =
                [(12.0, 5.8), (15.2, 7.0), (15.0, 10.2), (12.0, 13.4), (9.0, 10.2), (8.8, 7.0)];
            let centre = at(12.0, 9.5);
            for i in 0..shield.len() {
                s.triangle(
                    [
                        centre,
                        at(shield[i].0, shield[i].1),
                        at(shield[(i + 1) % shield.len()].0, shield[(i + 1) % shield.len()].1),
                    ],
                    colour,
                );
            }
        }
        Device::Server => {
            rect(s, 4.0, 3.5, 20.0, 11.0);
            rect(s, 4.0, 13.0, 20.0, 20.5);
            s.dot(x + 8.0 * k, y + 7.25 * k, 2.5 * k, colour);
            s.dot(x + 8.0 * k, y + 16.75 * k, 2.5 * k, colour);
        }
    }
}

/// The star's ten corners on the 24-unit grid (the board's path).
const STAR: [(f32, f32); 10] = [
    (12.0, 3.0),
    (14.7, 8.6),
    (20.8, 9.5),
    (16.4, 13.8),
    (17.4, 19.9),
    (12.0, 17.0),
    (6.6, 19.9),
    (7.6, 13.8),
    (3.2, 9.5),
    (9.3, 8.6),
];

/// A star in a box of `size` at `(x, y)`: filled, or its outline.
pub(crate) fn star(s: &mut Scene, x: f32, y: f32, size: f32, filled: bool, colour: Rgba) {
    let k = size / 24.0;
    let at = |(px, py): (f32, f32)| (x + px * k, y + py * k);
    if filled {
        let centre = at((12.0, 12.4));
        for i in 0..STAR.len() {
            s.triangle([centre, at(STAR[i]), at(STAR[(i + 1) % STAR.len()])], colour);
        }
    } else {
        for i in 0..STAR.len() {
            s.line(at(STAR[i]), at(STAR[(i + 1) % STAR.len()]), crate::ui::files::STROKE, colour);
        }
    }
}

/// A person's 16 px avatar in a sidebar row: their full
/// colour, their initials on it, ringed 1.5 px in `ring` (the row's
/// colour) unless that is clear.
pub(super) fn avatar(s: &mut Scene, look: &Look, fonts: &mut Fonts, a: &Avatar, place: Rect, ring: Rgba, alpha: f32) {
    let colour = look.theme.members[a.colour.min(look.theme.members.len() - 1)];
    let width = if ring.a == 0 { 0.0 } else { 1.5 };
    s.boxed(place, colour.colour.with_alpha(alpha), ring, width, place.w / 2.0);
    let tiny = look.ui_size * if a.initials.chars().count() > 1 { 7.5 } else { 9.0 } / 13.0;
    let lw = fonts.measure(Face::UiSemibold, tiny, &a.initials);
    let b = baseline(fonts, Face::UiSemibold, tiny, place.y, place.h);
    let x = (place.x + (place.w - lw) / 2.0).round();
    let initials = look.theme.initials(a.colour);
    text(s, x, b, Face::UiSemibold, tiny, initials.with_alpha(alpha), look.show(Theirs::initials(&a.initials)));
}

/// A spinner of ours: eight dots round a circle, the lit
/// one turning eight times a second, the rest fading behind it.
pub(crate) fn spinner(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba, now: std::time::Instant) {
    use std::sync::OnceLock;
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    let start = *START.get_or_init(|| now);
    let step = (now.duration_since(start).as_millis() / 125 % 8) as i32;
    let r = size / 2.0 - 1.5;
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4 - std::f32::consts::FRAC_PI_2;
        let age = (step - i).rem_euclid(8) as f32;
        let alpha = (1.0 - age / 8.0).max(0.15);
        s.dot(cx + r * a.cos(), cy + r * a.sin(), 2.4, colour.with_alpha(alpha));
    }
}

/// A rounded square with two eyes: the agents section, the rail and the
/// Agents view's tab.
pub(crate) fn agents_icon(s: &mut Scene, x: f32, y: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let stroke = crate::ui::files::STROKE;
    s.boxed(Rect::new(x + 4.0 * k, y + 5.0 * k, 16.0 * k, 14.0 * k), Rgba::default(), colour, stroke, 4.0 * k);
    s.dot(x + 9.5 * k, y + 12.0 * k, 2.6 * k, colour);
    s.dot(x + 14.5 * k, y + 12.0 * k, 2.6 * k, colour);
}

/// A plus: add a machine (the rail, and the footer beside the update pill).
pub(crate) fn plus(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let d = 7.0 * k;
    s.line((cx - d, cy), (cx + d, cy), crate::ui::files::STROKE, colour);
    s.line((cx, cy - d), (cx, cy + d), crate::ui::files::STROKE, colour);
}
