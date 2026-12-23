//! An extension's screenshots: a row of small ones on its page, each
//! opening large over the window.
use super::*;
use crate::{model::icon::Icon, ui::scene::Item};

/// The tallest a small screenshot is, and the room between two.
const THUMB: f32 = 160.;
const GAP: f32 = 12.;
/// Around a large screenshot, and under it for its buttons.
const MARGIN: f32 = 40.;
const FOOT: f32 = 64.;

/// The small screenshots across `top`, all in one row; where the page goes on.
pub(super) fn strip(c: &mut Canvas, p: &Panel, top: Rect, images: &[Icon]) -> Rect {
    let shapes: Vec<f32> = images.iter().map(|image| image.size().0 / image.size().1).collect();
    let room = top.w - GAP * images.len().saturating_sub(1) as f32;
    let height = (room / shapes.iter().sum::<f32>()).min(THUMB);
    let mut x = top.x;
    for (i, (image, shape)) in images.iter().zip(shapes).enumerate() {
        let r = Rect { x, w: height * shape, h: height, ..top };
        let hit = Hit::Browse(Nav::Image(Some(i)));
        let target = Target::Panel(p.generation, hit);
        picture(c, r, image);
        let marked = p.browser.focus == Some(hit) || c.look.hover.as_ref() == Some(&target);
        let edge = if marked { c.ui().focus } else { c.ui().dialog_border };
        c.s.boxed(r, edge.with_alpha(0.), edge, 1., 0.);
        c.s.hit_area(r, target, format!("Screenshot {} of {}", i + 1, images.len()));
        x = r.right() + GAP;
    }
    below(top, height)
}

/// The screenshot opened large, over everything in the window; a click
/// anywhere but its buttons puts it away.
pub(in crate::ui) fn enlarged(s: &mut Scene, p: &Panel, look: &Look, fonts: &mut Fonts) {
    let Some((index, images)) = p.browser.enlarged() else { return };
    let mut c = Canvas { s, look, fonts };
    let ui = c.ui();
    let (w, h) = c.s.size;
    let window = Rect::new(0., 0., w, h);
    c.s.cursor = None;
    c.s.extension_controls.clear();
    c.s.rect(window, ui.window.with_alpha(0.95), 0.);
    c.s.hit_area(window, Target::Panel(p.generation, Hit::Browse(Nav::Image(None))), "Close screenshot");
    let image = &images[index];
    picture(&mut c, largest(image.size(), window.inset(MARGIN, MARGIN, FOOT, MARGIN)), image);
    let foot = Rect::new(0., h - FOOT + 15., w, 34.);
    let count = format!("{} / {}", index + 1, images.len());
    let set = Type { face: Face::UiMedium, size: look.ui_size, colour: ui.secondary };
    let hint = if images.len() > 1 { count } else { "Esc or click to close".into() };
    let middle = (w - c.measure(set, &hint)) / 2.;
    c.text(Rect { x: middle, ..foot }, set, hint);
    if images.len() > 1 {
        let step = |by| Nav::Image(Some((index + by) % images.len()));
        nav(&mut c, p, Rect { x: w / 2. - 142., w: 92., ..foot }, step(images.len() - 1), "Previous");
        nav(&mut c, p, Rect { x: w / 2. + 50., w: 92., ..foot }, step(1), "Next");
    }
}

/// A picture `size` as large as `room` holds, never past its own pixels, centred.
fn largest(size: (f32, f32), room: Rect) -> Rect {
    let k = (room.w / size.0).min(room.h / size.1).clamp(0., 1.);
    let (w, h) = (size.0 * k, size.1 * k);
    Rect::new(room.x + (room.w - w) / 2., room.y + (room.h - h) / 2., w, h)
}

fn picture(c: &mut Canvas, rect: Rect, image: &Icon) {
    c.s.items.push(Item::Svg { rect, svg: image.clone(), dulled: false, alpha: 1. });
}

#[test]
fn a_large_screenshot_keeps_its_shape_inside_the_room() {
    let room = Rect::new(40., 40., 800., 400.);
    assert_eq!(largest((1600., 400.), room), Rect::new(40., 140., 800., 200.));
    assert_eq!(largest((400., 800.), room), Rect::new(340., 40., 200., 400.));
    assert_eq!(largest((100., 50.), room), Rect::new(390., 215., 100., 50.), "never blown up");
}
